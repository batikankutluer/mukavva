//! What changed in each version: the texts and pictures of the release pages.

use std::sync::{Arc, OnceLock};

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, FontWeight, Hsla, Image, ImageFormat, InteractiveElement as _,
    IntoElement, ObjectFit, ParentElement as _, Pixels, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window, div, img, px, rgb,
};
use gpui_component::ActiveTheme as _;
use gpui_component::text::TextView;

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

/// The newest first.
pub const RELEASES: &[Release] = releases!["0.3.1": "28 Aralık 2026", "0.3.0": "28 Aralık 2026"];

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

/// What is new, in front of everything: the newest version with its picture,
/// and the ones before below it.
pub struct NewsView;

impl NewsView {
    pub const WIDTH: Pixels = px(760.);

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
                    .child(TextView::markdown(
                        SharedString::from(format!("news-{}-{part}", release.version)),
                        text.to_string(),
                    ))
                    .into_any_element()
            })
            .collect()
    }

    /// A version before the newest one.
    fn render_earlier(release: &Release, cx: &App) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_col()
            .gap_5()
            .pt_6()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(
                div()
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
                            .text_color(cx.theme().muted_foreground)
                            .child(release.date),
                    ),
            )
            .children(Self::render_sections(release, cx))
    }
}

/// Capital letters, with the two kinds of i in Turkish.
fn upper(text: &str) -> String {
    text.replace('i', "İ").replace('ı', "I").to_uppercase()
}

impl Render for NewsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Made once, so that it is decoded once.
        static PICTURE: OnceLock<Arc<Image>> = OnceLock::new();
        let newest = &RELEASES[0];
        let picture = PICTURE
            .get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Png, newest.picture.to_vec())));
        let view = window.viewport_size();
        // In a small window the first notes are below the picture.
        let beside = view.width > px(680.);
        let mut sections = Self::render_sections(newest, cx).into_iter();
        let picture = div()
            .relative()
            .flex_shrink_0()
            .map(|frame| match beside {
                true => frame.w(px(400.)),
                false => frame.w_full(),
            })
            // Alone the picture would keep its own height.
            .aspect_ratio(1.6)
            .child(
                img(picture.clone())
                    .absolute()
                    .inset_0()
                    .size_full()
                    .rounded(px(16.))
                    .object_fit(ObjectFit::Cover),
            );
        let first = div()
            .flex()
            .when(!beside, |row| row.flex_col())
            .gap_6()
            .child(picture)
            .children(
                sections
                    .next()
                    .map(|notes| div().flex_1().min_w_0().child(notes)),
            );
        div()
            .flex()
            .flex_col()
            .h((view.height * 0.86).min(px(640.)))
            .child(
                div()
                    .flex_shrink_0()
                    .px_7()
                    .pt_6()
                    .pb_5()
                    .child(
                        div()
                            .text_size(px(24.))
                            .line_height(px(30.))
                            .font_weight(FontWeight::BOLD)
                            .child(format!("Mukavva {} ile yenilikler", newest.version)),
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
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_7()
                    .text_size(px(14.5))
                    .line_height(px(23.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_7()
                            .pb_7()
                            .child(first)
                            .children(sections)
                            .children(
                                RELEASES[1..]
                                    .iter()
                                    .map(|release| Self::render_earlier(release, cx)),
                            ),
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
    fn this_version_has_notes() {
        assert_eq!(RELEASES[0].version, env!("CARGO_PKG_VERSION"));
        for release in RELEASES {
            assert!(sections(release.changes()).len() > 1);
            assert!(!release.changes().contains("Uygulamalar klasörüne"));
        }
    }
}
