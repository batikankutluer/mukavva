//! The link popover and the link bubble.
//!
//! - The popover (Ctrl+K, the link button of the format bar) has a field for
//!   the URL. Enter applies it to the selection (at a caret inside a link it
//!   changes that link, elsewhere it inserts the URL as linked text), Escape
//!   cancels, "Remove" removes the link. The same popover asks for the
//!   source of an image inserted from the slash menu or the format bar.
//! - The bubble appears below a link while the caret is in it: the URL,
//!   "Open" (emits [`EditorEvent::LinkClicked`]), "Edit" and "Remove".

use gpui::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Pixels, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Window, div, prelude::FluentBuilder as _, px, size,
};
use gpui_component::Sizable as _;
use gpui_component::input::{Input, InputState};

use super::super::MarkdownEditor;
use super::super::keys::{ApplyPrompt, ClosePrompt, PROMPT_CONTEXT};
use super::{Palette, appear, overlay, panel, place, tool_button};
use crate::edit::Selection;
use crate::edit::inline_ops::span_at;
use crate::event::EditorEvent;
use crate::model::{BlockId, Mark};

const WIDTH: Pixels = px(340.);
const HEIGHT: Pixels = px(42.);
const BUBBLE_HEIGHT: Pixels = px(38.);
const CARD_WIDTH: Pixels = px(340.);
const PICTURE_HEIGHT: Pixels = px(165.);
/// How long the caret rests on a link before its page is loaded.
const PREVIEW_DELAY: std::time::Duration = std::time::Duration::from_millis(350);

/// What the popover asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::editor) enum PromptKind {
    Link,
    Image,
    Note,
    Footnote,
}

/// The open popover.
pub(in crate::editor) struct LinkPrompt {
    pub kind: PromptKind,
    pub input: Entity<InputState>,
    /// The selection when the popover opened, restored before applying.
    selection: Selection,
    /// The caret or selection is in a link: "Remove" is offered.
    existing: bool,
}

/// The link at the caret: its node, byte range and URL.
pub(in crate::editor) struct LinkAt {
    pub block: BlockId,
    pub range: std::ops::Range<usize>,
    pub url: SharedString,
}

fn link_kind() -> Mark {
    Mark::Link {
        url: "".into(),
        title: None,
    }
}

impl MarkdownEditor {
    /// The link around a collapsed caret.
    pub(in crate::editor) fn link_at_caret(&self) -> Option<LinkAt> {
        let head = self
            .state
            .selection
            .head()
            .filter(|_| self.state.selection.is_caret())?;
        let inline = self.state.text_of(head.block)?;
        let span = span_at(inline, head.offset, &link_kind())?;
        let Mark::Link { url, .. } = &span.mark else {
            return None;
        };
        Some(LinkAt {
            block: head.block,
            range: span.range.clone(),
            url: url.clone(),
        })
    }

    /// Ctrl+K and the link button: opens the popover for the selection or
    /// the link at the caret, prefilled with its URL or a URL from the
    /// clipboard.
    pub(in crate::editor) fn open_link_prompt(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let existing = self.state.has_mark(&link_kind());
        let url = self.link_at_caret().map(|l| l.url.to_string()).or_else(|| {
            let ordered = self.state.ordered()?;
            let inline = self.state.text_of(ordered.0.block)?;
            match &span_at(inline, ordered.0.offset, &link_kind())?.mark {
                Mark::Link { url, .. } => Some(url.to_string()),
                _ => None,
            }
        });
        let url = url.or_else(|| {
            cx.read_from_clipboard()
                .and_then(|item| item.text())
                .map(|text| text.trim().to_string())
                .filter(|text| crate::edit::is_url(text))
        });
        self.open_prompt(
            PromptKind::Link,
            url.unwrap_or_default(),
            existing,
            window,
            cx,
        );
    }

    /// Asks for the source of an image to insert below the current block.
    pub(in crate::editor) fn open_image_prompt(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_prompt(PromptKind::Image, String::new(), false, window, cx);
    }

    fn open_prompt(
        &mut self,
        kind: PromptKind,
        value: String,
        existing: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.state.read_only {
            return;
        }
        self.slash = None;
        let placeholder = self.tr(match kind {
            PromptKind::Link => "link.placeholder",
            PromptKind::Image => "image.placeholder",
            PromptKind::Note => "note.placeholder",
            PromptKind::Footnote => "footnote.placeholder",
        });
        let input = cx.new(|cx| {
            let mut state = InputState::new(window, cx).placeholder(placeholder);
            state.set_value(value, window, cx);
            state
        });
        input.update(cx, |state, cx| {
            state.focus(window, cx);
            state.select_all(window, cx);
        });
        self.prompt = Some(LinkPrompt {
            kind,
            input,
            selection: self.state.selection.clone(),
            existing,
        });
        cx.notify();
    }

    /// Applies the popover's value and closes it.
    pub(in crate::editor) fn apply_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(prompt) = self.prompt.take() else {
            return;
        };
        let value = prompt.input.read(cx).value().trim().to_string();
        self.focus.focus(window, cx);
        self.state.set_selection(prompt.selection);
        match prompt.kind {
            PromptKind::Link if value.is_empty() => {
                if prompt.existing {
                    self.state.set_link(None);
                }
            }
            PromptKind::Link => {
                self.state.set_link(Some(&value));
            }
            PromptKind::Note if value.is_empty() => {
                if prompt.existing {
                    self.state.set_mark(Mark::Note("".into()), false);
                }
            }
            PromptKind::Note => {
                self.state.set_mark(Mark::Note(value.into()), true);
            }
            PromptKind::Footnote if prompt.existing => {
                self.state.set_mark(Mark::Footnote(value.into()), true);
            }
            PromptKind::Footnote if value.is_empty() => {}
            PromptKind::Footnote => {
                self.state.insert_footnote(&value);
            }
            PromptKind::Image if !value.is_empty() => {
                self.state.insert_image(&value, "");
            }
            PromptKind::Image => {}
        }
        self.after_change(false, window, cx);
    }

    /// Closes the popover without changes, restoring the selection.
    pub(in crate::editor) fn cancel_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(prompt) = self.prompt.take() else {
            return;
        };
        self.focus.focus(window, cx);
        self.state.set_selection(prompt.selection);
        self.after_change(false, window, cx);
    }

    /// Removes the link at the caret or in the selection the popover was
    /// opened for.
    fn remove_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(prompt) = self.prompt.take() {
            self.state.set_selection(prompt.selection);
            self.focus.focus(window, cx);
        }
        self.state.set_link(None);
        self.after_change(false, window, cx);
    }

    /// The popover below the selection.
    pub(in crate::editor) fn render_prompt(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let prompt = self.prompt.as_ref()?;
        let palette = Palette::new(cx);
        let anchor = self.selection_anchor(&prompt.selection, window)?;
        let position = place(anchor, size(WIDTH, HEIGHT), self.view.bounds(), false);
        let text_button = |id: &'static str, label: SharedString| {
            tool_button(id, &palette, false, label.clone())
                .h(px(30.))
                .px(px(10.))
                .text_size(px(12.5))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .role(gpui::Role::Button)
                .aria_label(label)
        };
        let (label, apply) = match prompt.kind {
            PromptKind::Link => (self.tr("link.edit"), self.tr("link.apply")),
            PromptKind::Image => (self.tr("image.insert"), self.tr("image.insert_short")),
            PromptKind::Note => (self.tr("note.edit"), self.tr("link.apply")),
            PromptKind::Footnote => (self.tr("footnote.edit"), self.tr("link.apply")),
        };
        let bar = panel(&palette)
            .id("link-popover")
            .key_context(PROMPT_CONTEXT)
            .role(gpui::Role::Dialog)
            .aria_label(label)
            .occlude()
            .w(WIDTH)
            .h(HEIGHT)
            .p(px(5.))
            .gap(px(2.))
            .items_center()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(cx.listener(|this, _, window, cx| this.cancel_prompt(window, cx)))
            .on_action(
                cx.listener(|this, _: &ClosePrompt, window, cx| this.cancel_prompt(window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &ApplyPrompt, window, cx| this.apply_prompt(window, cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .child(Input::new(&prompt.input).appearance(false).small()),
            )
            .when(prompt.existing && prompt.kind == PromptKind::Link, |s| {
                s.child(
                    text_button("link-remove", self.tr("link.remove"))
                        .on_click(cx.listener(|this, _, window, cx| this.remove_link(window, cx))),
                )
            })
            .child(
                text_button("link-apply", apply)
                    .text_color(palette.accent)
                    .on_click(cx.listener(|this, _, window, cx| this.apply_prompt(window, cx))),
            );
        Some(overlay(position, appear(bar, "link-prompt", false)))
    }

    /// The note or footnote at the caret, as its range and text.
    fn remark_at_caret(&self, footnote: bool) -> Option<(crate::model::TextRange, SharedString)> {
        let selection = &self.state.selection;
        let head = selection.head()?;
        let inline = self.state.text_of(head.block)?;
        let kind = match footnote {
            true => Mark::Footnote("".into()),
            false => Mark::Note("".into()),
        };
        let span = span_at(inline, head.offset, &kind)?;
        let (Mark::Note(text) | Mark::Footnote(text)) = &span.mark else {
            return None;
        };
        let at = |offset| crate::model::TextPos {
            block: head.block,
            offset,
        };
        let range = crate::model::TextRange {
            start: at(span.range.start),
            end: at(span.range.end),
        };
        Some((range, text.clone()))
    }

    /// Asks for the text of the footnote or the note at the caret, or of a new
    /// one. A note without a selection is about the word at the caret.
    pub(in crate::editor) fn open_text_prompt(
        &mut self,
        footnote: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let kind = match footnote {
            true => PromptKind::Footnote,
            false => PromptKind::Note,
        };
        let caret = self.state.selection.is_caret();
        let existing = self.remark_at_caret(footnote).filter(|_| caret);
        if let Some((range, _)) = existing {
            self.state.set_selection(Selection::Text {
                anchor: range.start,
                head: range.end,
            });
        } else if caret
            && !footnote
            && let Some(head) = self.state.selection.head()
        {
            let ts = window.text_system().clone();
            let word = self.view.query(self.layout_input(), &ts).word_range(head);
            if let Some(word) = word {
                self.state.set_selection(Selection::Text {
                    anchor: word.start,
                    head: word.end,
                });
            }
        }
        let text = existing.as_ref().map(|(_, text)| text.to_string());
        self.open_prompt(
            kind,
            text.unwrap_or_default(),
            existing.is_some(),
            window,
            cx,
        );
    }

    /// The text of the note or footnote at the caret, below it.
    pub(in crate::editor) fn render_note_bubble(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if !self.focused
            || self.state.read_only
            || self.prompt.is_some()
            || self.drag.is_some()
            || !self.state.selection.is_caret()
        {
            return None;
        }
        let (footnote, (range, text)) = [true, false]
            .into_iter()
            .find_map(|footnote| Some((footnote, self.remark_at_caret(footnote)?)))?;
        let palette = Palette::new(cx);
        let ts = window.text_system().clone();
        let anchor = self
            .view
            .query(self.layout_input(), &ts)
            .bounds_for_range(range.start.block, range.start.offset..range.end.offset)?;
        let lines = text.chars().count().div_ceil(42).clamp(1, 8);
        let height = px(46. + 18. * lines as f32);
        let position = place(anchor, size(WIDTH, height), self.view.bounds(), false);
        let button = |id: &'static str, label: SharedString| {
            tool_button(id, &palette, false, label.clone())
                .h(px(24.))
                .px(px(8.))
                .text_size(px(12.5))
                .text_color(palette.muted)
                .role(gpui::Role::Button)
                .aria_label(label)
        };
        let bubble =
            panel(&palette)
                .id("note-bubble")
                .occlude()
                .flex_col()
                .max_w(WIDTH)
                .p(px(6.))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .id("note-text")
                        .max_h(px(150.))
                        .overflow_y_scroll()
                        .px(px(8.))
                        .py(px(2.))
                        .text_size(px(13.))
                        .child(text),
                )
                .child(
                    div()
                        .flex()
                        .child(button("note-edit", self.tr("link.edit_short")).on_click(
                            cx.listener(move |this, _, window, cx| {
                                this.open_text_prompt(footnote, window, cx)
                            }),
                        ))
                        .child(button("note-remove", self.tr("link.remove")).on_click(
                            cx.listener(move |this, _, window, cx| {
                                this.state.set_selection(Selection::Text {
                                    anchor: range.start,
                                    head: range.end,
                                });
                                match footnote {
                                    true => this.state.delete_selection(),
                                    false => this.state.set_mark(Mark::Note("".into()), false),
                                };
                                this.after_change(false, window, cx);
                            }),
                        )),
                );
        Some(overlay(position, appear(bubble, "note-bubble", false)))
    }

    /// Loads the preview of the link at the caret, once it stays there.
    pub(in crate::editor) fn request_link_preview(&mut self, cx: &mut Context<Self>) {
        let Some(load) = self.options.load_link.clone() else {
            return;
        };
        let Some(url) = self.link_at_caret().map(|link| link.url) else {
            return;
        };
        let url: SharedString = url.to_string().into();
        let web = url.starts_with("https://") || url.starts_with("http://");
        if !web || !self.focused || self.link_previews.contains_key(&url) {
            return;
        }
        // The new task ends the one before, whose page is still to be loaded.
        if let Some(waiting) = self.link_waiting.replace(url.clone()) {
            self.link_previews.remove(&waiting);
        }
        self.link_previews.insert(url.clone(), None);
        let cached = self.options.cached_link.clone();
        self.link_task = cx.spawn(async move |this, cx| {
            if let Some(cached) = cached {
                let address = url.clone();
                let found = cx
                    .background_executor()
                    .spawn(async move { cached(&address) })
                    .await;
                if found.is_some() {
                    this.update(cx, |this, cx| {
                        this.link_waiting = None;
                        this.link_previews.insert(url, found);
                        cx.notify();
                    })
                    .ok();
                    return;
                }
            }
            cx.background_executor().timer(PREVIEW_DELAY).await;
            let stays = this.update(cx, |this, _| {
                this.link_waiting = None;
                let stays = this
                    .link_at_caret()
                    .is_some_and(|link| link.url.as_ref() == url.as_ref());
                if !stays {
                    this.link_previews.remove(&url);
                }
                stays
            });
            if !stays.unwrap_or(false) {
                return;
            }
            let address = url.clone();
            let loading = cx
                .background_executor()
                .spawn(async move { load(&address) });
            // Another link must not stop this one from arriving.
            cx.spawn(async move |cx| {
                let preview = loading.await;
                this.update(cx, |this, cx| {
                    this.link_previews.insert(url, preview);
                    cx.notify();
                })
                .ok();
            })
            .detach();
        });
    }

    /// The bubble below the link at the caret, while nothing else is open.
    pub(in crate::editor) fn render_link_bubble(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if !self.options.ui.link_popover
            || self.state.read_only
            || !self.focused
            || self.prompt.is_some()
            || self.slash.is_some()
            || self.drag.is_some()
        {
            return None;
        }
        let link = self.link_at_caret()?;
        let palette = Palette::new(cx);
        let ts = window.text_system().clone();
        let anchor = self
            .view
            .query(self.layout_input(), &ts)
            .bounds_for_range(link.block, link.range.clone())?;
        let width = CARD_WIDTH;
        let preview = self.link_previews.get(link.url.as_ref()).cloned().flatten();
        let height = preview.as_ref().map_or(BUBBLE_HEIGHT, |preview| {
            let picture = preview.image.as_ref().map_or(px(0.), |_| PICTURE_HEIGHT);
            BUBBLE_HEIGHT + picture + px(112.)
        });
        let position = place(anchor, size(width, height), self.view.bounds(), false);
        let text_button = |id: &'static str, label: SharedString| {
            tool_button(id, &palette, false, label.clone())
                .h(px(28.))
                .px(px(9.))
                .text_size(px(12.5))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .role(gpui::Role::Button)
                .aria_label(label)
        };
        let url = link.url.clone();
        let buttons = div()
            .flex()
            .w_full()
            .h(BUBBLE_HEIGHT)
            .p(px(4.))
            .pl(px(10.))
            .gap(px(2.))
            .items_center()
            .child(
                div()
                    .debug_selector(|| "link-url".into())
                    .flex_1()
                    .min_w(px(0.))
                    .max_w(px(170.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(12.5))
                    .text_color(palette.muted)
                    .child(link.url.clone()),
            )
            .child(text_button("link-open", self.tr("link.open")).on_click(
                cx.listener(move |_, _, _, cx| cx.emit(EditorEvent::LinkClicked(url.to_string()))),
            ))
            .child(
                text_button("link-edit", self.tr("link.edit_short"))
                    .on_click(cx.listener(|this, _, window, cx| this.open_link_prompt(window, cx))),
            )
            .child(
                text_button("link-unlink", self.tr("link.remove"))
                    .on_click(cx.listener(|this, _, window, cx| this.remove_link(window, cx))),
            );
        let card = preview.map(|preview| render_card(&preview, palette.muted));
        let name = if card.is_some() {
            "link-card"
        } else {
            "link-bubble"
        };
        let bubble = panel(&palette)
            .id("link-bubble")
            .role(gpui::Role::Toolbar)
            .aria_label(self.tr("link.bubble"))
            .occlude()
            .flex_col()
            .map(|bubble| match card.is_some() {
                true => bubble.w(width),
                false => bubble.max_w(width),
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(card)
            .child(buttons);
        Some(overlay(position, appear(bubble, name, false)))
    }

    /// The window bounds of the start of `selection`, to place a popup at.
    pub(in crate::editor) fn selection_anchor(
        &self,
        selection: &Selection,
        window: &mut Window,
    ) -> Option<gpui::Bounds<Pixels>> {
        let ts = window.text_system().clone();
        let view = self.view.clone();
        let mut q = view.query(self.layout_input(), &ts);
        match selection {
            Selection::Text { anchor, head } => {
                let (start, end) = if self.state.cmp_pos(*anchor, *head).is_le() {
                    (*anchor, *head)
                } else {
                    (*head, *anchor)
                };
                let end = if end.block == start.block {
                    end.offset
                } else {
                    start.offset
                };
                q.bounds_for_range(start.block, start.offset..end)
            }
            Selection::Node(id) => q.block_bounds(*id),
            Selection::Cells { head, .. } => q.block_bounds(*head),
            Selection::All => None,
        }
    }
}

/// The picture, the site, the title and the description of a linked page.
fn render_card(
    preview: &crate::options::LinkPreview,
    muted: gpui::Hsla,
) -> impl IntoElement + use<> {
    let picture = preview.image.clone().map(|image| {
        let (width, height) = (CARD_WIDTH - px(12.), PICTURE_HEIGHT - px(5.));
        div().p(px(5.)).pb(px(0.)).child(
            gpui::img(image)
                .w(width)
                .h(height)
                // Otherwise the picture forces its own shape on the space.
                .aspect_ratio(width / height)
                .rounded(px(8.))
                .object_fit(gpui::ObjectFit::Cover),
        )
    });
    let icon = preview
        .icon
        .clone()
        .map(|icon| gpui::img(icon).size(px(15.)).flex_none().rounded(px(3.)));
    div().w_full().flex().flex_col().children(picture).child(
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .px(px(12.))
            .pt(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .text_color(muted)
                    .children(icon)
                    .child(div().truncate().child(preview.site.clone())),
            )
            .child(
                div()
                    .text_size(px(14.))
                    .line_height(px(19.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .line_clamp(2)
                    .text_ellipsis()
                    .child(preview.title.clone()),
            )
            .when(!preview.description.is_empty(), |text| {
                text.child(
                    div()
                        .text_size(px(12.5))
                        .line_height(px(17.))
                        .text_color(muted)
                        .line_clamp(2)
                        .text_ellipsis()
                        .child(preview.description.clone()),
                )
            }),
    )
}
