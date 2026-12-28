//! The main window: documents on the left, the open document on the right.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use anyhow::{Context as _, Result};
use chrono::{Local, TimeZone as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, Animation, AnimationExt as _, AnyElement, App, AppContext as _, ClickEvent,
    ClipboardItem, Context, Div, Entity, FocusHandle, Focusable as _, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, ParentElement as _, PathPromptOptions, Pixels, Point, PromptLevel, Render,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, Task, WeakEntity, Window,
    WindowBounds, actions, div, ease_out_quint, img, px, svg,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{self, Input, InputEvent, InputState};
use gpui_component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, Selectable as _, Sizable as _, WindowExt as _,
};
use gpui_kit_assets::IconName;
use gpui_markdown_editor::{Alignment, FirstLine, TextRange};
use hurriyet::backup::Backup;
use hurriyet::cover::{
    banner, card_path, cover_of, read_image, set_cover, thumbnail_path, write_thumbnail,
};
use hurriyet::document::{
    Content, DEFAULT_TITLE, Document, Meta, Version, excerpt, plain_text, search_text,
};
use hurriyet::engine::{
    CitationStyle, CitedSource, KnownSource, LintIssue, LinterInfo, Source, TextEngine, lint_with,
};
use hurriyet::library::DocumentLibrary;
use serde::{Deserialize, Serialize};

use crate::citation::{Chosen, CitationView};
use crate::editor::{
    Change, EditorCommand, Format, GpuiMarkdownEditor, Look, LookChange, TextEditor, markdown_of,
};
use crate::icons::{WORDMARK, WORDMARK_RATIO};
use crate::look;
use crate::news::{NewsView, newer_than};
use crate::page;
use crate::settings::Settings;
use crate::settings_view::SettingsView;
use crate::slide::Slide;
use crate::spelling::SpellChecker;
use crate::updater::Updater;

actions!(
    hurriyet,
    [
        NewDocument,
        OpenFile,
        Save,
        ExportMarkdown,
        ExportPdf,
        ExportWord,
        ExportBackup,
        ImportBackup,
        TrashDocument,
        ToggleHistory,
        ToggleSidebar,
        GoHome,
        CutText,
        CopyText,
        PasteText,
        PastePlainText,
        InsertCitation,
        SelectAllText,
        UndoEdit,
        RedoEdit,
        FindText,
        CheckForUpdates,
        OpenSettings,
        CloseTab,
        NextTab,
        PreviousTab,
        Quit,
    ]
);

/// The row that takes the place of the title bar.
pub const TOP_HEIGHT: Pixels = px(40.);
const TAB_WIDTH: Pixels = px(150.);
/// The open tab gets this wide for its title while it is only read.
const READING_TAB_WIDTH: Pixels = px(280.);
const WORDMARK_HEIGHT: Pixels = px(17.);
const SIDEBAR_WIDTH: Pixels = px(240.);
const OUTLINE_ROW: Pixels = px(28.);
const FONTS: [&str; 7] = [
    "Times New Roman",
    "Georgia",
    "Baskerville",
    "Palatino",
    "Arial",
    "Helvetica Neue",
    "Courier New",
];
const SIZES: [u16; 12] = [9, 10, 11, 12, 13, 14, 16, 18, 22, 26, 32, 40];
/// Readable on the dark and on the light page.
const COLORS: [(&str, &str); 7] = [
    ("#e05252", "Kırmızı"),
    ("#e07b39", "Turuncu"),
    ("#c49a1a", "Sarı"),
    ("#3fa45b", "Yeşil"),
    ("#3b82f6", "Mavi"),
    ("#9b6cf0", "Mor"),
    ("#8a8a8a", "Gri"),
];
const SAVE_DELAY: Duration = Duration::from_millis(400);
const RETRY_DELAY: Duration = Duration::from_secs(5);
const NOTICE_TIME: Duration = Duration::from_secs(10);

pub struct Services {
    pub library: DocumentLibrary,
    pub engine: Box<dyn TextEngine>,
    pub settings: Settings,
    pub image_cache: PathBuf,
    pub updater: Option<Rc<dyn Updater>>,
    pub spelling: Option<Box<dyn SpellChecker>>,
}

pub struct StartupError(pub String);

impl Render for StartupError {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .p_8()
            .child("Yazılar açılamadı. Verileriniz silinmedi.")
            .child(self.0.clone())
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Panel {
    None,
    Lint,
    History,
}

#[derive(Clone, Copy, PartialEq)]
enum SaveState {
    Saved,
    Pending,
    Failed,
}

#[derive(Clone, PartialEq)]
enum Notice {
    /// A file was written, which can be opened from here.
    Saved(PathBuf),
    Info(SharedString),
    Error(SharedString),
    SaveFailed(SharedString),
    Trashed {
        id: String,
        title: String,
        /// It was in a tab, to which it returns.
        reopen: bool,
    },
}

/// What the clipboard has besides the text of a document.
#[derive(Serialize, Deserialize)]
struct Copied {
    /// Tells it from the metadata of other apps.
    mukavva: bool,
    title: String,
    meta: Meta,
}

/// What fills the window.
#[derive(Clone)]
enum Screen {
    /// The open document with the list and the tools.
    Writing,
    Home,
    Settings {
        view: Entity<SettingsView>,
        /// Where going back leads.
        back: Box<Screen>,
    },
}

/// What is on screen instead of the editor.
enum Preview {
    /// The open document as its readers see it.
    Article,
    Version(Version),
}

pub struct Writer {
    services: Services,
    linters: Vec<LinterInfo>,
    editor: Box<dyn TextEditor>,
    title: Entity<InputState>,
    pub document: Document,
    /// The text last read from or given to the editor.
    text: String,
    state: SaveState,
    save_task: Task<()>,
    spelling_task: Task<()>,
    lint_task: Task<()>,
    bounds_task: Task<()>,
    pub documents: Vec<Document>,
    /// The beginning of each text for the list, with the revision it is from.
    pub excerpts: HashMap<String, (i64, SharedString)>,
    /// The small covers in the list, by document and its revision.
    pub thumbnails: HashMap<String, (i64, Option<PathBuf>)>,
    thumbnail_task: Task<()>,
    trash: Vec<Document>,
    versions: Vec<Version>,
    issues: Vec<(SharedString, LintIssue)>,
    panel: Panel,
    notice: Option<Notice>,
    /// Tells one notice from the next, so that each appears anew.
    notice_count: usize,
    notice_task: Task<()>,
    pub search: Entity<InputState>,
    /// Ids of the documents that contain the searched text.
    pub found: Option<Vec<String>>,
    /// The pointer is on the top row, which shows its menu only then.
    near_top: bool,
    trash_open: bool,
    screen: Screen,
    /// What is new, in front of the screen.
    news: Option<Entity<NewsView>>,
    /// How much of the home page covers the document.
    home_slide: Slide,
    /// Whether the last frame was a document or the home page.
    drawn: Option<bool>,
    /// The document that the home page offers first.
    pub home_first: String,
    preview: Option<Preview>,
    /// Ids of the documents in the tabs, always with the open one.
    tabs: Vec<String>,
    /// The next document gets a tab of its own instead of the current one.
    open_beside: bool,
    sidebar_slide: Slide,
    outline_slide: Slide,
    /// The mouse went down on an empty part of the top row.
    moves_window: bool,
    focus: FocusHandle,
}

pub fn time(milliseconds: i64) -> String {
    Local
        .timestamp_millis_opt(milliseconds)
        .single()
        .map(|time| time.format("%d.%m.%Y %H:%M").to_string())
        .unwrap_or_default()
}

/// The room for the window buttons of macOS, which lie on the top row.
pub fn controls_width(window: &Window) -> Pixels {
    match cfg!(target_os = "macos") && !window.is_fullscreen() {
        true => px(80.),
        false => px(8.),
    }
}

/// The label of a choice in a menu.
#[derive(Clone)]
enum AnyLabel {
    Text(SharedString),
    Icon(IconName, &'static str),
    /// With a dot in the color, or in the usual one.
    Color(Option<u32>, &'static str),
}

/// Explains `button`, with the shortcut of an action of the editor behind it.
fn editor_tip(button: Button, tip: &'static str, action: &str, cx: &App) -> Button {
    match cx.build_action(&format!("markdown_editor::{action}"), None) {
        Ok(action) => button.tooltip_with_action(tip, action.as_ref(), Some("MarkdownEditor")),
        Err(_) => button.tooltip(tip),
    }
}

/// The menu of a right click on the tab of document `id`.
fn tab_menu(menu: PopupMenu, writer: WeakEntity<Writer>, id: String, reading: bool) -> PopupMenu {
    type Act = fn(&mut Writer, &str, &mut Window, &mut Context<Writer>);
    let item = |label: &'static str, icon: IconName, act: Act| {
        let (writer, id) = (writer.clone(), id.clone());
        PopupMenuItem::new(label)
            .icon(Icon::new(icon))
            .on_click(move |_, window, cx| {
                writer
                    .update(cx, |writer, cx| act(writer, &id, window, cx))
                    .ok();
            })
    };
    let view = match reading {
        true => item(
            "Düzenlemeye dön",
            IconName::PenLine,
            |writer, _, window, cx| writer.close_preview(window, cx),
        ),
        false => item(
            "Ön izleme olarak görüntüle",
            IconName::Eye,
            |writer, id, window, cx| {
                if writer.document.id != id {
                    writer.open_document(id, window, cx);
                }
                // The document stays the same if the open one cannot be saved.
                if writer.document.id == id {
                    writer.show_preview(Preview::Article, window, cx);
                }
            },
        ),
    };
    menu.min_w(px(230.))
        .item(view)
        .separator()
        .item(item(
            "Sekmeyi kapat",
            IconName::X,
            |writer, id, window, cx| writer.close_tab(id, window, cx),
        ))
        .item(item(
            "Yazıyı sil",
            IconName::Trash,
            |writer, id, window, cx| writer.trash(id, window, cx),
        ))
}

/// An entry of the menu behind the three dots.
fn more_item(
    writer: &WeakEntity<Writer>,
    label: &'static str,
    icon: IconName,
    run: fn(&mut Writer, &mut Window, &mut Context<Writer>),
) -> PopupMenuItem {
    let writer = writer.clone();
    PopupMenuItem::new(label)
        .icon(Icon::new(icon))
        .on_click(move |_, window, cx| {
            writer.update(cx, |writer, cx| run(writer, window, cx)).ok();
        })
}

/// The menu behind the three dots: what belongs together is in a menu of its
/// own. `checks` are the linters with their label and whether they are on.
fn more_menu(
    menu: PopupMenu,
    writer: &WeakEntity<Writer>,
    status: String,
    (can_preview, has_cover): (bool, bool),
    checks: Vec<(String, String, bool)>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let [review, export, cover, file] = std::array::from_fn(|_| writer.clone());
    let icon = |name: IconName| Some(Icon::new(name));
    menu.min_w(px(210.))
        .label(status)
        .when(can_preview, |menu| {
            menu.item(more_item(
                writer,
                "Ön izleme",
                IconName::Eye,
                |writer, window, cx| writer.show_preview(Preview::Article, window, cx),
            ))
        })
        .separator()
        .submenu_with_icon(
            icon(IconName::SpellCheck),
            "İncele",
            window,
            cx,
            move |menu, _, _| {
                let menu = menu.item(more_item(
                    &review,
                    "Değişiklik geçmişi",
                    IconName::Clock,
                    |writer, _, cx| writer.toggle_panel(Panel::History, cx),
                ));
                checks.iter().fold(menu, |menu, (id, label, on)| {
                    let (writer, id, on) = (review.clone(), id.clone(), *on);
                    menu.item(
                        PopupMenuItem::new(label.clone())
                            .icon(Icon::new(IconName::BookMarked))
                            .on_click(move |_, _, cx| {
                                writer
                                    .update(cx, |writer, cx| match on {
                                        true => writer.toggle_panel(Panel::Lint, cx),
                                        false => writer.toggle_linter(&id, cx),
                                    })
                                    .ok();
                            }),
                    )
                })
            },
        )
        .submenu_with_icon(
            icon(IconName::FileDown),
            "Dışa aktar",
            window,
            cx,
            move |menu, _, _| {
                menu.item(more_item(
                    &export,
                    "PDF…",
                    IconName::FileDown,
                    |writer, window, cx| writer.export_pdf(&ExportPdf, window, cx),
                ))
                .item(more_item(
                    &export,
                    "Word…",
                    IconName::FileText,
                    |writer, window, cx| writer.export_word(&ExportWord, window, cx),
                ))
                .item(more_item(
                    &export,
                    "Markdown (.md)…",
                    IconName::Download,
                    |writer, window, cx| writer.export_markdown(&ExportMarkdown, window, cx),
                ))
            },
        )
        .submenu_with_icon(
            icon(IconName::ImagePlus),
            "Kapak",
            window,
            cx,
            move |menu, _, _| {
                menu.item(more_item(
                    &cover,
                    match has_cover {
                        true => "Değiştir…",
                        false => "Ekle…",
                    },
                    IconName::ImagePlus,
                    |writer, window, cx| writer.choose_cover(window, cx),
                ))
                .when(has_cover, |menu| {
                    menu.item(more_item(
                        &cover,
                        "Kaldır",
                        IconName::X,
                        |writer, _, cx| writer.change_cover(None, cx),
                    ))
                })
            },
        )
        .submenu_with_icon(
            icon(IconName::FolderOpen),
            "Dosya",
            window,
            cx,
            move |menu, _, _| {
                menu.item(more_item(
                    &file,
                    "Dosya aç…",
                    IconName::FolderOpen,
                    |writer, window, cx| writer.open_file(&OpenFile, window, cx),
                ))
                .separator()
                .item(more_item(
                    &file,
                    "Tüm yazıları yedekle…",
                    IconName::Archive,
                    |writer, window, cx| writer.export_backup(&ExportBackup, window, cx),
                ))
                .item(more_item(
                    &file,
                    "Yedek aç…",
                    IconName::Undo2,
                    |writer, window, cx| writer.import_backup(&ImportBackup, window, cx),
                ))
            },
        )
        .separator()
        .item(more_item(
            writer,
            "Yazıyı sil",
            IconName::Trash,
            |writer, window, cx| writer.trash_document(&TrashDocument, window, cx),
        ))
        .item(more_item(
            writer,
            "Ayarlar",
            IconName::Settings,
            |writer, window, cx| writer.open_settings(&OpenSettings, window, cx),
        ))
}

/// The menu of a right click on document `id` in the list.
pub fn document_menu(menu: PopupMenu, writer: WeakEntity<Writer>, id: String) -> PopupMenu {
    type Act = fn(&mut Writer, &str, &mut Window, &mut Context<Writer>);
    let item = |label: &'static str, icon: IconName, act: Act| {
        let (writer, id) = (writer.clone(), id.clone());
        PopupMenuItem::new(label)
            .icon(Icon::new(icon))
            .on_click(move |_, window, cx| {
                writer
                    .update(cx, |writer, cx| act(writer, &id, window, cx))
                    .ok();
            })
    };
    menu.min_w(px(200.))
        .item(item(
            "Yeni sekmede aç",
            IconName::FileText,
            |writer, id, window, cx| {
                writer.visit(id, window, cx);
            },
        ))
        .separator()
        .item(item(
            "Yazıyı sil",
            IconName::Trash,
            |writer, id, window, cx| writer.trash(id, window, cx),
        ))
}

type Correction = ((TextRange, String), Vec<String>);

/// The menu of a right click on the text, with corrections if it was on a
/// misspelled word.
fn text_menu(
    menu: PopupMenu,
    writer: WeakEntity<Writer>,
    selected: bool,
    correction: Option<Correction>,
) -> PopupMenu {
    type Act = fn(&mut Writer, &mut Window, &mut Context<Writer>);
    let item = |label: &'static str, icon: IconName, act: Act| {
        let writer = writer.clone();
        PopupMenuItem::new(label)
            .icon(Icon::new(icon))
            .on_click(move |_, window, cx| {
                writer.update(cx, |writer, cx| act(writer, window, cx)).ok();
            })
    };
    fn run(
        command: EditorCommand,
        writer: &mut Writer,
        window: &mut Window,
        cx: &mut Context<Writer>,
    ) {
        writer.editor.focus(window, cx);
        writer.editor.run(command, window, cx);
    }
    let menu = match correction {
        Some(((range, word), guesses)) => {
            let menu = match guesses.is_empty() {
                true => menu.label("Öneri yok"),
                false => menu,
            };
            let menu = guesses.into_iter().fold(menu, |menu, guess| {
                let writer = writer.clone();
                menu.item(
                    PopupMenuItem::new(guess.clone())
                        .icon(Icon::new(IconName::SpellCheck))
                        .on_click(move |_, window, cx| {
                            writer
                                .update(cx, |writer, cx| {
                                    writer.editor.focus(window, cx);
                                    writer.editor.replace(range, &guess, window, cx);
                                })
                                .ok();
                        }),
                )
            });
            let writer = writer.clone();
            menu.item(
                PopupMenuItem::new("Sözlüğe ekle")
                    .icon(Icon::new(IconName::BookPlus))
                    .on_click(move |_, window, cx| {
                        writer
                            .update(cx, |writer, cx| {
                                if let Some(checker) = &writer.services.spelling {
                                    checker.learn(&word);
                                }
                                writer.editor.focus(window, cx);
                                writer.editor.clear_spelling(cx);
                                writer.check_spelling(Duration::ZERO, cx);
                            })
                            .ok();
                    }),
            )
            .separator()
        }
        None => menu,
    };
    menu.min_w(px(230.))
        .item(
            item("Kes", IconName::Scissors, |writer, window, cx| {
                run(EditorCommand::Cut, writer, window, cx);
            })
            .action(Box::new(CutText))
            .disabled(!selected),
        )
        .item(
            item("Kopyala", IconName::Copy, |writer, window, cx| {
                run(EditorCommand::Copy, writer, window, cx);
            })
            .action(Box::new(CopyText))
            .disabled(!selected),
        )
        .item(
            item(
                "Yapıştır",
                IconName::ClipboardPaste,
                |writer, window, cx| {
                    run(EditorCommand::Paste, writer, window, cx);
                },
            )
            .action(Box::new(PasteText)),
        )
        .item(
            item(
                "Biçimsiz yapıştır",
                IconName::ClipboardType,
                |writer, window, cx| run(EditorCommand::PastePlain, writer, window, cx),
            )
            .action(Box::new(PastePlainText)),
        )
        .separator()
        .item(
            item(
                "Atıf ekle…",
                IconName::BookMarked,
                |writer, window, cx| {
                    writer.open_citation(&InsertCitation, window, cx);
                },
            )
            .action(Box::new(InsertCitation)),
        )
        .item(item(
            "Dipnot ekle",
            IconName::Superscript,
            |writer, window, cx| writer.editor.add_footnote(window, cx),
        ))
        .item(item(
            "Kendine not ekle",
            IconName::StickyNote,
            |writer, window, cx| writer.editor.add_note(window, cx),
        ))
        .item(item(
            "Bağlantı ekle",
            IconName::Link,
            |writer, window, cx| writer.editor.add_link(window, cx),
        ))
        .separator()
        .item(
            item(
                "Tümünü seç",
                IconName::SquareDashedText,
                |writer, window, cx| {
                    run(EditorCommand::SelectAll, writer, window, cx);
                },
            )
            .action(Box::new(SelectAllText)),
        )
}

fn panel_title(title: &'static str) -> impl IntoElement {
    div()
        .px_2()
        .py_1()
        .font_weight(FontWeight::SEMIBOLD)
        .child(title)
}

fn empty(text: &'static str, color: Hsla) -> impl IntoElement {
    div().p_2().text_color(color).child(text)
}

/// The title as it is edited: a document without one shows the placeholder.
fn title_text(title: &str) -> String {
    match title {
        DEFAULT_TITLE => String::new(),
        title => title.into(),
    }
}

fn today() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

impl Writer {
    pub fn load(services: Services, window: &mut Window, cx: &mut App) -> Result<Entity<Self>> {
        let last = match &services.settings.open {
            Some(id) => services.library.open(id)?,
            None => None,
        };
        let document = match last {
            Some(document) => document,
            None => services.library.open_last()?,
        };
        let linters = services.engine.linters()?;
        let writer = cx.new(|cx| Self::new(services, linters, document, window, cx));
        writer.update(cx, |writer, cx| {
            writer.refresh(cx);
            writer.check_spelling(Duration::ZERO, cx);
            // In an empty library there is nothing to choose from.
            let used = |document: &Document| {
                document.title != DEFAULT_TITLE || !markdown_of(&document.content).trim().is_empty()
            };
            let used = writer.documents.iter().any(used);
            let version = env!("CARGO_PKG_VERSION");
            // To someone new nothing is new.
            let before = writer.services.settings.update_to(version).filter(|_| used);
            // The variable is for working on what is shown then.
            let forced = std::env::var_os("HURRIYET_SHOW_NEWS").map(|_| String::new());
            if let Some(before) = before.or(forced) {
                // The window can show it once it is built.
                let this = cx.weak_entity();
                window.defer(cx, move |window, cx| {
                    this.update(cx, |writer, cx| {
                        writer.open_news(newer_than(&before), window, cx);
                    })
                    .ok();
                });
            }
            if used {
                writer.screen = Screen::Home;
                writer.focus.focus(window, cx);
            }
            cx.observe_window_bounds(window, |writer, window, cx| {
                writer.remember_window(window, cx);
            })
            .detach();
        });

        look::apply(window, cx);
        writer.update(cx, |writer, cx| writer.editor.theme_changed(cx));
        let themed = writer.downgrade();
        window
            .observe_window_appearance(move |window, cx| {
                look::apply(window, cx);
                themed
                    .update(cx, |writer, cx| writer.editor.theme_changed(cx))
                    .ok();
            })
            .detach();

        let closing = writer.downgrade();
        window.on_window_should_close(cx, move |_, cx| {
            closing
                .update(cx, |writer, cx| writer.leave(cx))
                .unwrap_or(true)
        });
        let quitting = writer.downgrade();
        let handle = window.window_handle();
        let app = cx.to_async();
        crate::quit_guard::install(move || {
            let saved = handle.update(&mut app.clone(), |_, _, cx| {
                quitting.update(cx, |writer, cx| writer.leave(cx))
            });
            // Without a window there is nothing left to save.
            saved.and_then(|saved| saved).unwrap_or(true)
        });
        let quitting = writer.downgrade();
        cx.on_app_quit(move |cx| {
            quitting.update(cx, |writer, cx| writer.leave(cx)).ok();
            async {}
        })
        .detach();
        Ok(writer)
    }

    fn new(
        services: Services,
        linters: Vec<LinterInfo>,
        document: Document,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let this = cx.weak_entity();
        let shown_in = window.window_handle();
        let editor = GpuiMarkdownEditor::new(
            services.image_cache.clone(),
            move |change, cx| match change {
                Change::Text => {
                    this.update(cx, |writer, cx| writer.edited(cx)).ok();
                }
                Change::Copied => {
                    this.update(cx, |writer, cx| writer.copied(cx)).ok();
                }
                Change::Pasted => {
                    let this = this.clone();
                    cx.defer(move |cx| {
                        shown_in
                            .update(cx, |_, window, cx| {
                                this.update(cx, |writer, cx| writer.pasted(window, cx)).ok();
                            })
                            .ok();
                    });
                }
            },
            window,
            cx,
        );
        let text = markdown_of(&document.content);
        editor.set_text(&text, cx);
        // The editor may normalize the text; that is not a change by the user.
        let text = editor.text(cx);
        if let Some(place) = services.settings.place(&document.id) {
            editor.restore_place(place, cx);
        }

        let title = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(title_text(&document.title))
                .placeholder("Başlık yazın")
        });
        if document.title == DEFAULT_TITLE {
            title.focus_handle(cx).focus(window, cx);
        } else {
            editor.focus(window, cx);
        }
        cx.subscribe_in(&title, window, |writer, _, event, _, cx| {
            if let InputEvent::Change = event {
                writer.edited(cx);
            }
        })
        .detach();

        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Yazılarda ara"));
        cx.subscribe(&search, |writer, _, event, cx| {
            if let InputEvent::Change = event {
                writer.find_documents(cx);
                cx.notify();
            }
        })
        .detach();

        let sidebar_slide = Slide::new(services.settings.sidebar);
        let outline_slide = Slide::new(services.settings.outline);
        let mut tabs = services.settings.tabs.clone();
        tabs.retain(|id| matches!(services.library.open(id), Ok(Some(_))));
        if !tabs.contains(&document.id) {
            tabs = vec![document.id.clone()];
        }
        Self {
            services,
            linters,
            editor: Box::new(editor),
            title,
            document,
            text,
            state: SaveState::Saved,
            save_task: Task::ready(()),
            spelling_task: Task::ready(()),
            lint_task: Task::ready(()),
            bounds_task: Task::ready(()),
            documents: Vec::new(),
            excerpts: HashMap::new(),
            thumbnails: HashMap::new(),
            thumbnail_task: Task::ready(()),
            trash: Vec::new(),
            versions: Vec::new(),
            issues: Vec::new(),
            panel: Panel::None,
            notice: None,
            notice_count: 0,
            notice_task: Task::ready(()),
            search,
            found: None,
            near_top: false,
            trash_open: false,
            screen: Screen::Writing,
            news: None,
            home_slide: Slide::new(false).lasting(Duration::from_millis(200)),
            drawn: None,
            home_first: String::new(),
            preview: None,
            tabs,
            open_beside: false,
            sidebar_slide,
            outline_slide,
            moves_window: false,
            focus: cx.focus_handle(),
        }
    }

    /// Errors stay until they are closed or solved; the rest goes away by itself.
    fn notify_user(&mut self, notice: Notice, cx: &mut Context<Self>) {
        self.notice_task = match notice {
            Notice::Error(_) | Notice::SaveFailed(_) => Task::ready(()),
            Notice::Info(_) | Notice::Saved(_) | Notice::Trashed { .. } => {
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(NOTICE_TIME).await;
                    this.update(cx, |writer, cx| {
                        writer.notice = None;
                        cx.notify();
                    })
                    .ok();
                })
            }
        };
        self.notice = Some(notice);
        self.notice_count += 1;
        cx.notify();
    }

    fn find_documents(&mut self, cx: &App) {
        let query = search_text(self.search.read(cx).value().trim());
        self.found = (!query.is_empty()).then(|| {
            self.documents
                .iter()
                .filter(|document| {
                    search_text(&document.title).contains(&query)
                        || search_text(&plain_text(&markdown_of(&document.content)))
                            .contains(&query)
                })
                .map(|document| document.id.clone())
                .collect()
        });
    }

    fn current_title(&self, cx: &App) -> String {
        let title = self.title.read(cx).value();
        match title.trim() {
            "" => DEFAULT_TITLE.into(),
            title => title.into(),
        }
    }

    /// Takes over what is on screen; returns whether it differs from the document.
    fn collect(&mut self, cx: &App) -> bool {
        let title = self.current_title(cx);
        let text = self.editor.text(cx);
        let changed = title != self.document.title || text != self.text;
        if text != self.text {
            self.document.content = Content::markdown(text.clone());
            self.text = text;
        }
        self.document.title = title;
        changed
    }

    fn edited(&mut self, cx: &mut Context<Self>) {
        if self.collect(cx) {
            self.state = SaveState::Pending;
            self.save_after(SAVE_DELAY, cx);
            self.check_spelling(SAVE_DELAY, cx);
        }
        cx.notify();
    }

    fn save_after(&mut self, delay: Duration, cx: &mut Context<Self>) {
        self.save_task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            this.update(cx, |writer, cx| writer.save(false, cx)).ok();
        });
    }

    /// Returns whether everything is stored. A failed save is retried.
    fn save(&mut self, force_version: bool, cx: &mut Context<Self>) -> bool {
        let changed = self.collect(cx);
        if !changed && self.state == SaveState::Saved && !force_version {
            return true;
        }
        let id = self.document.id.clone();
        match self.services.library.save(&self.document, force_version) {
            Ok(document) => {
                self.document = document;
                self.state = SaveState::Saved;
                if matches!(self.notice, Some(Notice::SaveFailed(_))) {
                    self.notice = None;
                }
                if self.document.id != id {
                    self.place_in_tabs(&id);
                    let text = "Bu yazı başka bir yerde değişti. Buradaki hâli ayrı bir kopya olarak kaydedildi.";
                    self.notify_user(Notice::Info(text.into()), cx);
                }
                self.refresh(cx);
                true
            }
            Err(error) => {
                self.state = SaveState::Failed;
                let text = format!("Yazı kaydedilemedi: {error}");
                self.notify_user(Notice::SaveFailed(text.into()), cx);
                self.save_after(RETRY_DELAY, cx);
                false
            }
        }
    }

    /// Saves everything and remembers the caret for the next time.
    fn leave(&mut self, cx: &mut Context<Self>) -> bool {
        if let Some(place) = self.editor.place(cx) {
            // Losing the place is not worth a message.
            self.services
                .settings
                .set_place(&self.document.id, place)
                .ok();
        }
        self.save(false, cx)
    }

    fn check_spelling(&mut self, delay: Duration, cx: &mut Context<Self>) {
        if !self.services.settings.spelling || self.services.spelling.is_none() {
            return;
        }
        self.spelling_task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            while let Ok(false) = this.update(cx, |writer, cx| {
                let checker = writer.services.spelling.as_deref();
                checker.is_none_or(|checker| writer.editor.check_spelling(checker, cx))
            }) {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
            }
        });
    }

    /// Whether spelling is checked, or nothing if this system cannot do it.
    pub fn spelling(&self) -> Option<bool> {
        let settings = &self.services.settings;
        self.services.spelling.as_ref().map(|_| settings.spelling)
    }

    pub fn toggle_spelling(&mut self, cx: &mut Context<Self>) {
        let result = self.services.settings.toggle_spelling();
        self.report(result, "Ayar kaydedilemedi.", cx);
        self.spelling_task = Task::ready(());
        self.editor.clear_spelling(cx);
        self.check_spelling(Duration::ZERO, cx);
    }

    fn remember_window(&mut self, window: &Window, cx: &mut Context<Self>) {
        let WindowBounds::Windowed(bounds) = window.window_bounds() else {
            return;
        };
        let place = [
            bounds.origin.x,
            bounds.origin.y,
            bounds.size.width,
            bounds.size.height,
        ]
        .map(|length| length.as_f32());
        self.bounds_task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAVE_DELAY).await;
            this.update(cx, |writer, _| {
                writer.services.settings.set_window(place).ok();
            })
            .ok();
        });
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let library = &self.services.library;
        let loaded = (|| -> Result<_> {
            let versions = match self.panel {
                Panel::History => library.versions(&self.document.id)?,
                _ => Vec::new(),
            };
            Ok((library.list()?, library.trash()?, versions))
        })();
        match loaded {
            Ok((documents, trash, versions)) => {
                self.documents = documents;
                self.trash = trash;
                self.versions = versions;
                self.find_documents(cx);
                self.update_excerpts();
                self.update_thumbnails(cx);
            }
            Err(error) => {
                self.notify_user(
                    Notice::Error(format!("Yazılar okunamadı: {error}").into()),
                    cx,
                );
            }
        }
        self.lint(cx);
        cx.notify();
    }

    /// Finds the small covers and draws the missing ones in the background.
    fn update_thumbnails(&mut self, cx: &mut Context<Self>) {
        let cache = &self.services.image_cache;
        let mut known = std::mem::take(&mut self.thumbnails);
        let mut missing = Vec::new();
        for document in &self.documents {
            let entry = known
                .remove(&document.id)
                .filter(|(revision, _)| *revision == document.revision)
                .unwrap_or_else(|| {
                    let path = cover_of(&document.meta).map(|cover| thumbnail_path(cover, cache));
                    (document.revision, path)
                });
            if let (Some(path), Some(cover)) = (&entry.1, cover_of(&document.meta))
                && !(path.exists() && card_path(path).exists())
            {
                missing.push((cover.to_string(), path.clone()));
            }
            self.thumbnails.insert(document.id.clone(), entry);
        }
        if missing.is_empty() {
            return;
        }
        self.thumbnail_task = cx.spawn(async move |this, cx| {
            for (cover, path) in missing {
                let drawn = cx
                    .background_executor()
                    .spawn(async move { write_thumbnail(&cover, &path) })
                    .await;
                if let Err(error) = drawn {
                    eprintln!("no thumbnail: {error}");
                }
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
            }
        });
    }

    fn update_excerpts(&mut self) {
        let mut known = std::mem::take(&mut self.excerpts);
        for document in &self.documents {
            let entry = known
                .remove(&document.id)
                .filter(|(revision, _)| *revision == document.revision)
                .unwrap_or_else(|| {
                    let text = excerpt(&markdown_of(&document.content));
                    (document.revision, text.into())
                });
            self.excerpts.insert(document.id.clone(), entry);
        }
    }

    fn choose_cover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.choose_file(window, cx, |writer, path, _, cx| {
            writer.load_cover(path, cx)
        });
    }

    fn choose_image(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.choose_file(window, cx, |writer, path, window, cx| {
            let id = writer.document.id.clone();
            let path = path.to_owned();
            let read = cx.background_spawn(async move { read_image(&path) });
            cx.spawn_in(window, async move |this, cx| {
                let image = read.await;
                this.update_in(cx, |writer, window, cx| match image {
                    // Another document may be open by now.
                    Ok(src) if writer.document.id == id => {
                        writer.editor.insert_image(src, window, cx);
                    }
                    Ok(_) => {}
                    Err(error) => writer.report(Err(error), "Görsel eklenemedi.", cx),
                })
                .ok();
            })
            .detach();
        });
    }

    fn load_cover(&mut self, path: &Path, cx: &mut Context<Self>) {
        let id = self.document.id.clone();
        let path = path.to_owned();
        let read = cx.background_spawn(async move { read_image(&path) });
        cx.spawn(async move |this, cx| {
            let cover = read.await;
            this.update(cx, |writer, cx| match cover {
                // Another document may be open by now.
                Ok(cover) if writer.document.id == id => {
                    writer.change_cover(Some(cover), cx);
                    writer.notify_user(
                        Notice::Info("Kapak eklendi. Ön izlemede görünür.".into()),
                        cx,
                    );
                }
                Ok(_) => {}
                Err(error) => writer.report(Err(error), "Kapak eklenemedi.", cx),
            })
            .ok();
        })
        .detach();
    }

    /// Adds what belongs to the document but is not in its text to the
    /// clipboard.
    fn copied(&self, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        let about = Copied {
            mukavva: true,
            title: title_text(&self.current_title(cx)),
            meta: self.document.meta.clone(),
        };
        cx.write_to_clipboard(ClipboardItem::new_string_with_json_metadata(text, about));
    }

    /// Takes the title, the cover and the like of a document whose whole text
    /// was pasted, where this one has none.
    fn pasted(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(about) = cx
            .read_from_clipboard()
            .and_then(|item| serde_json::from_str::<Copied>(item.metadata()?).ok())
            .filter(|about| about.mukavva)
        else {
            return;
        };
        if self.current_title(cx) == DEFAULT_TITLE {
            self.title
                .update(cx, |input, cx| input.set_value(about.title, window, cx));
        }
        for (key, value) in about.meta {
            // The address of an article is its own.
            if key != "slug" {
                self.document.meta.entry(key).or_insert(value);
            }
        }
        self.state = SaveState::Pending;
        self.save(false, cx);
    }

    fn change_cover(&mut self, cover: Option<String>, cx: &mut Context<Self>) {
        set_cover(&mut self.document.meta, cover);
        self.state = SaveState::Pending;
        self.save(false, cx);
        self.load_preview(cx);
    }

    /// Checks the text in the background. The issues so far stay until then.
    fn lint(&mut self, cx: &mut Context<Self>) {
        let active: Vec<_> = self
            .linters
            .iter()
            .filter(|linter| self.services.settings.linters.contains(&linter.id))
            .collect();
        if active.is_empty() {
            self.issues.clear();
            self.lint_task = Task::ready(());
            return;
        }
        let ids: Vec<String> = active.iter().map(|linter| linter.id.clone()).collect();
        let names: Vec<SharedString> = active
            .iter()
            .map(|linter| linter.name.clone().into())
            .collect();
        let (text, mut meta) = (self.text.clone(), self.document.meta.clone());
        // An embedded picture is nothing to check.
        meta.remove("cover");
        let result = cx
            .background_executor()
            .spawn(async move { lint_with(&ids, &text, &meta) });
        self.lint_task = cx.spawn(async move |this, cx| {
            let result = result.await;
            this.update(cx, |writer, cx| {
                match result {
                    Ok(issues) => {
                        let named = names.into_iter().zip(issues);
                        writer.issues = named
                            .flat_map(|(name, issues)| {
                                issues.into_iter().map(move |issue| (name.clone(), issue))
                            })
                            .collect();
                    }
                    Err(error) => {
                        let text = format!("Denetim çalışmadı: {error}");
                        writer.notify_user(Notice::Error(text.into()), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        });
    }

    fn show(&mut self, document: Document, window: &mut Window, cx: &mut Context<Self>) {
        self.save_task = Task::ready(());
        self.news = None;
        self.screen = Screen::Writing;
        self.preview = None;
        self.state = SaveState::Saved;
        self.text = markdown_of(&document.content);
        self.editor.set_text(&self.text, cx);
        // The editor may normalize the text; that is not a change by the user.
        self.text = self.editor.text(cx);
        if let Some(place) = self.services.settings.place(&document.id) {
            self.editor.restore_place(place, cx);
        }
        self.check_spelling(Duration::ZERO, cx);
        let title = title_text(&document.title);
        let untitled = title.is_empty();
        let previous = std::mem::replace(&mut self.document, document).id;
        self.place_in_tabs(&previous);
        self.title
            .update(cx, |input, cx| input.set_value(title, window, cx));
        self.refresh(cx);
        if untitled {
            self.title.focus_handle(cx).focus(window, cx);
        } else {
            self.editor.focus(window, cx);
        }
    }

    /// Puts the open document where `previous` was, or next to it.
    fn place_in_tabs(&mut self, previous: &str) {
        let id = self.document.id.clone();
        if !self.tabs.contains(&id) {
            match self.tabs.iter().position(|tab| tab == previous) {
                Some(at) if self.open_beside => self.tabs.insert(at + 1, id),
                Some(at) => self.tabs[at] = id,
                None => self.tabs.push(id),
            }
        }
        self.remember_tabs();
    }

    fn remember_tabs(&mut self) {
        let settings = &mut self.services.settings;
        // Losing the tabs is not worth a message while writing.
        settings.set_tabs(&self.tabs, &self.document.id).ok();
    }

    fn close_tab(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.tabs.iter().position(|tab| tab == id) else {
            return;
        };
        if self.document.id == id {
            let neighbor = self.tabs.get(at + 1).or_else(|| self.tabs[..at].last());
            let Some(neighbor) = neighbor.cloned() else {
                if self.save(false, cx) {
                    cx.quit();
                }
                return;
            };
            self.open_document(&neighbor, window, cx);
            if self.document.id != neighbor {
                return;
            }
        }
        self.tabs.retain(|tab| tab != id);
        self.remember_tabs();
        cx.notify();
    }

    fn step_tab(&mut self, step: usize, window: &mut Window, cx: &mut Context<Self>) {
        let at = self.tabs.iter().position(|tab| *tab == self.document.id);
        let next = self.tabs[(at.unwrap_or(0) + step) % self.tabs.len()].clone();
        if next != self.document.id {
            self.open_document(&next, window, cx);
        }
    }

    fn report(&mut self, result: Result<()>, failure: &str, cx: &mut Context<Self>) {
        if let Err(error) = result {
            self.notify_user(Notice::Error(format!("{failure} {error:#}").into()), cx);
        }
        cx.notify();
    }

    /// Saves the open document, then opens the one returned by `load`.
    fn switch(
        &mut self,
        load: impl FnOnce(&Services) -> Result<Document>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.leave(cx) {
            self.notice = None;
            match load(&self.services) {
                Ok(document) => self.show(document, window, cx),
                Err(error) => self.report(Err(error), "Yazı açılamadı.", cx),
            }
        }
        self.open_beside = false;
    }

    pub fn new_document(&mut self, _: &NewDocument, window: &mut Window, cx: &mut Context<Self>) {
        self.open_beside = true;
        self.switch(
            |services| {
                let content = Content::markdown("");
                Ok(services
                    .library
                    .create(DEFAULT_TITLE, content, Meta::new())?)
            },
            window,
            cx,
        );
    }

    fn open_document(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.switch(
            |services| services.library.open(id)?.context("Yazı bulunamadı."),
            window,
            cx,
        );
    }

    /// Goes back to `screen` after something opened a document.
    fn stay_on(&mut self, screen: Screen, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(screen, Screen::Writing) {
            return;
        }
        self.screen = screen;
        if let Some(Notice::Trashed { reopen, .. }) = &mut self.notice {
            *reopen = false;
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// Moves any document to the trash, also one that is not on screen.
    fn trash(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let screen = self.screen.clone();
        if self.document.id == id {
            self.trash_document(&TrashDocument, window, cx);
            self.stay_on(screen, window, cx);
            return;
        }
        let Some(title) = self
            .documents
            .iter()
            .find(|document| document.id == id)
            .map(|document| document.title.clone())
        else {
            return;
        };
        if let Err(error) = self.services.library.move_to_trash(id) {
            self.report(Err(error.into()), "Yazı silinemedi.", cx);
            return;
        }
        let reopen = self.is_writing() && self.tabs.iter().any(|tab| tab == id);
        self.tabs.retain(|tab| tab != id);
        self.remember_tabs();
        self.refresh(cx);
        let id = id.to_string();
        self.notify_user(Notice::Trashed { id, title, reopen }, cx);
    }

    fn trash_document(&mut self, _: &TrashDocument, window: &mut Window, cx: &mut Context<Self>) {
        // Saving can move the text to a copy with another id.
        if !self.save(false, cx) {
            return;
        }
        let Document { id, title, .. } = self.document.clone();
        let other = self.tabs.iter().find(|tab| **tab != id).cloned();
        self.switch(
            |services| {
                services.library.move_to_trash(&id)?;
                if let Some(other) = other
                    && let Some(document) = services.library.open(&other)?
                {
                    return Ok(document);
                }
                Ok(services.library.open_last()?)
            },
            window,
            cx,
        );
        if self.document.id != id {
            self.tabs.retain(|tab| *tab != id);
            self.remember_tabs();
            let reopen = true;
            self.notify_user(Notice::Trashed { id, title, reopen }, cx);
        }
    }

    fn undo_trash(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_beside = true;
        self.switch(
            |services| {
                services.library.restore_from_trash(id)?;
                services.library.open(id)?.context("Yazı bulunamadı.")
            },
            window,
            cx,
        );
    }

    fn put_back(&mut self, id: &str, cx: &mut Context<Self>) {
        let result = self.services.library.restore_from_trash(id);
        self.report(result.map_err(Into::into), "Yazı geri alınamadı.", cx);
        self.refresh(cx);
    }

    fn purge(&mut self, document: &Document, window: &mut Window, cx: &mut Context<Self>) {
        let id = document.id.clone();
        let answer = window.prompt(
            PromptLevel::Warning,
            &format!("“{}” kalıcı olarak silinsin mi?", document.title),
            Some("Yazı ve geçmişi geri getirilemez."),
            &["Vazgeç", "Kalıcı sil"],
            cx,
        );
        cx.spawn(async move |this, cx| {
            if answer.await != Ok(1) {
                return;
            }
            this.update(cx, |writer, cx| {
                let result = writer.services.library.purge(&id);
                writer.report(result.map_err(Into::into), "Yazı silinemedi.", cx);
                writer.refresh(cx);
            })
            .ok();
        })
        .detach();
    }

    fn restore(&mut self, version: &Version, window: &mut Window, cx: &mut Context<Self>) {
        if !self.save(true, cx) {
            return;
        }
        let mut document = self.document.clone();
        document.title = version.title.clone();
        document.content = version.content.clone();
        document.meta = version.meta.clone();
        match self.services.library.save(&document, true) {
            Ok(document) => self.show(document, window, cx),
            Err(error) => self.report(Err(error.into()), "Sürüm geri yüklenemedi.", cx),
        }
    }

    fn show_preview(&mut self, preview: Preview, window: &mut Window, cx: &mut Context<Self>) {
        self.news = None;
        self.preview = Some(preview);
        self.load_preview(cx);
        // The hidden editor must not receive keys.
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// Whether a page is open that leads back to another.
    fn is_on_page(&self) -> bool {
        matches!(self.screen, Screen::Settings { .. })
    }

    fn is_writing(&self) -> bool {
        matches!(self.screen, Screen::Writing)
    }

    /// Shows a document of the home page, which can be the open one.
    pub fn visit(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |input, cx| input.set_value("", window, cx));
        if self.document.id == id {
            self.preview = None;
            self.panel = Panel::None;
            self.screen = Screen::Writing;
            self.editor.focus(window, cx);
            cx.notify();
        } else {
            self.open_beside = true;
            self.open_document(id, window, cx);
        }
    }

    fn go_home(&mut self, _: &GoHome, window: &mut Window, cx: &mut Context<Self>) {
        self.news = None;
        // What cannot be saved stays in sight.
        if self.is_writing() && !self.leave(cx) {
            return;
        }
        self.screen = Screen::Home;
        self.focus.focus(window, cx);
        self.refresh(cx);
    }

    pub fn close_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.news = None;
        let Screen::Settings { back, .. } = &self.screen else {
            return;
        };
        self.screen = Screen::clone(back);
        if self.is_writing() && self.preview.is_none() {
            self.editor.focus(window, cx);
        }
        cx.notify();
    }

    /// Shows what is new in front of everything.
    pub fn open_news(&mut self, shown: usize, window: &mut Window, cx: &mut Context<Self>) {
        let writer = cx.weak_entity();
        self.news = Some(cx.new(|_| NewsView::new(shown, writer)));
        // Typing must not change the text behind it.
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// Closes the picture of the news, or else the news.
    fn dismiss_news(&mut self, cx: &mut Context<Self>) {
        if let Some(news) = &self.news {
            news.update(cx, |news, cx| news.close(cx));
        }
    }

    pub fn news_closed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.news = None;
        if self.is_writing() && self.preview.is_none() && self.focus.is_focused(window) {
            self.editor.focus(window, cx);
        }
        cx.notify();
    }

    fn close_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.news = None;
        self.preview = None;
        self.editor.focus(window, cx);
        cx.notify();
    }

    fn run(&mut self, command: EditorCommand, window: &mut Window, cx: &mut Context<Self>) {
        let contexts = window.context_stack();
        let in_context = |name| contexts.iter().any(|context| context.contains(name));
        if in_context("Input") {
            let action: Option<Box<dyn gpui::Action>> = match command {
                EditorCommand::Undo => Some(Box::new(input::Undo)),
                EditorCommand::Redo => Some(Box::new(input::Redo)),
                EditorCommand::Cut => Some(Box::new(input::Cut)),
                EditorCommand::Copy => Some(Box::new(input::Copy)),
                EditorCommand::Paste | EditorCommand::PastePlain => Some(Box::new(input::Paste)),
                EditorCommand::SelectAll => Some(Box::new(input::SelectAll)),
                EditorCommand::Find => None,
            };
            if let Some(action) = action {
                window.dispatch_action(action, cx);
                return;
            }
        }
        if !self.is_writing() {
            return;
        }
        match self.preview {
            Some(_) => self.editor.run_in_reader(command, window, cx),
            None => self.editor.run(command, window, cx),
        }
    }

    fn toggle_panel(&mut self, panel: Panel, cx: &mut Context<Self>) {
        self.preview = None;
        self.panel = if self.panel == panel {
            Panel::None
        } else {
            panel
        };
        if self.panel == Panel::History {
            self.save(true, cx);
        }
        self.refresh(cx);
    }

    pub fn linter_switches(&self) -> Vec<(String, SharedString, bool)> {
        self.linters
            .iter()
            .map(|linter| {
                let on = self.services.settings.linters.contains(&linter.id);
                (linter.id.clone(), linter.name.clone().into(), on)
            })
            .collect()
    }

    pub fn open_settings(&mut self, _: &OpenSettings, window: &mut Window, cx: &mut Context<Self>) {
        self.news = None;
        if matches!(self.screen, Screen::Settings { .. }) {
            return;
        }
        let updater = self.services.updater.clone();
        let writer = cx.weak_entity();
        self.screen = Screen::Settings {
            view: cx.new(|cx| SettingsView::new(updater, writer, cx)),
            back: Box::new(self.screen.clone()),
        };
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub fn toggle_linter(&mut self, id: &str, cx: &mut Context<Self>) {
        let result = self.services.settings.toggle_linter(id);
        self.preview = None;
        self.panel = if self.services.settings.linters.is_empty() {
            Panel::None
        } else {
            Panel::Lint
        };
        self.report(result, "Ayar kaydedilemedi.", cx);
        self.refresh(cx);
    }

    fn save_now(&mut self, _: &Save, _: &mut Window, cx: &mut Context<Self>) {
        if self.save(true, cx) {
            self.notice = None;
            cx.notify();
        }
    }

    fn choose_file(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        open: impl FnOnce(&mut Self, &Path, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = chosen.await
                && let Some(path) = paths.first()
            {
                this.update_in(cx, |writer, window, cx| open(writer, path, window, cx))
                    .ok();
            }
        })
        .detach();
    }

    pub fn open_file(&mut self, _: &OpenFile, window: &mut Window, cx: &mut Context<Self>) {
        self.choose_file(window, cx, |writer, path, window, cx| {
            writer.open_beside = true;
            writer.switch(
                |services| {
                    let raw = std::fs::read_to_string(path)
                        .context("Yalnızca .md ve .txt dosyaları açılabilir.")?;
                    let name = path.file_stem().unwrap_or_default().to_string_lossy();
                    let article = services.engine.parse_article(&raw, &name)?;
                    let content = Content::markdown(article.markdown);
                    Ok(services
                        .library
                        .create(&article.title, content, article.meta)?)
                },
                window,
                cx,
            );
        });
    }

    pub fn import_backup(&mut self, _: &ImportBackup, window: &mut Window, cx: &mut Context<Self>) {
        self.choose_file(window, cx, |writer, path, window, cx| {
            let mut summary = None;
            if !writer.save(false, cx) {
                return;
            }
            let id = writer.document.id.clone();
            let screen = writer.screen.clone();
            writer.switch(
                |services| {
                    let backup = Backup::parse(&std::fs::read_to_string(path)?)?;
                    let result = services.library.import_backup(backup)?;
                    summary = Some(format!(
                        "Yedek açıldı: {} yeni, {} güncellenen, {} aynı kalan yazı.",
                        result.added, result.updated, result.unchanged
                    ));
                    match services.library.open(&id)? {
                        Some(document) => Ok(document),
                        None => Ok(services.library.open_last()?),
                    }
                },
                window,
                cx,
            );
            writer.stay_on(screen, window, cx);
            if let Some(summary) = summary {
                writer.notify_user(Notice::Info(String::into(summary)), cx);
            }
        });
    }

    fn write_to(
        &mut self,
        name: &str,
        cx: &mut Context<Self>,
        write: impl FnOnce(&Path) -> Result<()> + 'static,
    ) {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let chosen = cx.prompt_for_new_path(&home.join("Documents"), Some(name));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = chosen.await {
                let result = write(&path);
                this.update(cx, |writer, cx| {
                    writer.notify_user(Notice::Saved(path), cx);
                    writer.report(result, "Dosya yazılamadı.", cx);
                })
                .ok();
            }
        })
        .detach();
    }

    fn export_markdown(&mut self, _: &ExportMarkdown, _: &mut Window, cx: &mut Context<Self>) {
        self.collect(cx);
        let Document { title, meta, .. } = &self.document;
        let article = self
            .services
            .engine
            .to_article(title, &self.text, meta, &today());
        match article {
            Ok(article) => {
                let name = article.file_name.clone();
                self.write_to(&name, cx, move |path| article.write(path));
            }
            Err(error) => self.report(Err(error), "Dosya oluşturulamadı.", cx),
        }
    }

    fn open_citation(&mut self, _: &InsertCitation, window: &mut Window, cx: &mut Context<Self>) {
        if self.preview.is_some() {
            return;
        }
        let present = self.editor.references(cx);
        let writer = cx.weak_entity();
        let view = cx.new(|cx| CitationView::new(writer, present, window, cx));
        window.open_dialog(cx, {
            let view = view.clone();
            move |dialog, _, _| dialog.title("Atıf ekle").w(px(580.)).child(view.clone())
        });
        // The view asks this writer, which is busy until now.
        cx.defer(move |cx| view.update(cx, |view, cx| view.update_result(cx)));
    }

    pub fn cite(
        &self,
        source: &Source,
        style: &CitationStyle,
        present: &[String],
    ) -> Result<(CitedSource, Vec<KnownSource>)> {
        let engine = &self.services.engine;
        Ok((
            engine.cite(source, style, present)?,
            engine.cite_present(present, style)?,
        ))
    }

    pub fn insert_citation(
        &mut self,
        chosen: &Chosen,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let reference = chosen
            .reference
            .as_ref()
            .map(|(text, position)| (text.as_str(), *position));
        self.editor
            .insert_citation(&chosen.citation, reference, window, cx);
    }

    /// The title for paper, or nothing if the text begins with it already.
    fn printed_title(&self) -> String {
        let title = title_text(&self.document.title);
        if self.starts_with_title() {
            String::new()
        } else {
            title
        }
    }

    /// Whether the text begins with a heading that repeats its title.
    fn starts_with_title(&self) -> bool {
        page::starts_with_title(&title_text(&self.document.title), &self.text)
    }

    /// A file name for the article without its extension.
    fn file_stem(&self) -> Result<String> {
        let Document { title, meta, .. } = &self.document;
        let article = self.services.engine.to_article(title, "", meta, &today())?;
        Ok(article.file_name.trim_end_matches(".md").to_string())
    }

    fn export_pdf(&mut self, _: &ExportPdf, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(target_os = "macos")]
        {
            self.collect(cx);
            let title = self.printed_title();
            let pages = self.editor.print(&title, window, cx);
            let size = gpui::size(crate::page::SHEET_WIDTH, crate::page::SHEET_HEIGHT);
            match self.file_stem() {
                Ok(name) => self.write_to(&format!("{name}.pdf"), cx, move |path| {
                    crate::pdf::write(path, &pages, size)
                }),
                Err(error) => self.report(Err(error), "Dosya oluşturulamadı.", cx),
            }
        }
        #[cfg(not(target_os = "macos"))]
        self.notify_user(
            Notice::Info("PDF yalnızca macOS'ta kaydedilebiliyor.".into()),
            cx,
        );
    }

    fn export_word(&mut self, _: &ExportWord, _: &mut Window, cx: &mut Context<Self>) {
        self.collect(cx);
        let bytes = self.editor.word(&self.printed_title(), cx);
        match self.file_stem() {
            Ok(name) => self.write_to(&format!("{name}.docx"), cx, move |path| {
                Ok(std::fs::write(path, bytes)?)
            }),
            Err(error) => self.report(Err(error), "Dosya oluşturulamadı.", cx),
        }
    }

    pub fn export_backup(&mut self, _: &ExportBackup, _: &mut Window, cx: &mut Context<Self>) {
        if !self.save(true, cx) {
            return;
        }
        let json = self
            .services
            .library
            .export_backup()
            .map_err(anyhow::Error::from)
            .and_then(|backup| Ok(serde_json::to_string(&backup)?));
        match json {
            Ok(json) => self.write_to(
                &format!("mukavva-yedek-{}.json", today()),
                cx,
                move |path| Ok(std::fs::write(path, json)?),
            ),
            Err(error) => self.report(Err(error), "Yedek alınamadı.", cx),
        }
    }

    fn render_document(&self, document: &Document, cx: &mut Context<Self>) -> AnyElement {
        let id = document.id.clone();
        let menu_for = id.clone();
        let writer = cx.entity().downgrade();
        let date = page::short_date(document.updated_at);
        let details = match self.excerpts.get(&id) {
            Some((_, excerpt)) if !excerpt.is_empty() => format!("{date} · {excerpt}"),
            _ => date,
        };
        let cover = self
            .thumbnails
            .get(&id)
            .and_then(|(_, path)| path.clone())
            // It is still being drawn otherwise.
            .filter(|path| path.exists())
            .map(|path| img(path).size(px(36.)).flex_shrink_0().rounded(px(6.)));
        div()
            .id(SharedString::from(id.clone()))
            .px_2()
            .py_1p5()
            .rounded_md()
            .cursor_pointer()
            .hover(|row| row.bg(cx.theme().muted.opacity(0.6)))
            .when(id == self.document.id, |row| row.bg(cx.theme().muted))
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().text_sm().child(document.title.clone()))
                    .child(
                        div()
                            .truncate()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(details),
                    ),
            )
            .children(cover)
            .on_click(cx.listener(move |writer, event: &ClickEvent, window, cx| {
                if writer.document.id != id {
                    writer.open_beside = event.modifiers().platform;
                    writer.open_document(&id, window, cx);
                } else if writer.preview.is_some() {
                    writer.close_preview(window, cx);
                }
            }))
            .context_menu(move |menu, _, _| document_menu(menu, writer.clone(), menu_for.clone()))
            .into_any_element()
    }

    pub fn render_trash(&self, cx: &mut Context<Self>) -> Option<Div> {
        (!self.trash.is_empty()).then(|| {
            let icon = match self.trash_open {
                true => IconName::ChevronDown,
                false => IconName::ChevronRight,
            };
            let rows: Vec<_> = match self.trash_open {
                true => self
                    .trash
                    .iter()
                    .map(|document| self.render_trashed(document, cx))
                    .collect(),
                false => Vec::new(),
            };
            div()
                .flex_shrink_0()
                .p_2()
                .child(
                    div()
                        .id("trash-toggle")
                        .flex()
                        .items_center()
                        .gap_1()
                        .px_1()
                        .py_1()
                        .rounded_md()
                        .cursor_pointer()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .hover(|row| row.bg(cx.theme().muted))
                        .child(Icon::new(icon).small())
                        .child(format!("Çöp kutusu ({})", self.trash.len()))
                        .on_click(cx.listener(|writer, _, _, cx| {
                            writer.trash_open = !writer.trash_open;
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .id("trash-documents")
                        .max_h(px(220.))
                        .overflow_y_scroll()
                        .text_sm()
                        .children(rows),
                )
        })
    }

    fn render_trashed(&self, document: &Document, cx: &mut Context<Self>) -> AnyElement {
        let id = document.id.clone();
        let purged = document.clone();
        div()
            .flex()
            .items_center()
            .gap_1()
            .pl_2()
            .py_1()
            .text_color(cx.theme().muted_foreground)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(document.title.clone()),
            )
            .child(
                Button::new(SharedString::from(format!("back-{id}")))
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(IconName::Undo2))
                    .tooltip("Geri al")
                    .on_click(cx.listener(move |writer, _, _, cx| writer.put_back(&id, cx))),
            )
            .child(
                Button::new(SharedString::from(format!("purge-{}", purged.id)))
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(IconName::Trash))
                    .tooltip("Kalıcı sil…")
                    .on_click(cx.listener(move |writer, _, window, cx| {
                        writer.purge(&purged, window, cx);
                    })),
            )
            .into_any_element()
    }

    fn render_sidebar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let faint = cx.theme().muted_foreground;
        let visible: Vec<_> = self
            .documents
            .iter()
            .filter(|document| {
                self.found
                    .as_ref()
                    .is_none_or(|found| found.contains(&document.id))
            })
            .map(|document| self.render_document(document, cx))
            .collect();
        let nothing = visible.is_empty();
        let trash = self.render_trash(cx);
        let line = || {
            div()
                .flex()
                .items_center()
                .gap_2()
                .h(px(32.))
                .px_2()
                .rounded_md()
                .text_sm()
        };
        div()
            .w(SIDEBAR_WIDTH)
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(cx.theme().sidebar)
            .border_r_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .h(TOP_HEIGHT)
                    .pl(controls_width(window))
                    .pr_2()
                    .child(
                        self.render_window_handle(cx)
                            .flex()
                            .items_center()
                            .min_w_0()
                            // It stays in its place while the sidebar slides,
                            // away from the window buttons.
                            .pl(px(8.) + SIDEBAR_WIDTH * (1. - self.sidebar_slide.shown))
                            // The letters are in the middle of the row, not
                            // the feather above them.
                            .pb(px(3.))
                            .child(
                                svg()
                                    .path(WORDMARK)
                                    .id("wordmark")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|writer, _, window, cx| {
                                        writer.go_home(&GoHome, window, cx);
                                    }))
                                    .h(WORDMARK_HEIGHT)
                                    .w(WORDMARK_HEIGHT * WORDMARK_RATIO)
                                    .flex_shrink_0()
                                    .text_color(cx.theme().foreground)
                                    .opacity(wordmark_opacity(self.sidebar_slide.shown)),
                            ),
                    )
                    // While it closes, the button in the row of the tabs is there.
                    .when(self.services.settings.sidebar, |row| {
                        let shown = ((self.sidebar_slide.shown - 0.5) * 4.).clamp(0., 1.);
                        row.child(
                            div()
                                .flex_shrink_0()
                                .opacity(shown)
                                .child(self.render_sidebar_button(cx)),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .px_2()
                    .pb_2()
                    .child(
                        line()
                            .id("home")
                            .cursor_pointer()
                            .hover(|row| row.bg(cx.theme().muted))
                            .child(Icon::new(IconName::House).small().text_color(faint))
                            .child("Ana sayfa")
                            .on_click(cx.listener(|writer, _, window, cx| {
                                writer.go_home(&GoHome, window, cx);
                            })),
                    )
                    .child(
                        line()
                            .child(Icon::new(IconName::Search).small().text_color(faint))
                            .child(
                                div().flex_1().min_w_0().child(
                                    Input::new(&self.search)
                                        .small()
                                        .appearance(false)
                                        .cleanable(true)
                                        .px_0(),
                                ),
                            ),
                    )
                    .child(
                        line()
                            .id("new")
                            .cursor_pointer()
                            .hover(|row| row.bg(cx.theme().muted))
                            .child(Icon::new(IconName::Plus).small().text_color(faint))
                            .child("Yeni yazı")
                            .on_click(cx.listener(|writer, _, window, cx| {
                                writer.new_document(&NewDocument, window, cx);
                            })),
                    ),
            )
            .child(
                div()
                    .id("documents")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_2()
                    .pb_2()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .children(visible)
                    .when(nothing, |list| {
                        list.child(empty("Sonuç bulunamadı.", faint))
                    }),
            )
            .children(self.render_outline(window, cx))
            .children(trash)
    }

    fn pointer_moved(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let near_top = at.y < TOP_HEIGHT;
        if near_top != self.near_top {
            self.near_top = near_top;
            cx.notify();
        }
    }

    /// Typing hides what the pointer brought up.
    fn key_pressed(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let modifiers = event.keystroke.modifiers;
        if event.keystroke.key == "escape" && self.news.is_some() {
            self.dismiss_news(cx);
            cx.stop_propagation();
            return;
        }
        if event.keystroke.key == "escape" && self.is_on_page() {
            self.close_page(window, cx);
            cx.stop_propagation();
            return;
        }
        if self.near_top
            && !modifiers.platform
            && !modifiers.control
            && self.editor.is_focused(window, cx)
        {
            self.near_top = false;
            cx.notify();
        }
    }

    fn render_sidebar_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        Button::new("sidebar")
            .ghost()
            .small()
            .icon(Icon::new(match self.services.settings.sidebar {
                true => IconName::ChevronLeft,
                false => IconName::ChevronRight,
            }))
            .accessibility_label("Yazı listesi")
            .on_click(cx.listener(|writer, _, _, cx| writer.toggle_sidebar(cx)))
    }

    /// The editor with its context menu.
    fn render_text(&self, cx: &Context<Self>) -> impl IntoElement {
        let writer = cx.entity().downgrade();
        div()
            .id("text")
            .size_full()
            .child(self.editor.view(cx))
            .context_menu(move |menu, window, cx| {
                let found = writer
                    .update(cx, |writer, cx| {
                        let word = writer.editor.context_click(window, cx)?;
                        let guesses = writer.services.spelling.as_ref()?.guesses(&word.1);
                        Some((word, guesses))
                    })
                    .ok()
                    .flatten();
                let selected = writer
                    .read_with(cx, |writer, cx| writer.editor.has_selection(cx))
                    .unwrap_or_default();
                text_menu(menu, writer.clone(), selected, found)
            })
    }

    /// The headings of the open document.
    fn render_outline(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let headings = self.editor.headings(cx);
        if headings.is_empty() {
            return None;
        }
        let levels: Vec<u8> = headings.iter().map(|heading| heading.level).collect();
        let depths = outline_depths(&levels, self.starts_with_title());
        let line = cx.theme().border;
        let faint = cx.theme().muted_foreground;
        let rows: Vec<_> = headings
            .into_iter()
            .zip(depths)
            .enumerate()
            .map(|(index, (heading, depth))| {
                // One line for each heading above this one in the tree.
                let guides = (0..depth).map(move |_| {
                    div()
                        .w(px(14.))
                        .flex_shrink_0()
                        .pl(px(3.))
                        .child(div().w_px().h_full().bg(line))
                });
                div()
                    .id(("heading", index))
                    .flex()
                    .flex_shrink_0()
                    .h(OUTLINE_ROW)
                    .px_2()
                    .rounded_md()
                    .cursor_pointer()
                    .when(depth == 0, |row| row.font_weight(FontWeight::MEDIUM))
                    .when(depth > 0, |row| row.text_color(faint))
                    .hover(|row| row.bg(cx.theme().muted.opacity(0.6)))
                    .children(guides)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .my_auto()
                            .truncate()
                            .child(heading.text.clone()),
                    )
                    .on_click(cx.listener(move |writer, _, window, cx| {
                        writer.preview = None;
                        writer.editor.jump_to(&heading, window, cx);
                        cx.notify();
                    }))
            })
            .collect();
        let shown = self.outline_slide.shown;
        // As high as the headings, but the documents keep their room.
        let most = window.viewport_size().height * 0.4;
        let height = (OUTLINE_ROW * rows.len() as f32 + px(8.)).min(most);
        let outline = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .border_t_1()
            .border_color(cx.theme().border)
            .text_sm()
            .child(
                div().px_2().py_1p5().child(
                    div()
                        .id("outline-title")
                        .flex()
                        .items_center()
                        .justify_between()
                        .h(px(26.))
                        .pl_2()
                        .pr_1p5()
                        .rounded_md()
                        .cursor_pointer()
                        .text_xs()
                        .text_color(faint)
                        .hover(|row| row.bg(cx.theme().muted.opacity(0.6)))
                        .child("İçindekiler")
                        .child(
                            Icon::new(match self.services.settings.outline {
                                true => IconName::ChevronDown,
                                false => IconName::ChevronUp,
                            })
                            .small(),
                        )
                        .on_click(cx.listener(|writer, _, _, cx| writer.toggle_outline(cx))),
                ),
            )
            .when(shown > 0., |outline| {
                // The list keeps its height and slides out below the window.
                outline.child(
                    div().h(height * shown).overflow_hidden().child(
                        div()
                            .id("outline")
                            .h(height)
                            .overflow_y_scroll()
                            .px_2()
                            .pb_2()
                            .children(rows),
                    ),
                )
            });
        Some(outline.into_any_element())
    }

    /// The empty part of the top row, which moves the window like a title bar.
    pub fn render_window_handle(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id("window-handle")
            .flex_1()
            .h_full()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|writer, event: &MouseDownEvent, window, _| {
                    writer.moves_window = event.click_count == 1;
                    if event.click_count == 2 {
                        window.titlebar_double_click();
                    }
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|writer, _, _, _| writer.moves_window = false),
            )
            .on_mouse_move(cx.listener(|writer, event: &MouseMoveEvent, window, _| {
                if std::mem::take(&mut writer.moves_window) && event.dragging() {
                    window.start_window_move();
                }
            }))
    }

    fn render_tabs(&self, window: &Window, cx: &Context<Self>) -> Vec<AnyElement> {
        let single = self.tabs.len() == 1;
        // A field cannot shorten its text with an ellipsis, so a tab shows
        // the title as plain text until it is clicked.
        let editing = self.title.focus_handle(cx).is_focused(window);
        let close = |id: &String, cx: &Context<Self>| {
            let closed = id.clone();
            Button::new(SharedString::from(format!("close-{id}")))
                .ghost()
                .xsmall()
                .icon(Icon::new(IconName::X))
                .accessibility_label("Sekmeyi kapat")
                .on_click(cx.listener(move |writer, _, window, cx| {
                    cx.stop_propagation();
                    writer.close_tab(&closed, window, cx);
                }))
        };
        let tab = |icon: IconName| {
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .w(TAB_WIDTH)
                .h(px(28.))
                .min_w(px(60.))
                .pl_2()
                .pr_1()
                .rounded_md()
                .text_sm()
                .child(
                    Icon::new(icon)
                        .xsmall()
                        .flex_shrink_0()
                        .text_color(cx.theme().muted_foreground),
                )
        };
        let writer = cx.entity().downgrade();
        let menu = |id: &String| {
            let (writer, id) = (writer.clone(), id.clone());
            let reading = self.preview.is_some() && id == self.document.id;
            move |menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
                tab_menu(menu, writer.clone(), id.clone(), reading)
            }
        };
        let render = |id: &String| {
            if *id == self.document.id {
                let icon = match self.preview {
                    Some(_) => IconName::Eye,
                    None => IconName::FileText,
                };
                return tab(icon)
                    .id(SharedString::from(format!("tab-{id}")))
                    .bg(look::tab(cx))
                    .capture_action(cx.listener(|writer, _: &input::Enter, window, cx| {
                        writer.editor.focus(window, cx);
                        cx.stop_propagation();
                    }))
                    .when(self.preview.is_some(), |tab| {
                        // As wide as its title, at the cost of the other tabs.
                        tab.w_auto()
                            .min_w(TAB_WIDTH)
                            .max_w(READING_TAB_WIDTH)
                            .flex_shrink_0()
                    })
                    .child(div().flex_auto().min_w_0().map(|title| {
                        match editing && self.preview.is_none() {
                            true => title
                                .child(Input::new(&self.title).small().appearance(false).px_0())
                                .into_any_element(),
                            false => title
                                .id("open-title")
                                .child(div().truncate().child(self.document.title.clone()))
                                .on_click(cx.listener(|writer, _, window, cx| {
                                    if writer.preview.is_none() {
                                        writer.title.focus_handle(cx).focus(window, cx);
                                    }
                                }))
                                .into_any_element(),
                        }
                    }))
                    .map(|tab| match single {
                        true => tab.pr_2(),
                        false => tab.child(close(id, cx)),
                    })
                    .context_menu(menu(id))
                    .into_any_element();
            }
            let title = self
                .documents
                .iter()
                .find(|document| document.id == *id)
                .map(|document| document.title.clone())
                .unwrap_or_default();
            let opened = id.clone();
            let group = SharedString::from(format!("tab-{id}"));
            tab(IconName::FileText)
                .id(group.clone())
                .group(group.clone())
                .relative()
                .cursor_pointer()
                .text_color(cx.theme().muted_foreground)
                .hover(|tab| tab.bg(cx.theme().muted))
                .child(div().flex_1().min_w_0().truncate().child(title))
                .child(
                    // Over the end of the title, so that it takes no room.
                    div()
                        .absolute()
                        .right_1()
                        .rounded_md()
                        .bg(cx.theme().muted)
                        .invisible()
                        .group_hover(group, |close| close.visible())
                        .child(close(id, cx)),
                )
                .on_click(cx.listener(move |writer, _, window, cx| {
                    writer.open_document(&opened, window, cx);
                }))
                .context_menu(menu(id))
                .into_any_element()
        };
        let mut tabs = Vec::new();
        for (index, id) in self.tabs.iter().enumerate() {
            if index > 0 {
                // The active tab stands out without a line.
                let beside = self.tabs[index - 1..=index].contains(&self.document.id);
                let line = div().flex_shrink_0().w_px().h(px(16.));
                tabs.push(
                    line.when(!beside, |line| line.bg(cx.theme().border))
                        .into_any_element(),
                );
            }
            tabs.push(render(id));
        }
        tabs
    }

    /// Starts the way between a document and the home page, and moves it on.
    fn step_home(&mut self, window: &Window) {
        let drawn = match self.screen {
            Screen::Writing => Some(false),
            Screen::Home => Some(true),
            Screen::Settings { .. } => None,
        };
        if drawn.is_some() && self.drawn.is_some() && drawn != self.drawn {
            self.home_slide.start();
        }
        self.drawn = drawn;
        let home = drawn == Some(true);
        self.home_slide.step(home, window);
        if home {
            self.home_first.clone_from(&self.document.id);
            if self.home_slide.shown >= 1. {
                self.preview = None;
                self.panel = Panel::None;
            }
        }
    }

    /// The open document with the list and the tools.
    fn render_writing(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let content = match &self.preview {
            Some(Preview::Version(version)) => self.render_preview(version, cx),
            Some(Preview::Article) => self.editor.reader(),
            None => div()
                .relative()
                .size_full()
                .child(self.render_text(cx))
                .into_any_element(),
        };
        div()
            .size_full()
            .flex()
            .bg(match self.preview {
                Some(_) => cx.theme().background,
                None => look::desk(cx),
            })
            .when(self.sidebar_slide.shown > 0., |row| {
                row.child(
                    div()
                        .relative()
                        .h_full()
                        .w(SIDEBAR_WIDTH * self.sidebar_slide.shown)
                        .flex_shrink_0()
                        .overflow_hidden()
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .right_0()
                                .h_full()
                                .child(self.render_sidebar(window, cx)),
                        ),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(self.render_header(window, cx))
                    .when(self.preview.is_none(), |column| {
                        column.child(self.render_toolbar(cx))
                    })
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_h_0()
                            .child(
                                div()
                                    .relative()
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .child(content)
                                    .children(self.render_notice(cx)),
                            )
                            .children(self.render_panel(cx)),
                    ),
            )
            .into_any_element()
    }

    fn render_header(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let reading = matches!(self.preview, Some(Preview::Article));
        let shown = self.near_top || self.preview.is_some() || self.panel != Panel::None;
        let checks: Vec<_> = self
            .linters
            .iter()
            .map(|linter| {
                let on = self.services.settings.linters.contains(&linter.id);
                let count = self
                    .issues
                    .iter()
                    .filter(|(name, _)| *name == linter.name)
                    .count();
                let label = match on {
                    true => format!("{} · {count} sorun", linter.name),
                    false => format!("{} denetimi", linter.name),
                };
                (linter.id.clone(), label, on)
            })
            .collect();
        let writer = cx.entity().downgrade();
        let has_cover = cover_of(&self.document.meta).is_some();
        let state = match self.state {
            SaveState::Saved => "Kaydedildi",
            SaveState::Pending => "Kaydediliyor…",
            SaveState::Failed => "Kaydedilemedi",
        };
        let status = format!(
            "{} kelime · {} sayfa · {state}",
            self.editor.word_count(cx),
            self.editor.page_count(cx)
        );
        let more = Button::new("more")
            .ghost()
            .small()
            .icon(Icon::new(IconName::Ellipsis))
            .tooltip("Diğer işlemler")
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
                more_menu(
                    menu,
                    &writer,
                    status.clone(),
                    (!reading, has_cover),
                    checks.clone(),
                    window,
                    cx,
                )
            });
        let sidebar = self.services.settings.sidebar;
        // The window buttons lie on whatever is at the left edge.
        let left = (controls_width(window) - SIDEBAR_WIDTH * self.sidebar_slide.shown).max(px(8.));
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap_1()
            .h(TOP_HEIGHT)
            .pr_2()
            .pl(left)
            .when(!sidebar, |row| {
                row.child(self.render_sidebar_button(cx)).child(
                    Button::new("home-button")
                        .ghost()
                        .small()
                        .icon(Icon::new(IconName::House))
                        .tooltip_with_action("Ana sayfa", &GoHome, None)
                        .on_click(cx.listener(|writer, _, window, cx| {
                            writer.go_home(&GoHome, window, cx);
                        })),
                )
            })
            .children(self.render_tabs(window, cx))
            .child(
                Button::new("add-tab")
                    .ghost()
                    .small()
                    .icon(Icon::new(IconName::Plus))
                    .accessibility_label("Yeni sekme")
                    .on_click(cx.listener(|writer, _, window, cx| {
                        writer.new_document(&NewDocument, window, cx);
                    })),
            )
            .child(self.render_window_handle(cx))
            .when(reading, |row| {
                row.child(
                    Button::new("edit")
                        .ghost()
                        .small()
                        .label("Düzenle")
                        .on_click(cx.listener(|writer, _, window, cx| {
                            writer.close_preview(window, cx);
                        })),
                )
            })
            .child(div().when(!shown, |more| more.invisible()).child(more))
    }

    /// A button with a menu that changes one property of the text.
    fn look_menu(
        &self,
        button: Button,
        choices: Vec<(AnyLabel, LookChange, bool)>,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let writer = cx.entity().downgrade();
        button
            .ghost()
            .text_color(look::tool(cx))
            .small()
            .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
                choices.iter().fold(menu, |menu, (label, change, on)| {
                    let (writer, change) = (writer.clone(), change.clone());
                    let item = match label.clone() {
                        AnyLabel::Text(text) => PopupMenuItem::new(text),
                        AnyLabel::Icon(icon, text) => {
                            PopupMenuItem::new(text).icon(Icon::new(icon))
                        }
                        AnyLabel::Color(color, text) => PopupMenuItem::element(move |_, cx| {
                            let color =
                                color.map_or(cx.theme().foreground, |hex| gpui::rgb(hex).into());
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().size(px(12.)).rounded_full().bg(color))
                                .child(text)
                        }),
                    };
                    menu.item(item.checked(*on).on_click(move |_, window, cx| {
                        writer
                            .update(cx, |writer, cx| {
                                writer.editor.change_look(change.clone(), window, cx);
                            })
                            .ok();
                    }))
                })
            })
    }

    fn font_menu(&self, look: &Look, cx: &Context<Self>) -> impl IntoElement + use<> {
        let mut choices = vec![(
            AnyLabel::Text("Varsayılan".into()),
            LookChange::Font(None),
            look.font.is_none(),
        )];
        choices.extend(FONTS.map(|font| {
            let on = look.font.as_deref() == Some(font);
            (
                AnyLabel::Text(font.into()),
                LookChange::Font(Some(font)),
                on,
            )
        }));
        let name = look.font.clone().unwrap_or_else(|| "Yazı tipi".into());
        let button = Button::new("font")
            .w(px(110.))
            .label(name)
            .dropdown_caret(true)
            .tooltip("Yazı tipi");
        self.look_menu(button, choices, cx)
    }

    fn size_menu(&self, look: &Look, cx: &Context<Self>) -> impl IntoElement + use<> {
        let usual = match () {
            () if self.editor.has_format(Format::Heading, cx) => 16,
            () if self.editor.has_format(Format::Subheading, cx) => 13,
            () => 12,
        };
        let size = look.size.unwrap_or(usual);
        let choices = SIZES.map(|choice| {
            let change = LookChange::Size((choice != usual).then_some(choice));
            (
                AnyLabel::Text(choice.to_string().into()),
                change,
                choice == size,
            )
        });
        let button = Button::new("size")
            .label(size.to_string())
            .dropdown_caret(true)
            .tooltip("Punto, paragrafın tamamı için");
        self.look_menu(button, choices.into(), cx)
    }

    fn color_menu(&self, look: &Look, cx: &Context<Self>) -> impl IntoElement + use<> {
        let mut choices = vec![(
            AnyLabel::Color(None, "Varsayılan"),
            LookChange::Color(None),
            look.color.is_none(),
        )];
        choices.extend(COLORS.map(|(hex, name)| {
            let value = u32::from_str_radix(&hex[1..], 16).expect("a color");
            let on = look.color.as_deref() == Some(hex);
            (
                AnyLabel::Color(Some(value), name),
                LookChange::Color(Some(hex)),
                on,
            )
        }));
        let color = look
            .color
            .as_deref()
            .and_then(|hex| u32::from_str_radix(hex.get(1..)?, 16).ok())
            .map_or(cx.theme().foreground, |hex| gpui::rgb(hex).into());
        let sign = div()
            .flex()
            .flex_col()
            .items_center()
            .w(px(14.))
            .child(div().text_sm().line_height(px(14.)).child("A"))
            .child(div().w_full().h(px(3.)).bg(color));
        let button = Button::new("color").child(sign).tooltip("Yazı rengi");
        self.look_menu(button, choices, cx)
    }

    fn align_menu(&self, look: &Look, cx: &Context<Self>) -> impl IntoElement + use<> {
        const WAYS: [(Alignment, IconName, &str); 4] = [
            (Alignment::Left, IconName::TextAlignStart, "Sola yasla"),
            (Alignment::Center, IconName::TextAlignCenter, "Ortala"),
            (Alignment::Right, IconName::TextAlignEnd, "Sağa yasla"),
            (
                Alignment::Justify,
                IconName::TextAlignJustify,
                "İki yana yasla",
            ),
        ];
        let icon = WAYS
            .into_iter()
            .find(|(align, _, _)| *align == look.align)
            .map_or(IconName::TextAlignStart, |(_, icon, _)| icon);
        let choices = WAYS.map(|(align, icon, name)| {
            (
                AnyLabel::Icon(icon, name),
                LookChange::Align(align),
                align == look.align,
            )
        });
        let button = Button::new("align")
            .icon(Icon::new(icon))
            .tooltip("Hizalama");
        self.look_menu(button, choices.into(), cx)
    }

    /// The distance of the lines and the shape of the paragraph.
    fn spacing_menu(&self, look: &Look, cx: &Context<Self>) -> impl IntoElement + use<> {
        const SPACINGS: [(Option<u16>, &str); 5] = [
            (None, "Varsayılan aralık"),
            (Some(100), "Tek satır (1,0)"),
            (Some(115), "1,15"),
            (Some(150), "1,5"),
            (Some(200), "Çift satır (2,0)"),
        ];
        const FIRST: [(FirstLine, &str); 2] = [
            (FirstLine::Indented, "İlk satır içeriden"),
            (FirstLine::Hanging, "Asılı girinti (kaynakça)"),
        ];
        let spacings = SPACINGS.map(|(spacing, name)| {
            (
                AnyLabel::Text(name.into()),
                LookChange::Spacing(spacing),
                spacing == look.spacing,
            )
        });
        let first = FIRST.map(|(first, name)| {
            let on = first == look.first_line;
            let next = if on { FirstLine::Even } else { first };
            (AnyLabel::Text(name.into()), LookChange::FirstLine(next), on)
        });
        let button = Button::new("spacing")
            .icon(Icon::new(IconName::UnfoldVertical))
            .tooltip("Satır aralığı ve ilk satır");
        self.look_menu(button, spacings.into_iter().chain(first).collect(), cx)
    }

    fn indent_button(
        &self,
        id: &'static str,
        icon: IconName,
        tip: &'static str,
        right: bool,
        cx: &Context<Self>,
    ) -> Button {
        Button::new(id)
            .ghost()
            .text_color(look::tool(cx))
            .small()
            .icon(Icon::new(icon))
            .map(|button| {
                let action = if right { "IndentBlock" } else { "OutdentBlock" };
                editor_tip(button, tip, action, cx)
            })
            .on_click(cx.listener(move |writer, _: &ClickEvent, window, cx| {
                writer
                    .editor
                    .change_look(LookChange::Indent(right), window, cx);
            }))
    }

    fn tool(&self, id: &'static str, tip: &'static str, format: Format, cx: &App) -> Button {
        Button::new(id)
            .ghost()
            .text_color(look::tool(cx))
            .small()
            .map(|button| match format {
                Format::Bold => editor_tip(button, tip, "ToggleBold", cx),
                Format::Italic => editor_tip(button, tip, "ToggleItalic", cx),
                Format::Underline => editor_tip(button, tip, "ToggleUnderline", cx),
                Format::Strike => editor_tip(button, tip, "ToggleStrike", cx),
                Format::Link => editor_tip(button, tip, "ToggleLink", cx),
                _ => button.tooltip(tip),
            })
            .selected(self.editor.has_format(format, cx))
    }

    /// The formatting of the text, below the tabs.
    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        const STYLES: [(Format, &str); 4] = [
            (Format::Text, "Normal metin"),
            (Format::Heading, "Başlık"),
            (Format::Subheading, "Alt başlık"),
            (Format::Quote, "Alıntı"),
        ];
        let look = self.editor.look(cx);
        let current = STYLES
            .into_iter()
            .find(|(format, _)| self.editor.has_format(*format, cx));
        let writer = cx.entity().downgrade();
        let styles = Button::new("styles")
            .ghost()
            .text_color(look::tool(cx))
            .small()
            .w(px(125.))
            .label(current.map_or("Normal metin", |(_, name)| name))
            .dropdown_caret(true)
            .tooltip("Paragraf biçimi")
            .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
                STYLES.into_iter().fold(menu, |menu, (format, name)| {
                    let writer = writer.clone();
                    let on = current.is_some_and(|(current, _)| current == format);
                    menu.item(PopupMenuItem::new(name).checked(on).on_click(
                        move |_, window, cx| {
                            // Applying a style twice would remove it.
                            if !on {
                                writer
                                    .update(cx, |writer, cx| {
                                        writer.editor.format(format, window, cx);
                                    })
                                    .ok();
                            }
                        },
                    ))
                })
            });
        let line = || div().w_px().h(px(18.)).mx_1().bg(cx.theme().border);
        let letter = |text: &'static str| div().w(px(14.)).text_center().text_base().child(text);
        let apply = |format: Format| {
            cx.listener(move |writer: &mut Self, _: &ClickEvent, window, cx| {
                writer.editor.format(format, window, cx);
            })
        };
        div()
            .flex()
            .flex_shrink_0()
            .flex_wrap()
            .items_center()
            .justify_center()
            .gap_0p5()
            .px_2()
            .pb_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                Button::new("undo")
                    .ghost()
                    .text_color(look::tool(cx))
                    .small()
                    .icon(Icon::new(IconName::Undo2))
                    .map(|button| editor_tip(button, "Geri al", "Undo", cx))
                    .disabled(!self.editor.can_undo(cx))
                    .on_click(cx.listener(|writer, _, window, cx| {
                        writer.editor.focus(window, cx);
                        writer.editor.run(EditorCommand::Undo, window, cx);
                    })),
            )
            .child(
                Button::new("redo")
                    .ghost()
                    .text_color(look::tool(cx))
                    .small()
                    .icon(Icon::new(IconName::Redo2))
                    .map(|button| editor_tip(button, "Yinele", "Redo", cx))
                    .disabled(!self.editor.can_redo(cx))
                    .on_click(cx.listener(|writer, _, window, cx| {
                        writer.editor.focus(window, cx);
                        writer.editor.run(EditorCommand::Redo, window, cx);
                    })),
            )
            .child(line())
            .child(styles)
            .child(self.font_menu(&look, cx))
            .child(self.size_menu(&look, cx))
            .child(line())
            .child(
                self.tool("bold", "Kalın", Format::Bold, cx)
                    .child(letter("K").font_weight(FontWeight::BOLD))
                    .on_click(apply(Format::Bold)),
            )
            .child(
                self.tool("italic", "İtalik", Format::Italic, cx)
                    .child(letter("İ").italic())
                    .on_click(apply(Format::Italic)),
            )
            .child(
                self.tool("underline", "Altı çizili", Format::Underline, cx)
                    .child(letter("A").underline())
                    .on_click(apply(Format::Underline)),
            )
            .child(
                self.tool("strike", "Üstü çizili", Format::Strike, cx)
                    .child(letter("ab").line_through())
                    .on_click(apply(Format::Strike)),
            )
            .child(self.color_menu(&look, cx))
            .child(line())
            .child(self.align_menu(&look, cx))
            .child(self.spacing_menu(&look, cx))
            .child(self.indent_button(
                "outdent",
                IconName::ListIndentDecrease,
                "Girintiyi azalt",
                false,
                cx,
            ))
            .child(self.indent_button(
                "indent",
                IconName::ListIndentIncrease,
                "Girintiyi artır",
                true,
                cx,
            ))
            .child(
                self.tool("bullets", "Madde listesi", Format::Bullets, cx)
                    .icon(Icon::new(IconName::List))
                    .on_click(apply(Format::Bullets)),
            )
            .child(
                self.tool("numbers", "Numaralı liste", Format::Numbers, cx)
                    .icon(Icon::new(IconName::ListOrdered))
                    .on_click(apply(Format::Numbers)),
            )
            .child(line())
            .child(
                self.tool("link", "Bağlantı", Format::Link, cx)
                    .icon(Icon::new(IconName::Link))
                    .on_click(apply(Format::Link)),
            )
            .child(
                Button::new("citation")
                    .ghost()
                    .text_color(look::tool(cx))
                    .small()
                    .icon(Icon::new(IconName::BookMarked))
                    .tooltip_with_action("Atıf ekle", &InsertCitation, None)
                    .on_click(cx.listener(|writer, _, window, cx| {
                        writer.open_citation(&InsertCitation, window, cx);
                    })),
            )
            .child(
                Button::new("footnote")
                    .ghost()
                    .text_color(look::tool(cx))
                    .small()
                    .icon(Icon::new(IconName::Superscript))
                    .tooltip("Dipnot ekle")
                    .on_click(cx.listener(|writer, _, window, cx| {
                        writer.editor.add_footnote(window, cx);
                    })),
            )
            .child(
                Button::new("note")
                    .ghost()
                    .text_color(look::tool(cx))
                    .small()
                    .icon(Icon::new(IconName::StickyNote))
                    .tooltip("Kendine not ekle")
                    .on_click(cx.listener(|writer, _, window, cx| {
                        writer.editor.add_note(window, cx);
                    })),
            )
            .child(
                Button::new("image")
                    .ghost()
                    .text_color(look::tool(cx))
                    .small()
                    .icon(Icon::new(IconName::ImagePlus))
                    .tooltip("Görsel ekle")
                    .on_click(cx.listener(|writer, _, window, cx| {
                        writer.choose_image(window, cx);
                    })),
            )
            .child(
                self.tool("table", "Tablo ekle", Format::Table, cx)
                    .icon(Icon::new(IconName::Table))
                    .on_click(apply(Format::Table)),
            )
    }

    fn toggle_outline(&mut self, cx: &mut Context<Self>) {
        self.outline_slide.start();
        let result = self.services.settings.toggle_outline();
        self.report(result, "Ayar kaydedilemedi.", cx);
    }

    fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_slide.start();
        let result = self.services.settings.toggle_sidebar();
        self.report(result, "Ayar kaydedilemedi.", cx);
    }

    pub fn render_notice(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let notice = self.notice.clone()?;
        let failed = matches!(notice, Notice::Error(_) | Notice::SaveFailed(_));
        let (text, icon) = match &notice {
            Notice::Saved(path) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                (format!("{name} kaydedildi").into(), IconName::CircleCheck)
            }
            Notice::Info(text) => (text.clone(), IconName::Info),
            Notice::Error(text) | Notice::SaveFailed(text) => (text.clone(), IconName::CircleAlert),
            Notice::Trashed { title, .. } => (
                format!("“{title}” çöp kutusuna taşındı.").into(),
                IconName::Trash,
            ),
        };
        let action = match notice {
            Notice::Info(_) | Notice::Error(_) => None,
            Notice::Saved(path) => {
                let shown = path.clone();
                // A backup is for this app only.
                let readable = path.extension().is_some_and(|kind| kind != "json");
                let open = readable.then(|| {
                    Button::new("open-saved")
                        .primary()
                        .small()
                        .label("Aç")
                        .on_click(cx.listener(move |writer, _, _, cx| {
                            cx.open_with_system(&path);
                            writer.notice = None;
                            cx.notify();
                        }))
                });
                let show = Button::new("show-saved")
                    .outline()
                    .small()
                    .icon(Icon::new(IconName::FolderOpen))
                    .tooltip("Finder'da göster")
                    .on_click(cx.listener(move |_, _, _, cx| cx.reveal_path(&shown)));
                Some(
                    div()
                        .flex()
                        .gap_1p5()
                        .children(open)
                        .child(show)
                        .into_any_element(),
                )
            }
            Notice::SaveFailed(_) => Some(
                Button::new("retry")
                    .outline()
                    .small()
                    .label("Yeniden dene")
                    .on_click(cx.listener(|writer, _, _, cx| {
                        writer.save(false, cx);
                    }))
                    .into_any_element(),
            ),
            Notice::Trashed { id, reopen, .. } => Some(
                Button::new("undo-trash")
                    .outline()
                    .small()
                    .icon(Icon::new(IconName::Undo2))
                    .label("Geri al")
                    .on_click(cx.listener(move |writer, _, window, cx| {
                        if reopen {
                            writer.undo_trash(&id, window, cx);
                        } else {
                            writer.notice = None;
                            writer.put_back(&id, cx);
                        }
                    }))
                    .into_any_element(),
            ),
        };
        let toast = div()
            .flex()
            .items_center()
            .gap_2()
            .max_w_full()
            .pl_3()
            .pr_1p5()
            .py_1p5()
            .text_sm()
            .rounded(px(12.))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().popover)
            .text_color(cx.theme().popover_foreground)
            .shadow_lg()
            .occlude()
            .when(failed, |toast| toast.text_color(cx.theme().danger))
            .child(Icon::new(icon).small().flex_shrink_0())
            .child(div().min_w_0().pr_1().child(text))
            .children(action)
            .child(
                Button::new("close-notice")
                    .ghost()
                    .small()
                    .icon(Icon::new(IconName::X))
                    .tooltip("Kapat")
                    .on_click(cx.listener(|writer, _, _, cx| {
                        writer.notice = None;
                        cx.notify();
                    })),
            );
        // Over the end of the text, so that nothing moves for it.
        let place = div()
            .absolute()
            .bottom_5()
            .left_0()
            .w_full()
            .px_4()
            .flex()
            .justify_center()
            .child(toast)
            .with_animation(
                ("notice", self.notice_count),
                Animation::new(Duration::from_millis(180)).with_easing(ease_out_quint()),
                |place, shown| place.opacity(shown).bottom(px(8. + 12. * shown)),
            );
        Some(place.into_any_element())
    }

    fn render_preview(&self, version: &Version, cx: &mut Context<Self>) -> AnyElement {
        let restored = version.clone();
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .text_sm()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().muted)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(format!("Önizleme: {}", time(version.saved_at))),
                    )
                    .child(
                        Button::new("restore")
                            .primary()
                            .small()
                            .label("Bu sürüme dön")
                            .on_click(cx.listener(move |writer, _, window, cx| {
                                writer.restore(&restored, window, cx);
                            })),
                    )
                    .child(
                        Button::new("close-preview")
                            .outline()
                            .small()
                            .label("Vazgeç")
                            .on_click(cx.listener(|writer, _, window, cx| {
                                writer.close_preview(window, cx);
                            })),
                    ),
            )
            .child(div().flex_1().min_h_0().child(self.editor.reader()))
            .into_any_element()
    }

    /// Loads what the preview shows: the cover, the title and the text.
    fn load_preview(&self, cx: &mut Context<Self>) {
        let (title, meta, text, date) = match &self.preview {
            Some(Preview::Article) => (
                self.document.title.clone(),
                &self.document.meta,
                self.text.clone(),
                self.document.updated_at,
            ),
            Some(Preview::Version(version)) => (
                version.title.clone(),
                &version.meta,
                markdown_of(&version.content),
                version.saved_at,
            ),
            None => return,
        };
        let cover = cover_of(meta).map(|cover| banner(cover).unwrap_or_else(|| cover.into()));
        let article = page::article(cover.as_deref(), &title_text(&title), meta, &text, date);
        self.editor.read(&article, cx);
    }

    fn render_panel(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let mut panel = div()
            .id("panel")
            .w(px(280.))
            .h_full()
            .flex_shrink_0()
            .overflow_y_scroll()
            .p_2()
            .text_sm()
            .border_l_1()
            .border_color(cx.theme().border);
        let muted = cx.theme().muted;
        let accent = cx.theme().accent;
        let faint = cx.theme().muted_foreground;
        match self.panel {
            Panel::None => return None,
            Panel::History => {
                panel = panel.child(panel_title("Değişiklik geçmişi"));
                if self.versions.is_empty() {
                    panel = panel.child(empty("Henüz kayıtlı sürüm yok.", faint));
                }
                let shown = match &self.preview {
                    Some(Preview::Version(version)) => Some(&version.id),
                    _ => None,
                };
                for (index, version) in self.versions.iter().enumerate() {
                    let shown = shown == Some(&version.id);
                    let previewed = version.clone();
                    panel = panel.child(
                        div()
                            .id(index)
                            .p_2()
                            .rounded_md()
                            .cursor_pointer()
                            .hover(|row| row.bg(muted))
                            .when(shown, |row| row.bg(accent))
                            .child(time(version.saved_at))
                            .child(
                                div()
                                    .truncate()
                                    .text_color(faint)
                                    .child(version.title.clone()),
                            )
                            .on_click(cx.listener(move |writer, _, window, cx| {
                                let preview = Preview::Version(previewed.clone());
                                writer.show_preview(preview, window, cx);
                            })),
                    );
                }
                panel = panel.child(div().p_2().text_xs().text_color(faint).child(
                    "Önizlemek için bir sürüme tıklayın. Geri dönerseniz şimdiki hâl de geçmişte kalır.",
                ));
            }
            Panel::Lint => {
                if self.issues.is_empty() {
                    panel = panel.child(empty("Sorun bulunamadı.", faint));
                }
                for (index, (linter, issue)) in self.issues.iter().enumerate() {
                    let kind = match issue.severity.as_str() {
                        "error" => "Hata",
                        _ => "Uyarı",
                    };
                    let excerpt = issue.excerpt.clone();
                    panel = panel.child(
                        div()
                            .id(index)
                            .p_2()
                            .rounded_md()
                            .cursor_pointer()
                            .hover(|row| row.bg(muted))
                            .child(format!("{linter} · {kind}: {}", issue.message))
                            .child(div().text_color(faint).child(issue.excerpt.clone()))
                            .on_click(cx.listener(move |writer, _, _, cx| {
                                writer.editor.reveal(&excerpt, cx);
                            })),
                    );
                }
                for linter in &self.linters {
                    if !self.services.settings.linters.contains(&linter.id) {
                        continue;
                    }
                    let id = linter.id.clone();
                    panel = panel.child(
                        Button::new(SharedString::from(format!("stop-{id}")))
                            .ghost()
                            .small()
                            .label(format!("{} denetimini kapat", linter.name))
                            .on_click(
                                cx.listener(move |writer, _, _, cx| writer.toggle_linter(&id, cx)),
                            ),
                    );
                }
                for hint in self.linters.iter().filter_map(|linter| linter.hint.clone()) {
                    panel = panel.child(div().p_2().text_xs().text_color(faint).child(hint));
                }
            }
        }
        Some(panel.into_any_element())
    }
}

impl Render for Writer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = &self.services.settings;
        self.sidebar_slide.step(settings.sidebar, window);
        self.outline_slide.step(settings.outline, window);
        self.step_home(window);
        let home = self.home_slide.shown;
        let writing = self.is_writing();
        // The screen that is left lies on the other one and fades away.
        let leaving = match &self.screen {
            Screen::Writing if home > 0. => Some((self.render_home(window, cx), home)),
            Screen::Home if home < 1. => Some((self.render_writing(window, cx), 1. - home)),
            _ => None,
        };
        let leaving = leaving.map(|(screen, visible)| {
            div()
                .absolute()
                .inset_0()
                .opacity(visible)
                .child(screen)
                .child(div().absolute().inset_0().occlude())
        });
        let screen = match &self.screen {
            Screen::Writing => self.render_writing(window, cx),
            Screen::Home => self.render_home(window, cx),
            Screen::Settings { view, .. } => self.render_settings(view.clone(), window, cx),
        };
        div()
            .id("writer")
            .relative()
            .size_full()
            .track_focus(&self.focus)
            .on_mouse_move(cx.listener(|writer, event: &MouseMoveEvent, _, cx| {
                writer.pointer_moved(event.position, cx);
            }))
            .capture_key_down(cx.listener(|writer, event, window, cx| {
                writer.key_pressed(event, window, cx);
            }))
            .text_color(cx.theme().foreground)
            .on_action(cx.listener(Self::new_document))
            .on_action(cx.listener(Self::open_file))
            // These are about the document on screen.
            .when(writing, |root| {
                root.on_action(cx.listener(Self::save_now))
                    .on_action(cx.listener(Self::export_markdown))
                    .on_action(cx.listener(Self::export_pdf))
                    .on_action(cx.listener(Self::export_word))
                    .on_action(cx.listener(Self::open_citation))
                    .on_action(cx.listener(Self::trash_document))
                    .on_action(cx.listener(|writer, _: &ToggleHistory, _, cx| {
                        writer.toggle_panel(Panel::History, cx);
                    }))
                    .on_action(
                        cx.listener(|writer, _: &ToggleSidebar, _, cx| writer.toggle_sidebar(cx)),
                    )
            })
            .on_action(cx.listener(Self::go_home))
            .on_action(cx.listener(Self::export_backup))
            .on_action(cx.listener(Self::import_backup))
            .on_action(cx.listener(Self::open_settings))
            .on_action(
                cx.listener(|writer, _: &CloseTab, window, cx| match writer.screen {
                    _ if writer.news.is_some() => writer.dismiss_news(cx),
                    Screen::Writing => {
                        let id = writer.document.id.clone();
                        writer.close_tab(&id, window, cx);
                    }
                    Screen::Settings { .. } => writer.close_page(window, cx),
                    Screen::Home => cx.quit(),
                }),
            )
            .on_action(cx.listener(|writer, _: &NextTab, window, cx| {
                writer.step_tab(1, window, cx);
            }))
            .on_action(cx.listener(|writer, _: &PreviousTab, window, cx| {
                writer.step_tab(writer.tabs.len() - 1, window, cx);
            }))
            .on_action(cx.listener(|writer, _: &UndoEdit, window, cx| {
                writer.run(EditorCommand::Undo, window, cx);
            }))
            .on_action(cx.listener(|writer, _: &RedoEdit, window, cx| {
                writer.run(EditorCommand::Redo, window, cx);
            }))
            .on_action(cx.listener(|writer, _: &FindText, window, cx| {
                writer.run(EditorCommand::Find, window, cx);
            }))
            .on_action(cx.listener(|writer, _: &CutText, window, cx| {
                writer.run(EditorCommand::Cut, window, cx);
            }))
            .on_action(cx.listener(|writer, _: &CopyText, window, cx| {
                writer.run(EditorCommand::Copy, window, cx);
            }))
            .on_action(cx.listener(|writer, _: &PasteText, window, cx| {
                writer.run(EditorCommand::Paste, window, cx);
            }))
            .on_action(cx.listener(|writer, _: &PastePlainText, window, cx| {
                writer.run(EditorCommand::PastePlain, window, cx);
            }))
            .on_action(cx.listener(|writer, _: &SelectAllText, window, cx| {
                writer.run(EditorCommand::SelectAll, window, cx);
            }))
            .on_action(cx.listener(|writer, _: &Quit, _, cx| {
                if writer.save(false, cx) {
                    cx.quit();
                }
            }))
            .child(screen)
            .children(leaving)
            .children(self.news.clone())
    }
}

/// The name of the app is gone before the sliding edge of the sidebar gets to
/// it, and comes back once there is room for it.
fn wordmark_opacity(sidebar_shown: f32) -> f32 {
    const ROOM: f32 = 0.87;
    ((sidebar_shown - ROOM) / (1. - ROOM)).clamp(0., 1.)
}

/// How deep each heading is in the table of contents: below the nearest one
/// before it with a higher rank, so skipped levels leave no gap. With `titled`
/// everything is below the first heading, whatever its level.
fn outline_depths(levels: &[u8], titled: bool) -> Vec<usize> {
    let mut above: Vec<u8> = Vec::new();
    levels
        .iter()
        .enumerate()
        .map(|(index, level)| {
            let level = if titled && index == 0 { 0 } else { *level };
            while above.last().is_some_and(|last| *last >= level) {
                above.pop();
            }
            above.push(level);
            above.len() - 1
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{outline_depths, wordmark_opacity};

    #[test]
    fn the_name_shows_on_an_open_sidebar_only() {
        assert_eq!(wordmark_opacity(1.), 1.);
        assert_eq!(wordmark_opacity(0.8), 0.);
    }

    #[test]
    fn headings_form_a_tree() {
        assert_eq!(outline_depths(&[2, 3, 3, 2, 3], false), [0, 1, 1, 0, 1]);
        // The title is above the others although it has their level.
        assert_eq!(outline_depths(&[2, 2, 3, 2], true), [0, 1, 2, 1]);
        assert_eq!(outline_depths(&[2, 5, 3, 1], false), [0, 1, 1, 0]);
        assert!(outline_depths(&[], true).is_empty());
    }
}
