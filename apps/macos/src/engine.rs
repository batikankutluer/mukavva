//! Runs the TypeScript in `packages/core` inside the app, so that linters and
//! the article format behave exactly as on the web.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context as _, Result, anyhow};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use rquickjs::{CatchResultExt as _, Context, Function, Runtime};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::document::Meta;

const CORE: &str = include_str!("../core/dist/core.js");

#[derive(Clone, Debug, Deserialize)]
pub struct LinterInfo {
    pub id: String,
    pub name: String,
    pub hint: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct LintIssue {
    pub rule: String,
    pub severity: String,
    pub message: String,
    pub excerpt: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArticleImage {
    pub file_name: String,
    pub data_url: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Article {
    pub file_name: String,
    pub text: String,
    pub images: Vec<ArticleImage>,
}

impl Article {
    /// Writes the article, and its images into a folder named after the file.
    pub fn write(&self, path: &Path) -> Result<()> {
        let stem = path.file_stem().context("no file name")?.to_string_lossy();
        // These characters have a meaning in links.
        let stem = stem.replace(['#', '%', '?', '&', '<', '>', '\\', '"'], "-");
        let folder = format!("{stem}-gorseller");
        let mut text = self.text.clone();
        for image in &self.images {
            let name = Path::new(&image.file_name)
                .file_name()
                .context("no image name")?
                .to_string_lossy();
            let (_, data) = image.data_url.split_once(',').context("damaged image")?;
            let target = path.with_file_name(&folder);
            std::fs::create_dir_all(&target)?;
            std::fs::write(target.join(&*name), STANDARD.decode(data)?)?;
            // The address ends at a bracket or before a title.
            for end in [")", " "] {
                text = text.replace(
                    &format!("(/images/{}{end}", image.file_name),
                    &format!("(<{folder}/{name}>{end}"),
                );
            }
            text = text.replace(
                &format!("cover: \"/images/{}\"", image.file_name),
                &format!("cover: \"{folder}/{name}\""),
            );
        }
        std::fs::write(path, text)?;
        Ok(())
    }
}

/// A source as the form for a citation asks for it.
#[derive(Debug, Serialize)]
pub struct Source {
    pub kind: String,
    /// The author is an institution.
    pub group: bool,
    pub fields: BTreeMap<String, String>,
}

#[derive(Debug, Default, Serialize)]
pub struct CitationStyle {
    pub pages: String,
    /// The author is part of the sentence.
    pub narrative: bool,
}

#[derive(Debug, Default, Deserialize)]
pub struct CitedSource {
    /// Empty as long as the source has no author or title.
    pub citation: String,
    pub reference: String,
    /// The index of the present reference it belongs in front of.
    pub position: usize,
    pub known: bool,
    pub missing: Vec<String>,
    pub hint: String,
}

/// A reference of the document.
#[derive(Debug, Deserialize)]
pub struct KnownSource {
    pub text: String,
    pub citation: String,
}

#[derive(Debug, Deserialize)]
pub struct ImportedArticle {
    pub title: String,
    pub markdown: String,
    pub meta: Meta,
}

/// Interprets the text of a document: checks it and converts articles.
pub trait TextEngine {
    fn linters(&self) -> Result<Vec<LinterInfo>>;
    fn lint(&self, linter: &str, markdown: &str, meta: &Meta) -> Result<Vec<LintIssue>>;
    fn to_article(&self, title: &str, markdown: &str, meta: &Meta, date: &str) -> Result<Article>;
    fn parse_article(&self, raw: &str, title: &str) -> Result<ImportedArticle>;
    fn cite(
        &self,
        source: &Source,
        style: &CitationStyle,
        present: &[String],
    ) -> Result<CitedSource>;
    /// The citation for each of the present references.
    fn cite_present(&self, present: &[String], style: &CitationStyle) -> Result<Vec<KnownSource>>;
}

pub struct JsEngine {
    context: Context,
}

impl JsEngine {
    pub fn new() -> Result<Self> {
        let context = Context::full(&Runtime::new()?)?;
        context.with(|ctx| {
            ctx.eval::<(), _>(CORE)
                .catch(&ctx)
                .map_err(|error| anyhow!("{error}"))
        })?;
        Ok(Self { context })
    }

    fn call<T: DeserializeOwned>(&self, name: &str, args: Value) -> Result<T> {
        let json: String = self.context.with(|ctx| {
            let call: Function = ctx.globals().get("callCore")?;
            call.call((name, args.to_string()))
                .catch(&ctx)
                .map_err(|error| anyhow!("{name}: {error}"))
        })?;
        serde_json::from_str(&json).with_context(|| format!("unexpected result of {name}"))
    }
}

/// The text without the data of embedded images, which takes long to search.
fn without_images(markdown: &str) -> String {
    let mut out = String::with_capacity(markdown.len().min(1 << 16));
    let mut rest = markdown;
    while let Some(start) = rest.find("](data:image/") {
        out.push_str(&rest[..start + 2]);
        rest = &rest[start + 2..];
        rest = &rest[rest.find([')', ' ', '\n']).unwrap_or(rest.len())..];
    }
    out.push_str(rest);
    out
}

/// Runs linters on a thread of its own choice: an engine cannot be shared.
pub fn lint_with(linters: &[String], markdown: &str, meta: &Meta) -> Result<Vec<Vec<LintIssue>>> {
    let engine = JsEngine::new()?;
    linters
        .iter()
        .map(|linter| engine.lint(linter, markdown, meta))
        .collect()
}

impl TextEngine for JsEngine {
    fn linters(&self) -> Result<Vec<LinterInfo>> {
        self.call("linters", json!([]))
    }

    fn lint(&self, linter: &str, markdown: &str, meta: &Meta) -> Result<Vec<LintIssue>> {
        self.call("lint", json!([linter, without_images(markdown), meta]))
    }

    fn to_article(&self, title: &str, markdown: &str, meta: &Meta, date: &str) -> Result<Article> {
        self.call("toArticle", json!([title, markdown, meta, date]))
    }

    fn parse_article(&self, raw: &str, title: &str) -> Result<ImportedArticle> {
        self.call("fromArticle", json!([raw, title]))
    }

    fn cite(
        &self,
        source: &Source,
        style: &CitationStyle,
        present: &[String],
    ) -> Result<CitedSource> {
        self.call("citeSource", json!([source, style, present]))
    }

    fn cite_present(&self, present: &[String], style: &CitationStyle) -> Result<Vec<KnownSource>> {
        self.call("citeReferences", json!([present, style]))
    }
}
