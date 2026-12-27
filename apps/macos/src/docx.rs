//! Writes a text as a Word document.

use std::fmt::Write as _;
use std::io::Cursor;
use std::ops::Range;

use gpui_markdown_editor::{Alignment, Block, BlockKind, Document, FirstLine, Inline, Look, Mark};

const NAMESPACES: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" \
xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"";
const RELATIONS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const HEADER: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>";
/// The width of the text in pixels: A4 without its margins of an inch.
const TEXT_WIDTH: u32 = 602;
const EMU_PER_PIXEL: u32 = 9525;
/// Twentieths of a point.
const INDENT: usize = 720;
const BULLETS: usize = 1;

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            // Not allowed in XML.
            c if c.is_control() && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

/// Files in an archive without compression.
#[derive(Default)]
struct Archive {
    bytes: Vec<u8>,
    directory: Vec<u8>,
    count: u16,
}

impl Archive {
    fn add(&mut self, name: &str, content: &[u8]) {
        let offset = self.bytes.len() as u32;
        let mut entry: Vec<u8> = Vec::new();
        // Version, flags (UTF-8 names), method, time and date.
        for value in [20u16, 0x800, 0, 0, 0x21] {
            entry.extend(value.to_le_bytes());
        }
        let size = content.len() as u32;
        for value in [crc32fast::hash(content), size, size] {
            entry.extend(value.to_le_bytes());
        }
        for value in [name.len() as u16, 0] {
            entry.extend(value.to_le_bytes());
        }
        self.bytes.extend(b"PK\x03\x04");
        self.bytes.extend(&entry);
        self.bytes.extend(name.as_bytes());
        self.bytes.extend(content);
        self.directory.extend(b"PK\x01\x02");
        self.directory.extend(20u16.to_le_bytes());
        self.directory.extend(&entry);
        // Comment, disk and attributes.
        self.directory.extend([0; 10]);
        self.directory.extend(offset.to_le_bytes());
        self.directory.extend(name.as_bytes());
        self.count += 1;
    }

    fn finish(mut self) -> Vec<u8> {
        let offset = self.bytes.len() as u32;
        self.bytes.extend(&self.directory);
        self.bytes.extend(b"PK\x05\x06");
        for value in [0, 0, self.count, self.count] {
            self.bytes.extend(value.to_le_bytes());
        }
        self.bytes
            .extend((self.directory.len() as u32).to_le_bytes());
        self.bytes.extend(offset.to_le_bytes());
        self.bytes.extend(0u16.to_le_bytes());
        self.bytes
    }
}

struct Writer<'a> {
    load_image: &'a dyn Fn(&str) -> Option<Vec<u8>>,
    /// Targets of links and pictures: type, target, whether it is outside.
    relations: Vec<(&'static str, String, bool)>,
    images: Vec<(String, Vec<u8>)>,
    footnotes: Vec<String>,
    /// The first number of every numbered list.
    lists: Vec<u32>,
    /// The number of the last item on every level.
    counts: Vec<u32>,
}

/// Writes `document` with its `title`. `load_image` gives the file for the
/// address of an image.
pub fn write(
    title: &str,
    document: &Document,
    load_image: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Vec<u8> {
    let mut writer = Writer {
        load_image,
        relations: ["styles", "numbering", "footnotes", "settings"]
            .map(|part| (part, format!("{part}.xml"), false))
            .into(),
        images: Vec::new(),
        footnotes: Vec::new(),
        lists: Vec::new(),
        counts: Vec::new(),
    };
    let mut body = String::new();
    if !title.trim().is_empty() {
        let _ = write!(
            body,
            "<w:p><w:pPr><w:pStyle w:val=\"Title\"/></w:pPr>{}</w:p>",
            run("", title)
        );
    }
    writer.blocks(document.blocks(), 0, "", &mut body);
    writer.package(&body)
}

fn run(properties: &str, text: &str) -> String {
    let mut out = String::from("<w:r>");
    if !properties.is_empty() {
        let _ = write!(out, "<w:rPr>{properties}</w:rPr>");
    }
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            out.push_str("<w:br/>");
        }
        let _ = write!(out, "<w:t xml:space=\"preserve\">{}</w:t>", escape(line));
    }
    out.push_str("</w:r>");
    out
}

impl Writer<'_> {
    fn relate(&mut self, kind: &'static str, target: String, outside: bool) -> usize {
        self.relations.push((kind, target, outside));
        self.relations.len()
    }

    fn inline(&mut self, inline: &Inline, look: Look) -> String {
        let text = inline.text();
        let mut cuts = vec![0, text.len()];
        for span in inline.marks() {
            cuts.extend([span.range.start, span.range.end]);
        }
        cuts.sort_unstable();
        cuts.dedup();
        let mut out = String::new();
        for window in cuts.windows(2) {
            let range = window[0]..window[1];
            out.push_str(&self.piece(inline, range, look));
        }
        out
    }

    /// The text in `range`, which has the same marks everywhere.
    fn piece(&mut self, inline: &Inline, range: Range<usize>, look: Look) -> String {
        let marks: Vec<&Mark> = inline
            .marks()
            .iter()
            .filter(|span| span.range.start <= range.start && range.end <= span.range.end)
            .map(|span| &span.mark)
            .collect();
        let has = |mark: Mark| marks.contains(&&mark);
        // Word expects the properties in this order.
        let mut properties = String::new();
        let font = marks.iter().find_map(|mark| match mark {
            Mark::Code => Some("Courier New"),
            Mark::Font(font) => Some(font.as_ref()),
            _ => None,
        });
        let link = marks.iter().find_map(|mark| match mark {
            Mark::Link { url, .. } => Some(url.to_string()),
            _ => None,
        });
        if let Some(font) = font {
            let font = escape(font);
            let _ = write!(
                properties,
                "<w:rFonts w:ascii=\"{font}\" w:hAnsi=\"{font}\" w:cs=\"{font}\"/>"
            );
        }
        for (mark, tag) in [
            (Mark::Bold, "<w:b/>"),
            (Mark::Italic, "<w:i/>"),
            (Mark::Strike, "<w:strike/>"),
        ] {
            if has(mark) {
                properties.push_str(tag);
            }
        }
        let color = marks.iter().find_map(|mark| match mark {
            Mark::Color(color) => Some(color.trim_start_matches('#')),
            _ => None,
        });
        if let Some(color) = color.or(link.as_ref().map(|_| "0563C1")) {
            let _ = write!(properties, "<w:color w:val=\"{color}\"/>");
        }
        if let Some(size) = look.size {
            let _ = write!(
                properties,
                "<w:sz w:val=\"{0}\"/><w:szCs w:val=\"{0}\"/>",
                size * 2
            );
        }
        if has(Mark::Underline) || link.is_some() {
            properties.push_str("<w:u w:val=\"single\"/>");
        }
        if has(Mark::Highlight) {
            properties.push_str("<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"FFF2A8\"/>");
        }
        if let Some(text) = marks.iter().find_map(|mark| match mark {
            Mark::Footnote(text) => Some(text.to_string()),
            _ => None,
        }) {
            return self.footnote(&text);
        }
        let run = run(&properties, &inline.text()[range]);
        match link {
            Some(url) => {
                let id = self.relate("hyperlink", url, true);
                format!("<w:hyperlink r:id=\"rId{id}\">{run}</w:hyperlink>")
            }
            None => run,
        }
    }

    fn footnote(&mut self, text: &str) -> String {
        let parsed = Document::parse(text);
        // The links of footnotes would need a list of their own.
        let mut inline = match parsed.blocks() {
            [block] if *block.kind() == BlockKind::Paragraph => block.content().clone(),
            _ => Inline::plain(text),
        };
        inline.retain_marks(|mark| !matches!(mark, Mark::Link { .. } | Mark::Footnote(_)));
        let content = self.inline(&inline, Look::default());
        self.footnotes.push(content);
        format!(
            "<w:r><w:rPr><w:vertAlign w:val=\"superscript\"/></w:rPr><w:footnoteReference w:id=\"{}\"/></w:r>",
            self.footnotes.len()
        )
    }

    fn paragraph(&mut self, block: &Block, properties: &str, extra: &str) -> String {
        let look = block.look();
        let align = match look.align {
            Alignment::Left => "",
            Alignment::Center => "<w:jc w:val=\"center\"/>",
            Alignment::Right => "<w:jc w:val=\"right\"/>",
            Alignment::Justify => "<w:jc w:val=\"both\"/>",
        };
        let spacing = look.spacing.map_or_else(String::new, |percent| {
            format!(
                "<w:spacing w:line=\"{}\" w:lineRule=\"auto\"/>",
                u32::from(percent) * 240 / 100
            )
        });
        let hanging = look.first_line == FirstLine::Hanging;
        let left = INDENT * (usize::from(look.indent) + usize::from(hanging));
        let first = match look.first_line {
            FirstLine::Even => String::new(),
            FirstLine::Indented => format!(" w:firstLine=\"{INDENT}\""),
            FirstLine::Hanging => format!(" w:hanging=\"{INDENT}\""),
        };
        // Lists and text in them have their own.
        let own = extra.is_empty() && (left > 0 || !first.is_empty());
        let indent = match own {
            true => format!("<w:ind w:left=\"{left}\"{first}/>"),
            false => String::new(),
        };
        // Word wants the numbering before the spacing, and that before the rest.
        let (numbering, extra) = match extra.starts_with("<w:numPr>") {
            true => (extra, ""),
            false => ("", extra),
        };
        let content = self.inline(block.content(), look);
        format!(
            "<w:p><w:pPr>{properties}{numbering}{spacing}{extra}{indent}{align}</w:pPr>{content}</w:p>"
        )
    }

    /// Writes blocks that are `level` lists deep. `style` is the paragraph
    /// style they inherit from a quote.
    fn blocks(&mut self, blocks: &[Block], level: usize, style: &str, out: &mut String) {
        self.counts.truncate(level);
        for block in blocks {
            let indent = match level {
                0 => String::new(),
                _ => format!("<w:ind w:left=\"{}\"/>", INDENT * level),
            };
            let mut inner = level;
            let mut inner_style = style;
            let ordered = matches!(block.kind(), BlockKind::OrderedItem { .. });
            if !ordered {
                self.counts.truncate(level);
            }
            match block.kind() {
                BlockKind::Heading(heading) => {
                    let heading = heading.saturating_sub(1).clamp(1, 3);
                    let style = format!("<w:pStyle w:val=\"Heading{heading}\"/>");
                    out.push_str(&self.paragraph(block, &style, &indent));
                }
                BlockKind::BulletItem | BlockKind::TaskItem { .. } | BlockKind::OrderedItem { .. } => {
                    inner = level + 1;
                    let list = match block.kind() {
                        BlockKind::OrderedItem { number } => self.list(*number, level),
                        _ => BULLETS,
                    };
                    let numbering = format!(
                        "<w:numPr><w:ilvl w:val=\"{}\"/><w:numId w:val=\"{list}\"/></w:numPr>",
                        level.min(8)
                    );
                    let mut item = self.paragraph(block, style, &numbering);
                    if let BlockKind::TaskItem { checked } = block.kind() {
                        let sign = run("", if *checked { "☑ " } else { "☐ " });
                        item = item.replacen("</w:pPr>", &format!("</w:pPr>{sign}"), 1);
                    }
                    out.push_str(&item);
                }
                BlockKind::Quote => {
                    inner_style = "<w:pStyle w:val=\"Quote\"/>";
                    if !block.content().is_empty() {
                        out.push_str(&self.paragraph(block, inner_style, ""));
                    }
                }
                BlockKind::CodeBlock { .. } => {
                    let _ = write!(
                        out,
                        "<w:p><w:pPr><w:pStyle w:val=\"Code\"/>{indent}</w:pPr>{}</w:p>",
                        run("", block.text())
                    );
                }
                BlockKind::Table(table) => {
                    let columns = table.rows.first().map_or(1, |row| row.len().max(1));
                    let width = TEXT_WIDTH as usize * 15 / columns;
                    out.push_str("<w:tbl><w:tblPr><w:tblStyle w:val=\"TableGrid\"/><w:tblW w:w=\"5000\" w:type=\"pct\"/>");
                    out.push_str(&borders());
                    out.push_str("</w:tblPr><w:tblGrid>");
                    for _ in 0..columns {
                        let _ = write!(out, "<w:gridCol w:w=\"{width}\"/>");
                    }
                    out.push_str("</w:tblGrid>");
                    for (index, row) in table.rows.iter().enumerate() {
                        out.push_str("<w:tr>");
                        for cell in row {
                            let content = self.inline(cell.content(), Look::default());
                            let content = match index {
                                // Bold text of a heading cell stays bold.
                                0 => format!("<w:pPr><w:pStyle w:val=\"TableHead\"/></w:pPr>{content}"),
                                _ => format!("<w:pPr><w:pStyle w:val=\"TableText\"/></w:pPr>{content}"),
                            };
                            let _ = write!(
                                out,
                                "<w:tc><w:tcPr><w:tcW w:w=\"{width}\" w:type=\"dxa\"/></w:tcPr><w:p>{content}</w:p></w:tc>"
                            );
                        }
                        out.push_str("</w:tr>");
                    }
                    // Two tables in a row would become one.
                    out.push_str("</w:tbl><w:p/>");
                }
                BlockKind::Image(image) => {
                    let picture = self.image(&image.src, &image.alt, image.width);
                    let content = picture.unwrap_or_else(|| run("<w:i/>", &image.alt));
                    let _ = write!(out, "<w:p>{content}</w:p>");
                }
                BlockKind::Rule => out.push_str(
                    "<w:p><w:pPr><w:pBdr><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"1\" w:color=\"999999\"/></w:pBdr></w:pPr></w:p>",
                ),
                _ => out.push_str(&self.paragraph(block, style, &indent)),
            }
            self.blocks(block.children(), inner, inner_style, out);
        }
    }

    /// The list for an item with `number`: that of the item above if it counts
    /// on, else a new one.
    fn list(&mut self, number: u32, level: usize) -> usize {
        if self.counts.len() <= level {
            self.counts.resize(level + 1, 0);
        }
        let last = std::mem::replace(&mut self.counts[level], number);
        if last == 0 || last + 1 != number {
            self.lists.push(number);
        }
        BULLETS + self.lists.len()
    }

    fn image(&mut self, src: &str, alt: &str, width: Option<u32>) -> Option<String> {
        let mut bytes = (self.load_image)(src)?;
        let format = image::guess_format(&bytes).ok()?;
        let decoded = image::load_from_memory(&bytes).ok()?;
        let extension = match format {
            image::ImageFormat::Jpeg => "jpeg",
            _ => {
                let mut png = Cursor::new(Vec::new());
                decoded.write_to(&mut png, image::ImageFormat::Png).ok()?;
                bytes = png.into_inner();
                "png"
            }
        };
        let shown = width.unwrap_or(decoded.width()).clamp(1, TEXT_WIDTH);
        let height = u64::from(shown) * u64::from(decoded.height()) / u64::from(decoded.width());
        let (cx, cy) = (
            u64::from(shown * EMU_PER_PIXEL),
            height * u64::from(EMU_PER_PIXEL),
        );
        let number = self.images.len() + 1;
        let name = format!("media/image{number}.{extension}");
        self.images.push((name.clone(), bytes));
        let id = self.relate("image", name, false);
        let alt = escape(alt);
        Some(format!(
            "<w:r><w:drawing><wp:inline><wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"{number}\" name=\"Görsel {number}\" descr=\"{alt}\"/><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic><pic:nvPicPr><pic:cNvPr id=\"{number}\" name=\"Görsel {number}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"rId{id}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"
        ))
    }

    fn package(self, body: &str) -> Vec<u8> {
        const WORD: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";
        let mut archive = Archive::default();
        let mut types = format!(
            "{HEADER}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Default Extension=\"jpeg\" ContentType=\"image/jpeg\"/><Override PartName=\"/word/document.xml\" ContentType=\"{WORD}.document.main+xml\"/>"
        );
        for part in ["styles", "numbering", "footnotes", "settings"] {
            let _ = write!(
                types,
                "<Override PartName=\"/word/{part}.xml\" ContentType=\"{WORD}.{part}+xml\"/>"
            );
        }
        types.push_str("</Types>");
        archive.add("[Content_Types].xml", types.as_bytes());
        let relations = |entries: &str| {
            format!(
                "{HEADER}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{entries}</Relationships>"
            )
        };
        archive.add(
            "_rels/.rels",
            relations(&format!(
                "<Relationship Id=\"rId1\" Type=\"{RELATIONS}/officeDocument\" Target=\"word/document.xml\"/>"
            ))
            .as_bytes(),
        );
        let mut entries = String::new();
        for (index, (kind, target, outside)) in self.relations.iter().enumerate() {
            let mode = if *outside {
                " TargetMode=\"External\""
            } else {
                ""
            };
            let _ = write!(
                entries,
                "<Relationship Id=\"rId{}\" Type=\"{RELATIONS}/{kind}\" Target=\"{}\"{mode}/>",
                index + 1,
                escape(target)
            );
        }
        archive.add(
            "word/_rels/document.xml.rels",
            relations(&entries).as_bytes(),
        );
        archive.add(
            "word/document.xml",
            format!(
                "{HEADER}<w:document {NAMESPACES}><w:body>{body}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"708\" w:footer=\"708\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>"
            )
            .as_bytes(),
        );
        archive.add("word/styles.xml", styles().as_bytes());
        archive.add(
            "word/settings.xml",
            format!("{HEADER}<w:settings {NAMESPACES}><w:footnotePr><w:footnote w:id=\"-1\"/><w:footnote w:id=\"0\"/></w:footnotePr><w:compat><w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/></w:compat></w:settings>").as_bytes(),
        );
        archive.add("word/numbering.xml", numbering(&self.lists).as_bytes());
        let mut notes = format!(
            "{HEADER}<w:footnotes {NAMESPACES}><w:footnote w:type=\"separator\" w:id=\"-1\"><w:p><w:r><w:separator/></w:r></w:p></w:footnote><w:footnote w:type=\"continuationSeparator\" w:id=\"0\"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>"
        );
        for (index, text) in self.footnotes.iter().enumerate() {
            let _ = write!(
                notes,
                "<w:footnote w:id=\"{}\"><w:p><w:pPr><w:pStyle w:val=\"FootnoteText\"/></w:pPr><w:r><w:rPr><w:vertAlign w:val=\"superscript\"/></w:rPr><w:footnoteRef/></w:r>{}{text}</w:p></w:footnote>",
                index + 1,
                run("", " ")
            );
        }
        notes.push_str("</w:footnotes>");
        archive.add("word/footnotes.xml", notes.as_bytes());
        for (name, bytes) in &self.images {
            archive.add(&format!("word/{name}"), bytes);
        }
        archive.finish()
    }
}

fn styles() -> String {
    let mut out = format!(
        "{HEADER}<w:styles {NAMESPACES}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Arial\" w:hAnsi=\"Arial\" w:cs=\"Arial\" w:eastAsia=\"Arial\"/><w:sz w:val=\"24\"/><w:szCs w:val=\"24\"/><w:lang w:val=\"tr-TR\"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after=\"160\" w:line=\"336\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:rPr><w:rFonts w:ascii=\"Arial\" w:hAnsi=\"Arial\" w:cs=\"Arial\"/></w:rPr></w:style>"
    );
    let heading = |level: u8| {
        format!(
            "<w:keepNext/><w:spacing w:before=\"280\" w:after=\"80\"/><w:outlineLvl w:val=\"{level}\"/>"
        )
    };
    let styles: [(&str, &str, String, &str); 9] = [
        ("Title", "Title", "<w:spacing w:after=\"320\"/><w:jc w:val=\"center\"/>".into(), "<w:b/><w:sz w:val=\"44\"/>"),
        ("Heading1", "heading 1", heading(0), "<w:b/><w:sz w:val=\"32\"/>"),
        ("Heading2", "heading 2", heading(1), "<w:b/><w:sz w:val=\"26\"/>"),
        ("Heading3", "heading 3", heading(2), "<w:b/>"),
        ("Quote", "Quote", "<w:pBdr><w:left w:val=\"single\" w:sz=\"18\" w:space=\"12\" w:color=\"BBBBBB\"/></w:pBdr><w:ind w:left=\"360\"/>".into(), "<w:color w:val=\"555555\"/>"),
        ("Code", "Code", "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F3F3F3\"/>".into(), "<w:rFonts w:ascii=\"Courier New\" w:hAnsi=\"Courier New\" w:cs=\"Courier New\"/><w:sz w:val=\"20\"/>"),
        ("FootnoteText", "footnote text", "<w:spacing w:after=\"40\" w:line=\"240\"/>".into(), "<w:sz w:val=\"20\"/>"),
        ("TableText", "Table Text", "<w:spacing w:before=\"60\" w:after=\"60\" w:line=\"264\"/>".into(), "<w:sz w:val=\"22\"/>"),
        ("TableHead", "Table Head", "<w:spacing w:before=\"60\" w:after=\"60\" w:line=\"264\"/>".into(), "<w:b/><w:sz w:val=\"22\"/>"),
    ];
    for (id, name, paragraph, text) in styles {
        let _ = write!(
            out,
            "<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/><w:pPr>{paragraph}</w:pPr><w:rPr>{text}</w:rPr></w:style>"
        );
    }
    out.push_str(
        "<w:style w:type=\"table\" w:styleId=\"TableGrid\"><w:name w:val=\"Table Grid\"/><w:tblPr>",
    );
    out.push_str(&borders());
    out.push_str("<w:tblCellMar><w:left w:w=\"108\" w:type=\"dxa\"/><w:right w:w=\"108\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr></w:style></w:styles>");
    out
}

fn borders() -> String {
    let sides = ["top", "left", "bottom", "right", "insideH", "insideV"]
        .map(|side| {
            format!("<w:{side} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"BBBBBB\"/>")
        })
        .concat();
    format!("<w:tblBorders>{sides}</w:tblBorders>")
}

fn numbering(lists: &[u32]) -> String {
    let mut out = format!("{HEADER}<w:numbering {NAMESPACES}>");
    for (id, format, sign) in [(0, "bullet", Some("•")), (1, "decimal", None)] {
        let _ = write!(out, "<w:abstractNum w:abstractNumId=\"{id}\">");
        for level in 0..9 {
            let text = sign.map_or(format!("%{}.", level + 1), str::to_string);
            let _ = write!(
                out,
                "<w:lvl w:ilvl=\"{level}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{format}\"/><w:lvlText w:val=\"{text}\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"{}\" w:hanging=\"360\"/></w:pPr></w:lvl>",
                INDENT * (level + 1)
            );
        }
        out.push_str("</w:abstractNum>");
    }
    let _ = write!(
        out,
        "<w:num w:numId=\"{BULLETS}\"><w:abstractNumId w:val=\"0\"/></w:num>"
    );
    for (index, start) in lists.iter().enumerate() {
        let _ = write!(
            out,
            "<w:num w:numId=\"{}\"><w:abstractNumId w:val=\"1\"/>",
            BULLETS + 1 + index
        );
        for level in 0..9 {
            let _ = write!(
                out,
                "<w:lvlOverride w:ilvl=\"{level}\"><w:startOverride w:val=\"{start}\"/></w:lvlOverride>"
            );
        }
        out.push_str("</w:num>");
    }
    out.push_str("</w:numbering>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part<'a>(archive: &'a [u8], name: &str) -> &'a str {
        let at = |bytes: &[u8]| archive.windows(bytes.len()).position(|part| part == bytes);
        let start = at(format!("{name}{HEADER}").as_bytes()).unwrap() + name.len();
        let rest = &archive[start..];
        let end = rest.windows(2).position(|part| part == b"PK");
        std::str::from_utf8(&rest[..end.unwrap()]).unwrap()
    }

    #[test]
    fn writes_looks_footnotes_and_lists_but_no_notes() {
        let document = Document::parse(
            "a <span style=\"color:#ff0000\">b</span>[^1] <span data-note=\"gizli\">c</span><!--text-align:center-->\n\n3. x\n4. y\n\n[^1]: *Yol* & <iz>\n",
        );
        let archive = write("Başlık", &document, &|_| None);
        let body = part(&archive, "word/document.xml");
        assert!(body.contains("<w:color w:val=\"ff0000\"/>"));
        assert!(body.contains("<w:jc w:val=\"center\"/>"));
        assert!(body.contains("<w:footnoteReference w:id=\"1\"/>"));
        assert!(!body.contains("gizli"));
        assert_eq!(body.matches("<w:numId w:val=\"2\"/>").count(), 2);
        assert!(part(&archive, "word/numbering.xml").contains("<w:startOverride w:val=\"3\"/>"));
        assert!(part(&archive, "word/footnotes.xml").contains("&amp;"));
    }
}
