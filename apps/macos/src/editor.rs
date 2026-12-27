//! The text editor behind an interface, so that the component can be replaced.

use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash as _, Hasher as _};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use gpui::{
    AnyElement, App, AppContext as _, Edges, Entity, Focusable as _, FontWeight, IntoElement as _,
    ParentElement as _, Pixels, SharedString, Styled as _, Window, div, px,
};
use gpui_component::ActiveTheme as _;
use gpui_markdown_editor::markdown::html_to_markdown;
use gpui_markdown_editor::{
    Alignment, BlockKind, Command, EditorEvent, EditorOptions, EditorStrings, EditorStyle,
    FirstLine, Heading, Mark, MarkdownEditor, PageSetup, PrintPage, TextRange, UiParts,
    reader_markdown,
};
use hurriyet::document::{Content, search_text};

use crate::look;
use crate::page::{SHEET_GAP, SHEET_HEIGHT, SHEET_MARGIN, SHEET_WIDTH, sheets};
use crate::spelling::SpellChecker;

pub enum EditorCommand {
    Undo,
    Redo,
    Find,
    Cut,
    Copy,
    Paste,
    PastePlain,
    SelectAll,
}

/// What the toolbar can do to the selected text or the current paragraph.
#[derive(Clone, Copy, PartialEq)]
pub enum Format {
    Text,
    Heading,
    Subheading,
    Quote,
    Bullets,
    Numbers,
    Bold,
    Italic,
    Underline,
    Strike,
    Link,
    Table,
}

impl Format {
    fn block(self) -> Option<BlockKind> {
        Some(match self {
            Self::Text => BlockKind::Paragraph,
            Self::Heading => BlockKind::Heading(2),
            Self::Subheading => BlockKind::Heading(3),
            Self::Quote => BlockKind::Quote,
            Self::Bullets => BlockKind::BulletItem,
            Self::Numbers => BlockKind::OrderedItem { number: 1 },
            _ => return None,
        })
    }

    fn mark(self) -> Option<Mark> {
        Some(match self {
            Self::Bold => Mark::Bold,
            Self::Italic => Mark::Italic,
            Self::Underline => Mark::Underline,
            Self::Strike => Mark::Strike,
            Self::Link => Mark::Link {
                url: "".into(),
                title: None,
            },
            _ => return None,
        })
    }
}

/// What the text at the caret or the start of the selection looks like. The
/// size is that of the paragraph if it differs from its kind.
#[derive(Clone, Default, PartialEq)]
pub struct Look {
    pub font: Option<String>,
    pub color: Option<String>,
    pub align: Alignment,
    pub size: Option<u16>,
    pub first_line: FirstLine,
    pub spacing: Option<u16>,
}

/// One change of the [`Look`]; nothing stands for the usual one.
#[derive(Clone)]
pub enum LookChange {
    Font(Option<&'static str>),
    Color(Option<&'static str>),
    Align(Alignment),
    Size(Option<u16>),
    /// A step to the right or to the left.
    Indent(bool),
    FirstLine(FirstLine),
    Spacing(Option<u16>),
}

pub trait TextEditor {
    fn look(&self, cx: &App) -> Look;
    fn change_look(&self, change: LookChange, window: &mut Window, cx: &mut App);
    fn has_selection(&self, cx: &App) -> bool;
    /// The entries below the heading of the reference list, as Markdown.
    fn references(&self, cx: &App) -> Vec<String>;
    /// Inserts a citation at the caret, and its reference in front of an entry
    /// of the reference list.
    fn insert_citation(
        &self,
        citation: &str,
        reference: Option<(&str, usize)>,
        window: &mut Window,
        cx: &mut App,
    );
    fn add_link(&self, window: &mut Window, cx: &mut App);
    /// Asks for the text of a footnote at the caret.
    fn add_footnote(&self, window: &mut Window, cx: &mut App);
    /// Asks for a note on the selected text or the word at the caret.
    fn add_note(&self, window: &mut Window, cx: &mut App);
    /// Applies `format`, or removes it from text that has it.
    fn format(&self, format: Format, window: &mut Window, cx: &mut App);
    fn has_format(&self, format: Format, cx: &App) -> bool;
    fn insert_image(&self, src: String, window: &mut Window, cx: &mut App);
    fn view(&self, cx: &App) -> AnyElement;
    fn can_undo(&self, cx: &App) -> bool;
    fn can_redo(&self, cx: &App) -> bool;
    fn focus(&self, window: &mut Window, cx: &mut App);
    fn is_focused(&self, window: &Window, cx: &App) -> bool;
    fn text(&self, cx: &App) -> String;
    fn set_text(&self, text: &str, cx: &mut App);
    fn word_count(&self, cx: &App) -> usize;
    fn page_count(&self, cx: &App) -> usize;
    /// Scrolls to the first place that contains `text` and marks it.
    fn reveal(&self, text: &str, cx: &mut App);
    fn run(&self, command: EditorCommand, window: &mut Window, cx: &mut App);
    /// How far the text is scrolled.
    fn scrolled(&self, cx: &App) -> Pixels;
    /// Loads `text` for [`reader`](Self::reader); the text being edited is not
    /// touched.
    fn read(&self, text: &str, cx: &mut App);
    /// The article for reading only.
    fn reader(&self) -> AnyElement;
    /// Copies or selects in the text for reading, or searches it.
    fn run_in_reader(&self, command: EditorCommand, window: &mut Window, cx: &mut App);
    fn theme_changed(&self, cx: &mut App);
    /// The pages with the title, in dark text on white.
    fn print(&self, title: &str, window: &Window, cx: &App) -> Vec<PrintPage>;
    /// The text as a Word document.
    fn word(&self, title: &str, cx: &App) -> Vec<u8>;
    /// The caret, in a form that stays valid when the text is loaded again.
    fn place(&self, cx: &App) -> Option<(usize, usize)>;
    fn restore_place(&self, place: (usize, usize), cx: &mut App);
    fn headings(&self, cx: &App) -> Vec<Heading>;
    fn jump_to(&self, heading: &Heading, window: &mut Window, cx: &mut App);
    /// Marks misspelled words. Works for a short time only and returns whether
    /// it is done.
    fn check_spelling(&self, checker: &dyn SpellChecker, cx: &mut App) -> bool;
    fn clear_spelling(&self, cx: &mut App);
    /// Puts the caret where the mouse is, unless it is over the selection.
    /// Returns the misspelled word there.
    fn context_click(&self, window: &mut Window, cx: &mut App) -> Option<(TextRange, String)>;
    fn replace(&self, range: TextRange, text: &str, window: &mut Window, cx: &mut App);
}

/// The Markdown of a document, converted if it only has HTML.
pub fn markdown_of(content: &Content) -> String {
    match (&content.markdown, &content.html) {
        (Some(markdown), _) => markdown.clone(),
        (None, Some(html)) => html_to_markdown(html),
        (None, None) => String::new(),
    }
}

/// Writes an image embedded in the text to a file the editor can draw.
pub fn cached_image(src: &str, cache: &Path) -> Option<PathBuf> {
    let (kind, data) = src.strip_prefix("data:image/")?.split_once(";base64,")?;
    let mut hasher = DefaultHasher::new();
    data.hash(&mut hasher);
    let extension: String = kind.chars().filter(char::is_ascii_alphanumeric).collect();
    let path = cache.join(format!("{:016x}.{extension}", hasher.finish()));
    if !path.exists() {
        std::fs::create_dir_all(cache).ok()?;
        std::fs::write(&path, STANDARD.decode(data).ok()?).ok()?;
    }
    Some(path)
}

pub struct GpuiMarkdownEditor {
    editor: Entity<MarkdownEditor>,
    /// Shows a text the way readers get it.
    reader: Entity<MarkdownEditor>,
    image_cache: PathBuf,
    /// The misspelled words of texts that were checked before.
    checked: RefCell<HashMap<String, Vec<Range<usize>>>>,
}

/// What the user did in the editor.
#[derive(Clone, Copy)]
pub enum Change {
    Text,
    /// The whole text is on the clipboard.
    Copied,
    /// The clipboard is the whole text now.
    Pasted,
}

impl GpuiMarkdownEditor {
    pub fn new(
        image_cache: PathBuf,
        on_change: impl Fn(Change, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let options = || EditorOptions {
            resolve_src: Some(Arc::new({
                let cache = image_cache.clone();
                move |src| cached_image(src, &cache)
            })),
            #[cfg(target_os = "macos")]
            load_link: Some(Arc::new({
                let cache = image_cache.clone();
                move |url| crate::link_card::load(url, &cache)
            })),
            #[cfg(target_os = "macos")]
            cached_link: Some(Arc::new({
                let cache = image_cache.clone();
                move |url| crate::link_card::cached(url, &cache)
            })),
            // Images stay inside the text, so that a document is never incomplete.
            on_image: Some(Arc::new(|bytes, mime| {
                Some(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
            })),
            max_width: Some(SHEET_WIDTH),
            page: Some(PageSetup {
                height: SHEET_HEIGHT,
                margin: SHEET_MARGIN,
                gap: SHEET_GAP,
            }),
            // The toolbar offers the blocks.
            ui: UiParts {
                slash_menu: false,
                ..Default::default()
            },
            strings: EditorStrings::english()
                .translate(|key, _| turkish(key).map(ToString::to_string)),
            ..Default::default()
        };
        let editor = cx.new(|cx| MarkdownEditor::new(window, cx, options()));
        let reader = cx.new(|cx| {
            let options = EditorOptions {
                max_width: Some(ARTICLE_WIDTH),
                page: None,
                ..options()
            };
            let mut reader = MarkdownEditor::new(window, cx, options);
            reader.set_read_only(true, cx);
            reader
        });
        cx.subscribe(&reader, |_, event: &EditorEvent, cx| open_link(event, cx))
            .detach();
        cx.subscribe(&editor, move |_, event: &EditorEvent, cx| match event {
            EditorEvent::Changed => on_change(Change::Text, cx),
            EditorEvent::DocumentCopied => on_change(Change::Copied, cx),
            EditorEvent::DocumentPasted => on_change(Change::Pasted, cx),
            _ => open_link(event, cx),
        })
        .detach();
        Self {
            editor,
            reader,
            image_cache,
            checked: RefCell::default(),
        }
    }
}

impl TextEditor for GpuiMarkdownEditor {
    fn view(&self, cx: &App) -> AnyElement {
        paper(&self.editor, cx)
    }

    fn can_undo(&self, cx: &App) -> bool {
        self.editor.read(cx).can_undo()
    }

    fn can_redo(&self, cx: &App) -> bool {
        self.editor.read(cx).can_redo()
    }

    fn format(&self, format: Format, window: &mut Window, cx: &mut App) {
        // The click on the toolbar took the focus.
        self.focus(window, cx);
        self.editor.update(cx, |editor, cx| {
            let command = match (format, format.mark(), format.block()) {
                (Format::Link, ..) => return editor.edit_link(window, cx),
                (_, Some(mark), _) => Command::ToggleMark(mark),
                (_, _, Some(kind)) => Command::SetBlock(kind),
                _ => Command::InsertTable { rows: 3, cols: 3 },
            };
            editor.command(command, window, cx);
        });
    }

    fn look(&self, cx: &App) -> Look {
        let editor = self.editor.read(cx);
        let text = |mark| match mark {
            Some(Mark::Font(text) | Mark::Color(text)) => Some(text.to_string()),
            _ => None,
        };
        let block = editor.current_look();
        Look {
            font: text(editor.current_mark(&Mark::Font("".into()))),
            color: text(editor.current_mark(&Mark::Color("".into()))),
            align: block.align,
            size: block.size,
            first_line: block.first_line,
            spacing: block.spacing,
        }
    }

    fn change_look(&self, change: LookChange, window: &mut Window, cx: &mut App) {
        let mark = |kind: fn(SharedString) -> Mark, value: Option<&'static str>| match value {
            Some(value) => Command::SetMark(kind(value.into())),
            None => Command::ClearMark(kind("".into())),
        };
        let command = match change {
            LookChange::Font(font) => mark(Mark::Font, font),
            LookChange::Color(color) => mark(Mark::Color, color),
            LookChange::Align(align) => Command::SetAlignment(align),
            LookChange::Size(size) => Command::SetTextSize(size),
            LookChange::Indent(right) => Command::SetIndent(right),
            LookChange::FirstLine(first) => Command::SetFirstLine(first),
            LookChange::Spacing(spacing) => Command::SetSpacing(spacing),
        };
        self.focus(window, cx);
        self.editor
            .update(cx, |editor, cx| editor.command(command, window, cx));
    }

    fn has_selection(&self, cx: &App) -> bool {
        self.editor.read(cx).has_selection()
    }

    fn references(&self, cx: &App) -> Vec<String> {
        self.editor.read(cx).references(is_reference_list)
    }

    fn insert_citation(
        &self,
        citation: &str,
        reference: Option<(&str, usize)>,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.focus(window, cx);
        self.editor.update(cx, |editor, cx| {
            editor.insert_citation(
                citation,
                reference,
                "Kaynakça",
                is_reference_list,
                window,
                cx,
            );
        });
    }

    fn add_link(&self, window: &mut Window, cx: &mut App) {
        self.format(Format::Link, window, cx);
    }

    fn add_footnote(&self, window: &mut Window, cx: &mut App) {
        self.focus(window, cx);
        self.editor
            .update(cx, |editor, cx| editor.edit_footnote(window, cx));
    }

    fn add_note(&self, window: &mut Window, cx: &mut App) {
        self.focus(window, cx);
        self.editor
            .update(cx, |editor, cx| editor.edit_note(window, cx));
    }

    fn has_format(&self, format: Format, cx: &App) -> bool {
        let editor = self.editor.read(cx);
        if let Some(mark) = format.mark() {
            return editor.has_mark(&mark);
        }
        match (editor.current_kind(), format.block()) {
            // The number of an item does not matter.
            (Some(BlockKind::OrderedItem { .. }), _) => format == Format::Numbers,
            (Some(current), Some(kind)) => *current == kind,
            _ => false,
        }
    }

    fn insert_image(&self, src: String, window: &mut Window, cx: &mut App) {
        self.focus(window, cx);
        let alt = String::new();
        self.editor.update(cx, |editor, cx| {
            editor.command(Command::InsertImage { src, alt }, window, cx);
        });
    }

    fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.editor.focus_handle(cx).is_focused(window)
    }

    fn focus(&self, window: &mut Window, cx: &mut App) {
        self.editor.focus_handle(cx).focus(window, cx);
    }

    fn text(&self, cx: &App) -> String {
        self.editor.read(cx).markdown()
    }

    fn set_text(&self, text: &str, cx: &mut App) {
        self.editor
            .update(cx, |editor, cx| editor.set_markdown(text, cx));
    }

    fn page_count(&self, cx: &App) -> usize {
        self.editor.read(cx).page_count()
    }

    fn word_count(&self, cx: &App) -> usize {
        self.editor.read(cx).word_count()
    }

    fn reveal(&self, text: &str, cx: &mut App) {
        self.editor.update(cx, |editor, cx| {
            let ranges: Vec<_> = editor.find(text).into_iter().take(1).collect();
            if let Some(range) = ranges.first() {
                editor.scroll_to(*range, cx);
            }
            editor.highlight(ranges, cx);
        });
    }

    fn run(&self, command: EditorCommand, window: &mut Window, cx: &mut App) {
        let command = match command {
            EditorCommand::Undo => Command::Undo,
            EditorCommand::Redo => Command::Redo,
            EditorCommand::Find => Command::OpenFind,
            EditorCommand::SelectAll => Command::SelectAll,
            EditorCommand::Cut => return clipboard("CutSelection", window, cx),
            EditorCommand::Copy => return clipboard("CopySelection", window, cx),
            EditorCommand::Paste => return clipboard("PasteClipboard", window, cx),
            EditorCommand::PastePlain => return clipboard("PastePlain", window, cx),
        };
        self.editor
            .update(cx, |editor, cx| editor.command(command, window, cx));
    }

    fn scrolled(&self, cx: &App) -> Pixels {
        self.editor.read(cx).scroll_extent().0
    }

    fn read(&self, text: &str, cx: &mut App) {
        let text = reader_markdown(text);
        self.reader
            .update(cx, |reader, cx| reader.set_markdown(&text, cx));
    }

    fn reader(&self) -> AnyElement {
        self.reader.clone().into_any_element()
    }

    fn run_in_reader(&self, command: EditorCommand, window: &mut Window, cx: &mut App) {
        window.focus(&self.reader.focus_handle(cx), cx);
        match command {
            EditorCommand::Copy => clipboard("CopySelection", window, cx),
            EditorCommand::SelectAll => clipboard("SelectAll", window, cx),
            EditorCommand::Find => self.reader.update(cx, |reader, cx| {
                reader.command(Command::OpenFind, window, cx)
            }),
            _ => {}
        }
    }

    fn print(&self, title: &str, window: &Window, cx: &App) -> Vec<PrintPage> {
        let mut style = sheet_style(cx);
        // Notes are for the writer only.
        style.note_color = gpui::transparent_black();
        self.editor
            .read(cx)
            .print(title, &style, SHEET_WIDTH, window)
    }

    fn word(&self, title: &str, cx: &App) -> Vec<u8> {
        crate::docx::write(title, self.editor.read(cx).document(), &|src| {
            let path = cached_image(src, &self.image_cache).unwrap_or_else(|| src.into());
            std::fs::read(path).ok()
        })
    }

    fn theme_changed(&self, cx: &mut App) {
        for (editor, style) in [
            (&self.editor, sheet_style(cx)),
            (&self.reader, article_style(cx)),
        ] {
            editor.update(cx, |editor, cx| editor.set_style(style, cx));
        }
    }

    fn place(&self, cx: &App) -> Option<(usize, usize)> {
        self.editor.read(cx).caret_place()
    }

    fn restore_place(&self, place: (usize, usize), cx: &mut App) {
        self.editor
            .update(cx, |editor, cx| editor.restore_place(place, cx));
    }

    fn headings(&self, cx: &App) -> Vec<Heading> {
        self.editor.read(cx).headings()
    }

    fn jump_to(&self, heading: &Heading, window: &mut Window, cx: &mut App) {
        self.editor
            .update(cx, |editor, cx| editor.jump_to(heading.id, window, cx));
    }

    fn check_spelling(&self, checker: &dyn SpellChecker, cx: &mut App) -> bool {
        let texts = self.editor.read(cx).prose();
        let mut checked = self.checked.borrow_mut();
        let started = Instant::now();
        for (_, text) in &texts {
            if !checked.contains_key(text) {
                if started.elapsed() > CHECK_TIME {
                    return false;
                }
                checked.insert(text.clone(), checker.check(text));
            }
        }
        let mut current = HashMap::new();
        let words: Vec<_> = texts
            .into_iter()
            .map(|(id, text)| {
                let words = checked[&text].clone();
                current.insert(text, words.clone());
                (id, words)
            })
            .collect();
        *checked = current;
        self.editor
            .update(cx, |editor, cx| editor.set_misspelled(words, cx));
        true
    }

    fn clear_spelling(&self, cx: &mut App) {
        self.checked.borrow_mut().clear();
        self.editor
            .update(cx, |editor, cx| editor.set_misspelled([], cx));
    }

    fn context_click(&self, window: &mut Window, cx: &mut App) -> Option<(TextRange, String)> {
        let point = window.mouse_position();
        self.editor
            .update(cx, |editor, cx| editor.context_click(point, window, cx))
    }

    fn replace(&self, range: TextRange, text: &str, window: &mut Window, cx: &mut App) {
        self.editor.update(cx, |editor, cx| {
            editor.replace_range(range, text, window, cx)
        });
    }
}

/// How wide an article for reading gets.
const ARTICLE_WIDTH: Pixels = px(720.);

/// The headings that `packages/core/src/article.ts` knows.
fn is_reference_list(heading: &str) -> bool {
    matches!(
        search_text(heading).as_str(),
        "kaynakça" | "kaynaklar" | "references"
    )
}

fn open_link(event: &EditorEvent, cx: &mut App) {
    if let EditorEvent::LinkClicked(url) = event
        && (url.starts_with("https://") || url.starts_with("http://"))
    {
        cx.open_url(url);
    }
}

/// The text on its sheets of paper.
fn paper(editor: &Entity<MarkdownEditor>, cx: &App) -> AnyElement {
    div()
        .relative()
        .size_full()
        .overflow_hidden()
        .child(sheets(editor.clone(), cx))
        .child(editor.clone())
        .into_any_element()
}

/// An article on the background of the window: one column in Times below a wide
/// cover and a large title.
fn article_style(cx: &App) -> EditorStyle {
    let theme = cx.theme();
    let mut style = EditorStyle::from_theme(cx);
    style.font_family = "Times New Roman".into();
    style.text_size = px(20.);
    style.line_height = 1.5;
    style.paragraph_spacing = px(16.);
    style.padding = Edges {
        top: px(24.),
        right: px(48.),
        bottom: px(96.),
        left: px(48.),
    };
    style.title_size = px(38.);
    style.title_weight = FontWeight::BOLD;
    style.h2_size = px(26.);
    style.h3_size = px(22.);
    style.table_text_size = px(17.);
    style.image_radius = px(16.);
    style.quote_bar_color = theme.muted_foreground;
    let link = look::link(cx);
    style.link_color = link;
    style.tag_color = link;
    style.selection_color = link.opacity(0.3);
    style
}

fn sheet_style(cx: &App) -> EditorStyle {
    let mut style = EditorStyle::from_theme(cx);
    style.padding.left = SHEET_MARGIN;
    style.padding.right = SHEET_MARGIN;
    style.padding.top = SHEET_GAP + SHEET_MARGIN;
    // 12, 16 and 13 points at 96 dpi, the scale of the page.
    style.text_size = px(16.);
    style.h2_size = px(16. * 4. / 3.);
    style.h3_size = px(13. * 4. / 3.);
    look::ink(&mut style);
    style
}

/// How long checking the spelling may hold up the window at a time.
const CHECK_TIME: Duration = Duration::from_millis(8);

/// The component offers the clipboard only as actions, reachable by name.
fn clipboard(action: &str, window: &mut Window, cx: &mut App) {
    match cx.build_action(&format!("markdown_editor::{action}"), None) {
        Ok(action) => window.dispatch_action(action, cx),
        Err(error) => eprintln!("{error}"),
    }
}

fn turkish(key: &str) -> Option<&'static str> {
    Some(match key {
        "slash.text" | "style.text" => "Metin",
        "slash.h1" => "Başlık 1",
        "slash.h2" => "Başlık 2",
        "slash.h3" => "Başlık 3",
        "slash.bullet" | "format.bullet_list" => "Madde listesi",
        "slash.numbered" => "Numaralı liste",
        "slash.checklist" | "format.checklist" => "Yapılacaklar listesi",
        "slash.quote" | "format.quote" => "Alıntı",
        "slash.code" => "Kod bloğu",
        "slash.divider" | "a11y.divider" => "Yatay çizgi",
        "slash.table" => "Tablo",
        "slash.image" => "Görsel",
        "format.bar" => "Biçim",
        "format.styles" => "Stiller",
        "format.bold" => "Kalın",
        "format.italic" => "İtalik",
        "format.underline" => "Altı çizili",
        "format.strikethrough" => "Üstü çizili",
        "format.code" => "Kod",
        "format.highlight" => "Vurgu",
        "format.indent" => "Girinti",
        "format.insert_table" => "Tablo ekle",
        "format.link" | "link.bubble" => "Bağlantı",
        "format.insert_image" | "image.insert" => "Görsel ekle",
        "format.add_row" => "Satır ekle",
        "format.add_column" => "Sütun ekle",
        "format.delete_row" | "table.delete_row" => "Satırı sil",
        "format.delete_column" | "table.delete_column" => "Sütunu sil",
        "style.title" => "Ana başlık",
        "style.heading" => "Başlık",
        "style.subheading" => "Alt başlık",
        "style.monospace" => "Eş aralıklı",
        "find.bar" => "Belgede bul",
        "note.placeholder" => "Kendine not",
        "note.edit" => "Not",
        "footnote.placeholder" => "Dipnot metni",
        "footnote.edit" => "Dipnot",
        "find.placeholder" => "Bul",
        "find.replacement" => "Yenisi",
        "find.replace" => "Değiştir",
        "find.replace_all" => "Tümünü",
        "find.no_results" => "Sonuç yok",
        "find.position" => "{current} / {total}",
        "find.found" => "{count} sonuç",
        "find.match_case" => "Büyük/küçük harf duyarlı",
        "find.previous" => "Önceki sonuç",
        "find.next" => "Sonraki sonuç",
        "find.close" => "Kapat",
        "link.placeholder" => "Bağlantı yapıştırın veya yazın",
        "link.edit" => "Bağlantıyı düzenle",
        "link.apply" => "Uygula",
        "link.remove" => "Kaldır",
        "link.open" => "Aç",
        "link.edit_short" => "Düzenle",
        "image.placeholder" => "Görsel yolu veya adresi",
        "image.insert_short" => "Ekle",
        "table.row" => "Satır",
        "table.column" => "Sütun",
        "table.insert_row_above" => "Üste satır ekle",
        "table.insert_row_below" => "Alta satır ekle",
        "table.move_row_up" => "Satırı yukarı taşı",
        "table.move_row_down" => "Satırı aşağı taşı",
        "table.insert_column_left" => "Sola sütun ekle",
        "table.insert_column_right" => "Sağa sütun ekle",
        "table.move_column_left" => "Sütunu sola taşı",
        "table.move_column_right" => "Sütunu sağa taşı",
        "table.align_left" => "Sola hizala",
        "table.align_center" => "Ortala",
        "table.align_right" => "Sağa hizala",
        "a11y.editor" => "Metin düzenleyici",
        "a11y.document" => "Belge",
        _ => return None,
    })
}
