//! The sheets of paper behind the text, and how an article is put together for
//! its readers: the cover, the title and the text.

use chrono::{DateTime, Datelike as _, Local, TimeZone as _};
use gpui::{App, Bounds, Entity, IntoElement, Pixels, Styled as _, canvas, fill, point, px, size};
use gpui_markdown_editor::MarkdownEditor;
use hurriyet::document::{Meta, plain_text};

use crate::look;

/// The sheet to write on: A4 at 96 dpi with margins of an inch.
pub const SHEET_WIDTH: Pixels = px(794.);
pub const SHEET_HEIGHT: Pixels = px(1123.);
pub const SHEET_MARGIN: Pixels = px(96.);
/// The part of the desk that shows between the sheets.
pub const SHEET_GAP: Pixels = px(12.);

const MONTHS: [&str; 12] = [
    "Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara",
];
const WORDS_PER_MINUTE: usize = 190;

/// "15 Ara", with the year if it is not the current one.
pub fn short_date(milliseconds: i64) -> String {
    Local
        .timestamp_millis_opt(milliseconds)
        .single()
        .map(|time| date_label(time, Local::now().year()))
        .unwrap_or_default()
}

fn date_label(time: DateTime<Local>, current_year: i32) -> String {
    let month = MONTHS[time.month0() as usize];
    match time.year() {
        year if year == current_year => format!("{} {month}", time.day()),
        year => format!("{} {month} {year}", time.day()),
    }
}

pub fn reading_time(words: usize) -> String {
    format!("{} dk okuma", words.div_ceil(WORDS_PER_MINUTE).max(1))
}

/// Draws the sheets behind the text of `editor`. They scroll with the text.
pub fn sheets(editor: Entity<MarkdownEditor>, cx: &App) -> impl IntoElement + use<> {
    let (paper, edge) = (look::page(), look::edge(cx));
    canvas(
        |_, _, _| {},
        // All layout is done by the time of painting, so this does not lag.
        move |area, _, window, cx| {
            let editor = editor.read(cx);
            let (scrolled, _) = editor.scroll_extent();
            let width = SHEET_WIDTH.min(area.size.width);
            let left = area.origin.x + (area.size.width - width) / 2.;
            for index in 0..editor.page_count() {
                let top = SHEET_GAP + (SHEET_HEIGHT + SHEET_GAP) * index as f32;
                let origin = point(left, area.origin.y + top - scrolled);
                let sheet = Bounds::new(origin, size(width, SHEET_HEIGHT));
                if sheet.intersects(&area) {
                    window.paint_quad(fill(sheet, edge));
                    window.paint_quad(fill(sheet.inset(px(1.)), paper));
                }
            }
        },
    )
    .absolute()
    .size_full()
}

/// Whether the text begins with a heading that repeats its title.
pub fn starts_with_title(title: &str, text: &str) -> bool {
    let title = title.trim();
    let first = plain_text(text.lines().next().unwrap_or_default());
    !title.is_empty() && text.starts_with('#') && first.trim().starts_with(title)
}

/// An article for reading, as Markdown: the cover and the title, with a quiet
/// line below it, in front of the text. A title in the text is not repeated.
pub fn article(cover: Option<&str>, title: &str, meta: &Meta, text: &str, date: i64) -> String {
    let mut out = String::new();
    if let Some(cover) = cover {
        out.push_str(&format!("![]({cover})\n\n"));
    }
    if !title.trim().is_empty() && !starts_with_title(title, text) {
        let authors: Vec<&str> = meta
            .get("authors")
            .and_then(|authors| authors.as_array())
            .into_iter()
            .flatten()
            .filter_map(|name| name.as_str())
            .collect();
        let words = plain_text(text).split_whitespace().count();
        let details = [authors.join(", "), short_date(date), reading_time(words)]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        // The title has the font the text begins with.
        let font = text
            .trim_start_matches(['#', ' '])
            .strip_prefix("<span style=\"font-family:")
            .and_then(|rest| rest.split_once('"'))
            .map(|(font, _)| font);
        let styled = |text: String| match font {
            Some(font) => format!("<span style=\"font-family:{font}\">{text}</span>"),
            None => text,
        };
        out.push_str(&format!(
            "# {}<!--text-align:center-->\n\n{}<!--text-align:center;font-size:9pt-->\n\n",
            styled(literal(title.trim())),
            styled(format!(
                "<span style=\"color:#8a8a8a\">{}</span>",
                literal(&details)
            )),
        ));
    }
    if starts_with_title(title, text) {
        // It is the title here, not one heading among others.
        out.push_str("# ");
        out.push_str(text.trim_start_matches('#').trim_start());
    } else {
        out.push_str(text);
    }
    out
}

/// Text that is not meant as Markdown.
fn literal(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if ch.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_short_in_the_current_year() {
        let day = Local.with_ymd_and_hms(2026, 12, 15, 12, 0, 0).unwrap();
        assert_eq!(date_label(day, 2026), "15 Ara");
        assert_eq!(date_label(day, 2027), "15 Ara 2026");
    }

    #[test]
    fn an_article_begins_with_its_title_once() {
        let meta = Meta::new();
        let out = article(Some("a.png"), "A *b*", &meta, "Metin.\n", 0);
        assert!(out.starts_with("![](a.png)\n\n# A \\*b\\*<!--text-align:center-->\n\n"));
        assert!(out.ends_with("-->\n\nMetin.\n"));
        let own = "## Baş - Ad\n\nMetin.\n";
        assert_eq!(article(None, "Baş", &meta, own, 0), &own[1..]);
        assert!(!starts_with_title("Baş", "Baş\n"));
    }

    #[test]
    fn reading_takes_at_least_a_minute() {
        assert_eq!(reading_time(0), "1 dk okuma");
        assert_eq!(reading_time(191), "2 dk okuma");
    }
}
