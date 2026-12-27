//! The pages that fill the window: the documents to choose from, and the
//! settings.

use std::path::PathBuf;
use std::time::Duration;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AbsoluteLength, Animation, AnimationExt as _, AnyElement, App, Context, Corners,
    CornersRefinement, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Window, div, ease_out_quint, img, px, relative, svg,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::Input;
use gpui_component::menu::ContextMenuExt as _;
use gpui_component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit_assets::IconName;
use hurriyet::cover::card_path;
use hurriyet::document::{DEFAULT_TITLE, Document};

use crate::app::{NewDocument, OpenFile, OpenSettings, TOP_HEIGHT, Writer};
use crate::app::{controls_width, document_menu};
use crate::flight::mark;
use crate::icons::{WORDMARK, WORDMARK_RATIO};
use crate::settings_view::SettingsView;
use crate::{look, page};

const HOME_WIDTH: Pixels = px(1040.);
const SETTINGS_WIDTH: Pixels = px(620.);
const MARGIN: Pixels = px(40.);
const GAP: Pixels = px(20.);
const CARD_WIDTH: Pixels = px(230.);
const PICTURE_HEIGHT: Pixels = px(130.);
/// Of the pictures inside the border of a card.
const RADIUS: Pixels = px(11.);

impl Writer {
    /// A page below the row that takes the place of the title bar.
    fn render_page(
        &self,
        id: &'static str,
        width: Pixels,
        top: Div,
        content: Div,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .child(top)
            .child(
                div().id(id).flex_1().min_h_0().overflow_y_scroll().child(
                    content
                        .w_full()
                        .max_w(width + MARGIN * 2.)
                        .mx_auto()
                        .px(MARGIN)
                        .pt_6()
                        .pb(px(80.)),
                ),
            )
            .children(self.render_notice(cx))
            .with_animation(
                id,
                Animation::new(Duration::from_millis(160)).with_easing(ease_out_quint()),
                |page, shown| page.opacity(shown),
            )
            .into_any_element()
    }

    /// The top row of a page that leads back to another.
    fn render_way_back(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        top_row(window)
            .child(
                Button::new("back")
                    .ghost()
                    .small()
                    .icon(Icon::new(IconName::ArrowLeft))
                    .label("Geri")
                    .on_click(cx.listener(|writer, _, window, cx| {
                        writer.close_page(window, cx);
                    })),
            )
            .child(self.render_window_handle(cx))
    }

    pub fn render_settings(
        &self,
        view: Entity<SettingsView>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let top = self.render_way_back(window, cx);
        let content = div().child(heading("Ayarlar").pb_6()).child(view);
        self.render_page("settings-page", SETTINGS_WIDTH, top, content, cx)
    }

    pub fn render_home(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        const LOGO: Pixels = px(17.);
        let searching = self.found.is_some();
        let top = top_row(window)
            .child(
                svg()
                    .path(WORDMARK)
                    .mb(px(3.))
                    .ml_2()
                    .h(LOGO)
                    .w(LOGO * WORDMARK_RATIO)
                    .flex_shrink_0()
                    .text_color(cx.theme().foreground),
            )
            .child(self.render_window_handle(cx))
            .child(
                Button::new("home-settings")
                    .ghost()
                    .small()
                    .icon(Icon::new(IconName::Settings))
                    .tooltip_with_action("Ayarlar", &OpenSettings, None)
                    .on_click(cx.listener(|writer, _, window, cx| {
                        writer.open_settings(&OpenSettings, window, cx);
                    })),
            );
        let tools = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .pb_6()
            .child(heading("Yazılar").flex_1())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .w(px(220.))
                    .h(px(32.))
                    .px_2p5()
                    .rounded(px(8.))
                    .bg(cx.theme().muted)
                    .text_sm()
                    .child(
                        Icon::new(IconName::Search)
                            .small()
                            .text_color(cx.theme().muted_foreground),
                    )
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
                Button::new("home-open")
                    .outline()
                    .icon(Icon::new(IconName::FolderOpen))
                    .label("Dosya aç…")
                    .on_click(cx.listener(|writer, _, window, cx| {
                        writer.open_file(&OpenFile, window, cx);
                    })),
            )
            .child(
                Button::new("home-new")
                    .primary()
                    .icon(Icon::new(IconName::Plus))
                    .label("Yeni yazı")
                    .on_click(cx.listener(|writer, _, window, cx| {
                        writer.new_document(&NewDocument, window, cx);
                    })),
            );

        // The one that was open last is offered first.
        let first = match &self.flight {
            Some(flight) => &flight.featured,
            None => &self.document.id,
        };
        let last = self
            .documents
            .iter()
            .find(|document| document.id == *first && !searching);
        let room = window.viewport_size().width.min(HOME_WIDTH + MARGIN * 2.) - MARGIN * 2.;
        let columns = ((room + GAP) / (CARD_WIDTH + GAP)).floor().clamp(1., 4.) as u16;
        let cards: Vec<_> = self
            .documents
            .iter()
            .filter(|document| last.is_none_or(|last| last.id != document.id))
            .filter(|document| {
                self.found
                    .as_ref()
                    .is_none_or(|found| found.contains(&document.id))
            })
            .map(|document| self.render_card(document, cx))
            .collect();
        let nothing = cards.is_empty() && searching;
        let content = div()
            .child(tools)
            .children(last.map(|document| self.render_last(document, room, cx)))
            .when(!cards.is_empty(), |page| {
                page.child(div().grid().grid_cols(columns).gap(GAP).children(cards))
            })
            .when(nothing, |page| {
                page.child(
                    div()
                        .py_8()
                        .text_center()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child("Sonuç bulunamadı."),
                )
            })
            .children(self.render_trash(cx).map(|trash| trash.mt_6().mx(px(-12.))));
        self.render_page("home-page", HOME_WIDTH, top, content, cx)
    }

    /// The cover of a document, or the beginning of its text on paper.
    /// Its corners follow those of the card, which cannot cut them.
    fn render_picture(&self, document: &Document, corners: Corners<Pixels>, cx: &App) -> Div {
        let cover = self.card_picture(&document.id);
        let id = document.id.clone();
        let picture =
            div()
                .relative()
                .overflow_hidden()
                .child(mark(&self.places, move |places, bounds| {
                    places.cards.insert(id, bounds);
                }));
        match cover {
            Some(path) => {
                let mut image = img(path)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(gpui::ObjectFit::Cover);
                image.style().corner_radii = refined(corners);
                picture.child(image)
            }
            None => {
                let mut desk = picture.bg(cx.theme().muted);
                desk.style().corner_radii = refined(corners);
                // A sheet that comes out of the lower edge.
                desk.child(
                    div()
                        .absolute()
                        .top(px(20.))
                        .left(relative(0.14))
                        .right(relative(0.14))
                        .bottom_0()
                        .overflow_hidden()
                        .rounded_t(px(3.))
                        .bg(look::page())
                        .px(px(16.))
                        .pt(px(14.))
                        .font_family("Times New Roman")
                        .text_size(px(11.))
                        .line_height(px(16.))
                        .text_color(gpui::black().opacity(0.75))
                        .child(self.excerpt_of(document)),
                )
            }
        }
    }

    pub fn card_picture(&self, id: &str) -> Option<PathBuf> {
        self.thumbnails
            .get(id)
            .and_then(|(_, path)| path.as_deref())
            .map(card_path)
            .filter(|path| path.exists())
    }

    fn excerpt_of(&self, document: &Document) -> SharedString {
        self.excerpts
            .get(&document.id)
            .map(|(_, excerpt)| excerpt.clone())
            .unwrap_or_default()
    }

    /// The document that was open last, larger than the others.
    fn render_last(&self, document: &Document, room: Pixels, cx: &mut Context<Self>) -> AnyElement {
        let picture = (room * 0.45).min(px(420.));
        let id = document.id.clone();
        let left = Corners {
            top_left: RADIUS,
            bottom_left: RADIUS,
            ..Default::default()
        };
        self.clickable("last", document, cx)
            .flex()
            .mb(GAP)
            .child(
                self.render_picture(document, left, cx)
                    .w(picture)
                    .h(px(210.))
                    .flex_shrink_0(),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap_2()
                    .px_6()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!(
                                "Kaldığın yer · {}",
                                page::short_date(document.updated_at)
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(22.))
                            .line_height(px(28.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_clamp(2)
                            .text_ellipsis()
                            .child(document.title.clone()),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .line_clamp(2)
                            .text_ellipsis()
                            .child(self.excerpt_of(document)),
                    )
                    .child(
                        div().flex().pt_1().child(
                            Button::new("continue")
                                .outline()
                                .small()
                                .label("Devam et")
                                .on_click(cx.listener(move |writer, _, window, cx| {
                                    cx.stop_propagation();
                                    writer.visit(&id, window, cx);
                                })),
                        ),
                    ),
            )
            .context_menu({
                let (writer, id) = (cx.entity().downgrade(), document.id.clone());
                move |menu, _, _| document_menu(menu, writer.clone(), id.clone())
            })
            .into_any_element()
    }

    fn render_card(&self, document: &Document, cx: &mut Context<Self>) -> AnyElement {
        let top = Corners {
            top_left: RADIUS,
            top_right: RADIUS,
            ..Default::default()
        };
        self.clickable("card", document, cx)
            .child(
                self.render_picture(document, top, cx)
                    .w_full()
                    .h(PICTURE_HEIGHT),
            )
            .child(
                div()
                    .px_3()
                    .py_2p5()
                    .child(
                        div()
                            .truncate()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child(document.title.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(page::short_date(document.updated_at)),
                    ),
            )
            .context_menu({
                let (writer, id) = (cx.entity().downgrade(), document.id.clone());
                move |menu, _, _| document_menu(menu, writer.clone(), id.clone())
            })
            .into_any_element()
    }

    /// A card that opens a document.
    fn clickable(
        &self,
        kind: &'static str,
        document: &Document,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let id = document.id.clone();
        let border = cx.theme().border;
        div()
            .id(SharedString::from(format!("{kind}-{id}")))
            .min_w_0()
            .rounded(px(12.))
            .overflow_hidden()
            .border_1()
            .border_color(border)
            .bg(cx.theme().sidebar)
            .cursor_pointer()
            .hover(|card| {
                card.bg(cx.theme().muted)
                    .border_color(cx.theme().muted_foreground)
            })
            .when(document.title == DEFAULT_TITLE, |card| {
                card.text_color(cx.theme().muted_foreground)
            })
            .on_click(cx.listener(move |writer, _, window, cx| writer.visit(&id, window, cx)))
    }
}

fn refined(corners: Corners<Pixels>) -> CornersRefinement<AbsoluteLength> {
    CornersRefinement {
        top_left: Some(corners.top_left.into()),
        top_right: Some(corners.top_right.into()),
        bottom_right: Some(corners.bottom_right.into()),
        bottom_left: Some(corners.bottom_left.into()),
    }
}

fn top_row(window: &Window) -> Div {
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .h(TOP_HEIGHT)
        .pl(controls_width(window))
        .pr_2()
}

fn heading(text: &'static str) -> Div {
    div()
        .text_size(px(26.))
        .line_height(px(34.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}
