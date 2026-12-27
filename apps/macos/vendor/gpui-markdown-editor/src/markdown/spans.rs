//! Formatting that Markdown has no syntax for: the font and color of text,
//! notes on it, footnotes, and the alignment and size of paragraphs.
//!
//! Text uses `<span>` tags, which other programs show as plain text. A
//! paragraph ends with a comment, which they do not show at all. Footnotes use
//! the common `[^1]` syntax.

use std::sync::Arc;

use crate::model::{Alignment, Block, BlockKind, Document, FirstLine, Look, Mark};

/// Stands for a footnote in the text. A space that does not break lines and
/// is as wide as a digit; the number is drawn over it.
pub(crate) const FOOTNOTE: &str = "\u{2007}";

const FONT_CHARS: [char; 3] = [' ', '-', '.'];

/// The opening tag for `mark`, or `None` for marks with their own syntax.
pub(crate) fn open_tag(mark: &Mark) -> Option<String> {
    Some(match mark {
        Mark::Color(color) => format!("<span style=\"color:{color}\">"),
        Mark::Font(font) => format!("<span style=\"font-family:{font}\">"),
        Mark::Note(text) => format!("<span data-note=\"{}\">", escape(text)),
        _ => return None,
    })
}

/// The marks of a `<span>` tag. Empty if it has nothing the editor knows.
pub(crate) fn parse_tag(tag: &str) -> Vec<Mark> {
    let mut marks = Vec::new();
    if let Some(style) = attribute(tag, "style") {
        marks.extend(style_marks(&style));
    }
    if let Some(note) = attribute(tag, "data-note") {
        marks.push(Mark::Note(note.into()));
    }
    marks
}

/// The marks for a CSS `style` attribute.
pub(crate) fn style_marks(style: &str) -> Vec<Mark> {
    declarations(style)
        .filter_map(|(name, value)| match name.as_str() {
            "color" => Some(Mark::Color(hex_color(value)?.into())),
            "font-family" => {
                let font = value.split(',').next()?.trim_matches(['"', '\'', ' ']);
                let plain = |c: char| c.is_alphanumeric() || FONT_CHARS.contains(&c);
                (!font.is_empty() && font.chars().all(plain))
                    .then(|| Mark::Font(font.to_string().into()))
            }
            _ => None,
        })
        .collect()
}

fn declarations(style: &str) -> impl Iterator<Item = (String, &str)> {
    style.split(';').filter_map(|declaration| {
        let (name, value) = declaration.split_once(':')?;
        Some((name.trim().to_ascii_lowercase(), value.trim()))
    })
}

/// `#rrggbb` for a hex color or `rgb(…)`.
fn hex_color(value: &str) -> Option<String> {
    if let Some(hex) = value.strip_prefix('#') {
        let valid = hex.chars().all(|c| c.is_ascii_hexdigit());
        return match hex.len() {
            6 if valid => Some(value.to_ascii_lowercase()),
            3 if valid => {
                let long: String = hex.chars().flat_map(|c| [c, c]).collect();
                Some(format!("#{}", long.to_ascii_lowercase()))
            }
            _ => None,
        };
    }
    let list = value.strip_prefix("rgb")?.trim_start_matches('a');
    let list = list.strip_prefix('(')?.strip_suffix(')')?;
    let mut parts = list
        .split([',', ' '])
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<u8>().ok());
    let (r, g, b) = (parts.next()??, parts.next()??, parts.next()??);
    Some(format!("#{r:02x}{g:02x}{b:02x}"))
}

/// The value of an attribute in double quotes.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let start = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    let value = &tag[start..];
    Some(unescape(&value[..value.find('"')?]))
}

/// Characters that would end the attribute, the tag, the table cell or the
/// line, as character references.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '"' | '<' | '>' | '&' | '|' | '\n' | '`' | '\\' | '*' | '_' | '[' | ']' | '$' => {
                out.push_str(&format!("&#{};", ch as u32))
            }
            _ => out.push(ch),
        }
    }
    out
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("&#") {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let code = rest.find(';').and_then(|end| {
            let ch = rest[2..end].parse().ok().and_then(char::from_u32)?;
            Some((ch, end + 1))
        });
        let (ch, len) = code.unwrap_or(('&', 1));
        out.push(ch);
        rest = &rest[len..];
    }
    out.push_str(rest);
    out.replace("&quot;", "\"").replace("&amp;", "&")
}

/// The comment that stores the look of a paragraph.
pub(crate) fn look_comment(look: &Look) -> Option<String> {
    let align = match look.align {
        Alignment::Left => None,
        Alignment::Center => Some("text-align:center".to_string()),
        Alignment::Right => Some("text-align:right".to_string()),
        Alignment::Justify => Some("text-align:justify".to_string()),
    };
    let size = look.size.map(|size| format!("font-size:{size}pt"));
    let indent =
        (look.indent > 0).then(|| format!("margin-left:{}pt", 36 * u16::from(look.indent)));
    let first = match look.first_line {
        FirstLine::Even => None,
        FirstLine::Indented => Some("text-indent:36pt".to_string()),
        FirstLine::Hanging => Some("text-indent:-36pt".to_string()),
    };
    let spacing = look
        .spacing
        .map(|percent| format!("line-height:{}", f32::from(percent) / 100.));
    let parts: Vec<String> = [align, size, indent, first, spacing]
        .into_iter()
        .flatten()
        .collect();
    (!parts.is_empty()).then(|| format!("<!--{}-->", parts.join(";")))
}

/// The look in a comment or a `style` attribute, if it has one.
pub(crate) fn parse_look(style: &str) -> Look {
    let mut look = Look::default();
    for (name, value) in declarations(style) {
        match (name.as_str(), value) {
            ("text-align", "center") => look.align = Alignment::Center,
            ("text-align", "right" | "end") => look.align = Alignment::Right,
            ("text-align", "justify") => look.align = Alignment::Justify,
            ("text-indent", "36pt") => look.first_line = FirstLine::Indented,
            ("text-indent", "-36pt") => look.first_line = FirstLine::Hanging,
            ("margin-left", indent) => {
                look.indent = indent
                    .strip_suffix("pt")
                    .and_then(|points| points.trim().parse::<f32>().ok())
                    .map_or(0, |points| (points / 36.).round().clamp(0., 8.) as u8);
            }
            ("line-height", spacing) => {
                look.spacing = spacing
                    .parse::<f32>()
                    .ok()
                    .map(|lines| (lines * 100.).round())
                    .filter(|percent| (80. ..=400.).contains(percent))
                    .map(|percent| percent as u16);
            }
            ("font-size", size) => {
                look.size = size
                    .strip_suffix("pt")
                    .and_then(|size| size.trim().parse().ok())
                    .filter(|size| (6..=96).contains(size));
            }
            _ => {}
        }
    }
    look
}

/// Takes the comments with the look of a paragraph out of its text.
pub(crate) fn extract_looks(blocks: &mut [Block]) {
    for block in blocks {
        let text = &block.content.text;
        let comment = block.content.marks.iter().rposition(|span| {
            span.mark == Mark::Raw
                && span.range.end == text.len()
                && text[span.range.clone()].starts_with("<!--")
        });
        if let Some(index) = comment {
            let range = block.content.marks[index].range.clone();
            let style = text[range.clone()]
                .trim_start_matches("<!--")
                .trim_end_matches("-->");
            let look = parse_look(style);
            if look != Look::default() {
                block.look = look;
                block.content.marks.remove(index);
                block.content.text.truncate(range.start);
            }
        }
        extract_looks(&mut block.children);
    }
}

/// Calls `f` with every inline content in document order.
fn visit(blocks: &mut [Block], f: &mut impl FnMut(&mut crate::model::Inline)) {
    for block in blocks {
        f(&mut block.content);
        if let BlockKind::Table(table) = &mut block.kind {
            for cell in table.rows.iter_mut().flatten() {
                f(&mut cell.content);
            }
        }
        visit(&mut block.children, f);
    }
}

/// `[^label]: text` as label and text.
fn definition(block: &Block) -> Option<(String, String)> {
    if block.kind != BlockKind::Raw || block.content.text.contains("\n\n") {
        return None;
    }
    let (label, text) = block
        .content
        .text
        .trim()
        .strip_prefix("[^")?
        .split_once("]:")?;
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    // Two definitions in one block stay as they are.
    let single = !lines.iter().skip(1).any(|line| line.starts_with("[^"));
    (single && !label.contains(']')).then(|| (label.to_string(), lines.join(" ").trim().into()))
}

/// Moves the text of footnotes from the end of the document into their marks.
/// From then on the document is written anew, with the numbers in order.
pub(crate) fn attach_footnotes(document: &mut Document) {
    let definitions: Vec<(String, String)> =
        document.blocks.iter().filter_map(definition).collect();
    if definitions.is_empty() {
        return;
    }
    let mut used = std::collections::HashSet::new();
    visit(&mut document.blocks, &mut |inline| {
        for index in 0..inline.marks.len() {
            if inline.marks[index].mark != Mark::Raw {
                continue;
            }
            let range = inline.marks[index].range.clone();
            let Some((label, text)) = inline.text[range.clone()]
                .strip_prefix("[^")
                .and_then(|label| label.strip_suffix(']'))
                .and_then(|label| definitions.iter().find(|(known, _)| known == label))
            else {
                continue;
            };
            used.insert(label.clone());
            inline.text.replace_range(range.clone(), FOOTNOTE);
            let removed = range.len() - FOOTNOTE.len();
            for span in &mut inline.marks {
                for edge in [&mut span.range.start, &mut span.range.end] {
                    if *edge >= range.end {
                        *edge -= removed;
                    }
                }
            }
            inline.marks[index].mark = Mark::Footnote(text.clone().into());
        }
    });
    if used.is_empty() {
        return;
    }
    document
        .blocks
        .retain(|block| definition(block).is_none_or(|(label, _)| !used.contains(&label)));
    fn detach(blocks: &mut [Block]) {
        for block in blocks {
            block.origin = None;
            block.dirty = true;
            detach(&mut block.children);
        }
    }
    detach(&mut document.blocks);
    document.source = Arc::from("");
}

/// The texts of the footnotes in the order of their numbers.
pub(crate) fn footnotes(blocks: &[Block]) -> Vec<String> {
    fn of(inline: &crate::model::Inline, out: &mut Vec<String>) {
        for span in &inline.marks {
            if let Mark::Footnote(text) = &span.mark {
                out.push(text.to_string());
            }
        }
    }
    let mut out = Vec::new();
    for block in blocks {
        of(&block.content, &mut out);
        if let BlockKind::Table(table) = &block.kind {
            for cell in table.rows.iter().flatten() {
                of(&cell.content, &mut out);
            }
        }
        out.extend(footnotes(&block.children));
    }
    out
}

/// The text without the notes its author left on it. Its footnotes are listed
/// at the end, for where there are no pages to show them on.
pub fn reader_markdown(markdown: &str) -> String {
    let mut document = Document::parse(markdown);
    visit(&mut document.blocks, &mut |inline| {
        inline.retain_marks(|mark| !matches!(mark, Mark::Note(_)));
    });
    let notes = footnotes(&document.blocks);
    let mut out = document.normalized();
    if !notes.is_empty() {
        out.push_str("\n---\n\n");
        for (index, note) in notes.iter().enumerate() {
            let note = note.split_whitespace().collect::<Vec<_>>().join(" ");
            out.push_str(&format!("{}. {note}\n", index + 1));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round(markdown: &str) {
        let document = Document::parse(markdown);
        assert_eq!(document.normalized(), markdown);
    }

    #[test]
    fn keeps_colors_fonts_and_notes() {
        round("a <span style=\"color:#c0392b\">**kırmızı** söz</span> b\n");
        round("<span style=\"font-family:Times New Roman\">Bir *iki*</span> üç\n");
        round("Metin <span data-note=\"kaynak &#34;bul&#34;\">burası</span>.\n");
        round(
            "**a <span style=\"color:#c0392b\"><span style=\"font-family:Georgia\">b</span> c</span>**\n",
        );
    }

    #[test]
    fn reads_combined_styles() {
        let document = Document::parse(
            "<span style=\"color: rgb(255, 0, 10); font-family: 'Arial', sans\">x</span> y",
        );
        assert_eq!(document.blocks()[0].text(), "x y");
        let marks: Vec<_> = document.blocks()[0]
            .content()
            .marks()
            .iter()
            .map(|span| span.mark.clone())
            .collect();
        assert!(marks.contains(&Mark::Color("#ff000a".into())));
        assert!(marks.contains(&Mark::Font("Arial".into())));
    }

    #[test]
    fn readers_get_no_notes() {
        assert_eq!(
            reader_markdown(
                "a <span style=\"color:#c0392b\">**b**</span>[^1] <span data-note=\"x\">c</span>\n\n[^1]: Not\n"
            ),
            "a <span style=\"color:#c0392b\">**b**</span>[^1] c\n\n[^1]: Not\n\n---\n\n1. Not\n"
        );
    }

    #[test]
    fn unknown_spans_stay_source() {
        round("a <span class=\"x\">b <span style=\"color:#000000\">c</span></span> d\n");
    }

    #[test]
    fn keeps_the_look_of_paragraphs() {
        round(
            "## Başlık<!--text-align:center-->\n\nMetin<!--text-align:justify;font-size:14pt-->\n\n- madde<!--text-align:right-->\n\nGirinti<!--margin-left:72pt;text-indent:-36pt;line-height:1.5-->\n\n> alıntı<!--text-align:center-->\n",
        );
        let document = Document::parse("Metin <!-- not -->\n");
        assert_eq!(document.blocks()[0].look, Look::default());
    }

    #[test]
    fn numbers_footnotes_in_order() {
        let document = Document::parse(
            "Bir[^b] iki **üç[^a]**.\n\n| a[^c] | b |\n| --- | --- |\n| c | d |\n\n[^a]: A *notu*\n\n[^b]: B notu\n    devam\n\n[^c]: C\n",
        );
        assert_eq!(
            footnotes(document.blocks()),
            ["B notu devam", "A *notu*", "C"]
        );
        let written = document.to_markdown();
        assert!(
            written.starts_with("Bir[^1] iki **üç[^2]**.\n"),
            "{written}"
        );
        assert!(written.contains("| a[^3] |"), "{written}");
        assert!(
            written.ends_with("\n\n[^1]: B notu devam\n\n[^2]: A *notu*\n\n[^3]: C\n"),
            "{written}"
        );
        assert_eq!(Document::parse(&written).to_markdown(), written);
    }
}
