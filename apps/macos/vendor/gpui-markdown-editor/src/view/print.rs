//! The pages as a list of things to draw, for printing and PDF files.

use std::ops::Range;
use std::sync::Arc;

use gpui::{
    Bounds, FontStyle, FontWeight, Hsla, Pixels, Point, SharedString, WindowTextSystem, point, px,
    size,
};

use super::LayoutInput;
use super::images::{ImageInfo, ImageStates};
use super::layout::Decoration;
use super::pages::{NOTE_TEXT_X, NOTES_LINE_Y};
use super::state::ViewState;
use super::text::TextLayout;
use crate::model::Mark;

/// Something on a page, from its top left corner.
pub enum PrintItem {
    /// Text in one look, on one line.
    Text {
        /// The left end of the baseline.
        origin: Point<Pixels>,
        text: String,
        family: SharedString,
        size: Pixels,
        weight: FontWeight,
        italic: bool,
        color: Hsla,
    },
    Rect {
        bounds: Bounds<Pixels>,
        color: Hsla,
    },
    Image {
        bounds: Bounds<Pixels>,
        image: Arc<gpui::RenderImage>,
    },
    Link {
        bounds: Bounds<Pixels>,
        url: SharedString,
    },
}

/// One printed page.
#[derive(Default)]
pub struct PrintPage {
    pub items: Vec<PrintItem>,
}

/// Draws the lines of `text` for which `keep` is true.
fn text_items(
    text: &TextLayout,
    origin: Point<Pixels>,
    offset: impl Fn(usize) -> Pixels,
    keep: impl Fn(Pixels) -> bool,
    out: &mut Vec<PrintItem>,
) {
    for line in 0..text.lines.len() {
        let top = origin.y + text.line_height * line as f32;
        if !keep(top) {
            continue;
        }
        let baseline = top + text.baseline(line);
        for (range, x, width, run) in text.pieces(line) {
            let content = text.text[range].to_string();
            if run.color.a == 0. || content.trim().is_empty() {
                continue;
            }
            let left = origin.x + offset(line) + x;
            let mut stroke = |y: Pixels, color: Hsla| {
                out.push(PrintItem::Rect {
                    bounds: Bounds::new(point(left, y), size(width, px(0.8))),
                    color,
                });
            };
            if let Some(underline) = &run.underline {
                stroke(baseline + px(2.), underline.color.unwrap_or(run.color));
            }
            if run.strikethrough.is_some() {
                stroke(baseline - text.font_size * 0.28, run.color);
            }
            out.push(PrintItem::Text {
                origin: point(left, baseline),
                text: content,
                family: run.font.family.clone(),
                size: text.font_size,
                weight: run.font.weight,
                italic: run.font.style != FontStyle::Normal,
                color: run.color,
            });
        }
    }
}

/// Lays the document out on pages of `width`. Without a page setup there are
/// no pages.
pub(crate) fn print(
    input: &LayoutInput<'_>,
    images: ImageStates,
    width: Pixels,
    ts: &WindowTextSystem,
) -> Vec<PrintPage> {
    let Some(setup) = input.page else {
        return Vec::new();
    };
    let mut state = ViewState::default();
    state.images = images;
    state.bounds = Bounds::new(Point::default(), size(width, setup.height));
    state.sync(input);
    state.paginate(input, ts);

    let left = state.column_x;
    let ranges: Vec<Range<Pixels>> = state
        .pages
        .pages
        .iter()
        .map(|page| page.start..page.end)
        .collect();
    let last = ranges.len().saturating_sub(1);
    let mut pages: Vec<PrintPage> = Vec::new();
    for (index, range) in ranges.iter().enumerate() {
        let up = setup.margin - range.start;
        let on_page =
            |y: Pixels| y >= range.start - px(0.5) && (index == last || y < range.end - px(0.5));
        let mut items = Vec::new();
        let mut texts = Vec::new();
        for slot in 0..state.slots.len() {
            let Some(layout) = state.layout(input, slot, ts) else {
                continue;
            };
            let top = state.top_of(slot);
            if top > range.end || top + layout.height < range.start {
                continue;
            }
            let origin = point(left, top + up);
            let clip = |bounds: Bounds<Pixels>| {
                let from = (top + bounds.top()).max(range.start);
                let to = (top + bounds.bottom()).min(range.end);
                (from < to).then(|| {
                    Bounds::new(
                        point(left + bounds.left(), from + up),
                        size(bounds.size.width, to - from),
                    )
                })
            };
            for decoration in &layout.decorations {
                match decoration {
                    Decoration::Rect { bounds, color, .. } => {
                        items.extend(clip(*bounds).map(|bounds| PrintItem::Rect {
                            bounds,
                            color: *color,
                        }));
                    }
                    Decoration::Text {
                        origin: at,
                        text,
                        align,
                        width,
                    } => {
                        let offsets = text.line_offsets(*align, *width);
                        text_items(
                            text,
                            *at + origin,
                            |line| offsets.get(line).copied().unwrap_or_default(),
                            |y| on_page(y - up),
                            &mut texts,
                        );
                    }
                    Decoration::Checkbox {
                        bounds, checked, ..
                    } if on_page(top + bounds.top()) => {
                        texts.push(PrintItem::Text {
                            origin: point(
                                bounds.left() + origin.x,
                                bounds.bottom() + origin.y - px(4.),
                            ),
                            text: if *checked { "☑" } else { "☐" }.into(),
                            family: input.style.font_family.clone(),
                            size: input.style.text_size,
                            weight: FontWeight::NORMAL,
                            italic: false,
                            color: input.style.text_color,
                        });
                    }
                    Decoration::Image { bounds, src } if on_page(top + bounds.top()) => {
                        if let Some(ImageInfo::Ready { image, .. }) = state.images.get(src) {
                            items.push(PrintItem::Image {
                                bounds: *bounds + origin,
                                image: image.clone(),
                            });
                        }
                    }
                    _ => {}
                }
            }
            for node in &layout.nodes {
                for (range, color) in &node.backgrounds {
                    for rect in node.range_rects(range.clone()) {
                        if color.a > 0. && on_page(top + rect.top()) {
                            items.push(PrintItem::Rect {
                                bounds: rect + origin,
                                color: *color,
                            });
                        }
                    }
                }
                text_items(
                    &node.text,
                    node.origin + origin,
                    |line| node.line_offset(line),
                    |y| on_page(y - up),
                    &mut texts,
                );
                for span in &node.links {
                    let Mark::Link { url, .. } = &span.mark else {
                        continue;
                    };
                    for rect in node.range_rects(span.range.clone()) {
                        if on_page(top + rect.top()) {
                            texts.push(PrintItem::Link {
                                bounds: rect + origin,
                                url: url.clone(),
                            });
                        }
                    }
                }
                for (offset, number) in input.footnotes.get(&node.id).into_iter().flatten() {
                    let (_, at) = node.caret_point(*offset);
                    if !on_page(top + at.y) {
                        continue;
                    }
                    let number = super::paint::footnote_number(
                        *number,
                        node.text.font_size,
                        input.style,
                        ts,
                    );
                    let raised = node.text.line_height / 2. - node.text.font_size * 0.72;
                    let at = at + origin + point(px(1.), raised);
                    text_items(&number, at, |_| Pixels::ZERO, |_| true, &mut texts);
                }
            }
        }
        let notes = &state.pages.pages[index].notes;
        if !notes.is_empty() {
            let above = setup.gap + (setup.height + setup.gap) * index as f32;
            let origin = point(left, state.pages.notes_top(index) - above);
            items.push(PrintItem::Rect {
                bounds: Bounds::new(
                    origin + point(Pixels::ZERO, NOTES_LINE_Y),
                    size(px(150.), px(0.8)),
                ),
                color: input.style.table_border_color,
            });
            for note in notes {
                for (x, text) in [(Pixels::ZERO, &note.number), (NOTE_TEXT_X, &note.text)] {
                    let at = origin + point(x, note.y);
                    text_items(text, at, |_| Pixels::ZERO, |_| true, &mut texts);
                }
            }
        }
        items.append(&mut texts);
        pages.push(PrintPage { items });
    }
    pages
}
