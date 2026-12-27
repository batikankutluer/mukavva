//! What this app needs from the editor beyond upstream: the place of the
//! caret, headings to jump to, spelling marks and replacing text.

use std::collections::HashMap;
use std::ops::Range;
use std::time::Instant;

use gpui::{Context, Pixels, Point, Window};

use super::{MarkdownEditor, visit_texts};
use crate::edit::history::EditKind;
use crate::edit::{Selection, inline_ops};
use crate::model::{Block, BlockId, BlockKind, Inline, Mark, TextPos, TextRange};

/// The misspelled words of each text, with the text they were found in.
pub(crate) type Misspelled = HashMap<BlockId, (String, Vec<Range<usize>>)>;

/// The offset and the number of the footnotes in each text.
pub(crate) type Numbers = HashMap<BlockId, Vec<(usize, usize)>>;

fn numbers(blocks: &[Block]) -> Numbers {
    fn add(id: BlockId, inline: &Inline, number: &mut usize, out: &mut Numbers) {
        for span in inline.marks() {
            if matches!(span.mark, Mark::Footnote(_)) {
                *number += 1;
                out.entry(id).or_default().push((span.range.start, *number));
            }
        }
    }
    fn walk(blocks: &[Block], number: &mut usize, out: &mut Numbers) {
        for block in blocks {
            add(block.id(), block.content(), number, out);
            if let BlockKind::Table(table) = block.kind() {
                for cell in table.rows.iter().flatten() {
                    add(cell.id(), cell.content(), number, out);
                }
            }
            walk(block.children(), number, out);
        }
    }
    let mut out = Numbers::new();
    walk(blocks, &mut 0, &mut out);
    out
}

/// A heading of the document.
#[derive(Clone, Debug, PartialEq)]
pub struct Heading {
    pub id: BlockId,
    pub level: u8,
    pub text: String,
}

impl MarkdownEditor {
    /// The caret as the number of its text in the document and the offset in
    /// it. Unlike a [`TextPos`] it is still valid after loading the same text.
    pub fn caret_place(&self) -> Option<(usize, usize)> {
        let head = self.state.selection.head()?;
        let (mut index, mut found) = (0, None);
        visit_texts(self.state.doc.blocks(), &mut |id, _| {
            if id == head.block {
                found = Some(index);
            }
            index += 1;
        });
        Some((found?, head.offset))
    }

    /// Puts the caret back to a place from [`caret_place`](Self::caret_place).
    pub fn restore_place(&mut self, (text, offset): (usize, usize), cx: &mut Context<Self>) {
        let (mut index, mut found) = (0, None);
        visit_texts(self.state.doc.blocks(), &mut |id, content| {
            if index == text {
                found = Some(TextPos {
                    block: id,
                    offset: inline_ops::floor_boundary(content, offset),
                });
            }
            index += 1;
        });
        if let Some(pos) = found
            && self.state.set_selection(Selection::caret(pos))
        {
            self.state.take_changes();
            self.reveal_selection();
            cx.notify();
        }
    }

    pub(super) fn number_footnotes(&mut self) {
        self.footnotes = numbers(self.state.doc.blocks());
    }

    /// Lays the document out for printing, with its title and in `style`.
    pub fn print(
        &self,
        title: &str,
        style: &crate::style::EditorStyle,
        width: Pixels,
        window: &Window,
    ) -> Vec<crate::view::print::PrintPage> {
        let mut document = crate::model::Document::parse(&self.markdown());
        if !title.trim().is_empty() {
            let id = document.alloc_id();
            let title = Inline::plain(title);
            let mut title = crate::edit::ops::new_block(id, BlockKind::Heading(1), title);
            title.look.align = crate::model::Alignment::Center;
            document.blocks.insert(0, title);
        }
        let input = crate::view::LayoutInput {
            document: &document,
            style,
            footnotes: &numbers(&document.blocks),
            hidden: &Default::default(),
            column_widths: &Default::default(),
            image_preview: None,
            ..self.layout_input()
        };
        crate::view::print::print(&input, self.view.images(), width, window.text_system())
    }

    /// The mark of the kind of `kind` that the selection starts with, or that
    /// typed text gets.
    pub fn current_mark(&self, kind: &Mark) -> Option<Mark> {
        let marks = match self.state.ordered() {
            Some((start, end)) if start != end => {
                let inline = self.state.text_of(start.block)?;
                let inside =
                    |range: &Range<usize>| range.start <= start.offset && start.offset < range.end;
                inline
                    .marks()
                    .iter()
                    .filter(|span| inside(&span.range))
                    .map(|span| span.mark.clone())
                    .collect()
            }
            _ => self.state.caret_marks(),
        };
        marks
            .into_iter()
            .find(|mark| inline_ops::same_kind(mark, kind))
    }

    /// The look of the block with the caret.
    pub fn current_look(&self) -> crate::model::Look {
        self.state
            .current_block()
            .and_then(|id| self.state.doc.block(id))
            .map(Block::look)
            .unwrap_or_default()
    }

    /// Shows the text without a way to change it.
    pub fn set_read_only(&mut self, read_only: bool, cx: &mut Context<Self>) {
        self.state.read_only = read_only;
        cx.notify();
    }

    /// How many pages the document has, with [`EditorOptions::page`].
    ///
    /// [`EditorOptions::page`]: crate::EditorOptions::page
    pub fn page_count(&self) -> usize {
        self.view.page_count().max(1)
    }

    /// Asks for the text of a note on the selection.
    pub fn edit_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_text_prompt(false, window, cx);
    }

    /// Asks for the text of a footnote at the caret.
    pub fn edit_footnote(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_text_prompt(true, window, cx);
    }

    /// The headings in document order.
    pub fn headings(&self) -> Vec<Heading> {
        fn walk(blocks: &[Block], out: &mut Vec<Heading>) {
            for block in blocks {
                if let BlockKind::Heading(level) = block.kind()
                    && !block.text().trim().is_empty()
                {
                    out.push(Heading {
                        id: block.id(),
                        level: *level,
                        text: block.text().replace('\n', " "),
                    });
                }
                walk(block.children(), out);
            }
        }
        let mut out = Vec::new();
        walk(self.state.doc.blocks(), &mut out);
        out
    }

    /// Puts the caret into a block and scrolls it to the top.
    pub fn jump_to(&mut self, block: BlockId, window: &mut Window, cx: &mut Context<Self>) {
        self.unfold_around(block, cx);
        self.focus.focus(window, cx);
        self.state
            .set_selection(Selection::caret(TextPos { block, offset: 0 }));
        self.after_change(false, window, cx);
        self.view.request_top(block);
        cx.notify();
    }

    /// The texts to check for spelling, as the reader sees them. Code and
    /// links are blanked out, so that offsets stay the same.
    pub fn prose(&self) -> Vec<(BlockId, String)> {
        fn blank(inline: &Inline) -> String {
            let mut text = inline.text().to_string();
            for span in inline.marks() {
                if matches!(
                    span.mark,
                    Mark::Code | Mark::Raw | Mark::Link { .. } | Mark::Footnote(_)
                ) {
                    let spaces = " ".repeat(span.range.len());
                    text.replace_range(span.range.clone(), &spaces);
                }
            }
            text
        }
        fn walk(blocks: &[Block], out: &mut Vec<(BlockId, String)>) {
            for block in blocks {
                match block.kind() {
                    BlockKind::CodeBlock { .. } | BlockKind::Raw | BlockKind::Custom(_) => {}
                    BlockKind::Table(table) => out.extend(
                        table
                            .rows
                            .iter()
                            .flatten()
                            .map(|cell| (cell.id(), blank(cell.content()))),
                    ),
                    _ => out.push((block.id(), blank(block.content()))),
                }
                walk(block.children(), out);
            }
        }
        let mut out = Vec::new();
        walk(self.state.doc.blocks(), &mut out);
        out.retain(|(_, text)| !text.trim().is_empty());
        out
    }

    /// Replaces the spelling marks of the whole document.
    pub fn set_misspelled(
        &mut self,
        words: impl IntoIterator<Item = (BlockId, Vec<Range<usize>>)>,
        cx: &mut Context<Self>,
    ) {
        self.misspelled = words
            .into_iter()
            .filter(|(_, ranges)| !ranges.is_empty())
            .filter_map(|(id, ranges)| {
                let text = self.state.text_of(id)?.text.clone();
                Some((id, (text, ranges)))
            })
            .collect();
        cx.notify();
    }

    /// Moves the marks of edited texts along until they are checked again.
    /// Marks that the edit touched go away.
    pub(super) fn shift_misspelled(&mut self, blocks: &[BlockId]) {
        for id in blocks {
            let Some((old, ranges)) = self.misspelled.get_mut(id) else {
                continue;
            };
            let Some(new) = self.state.text_of(*id).map(|inline| &inline.text) else {
                self.misspelled.remove(id);
                continue;
            };
            let shared = |a: &mut dyn Iterator<Item = u8>, b: &mut dyn Iterator<Item = u8>| {
                a.zip(b).take_while(|(a, b)| a == b).count()
            };
            let prefix = shared(&mut old.bytes(), &mut new.bytes());
            let rest = old.len().min(new.len()) - prefix;
            let suffix = shared(&mut old.bytes().rev(), &mut new.bytes().rev()).min(rest);
            let (old_len, new_len) = (old.len(), new.len());
            ranges.retain_mut(|range| {
                if range.end < prefix {
                    return true;
                }
                if range.start > old_len - suffix {
                    range.start = range.start + new_len - old_len;
                    range.end = range.end + new_len - old_len;
                    return true;
                }
                false
            });
            *old = new.clone();
        }
    }

    /// Prepares for a context menu at `point`: puts the caret there unless
    /// the point is in the selection. Returns the misspelled word there.
    pub fn context_click(
        &mut self,
        point: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(TextRange, String)> {
        self.focus.focus(window, cx);
        let ts = window.text_system().clone();
        let view = self.view.clone();
        let pos = view.query(self.layout_input(), &ts).position_at(point)?;
        let word = self.misspelled.get(&pos.block).and_then(|(text, ranges)| {
            let range = ranges
                .iter()
                .find(|range| (range.start..=range.end).contains(&pos.offset))?;
            let at = |offset| TextPos {
                block: pos.block,
                offset,
            };
            let word = TextRange {
                start: at(range.start),
                end: at(range.end),
            };
            Some((word, text.get(range.clone())?.to_string()))
        });
        let selected = self.state.ordered().is_some_and(|(start, end)| {
            start != end
                && self.state.cmp_pos(start, pos).is_le()
                && self.state.cmp_pos(pos, end).is_le()
        });
        if !selected {
            self.state.set_selection(Selection::caret(pos));
            self.after_change(false, window, cx);
        }
        word
    }

    /// Replaces a piece of text and keeps its formatting.
    pub fn replace_range(
        &mut self,
        range: TextRange,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state.set_selection(Selection::Text {
            anchor: range.start,
            head: range.end,
        });
        self.state.type_text(text, Instant::now());
        self.state.history.seal();
        self.after_change(false, window, cx);
    }

    /// Replaces several pieces of text as one change.
    pub(super) fn replace_ranges(
        &mut self,
        ranges: &[TextRange],
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ranges = ranges.to_vec();
        let text = text.to_string();
        self.state
            .transact(EditKind::Other, None, "", move |tr, selection| {
                let mut selection = selection.clone();
                // From the end, so that the other ranges stay valid.
                for range in ranges.iter().rev() {
                    let (block, span) = (range.start.block, range.start.offset..range.end.offset);
                    let marks = inline_ops::marks_at(tr.inline(block)?, span.end);
                    let insert = match tr.is_literal(block) {
                        true => Inline::plain(text.as_str()),
                        false => inline_ops::typed(&text, &marks),
                    };
                    tr.replace(block, span.clone(), insert)?;
                    selection = Selection::caret(TextPos {
                        block,
                        offset: span.start + text.len(),
                    });
                }
                Ok(selection)
            });
        self.after_change(false, window, cx);
    }

    /// The top-level blocks below the first heading for which `is_list` is true,
    /// up to the next heading, and the end of the list as block index.
    fn reference_blocks(&self, is_list: impl Fn(&str) -> bool) -> Option<(Vec<usize>, usize)> {
        let blocks = self.state.doc.blocks();
        let heading = |block: &Block| matches!(block.kind(), BlockKind::Heading(_));
        let start = blocks
            .iter()
            .position(|block| heading(block) && is_list(block.text().trim()))?
            + 1;
        let end = blocks[start..]
            .iter()
            .position(heading)
            .map_or(blocks.len(), |length| start + length);
        let filled = (start..end)
            .filter(|index| !blocks[*index].text().trim().is_empty())
            .collect();
        Some((filled, end))
    }

    /// The entries of the reference list as Markdown.
    pub fn references(&self, is_list: impl Fn(&str) -> bool) -> Vec<String> {
        let Some((entries, _)) = self.reference_blocks(is_list) else {
            return Vec::new();
        };
        let blocks = self.state.doc.blocks();
        entries
            .into_iter()
            .map(|index| {
                let mut document = crate::model::Document::parse("");
                let id = document.alloc_id();
                let mut content = blocks[index].content().clone();
                content.retain_marks(|mark| matches!(mark, Mark::Italic | Mark::Bold));
                let entry = crate::edit::ops::new_block(id, BlockKind::Paragraph, content);
                document.blocks = vec![entry];
                document.normalized().trim().to_string()
            })
            .collect()
    }

    /// Inserts a citation behind the selection, in front of the period of its
    /// sentence. A reference goes in front of entry `position` of the list; the
    /// list is made below a heading `title` if there is none.
    pub fn insert_citation(
        &mut self,
        citation: &str,
        reference: Option<(&str, usize)>,
        title: &str,
        is_list: impl Fn(&str) -> bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let end = self.state.ordered().map(|(_, end)| end);
        let Some(mut at) = end.or_else(|| self.state.last_pos()) else {
            return;
        };
        let list = self.reference_blocks(is_list);
        let blocks = self.state.doc.blocks();
        let place = |position: usize| match &list {
            Some((entries, end)) => {
                let next = entries.get(position).copied();
                let last = entries.last().map(|last| last + 1);
                let near = next.or_else(|| entries.last().copied());
                let near = near.map(|index| (blocks[index].kind().clone(), blocks[index].look()));
                (false, next.or(last).unwrap_or(*end), near)
            }
            None => (true, blocks.len(), None),
        };
        let reference = reference.map(|(text, position)| {
            let parsed = crate::model::Document::parse(text);
            let content = parsed.blocks().first().map(|block| block.content().clone());
            (
                content.unwrap_or_else(|| Inline::plain(text)),
                place(position),
            )
        });
        let (citation, title) = (citation.to_string(), title.to_string());
        // A new heading looks like the others of the text.
        let heading_look = blocks
            .iter()
            .rfind(|block| matches!(block.kind(), BlockKind::Heading(_)))
            .map(Block::look)
            .unwrap_or_default();
        self.state
            .transact(EditKind::Other, None, "", move |tr, _| {
                let text = &tr.inline(at.block)?.text;
                let before = text[..at.offset].trim_end();
                // After the end of a sentence it belongs into the sentence.
                let stop = before.ends_with(['.', '!', '?']) && !before.ends_with("..");
                if stop {
                    at.offset = before.len() - 1;
                }
                let before = &text[..at.offset];
                let after = &text[at.offset..];
                let lead = match before.is_empty() || before.ends_with([' ', '\n', '(', '\u{a0}']) {
                    true => "",
                    false => " ",
                };
                let trail = match after.chars().next() {
                    Some(next) if next.is_alphanumeric() => " ",
                    _ => "",
                };
                let citation = format!("{lead}{citation}{trail}");
                let marks = inline_ops::marks_at(tr.inline(at.block)?, at.offset);
                let insert = match tr.is_literal(at.block) {
                    true => Inline::plain(citation.as_str()),
                    false => inline_ops::typed(&citation, &marks),
                };
                tr.replace(at.block, at.offset..at.offset, insert)?;
                // The list has the font of the text.
                let font = marks.into_iter().find(|mark| matches!(mark, Mark::Font(_)));
                let with_font = |mut content: Inline| {
                    if let Some(font) = &font {
                        let all = 0..content.text.len();
                        inline_ops::add_mark(&mut content, all, font.clone());
                    }
                    content
                };
                if let Some((content, (new_list, mut index, near))) = reference {
                    if new_list {
                        let title = with_font(Inline::plain(title));
                        let mut heading = tr.new_block(BlockKind::Heading(2), title);
                        heading.look = heading_look;
                        tr.insert_block(None, index, heading)?;
                        index += 1;
                    }
                    // It looks like its neighbor, or as APA wants it.
                    let hanging = crate::model::Look {
                        first_line: crate::model::FirstLine::Hanging,
                        ..Default::default()
                    };
                    let (kind, look) = near.unwrap_or((BlockKind::Paragraph, hanging));
                    let mut entry = tr.new_block(kind, with_font(content));
                    entry.look = look;
                    tr.insert_block(None, index, entry)?;
                }
                Ok(Selection::caret(TextPos {
                    block: at.block,
                    offset: at.offset + citation.len() + usize::from(stop),
                }))
            });
        self.after_change(false, window, cx);
    }

    /// Whether something is selected.
    pub fn has_selection(&self) -> bool {
        !self.state.selection.is_caret()
    }

    /// Pastes the clipboard as unformatted text.
    pub fn paste_plain(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.state.insert_plain_text(&text);
            self.after_change(false, window, cx);
        }
    }
}
