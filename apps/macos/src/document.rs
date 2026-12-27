//! The document model. Mirrors `packages/core/src/document.ts`.

use std::time::{SystemTime, UNIX_EPOCH};

use pulldown_cmark::{Event, Options, Parser, TagEnd};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub type Meta = Map<String, Value>;

pub const DEFAULT_TITLE: &str = "Adsız doküman";

/// `html` keeps all formatting; this app edits `markdown` and drops `html`
/// once the text changes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Content {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub html: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub markdown: Option<String>,
}

impl Content {
    pub fn markdown(text: impl Into<String>) -> Self {
        Self {
            html: None,
            markdown: Some(text.into()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub id: String,
    pub title: String,
    pub content: Content,
    pub meta: Meta,
    pub revision: i64,
    pub created_at: i64,
    pub updated_at: i64,
    pub deleted_at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub id: String,
    pub document_id: String,
    pub title: String,
    pub content: Content,
    pub meta: Meta,
    pub saved_at: i64,
}

impl Document {
    pub fn same_text(&self, title: &str, content: &Content) -> bool {
        if self.title != title {
            return false;
        }
        match (&self.content.html, &content.html) {
            (Some(a), Some(b)) => a == b,
            _ => self.content.markdown.is_some() && self.content.markdown == content.markdown,
        }
    }
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_millis() as i64)
}

/// The words of a Markdown text, without its marks, addresses and images.
pub fn plain_text(markdown: &str) -> String {
    // Smart punctuation and math would change or hide what the user typed.
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES;
    let mut plain = String::new();
    for event in Parser::new_ext(markdown, options) {
        match event {
            Event::Text(text) | Event::Code(text) => plain.push_str(&text),
            Event::SoftBreak | Event::HardBreak => plain.push(' '),
            Event::End(TagEnd::TableCell) => plain.push(' '),
            Event::End(TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::Item) => plain.push('\n'),
            _ => {}
        }
    }
    plain
}

/// The beginning of the text in one line, for lists.
pub fn excerpt(markdown: &str) -> String {
    const LENGTH: usize = 120;
    let plain = plain_text(markdown);
    let mut words = plain.split_whitespace();
    let mut line = String::new();
    while line.len() < LENGTH
        && let Some(word) = words.next()
    {
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    line
}

/// Text as it is compared in a search, in Turkish lower case.
pub fn search_text(text: &str) -> String {
    text.replace('İ', "i").replace('I', "ı").to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::{excerpt, plain_text, search_text};

    #[test]
    fn excerpt_is_one_short_line() {
        assert_eq!(
            excerpt("## Giriş\n\nHür **irade**\nve"),
            "Giriş Hür irade ve"
        );
        assert!(excerpt(&"kelime ".repeat(500)).len() < 140);
    }

    #[test]
    fn search_follows_turkish_letters() {
        assert_eq!(search_text("İKTİSAT ve ISLAHAT"), "iktisat ve ıslahat");
    }

    #[test]
    fn plain_text_drops_marks_and_images() {
        let text = "önce **serbest** _piyasa_ [yazı](https://a.b)\nve ![harita](data:image/png;base64,QUJD)";
        assert_eq!(plain_text(text), "önce serbest piyasa yazı ve harita\n");
    }

    #[test]
    fn plain_text_keeps_apostrophes_and_math() {
        let text = "Ankara'nın geliri $Y_d$";
        assert_eq!(plain_text(text), "Ankara'nın geliri $Y_d$\n");
    }
}
