//! The dialog that builds a citation: it asks for what a kind of source needs
//! and shows the result in APA 7 while typing.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Entity, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, WeakEntity, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::checkbox::Checkbox;
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, WindowExt as _};
use gpui_kit_assets::IconName;
use hurriyet::document::search_text;
use hurriyet::engine::{CitationStyle, CitedSource, KnownSource, Source};

use crate::app::Writer;

struct Kind {
    id: &'static str,
    name: &'static str,
    icon: IconName,
    /// The fields in rows, as in the reference from left to right.
    rows: &'static [&'static [&'static str]],
}

const KINDS: [Kind; 5] = [
    Kind {
        id: "book",
        name: "Kitap",
        icon: IconName::BookOpen,
        rows: &[&["authors", "year"], &["title"], &["publisher"], &["url"]],
    },
    Kind {
        id: "article",
        name: "Makale",
        icon: IconName::Newspaper,
        rows: &[
            &["authors", "year"],
            &["title"],
            &["journal"],
            &["volume", "issue", "pages"],
            &["url"],
        ],
    },
    Kind {
        id: "web",
        name: "Web sayfası",
        icon: IconName::Globe,
        rows: &[
            &["authors", "year", "date"],
            &["title"],
            &["site"],
            &["url"],
        ],
    },
    Kind {
        id: "chapter",
        name: "Kitap bölümü",
        icon: IconName::BookMarked,
        rows: &[
            &["authors", "year"],
            &["title"],
            &["editors"],
            &["book", "pages"],
            &["publisher"],
        ],
    },
    Kind {
        id: "thesis",
        name: "Tez",
        icon: IconName::GraduationCap,
        rows: &[
            &["authors", "year"],
            &["title"],
            &["publisher", "degree"],
            &["url"],
        ],
    },
];

/// The id, the label and an example of every field.
const FIELDS: [(&str, &str, &str); 14] = [
    ("authors", "Yazar", "Friedrich A. Hayek; Ludwig von Mises"),
    ("year", "Yıl", "1944"),
    ("title", "Başlık", "Kölelik yolu"),
    ("publisher", "Yayınevi", "Liberte"),
    ("journal", "Dergi", "Liberal Düşünce"),
    ("volume", "Cilt", "4"),
    ("issue", "Sayı", "1"),
    ("pages", "Sayfalar", "10-20"),
    ("site", "Site adı", "TCMB"),
    ("date", "Gün ve ay", "5 Mayıs"),
    ("editors", "Kitabın editörü", "Ali Ak; Can Su"),
    ("book", "Kitabın adı", "İktisat yazıları"),
    ("degree", "Tez türü", "Doktora tezi"),
    ("url", "DOI veya adres", "10.1234/abc ya da https://…"),
];

fn label(kind: &Kind, field: &str) -> &'static str {
    match (kind.id, field) {
        ("thesis", "publisher") => "Üniversite",
        ("chapter", "title") => "Bölümün başlığı",
        ("chapter", "pages") => "Bölümün sayfaları",
        _ => {
            FIELDS
                .iter()
                .find(|(id, _, _)| *id == field)
                .expect("a field")
                .1
        }
    }
}

/// The citation to insert, and the reference that goes with it.
pub struct Chosen {
    pub citation: String,
    pub reference: Option<(String, usize)>,
}

pub struct CitationView {
    writer: WeakEntity<Writer>,
    /// The references of the document as Markdown.
    present: Vec<String>,
    /// Shows the present references instead of the form for a new one.
    choosing: bool,
    chosen: Option<usize>,
    kind: usize,
    group: bool,
    narrative: bool,
    fields: Vec<Entity<InputState>>,
    pages: Entity<InputState>,
    query: Entity<InputState>,
    known: Vec<KnownSource>,
    cited: CitedSource,
    _changes: Vec<Subscription>,
}

impl CitationView {
    pub fn new(
        writer: WeakEntity<Writer>,
        present: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut field =
            |example: &'static str| cx.new(|cx| InputState::new(window, cx).placeholder(example));
        let fields: Vec<_> = FIELDS.map(|(_, _, example)| field(example)).into();
        let pages = field("12 ya da 12-15");
        let query = field("Kaynaklarda ara");
        let changes = fields
            .iter()
            .chain([&pages, &query])
            .map(|input| {
                cx.subscribe(input, |view, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        view.update_result(cx);
                    }
                })
            })
            .collect();
        let choosing = !present.is_empty();
        // The dialog takes the focus when it opens.
        let first = if choosing { &query } else { &fields[0] }.downgrade();
        window.defer(cx, move |window, cx| {
            first.update(cx, |input, cx| input.focus(window, cx)).ok();
        });
        Self {
            writer,
            present,
            choosing,
            chosen: None,
            kind: 0,
            group: false,
            narrative: false,
            fields,
            pages,
            query,
            known: Vec::new(),
            cited: CitedSource::default(),
            _changes: changes,
        }
    }

    /// Computes the citation again after a field changed.
    pub fn update_result(&mut self, cx: &mut Context<Self>) {
        let style = CitationStyle {
            pages: self.pages.read(cx).value().to_string(),
            narrative: self.narrative,
        };
        let source = Source {
            kind: KINDS[self.kind].id.into(),
            group: self.group,
            fields: KINDS[self.kind]
                .rows
                .iter()
                .flat_map(|row| row.iter())
                .map(|id| {
                    let index = FIELDS.iter().position(|(field, _, _)| field == id);
                    let input = &self.fields[index.expect("a field")];
                    (id.to_string(), input.read(cx).value().to_string())
                })
                .collect(),
        };
        let result = self
            .writer
            .read_with(cx, |writer, _| writer.cite(&source, &style, &self.present));
        if let Ok(Ok((cited, known))) = result {
            self.cited = cited;
            self.known = known;
        }
        cx.notify();
    }

    fn result(&self) -> Option<Chosen> {
        if self.choosing {
            let known = self.known.get(self.chosen?)?;
            return Some(Chosen {
                citation: known.citation.clone(),
                reference: None,
            });
        }
        let CitedSource {
            citation,
            reference,
            position,
            known,
            missing,
            ..
        } = &self.cited;
        (!citation.is_empty() && missing.is_empty()).then(|| Chosen {
            citation: citation.clone(),
            reference: (!known).then(|| (reference.clone(), *position)),
        })
    }

    fn insert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chosen) = self.result() else {
            return;
        };
        window.close_dialog(cx);
        let writer = self.writer.clone();
        // The dialog gives the focus back first.
        window.defer(cx, move |window, cx| {
            writer
                .update(cx, |writer, cx| {
                    writer.insert_citation(&chosen, window, cx);
                })
                .ok();
        });
    }

    fn render_field(&self, id: &'static str, cx: &Context<Self>) -> AnyElement {
        let kind = &KINDS[self.kind];
        let index = FIELDS.iter().position(|(field, _, _)| *field == id);
        let narrow = matches!(
            id,
            "year" | "date" | "volume" | "issue" | "pages" | "degree"
        );
        let needed = self.cited.missing.iter().any(|field| field == id)
            || (self.cited.citation.is_empty() && matches!(id, "authors" | "title"));
        div()
            .when(!narrow, |field| field.flex_1())
            .when(narrow, |field| field.w(px(125.)))
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .gap_1()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(label(kind, id))
                    .when(needed, |label| {
                        label.child(div().text_color(cx.theme().danger).child("•"))
                    }),
            )
            .child(Input::new(&self.fields[index.expect("a field")]).small())
            .into_any_element()
    }

    fn render_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let kinds = KINDS.iter().enumerate().map(|(index, kind)| {
            let on = index == self.kind;
            let button = Button::new(kind.id)
                .small()
                .icon(Icon::new(kind.icon))
                .label(kind.name)
                .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                    view.kind = index;
                    view.update_result(cx);
                }));
            if on {
                button.secondary()
            } else {
                button.ghost().text_color(cx.theme().muted_foreground)
            }
        });
        let rows: Vec<_> = KINDS[self.kind]
            .rows
            .iter()
            .map(|row| {
                div()
                    .flex()
                    .gap_2()
                    .children(row.iter().map(|id| self.render_field(id, cx)))
            })
            .collect();
        let hint = match self.group {
            true => "Kurumun tam adını yaz: Türkiye Cumhuriyet Merkez Bankası",
            false => "Birden çok yazarı noktalı virgülle ayır.",
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().flex().flex_wrap().gap_1().children(kinds))
            .children(rows)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(hint),
                    )
                    .child(
                        Checkbox::new("group")
                            .small()
                            .label("Yazar bir kurum")
                            .checked(self.group)
                            .on_change(cx.listener(|view, on: &bool, _, cx| {
                                view.group = *on;
                                view.update_result(cx);
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let query = search_text(self.query.read(cx).value().trim());
        let rows: Vec<_> = self
            .known
            .iter()
            .enumerate()
            .filter(|(_, source)| search_text(&source.text).contains(&query))
            .map(|(index, source)| {
                div()
                    .id(("source", index))
                    .flex_shrink_0()
                    .px_2()
                    .py_1p5()
                    .rounded_md()
                    .cursor_pointer()
                    .when(self.chosen == Some(index), |row| row.bg(cx.theme().accent))
                    .hover(|row| row.bg(cx.theme().muted))
                    .child(source.text.clone())
                    .on_click(cx.listener(move |view, event: &ClickEvent, window, cx| {
                        view.chosen = Some(index);
                        if event.click_count() == 2 {
                            view.insert(window, cx);
                        }
                        cx.notify();
                    }))
            })
            .collect();
        let nothing = rows.is_empty();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                Input::new(&self.query)
                    .small()
                    .prefix(Icon::new(IconName::Search).small()),
            )
            .child(
                div()
                    .id("sources")
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .h(px(220.))
                    .overflow_y_scroll()
                    .children(rows)
                    .when(nothing, |list| {
                        list.child(
                            div()
                                .p_2()
                                .text_color(cx.theme().muted_foreground)
                                .child("Bulunamadı. Yeni kaynak olarak ekleyebilirsin."),
                        )
                    }),
            )
            .into_any_element()
    }

    /// What the text gets, or what is still needed for it.
    fn render_result(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let faint = cx.theme().muted_foreground;
        let line = |name: &'static str, text: SharedString| {
            div()
                .flex()
                .gap_3()
                .child(
                    div()
                        .w(px(88.))
                        .flex_shrink_0()
                        .text_color(faint)
                        .child(name),
                )
                .child(div().flex_1().min_w_0().child(text))
        };
        let (citation, reference, hint) = if self.choosing {
            let citation = self
                .chosen
                .and_then(|index| self.known.get(index))
                .map(|source| source.citation.clone());
            let hint = match citation {
                Some(_) => String::new(),
                None => "Listeden bir kaynak seç.".into(),
            };
            (citation.unwrap_or_default(), String::new(), hint)
        } else {
            let missing: Vec<_> = match self.cited.citation.is_empty() {
                true => vec!["Yazar", "Başlık"],
                false => self
                    .cited
                    .missing
                    .iter()
                    .map(|field| label(&KINDS[self.kind], field))
                    .collect(),
            };
            let hint = match (missing.is_empty(), self.cited.known) {
                (false, _) => format!("Eksik: {}", missing.join(", ").to_lowercase()),
                (true, true) => "Bu kaynak Kaynakça'da var, yalnızca atıf eklenecek.".into(),
                (true, false) => self.cited.hint.clone(),
            };
            (
                self.cited.citation.clone(),
                self.cited.reference.replace('*', ""),
                hint,
            )
        };
        div()
            .flex()
            .flex_col()
            .gap_1p5()
            .p_3()
            .rounded_md()
            .bg(cx.theme().muted)
            .when(!citation.is_empty(), |result| {
                result.child(line("Metinde", citation.into()).font_weight(FontWeight::MEDIUM))
            })
            .when(!reference.is_empty(), |result| {
                result.child(line("Kaynakçada", reference.into()))
            })
            .when(!hint.is_empty(), |result| {
                result.child(div().text_xs().text_color(faint).child(hint))
            })
    }
}

impl Render for CitationView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tab = |id: &'static str, name: String, choosing: bool, cx: &mut Context<Self>| {
            let button = Button::new(id).small().label(name).on_click(cx.listener(
                move |view, _: &ClickEvent, window, cx| {
                    view.choosing = choosing;
                    let first = if choosing {
                        &view.query
                    } else {
                        &view.fields[0]
                    };
                    first.update(cx, |input, cx| input.focus(window, cx));
                    view.update_result(cx);
                },
            ));
            if self.choosing == choosing {
                button.secondary()
            } else {
                button.ghost().text_color(cx.theme().muted_foreground)
            }
        };
        let tabs = (!self.present.is_empty()).then(|| {
            div()
                .flex()
                .gap_1()
                .child(tab(
                    "present",
                    format!("Kaynakçadan seç ({})", self.present.len()),
                    true,
                    cx,
                ))
                .child(tab("new", "Yeni kaynak".into(), false, cx))
        });
        let content = match self.choosing {
            true => self.render_list(cx),
            false => self.render_form(cx),
        };
        let ready = self.result().is_some();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .pt_2()
            .text_sm()
            .children(tabs)
            .child(content)
            .child(
                div()
                    .flex()
                    .items_end()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .w(px(180.))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Alıntılanan sayfa (isteğe bağlı)"),
                            )
                            .child(Input::new(&self.pages).small()),
                    )
                    .child(
                        Checkbox::new("narrative")
                            .small()
                            .label("Cümle içinde: Hayek (1944)")
                            .checked(self.narrative)
                            .on_change(cx.listener(|view, on: &bool, _, cx| {
                                view.narrative = *on;
                                view.update_result(cx);
                            })),
                    ),
            )
            .child(self.render_result(cx))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("cancel")
                            .ghost()
                            .small()
                            .label("Vazgeç")
                            .on_click(|_, window, cx: &mut App| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("insert")
                            .primary()
                            .small()
                            .label("Atıf ekle")
                            .disabled(!ready)
                            .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
                                view.insert(window, cx);
                            })),
                    ),
            )
    }
}
