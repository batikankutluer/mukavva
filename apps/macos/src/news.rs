//! What changed in each version: the texts and pictures of the release pages.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Div, FontWeight, Hsla, Image, ImageFormat, InteractiveElement as _,
    IntoElement, ObjectFit, ParentElement as _, PinchEvent, Pixels, Render, ScrollEvent,
    ScrollHandle, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, WeakEntity, Window, div, img, point, px, rgb,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::text::{
    MarkdownNode, MarkdownParseContext, MarkdownPlugin, TextView, markdown_ast::Node,
};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit_assets::IconName;

use crate::app::{TOP_HEIGHT, Writer};
use crate::slide::Slide;

pub struct Release {
    pub version: &'static str,
    date: &'static str,
    notes: &'static str,
    picture: &'static [u8],
}

macro_rules! releases {
    ($($version:literal: $date:literal),*) => {
        &[$(Release {
            version: $version,
            date: $date,
            notes: include_str!(concat!("../bundle/releases/", $version, ".md")),
            picture: include_bytes!(concat!("../bundle/releases/", $version, ".png")),
        }),*]
    };
}

/// The newest first. The next version is here from the start, with
/// "Hazırlanıyor" for its date until it is published.
pub const RELEASES: &[Release] =
    releases!["0.4.0": "28 Aralık 2026", "0.3.1": "28 Aralık 2026", "0.3.0": "28 Aralık 2026"];

impl Release {
    /// The notes without how to install the app, which is done.
    pub fn changes(&self) -> &'static str {
        let end = self.notes.find("### Kurulum");
        self.notes[..end.unwrap_or(self.notes.len())].trim()
    }
}

/// The heading of a part of the notes and the text below it.
fn sections(notes: &str) -> Vec<(&str, &str)> {
    let mut parts = notes.split("### ");
    let intro = parts.next().unwrap_or_default().trim();
    let parts = parts.filter_map(|part| part.split_once('\n'));
    std::iter::once(("", intro))
        .chain(parts.map(|(title, text)| (title.trim(), text.trim())))
        .filter(|(_, text)| !text.is_empty())
        .collect()
}

/// Shows the sign of GitHub in front of the links to it.
struct GithubLinks;

impl MarkdownPlugin for GithubLinks {
    fn name(&self) -> &str {
        "github-link"
    }

    fn parse(&self, node: &Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let Node::Link(link) = node else {
            return None;
        };
        if !link.url.starts_with("https://github.com/") {
            return None;
        }
        let source = cx.node_source(node)?;
        let label = source.strip_prefix('[')?.split_once("](")?.0.to_string();
        let node = MarkdownNode::new(self.name().to_string(), link.url.clone());
        Some(node.text(label).markdown(source.to_string()))
    }

    fn render(&self, node: &MarkdownNode, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let label = SharedString::from(node.as_text().to_string());
        let url = node.data::<String>().cloned().unwrap_or_default();
        div()
            .id(SharedString::from(format!("{label}-{url}")))
            .flex()
            .items_center()
            .gap_1()
            // The space in front of it is narrow next to a picture.
            .pl(px(3.))
            .cursor_pointer()
            .hover(|link| link.opacity(0.75))
            .child(Icon::new(IconName::Github).size(px(15.)))
            .child(
                div()
                    .underline()
                    .text_decoration_color(cx.theme().muted_foreground)
                    .child(label),
            )
            .on_click(move |_, _, cx| cx.open_url(&url))
    }
}

fn accent(title: &str, cx: &App) -> Hsla {
    let color = |hex: u32| Hsla::from(rgb(hex));
    match title {
        "Düzeltmeler" => color(0xf5a524),
        "Kaynaklar" | "Hız" => color(0x4aa8ff),
        "Okuma ve çıktı" => color(0xc084fc),
        "" => cx.theme().foreground,
        _ => color(0x3ecf8e),
    }
}

/// The pictures of all versions, made once so that they are decoded once.
fn pictures() -> &'static [Arc<Image>] {
    static PICTURES: OnceLock<Vec<Arc<Image>>> = OnceLock::new();
    PICTURES.get_or_init(|| {
        RELEASES
            .iter()
            .map(|release| {
                Arc::new(Image::from_bytes(
                    ImageFormat::Png,
                    release.picture.to_vec(),
                ))
            })
            .collect()
    })
}

/// How many versions are newer than `version`; one if it is not known.
pub fn newer_than(version: &str) -> usize {
    RELEASES
        .iter()
        .position(|release| release.version == version)
        .unwrap_or(1)
        .max(1)
}

/// What is new, in front of everything: the newest version with its picture,
/// and more of the ones before if they are wanted.
pub struct NewsView {
    writer: WeakEntity<Writer>,
    /// How visible it is.
    fade: Slide,
    closing: bool,
    /// The picture in front of the notes, and its size as a part of the
    /// largest that fits.
    enlarged: Option<(usize, f32)>,
    /// How many versions are shown at first.
    shown: usize,
    scroll: ScrollHandle,
    /// Whether the user asked for the versions before those.
    opened: bool,
    slide: Slide,
    /// The height of the notes without the versions before.
    closed_height: Pixels,
    /// The notes move up a bit while the versions before appear.
    nudging: bool,
    /// Where the text was then.
    nudged_from: Pixels,
    /// The user was further down, so that being at the top means coming back.
    was_down: bool,
}

impl NewsView {
    const WIDTH: Pixels = px(760.);
    /// Of the title above the notes.
    const TOP: Pixels = px(98.);
    const NUDGE: Pixels = px(200.);

    pub fn new(shown: usize, writer: WeakEntity<Writer>) -> Self {
        let mut fade = Slide::new(false).lasting(Duration::from_millis(160));
        fade.start();
        Self {
            writer,
            fade,
            closing: false,
            enlarged: None,
            shown,
            scroll: ScrollHandle::new(),
            opened: false,
            slide: Slide::new(false).lasting(Duration::from_millis(340)),
            closed_height: px(0.),
            nudging: false,
            nudged_from: px(0.),
            was_down: false,
        }
    }

    /// Closes the picture, or everything if there is none.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.enlarged.take().is_none() && !self.closing {
            self.closing = true;
            self.fade.start();
        }
        cx.notify();
    }

    /// A quiet sign that lights up under the pointer.
    fn render_close(id: &'static str, cx: &Context<Self>) -> Stateful<Div> {
        div()
            .id(id)
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .size(px(32.))
            .rounded(px(8.))
            .text_color(cx.theme().foreground.opacity(0.45))
            .cursor_pointer()
            .hover(|sign| {
                sign.bg(cx.theme().foreground.opacity(0.1))
                    .text_color(cx.theme().foreground)
            })
            .child(Icon::new(IconName::X).size(px(18.)))
            .on_click(cx.listener(|view, _, _, cx| {
                cx.stop_propagation();
                view.close(cx);
            }))
    }

    fn resize(&mut self, factor: f32, cx: &mut Context<Self>) {
        if let Some((_, size)) = &mut self.enlarged {
            *size = (*size * factor).clamp(0.4, 1.);
            cx.notify();
        }
    }

    /// A picture in front of the notes. Scrolling and pinching change its size.
    fn render_enlarged(
        &self,
        index: usize,
        size: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let view = window.viewport_size();
        // Next to it there is room for the button that closes it.
        let most = (view.width - px(112.)).min((view.height - TOP_HEIGHT - px(48.)) * 1.6);
        let width = most * size;
        div()
            .id("enlarged")
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(cx.theme().overlay)
            .on_click(cx.listener(|view, _, _, cx| view.close(cx)))
            .on_scroll(cx.listener(|view, event: &ScrollEvent, _, cx| {
                let way = f32::from(event.delta.pixel_delta(px(20.)).y);
                view.resize((way * 0.003).exp(), cx);
            }))
            .on_pinch(cx.listener(|view, event: &PinchEvent, _, cx| {
                view.resize(1. + event.delta, cx);
            }))
            .child(
                img(pictures()[index].clone())
                    .id("enlarged-picture")
                    .w(width)
                    .h(width / 1.6)
                    .rounded(px(18.))
                    .object_fit(ObjectFit::Cover)
                    // Only a click next to it closes it.
                    .on_click(|_, _, cx| cx.stop_propagation()),
            )
            .child(
                Self::render_close("close-picture", cx)
                    .absolute()
                    .top(px(10.))
                    .right(px(12.)),
            )
    }

    fn open_earlier(&mut self, cx: &mut Context<Self>) {
        self.closed_height = self.scroll.bounds().size.height;
        self.opened = true;
        self.nudging = true;
        self.nudged_from = self.scroll.offset().y;
        self.was_down = false;
        self.slide.start();
        cx.notify();
    }

    /// Follows the scrolling: at the top the versions before close again.
    fn follow(&mut self, window: &Window) {
        self.slide.step(self.opened, window);
        if self.nudging {
            let start = point(px(0.), self.nudged_from - Self::NUDGE * self.slide.shown);
            self.scroll.set_offset(start);
            self.nudging = self.slide.shown < 1.;
            return;
        }
        if !self.opened {
            if self.slide.shown > 0. {
                self.scroll.set_offset(point(px(0.), px(0.)));
            }
            return;
        }
        let down = -self.scroll.offset().y;
        self.was_down |= down > px(40.);
        if self.was_down && down < px(1.) {
            self.opened = false;
            self.slide.start();
            // Nothing else draws the next frame once the scrolling ends.
            window.request_animation_frame();
        }
    }

    /// The parts of the notes, each with a heading in its color.
    fn render_sections(release: &Release, cx: &App) -> Vec<AnyElement> {
        let sections = sections(release.changes()).into_iter().enumerate();
        sections
            .map(|(part, (title, text))| {
                let accent = accent(title, cx);
                div()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .when(!title.is_empty(), |section| {
                        section.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .text_color(accent)
                                .text_size(px(13.))
                                .font_weight(FontWeight::BOLD)
                                .child(upper(title))
                                .child(div().flex_1().h_px().bg(accent.opacity(0.35))),
                        )
                    })
                    .child(
                        TextView::markdown(
                            SharedString::from(format!("news-{}-{part}", release.version)),
                            text.to_string(),
                        )
                        .plugin(GithubLinks),
                    )
                    .into_any_element()
            })
            .collect()
    }

    /// The picture of a version with its first notes next to it.
    fn render_opening(
        index: usize,
        notes: Option<AnyElement>,
        width: Pixels,
        beside: bool,
        view: &WeakEntity<Self>,
    ) -> impl IntoElement + use<> {
        let view = view.clone();
        let picture = div()
            .id(("news-picture", index))
            .relative()
            .flex_shrink_0()
            .cursor_pointer()
            .hover(|picture| picture.opacity(0.88))
            .on_click(move |_, _, cx| {
                view.update(cx, |view, cx| {
                    view.enlarged = Some((index, 0.8));
                    cx.notify();
                })
                .ok();
            })
            .map(|frame| match beside {
                true => frame.w(width),
                false => frame.w_full(),
            })
            // Alone the picture would keep its own height.
            .aspect_ratio(1.6)
            .child(
                img(pictures()[index].clone())
                    .absolute()
                    .inset_0()
                    .size_full()
                    .rounded(px(16.))
                    .object_fit(ObjectFit::Cover),
            );
        div()
            .flex()
            .when(!beside, |row| row.flex_col())
            .gap_6()
            .child(picture)
            .children(notes.map(|notes| div().flex_1().min_w_0().child(notes)))
    }

    /// A version before the newest one, as a stop on a line through time.
    fn render_earlier(
        index: usize,
        last: bool,
        beside: bool,
        view: &WeakEntity<Self>,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let release = &RELEASES[index];
        let mut sections = Self::render_sections(release, cx).into_iter();
        let opening = Self::render_opening(index, sections.next(), px(300.), beside, view);
        let theme = cx.theme();
        let line = div()
            .absolute()
            .top(px(8.))
            .left(px(5.))
            .w_px()
            .bg(theme.border)
            .map(|line| match last {
                true => line.bottom_0(),
                // Through the gap to the next stop.
                false => line.bottom(px(-36.)),
            });
        let stop = div()
            .absolute()
            .top(px(8.))
            .size(px(11.))
            .rounded_full()
            .border_2()
            .border_color(theme.muted_foreground)
            .bg(theme.background);
        let rail = div().relative().flex_shrink_0().w(px(11.));
        let name = div()
            .flex()
            .items_baseline()
            .gap_3()
            .child(
                div()
                    .text_size(px(19.))
                    .font_weight(FontWeight::BOLD)
                    .child(format!("Mukavva {}", release.version)),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(theme.muted_foreground)
                    .child(release.date),
            );
        div()
            .flex()
            .gap_5()
            .child(rail.child(line).child(stop))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_5()
                    .child(name)
                    .child(opening)
                    .children(sections),
            )
    }
}

/// Capital letters, with the two kinds of i in Turkish.
fn upper(text: &str) -> String {
    text.replace('i', "İ").replace('ı', "I").to_uppercase()
}

impl Render for NewsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.fade.step(!self.closing, window);
        let visible = self.fade.shown;
        if self.closing && visible <= 0. {
            let writer = self.writer.clone();
            window.defer(cx, move |window, cx| {
                writer
                    .update(cx, |writer, cx| writer.news_closed(window, cx))
                    .ok();
            });
        }
        let panel = self.render_panel(window, cx);
        let enlarged = self
            .enlarged
            .map(|(index, size)| self.render_enlarged(index, size, window, cx));
        // The row of the tabs stays free: it moves the window.
        div()
            .id("news-layer")
            .absolute()
            .top(TOP_HEIGHT)
            .bottom_0()
            .left_0()
            .right_0()
            .when(!self.closing, |layer| layer.occlude())
            .flex()
            .items_center()
            .justify_center()
            .bg(cx.theme().overlay)
            .opacity(visible)
            .on_click(cx.listener(|view, _, _, cx| view.close(cx)))
            .child(panel)
            .children(enlarged)
    }
}

impl NewsView {
    fn render_panel(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let this = cx.weak_entity();
        let newest = &RELEASES[0];
        self.follow(window);
        let open = self.slide.shown;
        let can_open = self.shown < RELEASES.len();
        let closed = if can_open { 1. - open } else { 0. };
        let expanded = self.opened || open > 0.;
        let view = window.viewport_size();
        let most = ((view.height - TOP_HEIGHT) * 0.9).min(px(640.));
        // In a small window the first notes are below the picture.
        let beside = view.width > px(680.);
        let count = RELEASES.len();
        let shown = self.shown.min(count);
        let stops = |from: usize, to: usize, cx: &App| -> Vec<_> {
            (from..to)
                .map(|index| {
                    let last = index + 1 == count || (index + 1 == shown && !expanded);
                    Self::render_earlier(index, last, beside, &this, cx)
                })
                .collect()
        };
        let line = cx.theme().border;
        let timeline = |stops: Vec<_>, first: bool| {
            div()
                .flex()
                .flex_col()
                .gap(px(36.))
                .children(stops)
                .map(|part| match first {
                    true => part.pt_7().border_t_1().border_color(line),
                    // The gap above is smaller than the one between stops.
                    false => part.pt(px(8.)),
                })
        };
        let earlier = (shown > 1).then(|| timeline(stops(1, shown, cx), true));
        // The versions before are there from the start, without any height, so
        // that their text is ready when they open.
        let more = (shown < count).then(|| {
            let hidden = timeline(stops(shown, count, cx), shown == 1).opacity(open);
            let button = div().flex().justify_center().opacity(1. - open).child(
                Button::new("all-news")
                    .ghost()
                    .small()
                    .text_color(cx.theme().muted_foreground)
                    .icon(Icon::new(IconName::ChevronDown))
                    .label("Önceki sürümler")
                    .on_click(cx.listener(|view, _, _, cx| {
                        if !view.opened {
                            view.open_earlier(cx);
                        }
                    })),
            );
            div()
                .relative()
                // The button needs less room than the versions.
                .mt(px(-16.) * (1. - open))
                .child(
                    div()
                        .when(!expanded, |part| part.h_0().overflow_hidden())
                        .child(hidden),
                )
                .when(open < 1., |part| {
                    part.child(button.when(expanded, |button| {
                        button.absolute().top_0().left_0().right_0()
                    }))
                })
        });
        let mut sections = Self::render_sections(newest, cx).into_iter();
        let first = Self::render_opening(0, sections.next(), px(400.), beside, &this);
        div()
            .flex()
            .flex_col()
            .max_h(most)
            .id("news-panel")
            .occlude()
            .w(Self::WIDTH.min(view.width - px(32.)))
            .rounded(px(22.))
            .border_1()
            .border_color(line)
            .bg(cx.theme().background)
            .shadow_lg()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex_shrink_0()
                    .px_7()
                    .pt_6()
                    .pb_5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(24.))
                                    .line_height(px(30.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(format!("Mukavva {} ile yenilikler", newest.version)),
                            )
                            .child(
                                // The sign ends where the text below does.
                                Self::render_close("close-news", cx).mr(px(-7.)),
                            ),
                    )
                    .child(
                        div()
                            .pt_1()
                            .text_size(px(13.))
                            .text_color(cx.theme().muted_foreground)
                            .child(newest.date),
                    ),
            )
            .child(
                div()
                    .id("news")
                    .track_scroll(&self.scroll)
                    .min_h_0()
                    .when(expanded, |notes| {
                        let grown = (most - Self::TOP - self.closed_height).max(px(0.));
                        notes.h(self.closed_height + grown * open)
                    })
                    .overflow_y_scroll()
                    .when(can_open && !expanded, |notes| {
                        notes.on_scroll(cx.listener(|view, event: &ScrollEvent, _, cx| {
                            let down = event.delta.pixel_delta(px(20.)).y < px(0.);
                            let left = view.scroll.max_offset().y + view.scroll.offset().y;
                            if down && !view.opened && left < px(1.) {
                                view.open_earlier(cx);
                            }
                        }))
                    })
                    .px_7()
                    .text_size(px(14.5))
                    .line_height(px(23.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_7()
                            .pb(px(28.) - px(14.) * closed)
                            .child(first)
                            .children(sections)
                            .children(earlier)
                            .children(more),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_are_turkish() {
        assert_eq!(upper("Hız ve i"), "HIZ VE İ");
    }

    #[test]
    fn skipped_versions_are_new_too() {
        assert_eq!(newer_than(RELEASES[1].version), 1);
        assert_eq!(
            newer_than(RELEASES[RELEASES.len() - 1].version),
            RELEASES.len() - 1
        );
        assert_eq!(newer_than(""), 1);
    }

    #[test]
    fn this_version_has_notes() {
        assert_eq!(RELEASES[0].version, env!("CARGO_PKG_VERSION"));
        for release in RELEASES {
            assert!(sections(release.changes()).len() > 1);
            assert!(!release.changes().contains("Uygulamalar klasörüne"));
        }
    }
}
