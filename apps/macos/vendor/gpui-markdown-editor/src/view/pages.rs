//! Splits the document into pages.
//!
//! Everything is laid out in one long column, the *flow*. A page shows a part
//! of it. The parts are cut between lines, table rows and images, so nothing
//! else has to know about pages: only the way between flow and screen
//! coordinates goes through [`Pages`], and a frame is painted page by page.

use std::collections::HashMap;
use std::sync::Arc;

use gpui::{Bounds, Pixels, Point, WindowTextSystem, point, px, size};

use super::LayoutInput;
use super::layout::{BlockLayout, Decoration, RectKind};
use super::state::ViewState;
use super::text::{TextLayout, TextSpec, build_runs};
use crate::markdown::spans;
use crate::model::{Alignment, BlockId, BlockKind, Document, TextPos};

/// The size of a page, see [`EditorOptions::page`](crate::EditorOptions::page).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageSetup {
    /// The height of the sheet.
    pub height: Pixels,
    /// The margin at the top and the bottom of the sheet.
    pub margin: Pixels,
    /// The space around the sheets.
    pub gap: Pixels,
}

impl PageSetup {
    fn content(&self) -> Pixels {
        self.height - self.margin * 2.
    }

    /// From one page to the next.
    fn step(&self) -> Pixels {
        self.height + self.gap
    }

    pub(crate) fn top(&self) -> Pixels {
        self.gap + self.margin
    }
}

/// A footnote at the bottom of a page.
pub(crate) struct NoteLayout {
    /// Where its number is in the text.
    pub at: TextPos,
    pub number: Arc<TextLayout>,
    pub text: Arc<TextLayout>,
    /// Relative to the start of the notes on the page.
    pub y: Pixels,
    /// The flow position of its number.
    flow: Pixels,
}

const OVERHANG: Pixels = px(12.);
const NOTE_SIZE: Pixels = px(10. * 4. / 3.);
const NOTE_INDENT: Pixels = px(16.);
const NOTE_GAP: Pixels = px(4.);
/// The space above the first footnote, with the line in it.
const NOTES_TOP: Pixels = px(18.);

pub(crate) struct Page {
    /// The part of the flow on this page.
    pub start: Pixels,
    pub end: Pixels,
    pub notes: Vec<NoteLayout>,
    notes_height: Pixels,
}

#[derive(Default)]
pub(crate) struct Pages {
    pub setup: Option<PageSetup>,
    pub pages: Vec<Page>,
    /// The parts of every block that stay on one page, relative to its top.
    pieces: HashMap<BlockId, (usize, Vec<(Pixels, Pixels)>)>,
    pub scroll: Pixels,
}

impl Page {
    fn new(start: Pixels) -> Self {
        Self {
            start,
            end: Pixels::ZERO,
            notes: Vec::new(),
            notes_height: Pixels::ZERO,
        }
    }

    fn add_note(&mut self, mut note: NoteLayout) {
        if self.notes.is_empty() {
            self.notes_height = NOTES_TOP;
        }
        note.y = self.notes_height;
        self.notes_height += note.text.height() + NOTE_GAP;
        self.notes.push(note);
    }

    /// Ends the page at `cut` and returns the next one, with the footnotes of
    /// the text behind the cut.
    fn split(&mut self, cut: Pixels) -> Self {
        self.end = cut;
        let mut next = Self::new(cut);
        for note in std::mem::take(&mut self.notes) {
            let page = if note.flow < cut - px(0.5) {
                &mut *self
            } else {
                &mut next
            };
            page.add_note(note);
        }
        if self.notes.is_empty() {
            self.notes_height = Pixels::ZERO;
        }
        next
    }
}

/// Which of the `count` lines of a paragraph starts the next page if line
/// `line` does not fit: no line is left alone on either page.
fn first_moved(line: usize, count: usize) -> usize {
    let line = if line + 1 == count {
        line.saturating_sub(1)
    } else {
        line
    };
    if line == 1 { 0 } else { line }
}

impl Pages {
    /// The page with flow position `y`.
    pub fn page_of(&self, y: Pixels) -> usize {
        self.pages
            .partition_point(|page| page.start <= y)
            .saturating_sub(1)
    }

    /// How far the flow of page `index` is moved on the screen.
    pub fn shift(&self, index: usize) -> Pixels {
        let (Some(setup), Some(page)) = (self.setup, self.pages.get(index)) else {
            return Pixels::ZERO;
        };
        setup.top() + setup.step() * index as f32 - page.start
    }

    pub fn to_screen(&self, y: Pixels) -> Pixels {
        y + self.shift(self.page_of(y))
    }

    pub fn page_at(&self, screen: Pixels) -> usize {
        let Some(setup) = self.setup else {
            return 0;
        };
        let index = ((screen - setup.gap / 2.) / setup.step()).floor().max(0.);
        (index as usize).min(self.pages.len().saturating_sub(1))
    }

    /// The flow position at a height of the screen. The margins of a page
    /// belong to its first and last line.
    pub fn to_flow(&self, screen: Pixels) -> Pixels {
        let index = self.page_at(screen);
        let Some(page) = self.pages.get(index) else {
            return screen;
        };
        let last = index + 1 == self.pages.len();
        let y = (screen - self.shift(index)).max(page.start);
        if last { y } else { y.min(page.end - px(1.)) }
    }

    pub fn height(&self) -> Pixels {
        self.setup.map_or(Pixels::ZERO, |setup| {
            setup.gap + setup.step() * self.pages.len().max(1) as f32
        })
    }

    /// Where the footnotes of page `index` start on the screen.
    pub fn notes_top(&self, index: usize) -> Pixels {
        let (Some(setup), Some(page)) = (self.setup, self.pages.get(index)) else {
            return Pixels::ZERO;
        };
        setup.top() + setup.step() * index as f32 + setup.content() - page.notes_height
    }
}

/// The intervals of `layout` that must not be cut, merged and in order.
fn pieces_of(layout: &BlockLayout) -> Vec<(Pixels, Pixels)> {
    let mut parts: Vec<(Pixels, Pixels)> = Vec::new();
    for (_, kind, rect) in &layout.rects {
        if matches!(kind, RectKind::Rule | RectKind::Image | RectKind::Cell) {
            parts.push((rect.top(), rect.bottom()));
        }
    }
    for node in &layout.nodes {
        for line in 0..node.text.lines.len() {
            let rect = node.line_rect(line);
            parts.push((rect.top(), rect.bottom()));
        }
    }
    parts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut merged: Vec<(Pixels, Pixels)> = Vec::with_capacity(parts.len());
    for (top, bottom) in parts {
        match merged.last_mut() {
            // Neighbouring table rows and lines only touch.
            Some(last) if top < last.1 - px(1.) => last.1 = last.1.max(bottom),
            _ => merged.push((top, bottom)),
        }
    }
    // The head of a table stays with the first row.
    for (_, _, table) in layout.rects.iter().filter(|r| r.1 == RectKind::Table) {
        let head = merged.partition_point(|piece| piece.0 < table.top() - px(1.));
        if merged
            .get(head + 1)
            .is_some_and(|row| row.0 < table.bottom())
        {
            merged[head].1 = merged.remove(head + 1).1;
        }
    }
    // Bars and backgrounds reach a bit over the text they belong to.
    for decoration in &layout.decorations {
        let Decoration::Rect { bounds, .. } = decoration else {
            continue;
        };
        if let Some(first) = merged.iter_mut().find(|piece| piece.0 >= bounds.top())
            && first.0 - bounds.top() <= OVERHANG
        {
            first.0 = bounds.top();
        }
        if let Some(last) = merged.iter_mut().rfind(|p| p.1 <= bounds.bottom())
            && bounds.bottom() - last.1 <= OVERHANG
        {
            last.1 = bounds.bottom();
        }
    }
    merged
}

fn note_text(
    text: &str,
    number: bool,
    width: Pixels,
    input: &LayoutInput<'_>,
    ts: &WindowTextSystem,
) -> Arc<TextLayout> {
    let style = input.style;
    let spec = TextSpec {
        family: style.font_family.clone(),
        size: if number { NOTE_SIZE * 0.75 } else { NOTE_SIZE },
        line_height: NOTE_SIZE * 1.4,
        weight: gpui::FontWeight::NORMAL,
        italic: false,
        color: if number {
            style.link_color
        } else {
            style.text_color
        },
        strike: false,
        plain: number,
        tabular: false,
        justify: false,
        first_line: Pixels::ZERO,
    };
    let parsed = Document::parse(text);
    let inline = match parsed.blocks().first() {
        Some(block) if parsed.blocks().len() == 1 && block.kind == BlockKind::Paragraph => {
            block.content.clone()
        }
        _ => crate::model::Inline::plain(text),
    };
    let (runs, _) = build_runs(&inline, &spec, style, &Default::default());
    Arc::new(TextLayout::shape(
        ts,
        inline.text(),
        &runs,
        &spec,
        (!number).then_some(width),
    ))
}

impl ViewState {
    /// Lays out the whole document and cuts it into pages.
    pub fn paginate(&mut self, input: &LayoutInput<'_>, ts: &WindowTextSystem) {
        let Some(setup) = self.pages.setup else {
            return;
        };
        for index in 0..self.slots.len() {
            let id = self.slots[index].id;
            let measured = self.slots[index].measured;
            if measured && self.pages.pieces.contains_key(&id) {
                continue;
            }
            if let Some(layout) = self.layout(input, index, ts) {
                let key = Arc::as_ptr(&layout) as usize;
                self.pages.pieces.insert(id, (key, pieces_of(&layout)));
            }
        }
        if self.pages.pieces.len() > self.slots.len() * 2 + 64 {
            let known: std::collections::HashSet<BlockId> =
                self.slots.iter().map(|slot| slot.id).collect();
            self.pages.pieces.retain(|id, _| known.contains(id));
        }

        // The footnotes by the flow position of their numbers.
        let texts = spans::footnotes(input.document.blocks());
        let mut notes: Vec<(Pixels, usize, TextPos)> = Vec::new();
        for (id, entries) in input.footnotes {
            let Some(slot) = self.locate(input.document, *id) else {
                continue;
            };
            let Some(layout) = self.layout(input, slot, ts) else {
                continue;
            };
            let top = self.top_of(slot);
            let Some((_, node)) = layout.node(*id) else {
                continue;
            };
            for (offset, number) in entries {
                let y = top + node.caret_point(*offset).1.y;
                let at = TextPos {
                    block: *id,
                    offset: *offset,
                };
                notes.push((y, *number, at));
            }
        }
        notes.sort_by_key(|(_, number, _)| *number);
        let mut notes = notes.into_iter().peekable();

        let mut pages: Vec<Page> = Vec::new();
        let mut page = Page::new(self.top_of(0));
        // Headings, and pictures with a caption, are kept with the text behind
        // them.
        let mut lead: Option<Pixels> = None;
        for index in 0..self.slots.len() {
            let top = self.top_of(index);
            let id = self.slots[index].id;
            let Some((_, pieces)) = self.pages.pieces.get(&id) else {
                continue;
            };
            let blocks = input.document.blocks();
            let kind = blocks.get(index).map(|block| &block.kind);
            let leads = match kind {
                Some(BlockKind::Heading(_)) => true,
                Some(BlockKind::Image(_)) => blocks.get(index + 1).is_some_and(|next| {
                    next.kind == BlockKind::Paragraph && next.look.align == Alignment::Center
                }),
                _ => false,
            };
            let lines = !matches!(
                kind,
                Some(BlockKind::Table(_) | BlockKind::CodeBlock { .. } | BlockKind::Raw)
            );
            let before = lead;
            for (piece, (from, to)) in pieces.iter().enumerate() {
                let (from, to) = (top + *from, top + *to);
                let mut own: Vec<NoteLayout> = Vec::new();
                while let Some((flow, number, at)) = notes.next_if(|(y, _, _)| *y < to - px(0.5)) {
                    let text = texts.get(number - 1).map_or("", String::as_str);
                    own.push(NoteLayout {
                        at,
                        number: note_text(&number.to_string(), true, NOTE_INDENT, input, ts),
                        text: note_text(text, false, self.width - NOTE_INDENT, input, ts),
                        y: Pixels::ZERO,
                        flow,
                    });
                }
                let mut height: Pixels = own.iter().map(|note| note.text.height() + NOTE_GAP).sum();
                if page.notes.is_empty() && !own.is_empty() {
                    height += NOTES_TOP;
                }
                let needed = to - page.start + page.notes_height + height;
                if needed > setup.content() && from > page.start {
                    let moved = match lines {
                        true => first_moved(piece, pieces.len()),
                        false => piece,
                    };
                    let start = top + pieces[moved].0;
                    let cut = match moved {
                        0 => before.unwrap_or(start),
                        _ => start,
                    };
                    // Something longer than a page is cut where it has to be.
                    let cut = [cut, start, from]
                        .into_iter()
                        .find(|cut| *cut > page.start)
                        .unwrap_or(from);
                    let next = page.split(cut);
                    pages.push(std::mem::replace(&mut page, next));
                }
                for note in own {
                    page.add_note(note);
                }
            }
            lead = match leads {
                true => before.or_else(|| Some(top + pieces.first()?.0)),
                false => None,
            };
        }
        page.end = self.top_of(self.slots.len()).max(page.start);
        pages.push(page);
        self.pages.pages = pages;
    }

    /// The parts of the flow in the viewport: for each page how far it is
    /// moved, and the area of the window it is seen in.
    pub fn page_views(&mut self) -> Vec<(Pixels, Bounds<Pixels>)> {
        let count = self.pages.pages.len();
        let top = self.pages.scroll;
        let bottom = top + self.viewport_height();
        (self.pages.page_at(top)..=self.pages.page_at(bottom))
            .filter(|index| *index < count)
            .map(|index| {
                let page = &self.pages.pages[index];
                let shift = self.pages.shift(index);
                let origin = self.bounds.origin.y - top;
                // What reaches over the edge of the flow stays visible.
                let from = match index {
                    0 => self.bounds.top(),
                    _ => origin + page.start + shift,
                };
                let to = match index + 1 == count {
                    true => self.bounds.bottom(),
                    false => origin + page.end + shift,
                };
                let from = from.max(self.bounds.top());
                let to = to.min(self.bounds.bottom()).max(from);
                let area = Bounds::new(
                    point(self.bounds.origin.x, from),
                    size(self.bounds.size.width, to - from),
                );
                (shift, area)
            })
            .collect()
    }

    /// The footnote under a point of the window.
    pub fn note_at(&self, p: Point<Pixels>) -> Option<TextPos> {
        let screen = p.y - self.bounds.origin.y + self.pages.scroll;
        let index = self.pages.page_at(screen);
        let y = screen - self.pages.notes_top(index);
        let x = p.x - self.bounds.origin.x - self.column_x;
        if x < Pixels::ZERO || x > self.width {
            return None;
        }
        self.pages
            .pages
            .get(index)?
            .notes
            .iter()
            .find(|note| (note.y..note.y + note.text.height()).contains(&y))
            .map(|note| note.at)
    }

    /// The left edge and the height of the notes on the screen, by page.
    pub fn note_origin(&self, index: usize) -> Point<Pixels> {
        point(
            self.bounds.origin.x + self.column_x,
            self.bounds.origin.y - self.pages.scroll + self.pages.notes_top(index),
        )
    }
}

pub(crate) const NOTE_TEXT_X: Pixels = NOTE_INDENT;
pub(crate) const NOTES_LINE_Y: Pixels = px(8.);

#[cfg(test)]
mod tests {
    use super::first_moved;

    #[test]
    fn no_line_of_a_paragraph_is_alone() {
        // Two and three lines stay together.
        assert_eq!(first_moved(1, 2), 0);
        assert_eq!(first_moved(1, 3), 0);
        assert_eq!(first_moved(2, 3), 0);
        // Of more, two lines are on each page at least.
        assert_eq!(first_moved(1, 5), 0);
        assert_eq!(first_moved(2, 5), 2);
        assert_eq!(first_moved(4, 5), 3);
        assert_eq!(first_moved(0, 1), 0);
    }
}
