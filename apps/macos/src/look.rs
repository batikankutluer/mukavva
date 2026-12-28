//! The colors of the dark appearance: soft greys close to each other around a
//! white page. The light one is that of the components.

use gpui::{App, Hsla, Rgba, Window, rgb};
use gpui_component::{ActiveTheme as _, Theme};
use gpui_markdown_editor::EditorStyle;

const DESK: u32 = 0x0f0f0f;
const PANEL: u32 = 0x141414;
const RAISED: u32 = 0x202020;
const FLOATING: u32 = 0x242424;
const PRESSED: u32 = 0x2f2f2f;
const TEXT: u32 = 0xe6e6e6;
const TOOL: u32 = 0xa6a6a6;
const FAINT: u32 = 0x828282;

pub fn apply(window: &mut Window, cx: &mut App) {
    Theme::sync_system_appearance(Some(window), cx);
    if cx.theme().is_dark() {
        darken(cx);
    }
}

fn darken(cx: &mut App) {
    let color = |hex| Hsla::from(rgb(hex));
    Theme::update(cx, |theme| {
        let colors = &mut theme.colors;
        colors.background = color(DESK);
        colors.sidebar = color(PANEL);
        colors.popover = color(FLOATING);
        colors.border = color(PRESSED);
        // What is behind a dialog almost disappears.
        colors.overlay = gpui::black().opacity(0.72);
        colors.input = color(PRESSED);
        colors.muted = color(RAISED);
        colors.accent = color(PRESSED);
        colors.secondary_active = color(PRESSED);
        for text in [
            &mut colors.foreground,
            &mut colors.popover_foreground,
            &mut colors.accent_foreground,
            &mut colors.secondary_foreground,
        ] {
            *text = color(TEXT);
        }
        colors.muted_foreground = color(FAINT);
    });
}

fn choose(dark: u32, light: u32, cx: &App) -> Hsla {
    let color: Rgba = rgb(if cx.theme().is_dark() { dark } else { light });
    color.into()
}

/// What the page lies on.
pub fn desk(cx: &App) -> Hsla {
    choose(DESK, 0xf1f1f1, cx)
}

/// The sheet of paper, which stays white in the dark.
pub fn page() -> Hsla {
    gpui::white()
}

/// Links on the background of the window.
pub fn link(cx: &App) -> Hsla {
    choose(0x48abf7, 0x0b57d0, cx)
}

/// The colors of the text: ink on white paper, whatever the window looks like.
pub fn ink(style: &mut EditorStyle) {
    let color = |hex: u32| Hsla::from(rgb(hex));
    style.text_color = gpui::black();
    style.caret_color = gpui::black();
    style.muted_color = color(0x555555);
    style.faint_color = color(0x777777);
    style.link_color = color(0x0b57d0);
    style.tag_color = style.link_color;
    style.selection_color = style.link_color.opacity(0.22);
    style.node_selection_color = style.link_color;
    style.error_color = color(0xd93025);
    style.code_background = color(0xf3f3f3);
    style.quote_bar_color = color(0xbbbbbb);
    style.table_border_color = color(0xc4c4c4);
    style.table_header_background = color(0xf3f3f3);
    style.highlight_color = color(0xfff2a8);
    style.checkbox_border_color = style.faint_color;
    style.checkbox_checked_color = style.link_color;
}

/// Text and icons of the tools: quieter than the text of the page.
pub fn tool(cx: &App) -> Hsla {
    choose(TOOL, 0x5f6368, cx)
}

/// The tab of the open document.
pub fn tab(cx: &App) -> Hsla {
    choose(FLOATING, 0xffffff, cx)
}

/// The outline of floating controls and of the page.
pub fn edge(cx: &App) -> Hsla {
    choose(PRESSED, 0xe0e0e0, cx)
}
