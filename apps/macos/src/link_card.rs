//! Reads what a web page says about itself: its title, description, picture
//! and icon, for the card of a link.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash as _, Hasher as _};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use gpui_markdown_editor::LinkPreview;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

const PAGE_LIMIT: &str = "3000000";
const PICTURE_LIMIT: &str = "8000000";
/// Longest sides in pixels, twice the size on screen.
const ICON_SIZE: u32 = 64;
const PICTURE_SIZE: u32 = 720;

/// The name and the icon of a site hardly ever change, its pages do.
const SITE_AGE: Duration = Duration::from_secs(90 * 24 * 60 * 60);
const PAGE_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// How many files each folder of the cache keeps.
const KEPT: usize = 300;

/// What all pages of a site share.
#[derive(Clone, Serialize, Deserialize)]
struct Site {
    name: String,
    icon: Option<PathBuf>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Page {
    title: String,
    description: String,
    image: Option<PathBuf>,
    /// The host after all redirections, which names the site.
    host: String,
}

struct Cache(PathBuf);

impl Cache {
    fn new(images: &Path) -> Self {
        Self(images.join("links"))
    }

    /// The file for `key`; the same key always has the same one.
    fn path(&self, folder: &str, key: &str, extension: &str) -> PathBuf {
        let mut hasher = DefaultHasher::new();
        key.hash(&mut hasher);
        let name = format!("{:016x}.{extension}", hasher.finish());
        self.0.join(folder).join(name)
    }

    /// The entry for `key` and whether it is younger than `age`.
    fn get<T: DeserializeOwned>(
        &self,
        folder: &str,
        key: &str,
        age: Duration,
    ) -> Option<(T, bool)> {
        let path = self.path(folder, key, "json");
        let entry = serde_json::from_slice(&std::fs::read(&path).ok()?).ok()?;
        let written = std::fs::metadata(&path).ok()?.modified().ok()?;
        let fresh = written.elapsed().is_ok_and(|passed| passed < age);
        Some((entry, fresh))
    }

    fn put(&self, folder: &str, key: &str, entry: &impl Serialize) {
        // Without the cache the page is loaded again, that is all.
        let path = self.path(folder, key, "json");
        self.prepare(folder);
        if let Ok(json) = serde_json::to_vec(entry) {
            std::fs::write(path, json).ok();
        }
    }

    /// Makes `folder` and removes its oldest files if there are many.
    fn prepare(&self, folder: &str) {
        let folder = self.0.join(folder);
        std::fs::create_dir_all(&folder).ok();
        let mut files: Vec<_> = std::fs::read_dir(&folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|file| Some((file.metadata().ok()?.modified().ok()?, file.path())))
            .collect();
        files.sort();
        for (_, path) in files.iter().take(files.len().saturating_sub(KEPT)) {
            std::fs::remove_file(path).ok();
        }
    }

    /// The preview of `url`, and whether all of it is fresh.
    fn preview(&self, url: &str) -> Option<(LinkPreview, bool)> {
        let (page, page_fresh) = self.get::<Page>("pages", url, PAGE_AGE)?;
        let site = self.get::<Site>("sites", &page.host, SITE_AGE);
        let fresh = page_fresh && site.as_ref().is_some_and(|(_, fresh)| *fresh);
        Some((preview(page, site.map(|(site, _)| site)), fresh))
    }
}

fn preview(page: Page, site: Option<Site>) -> LinkPreview {
    // The files can be gone although the entry is there.
    let there = |path: Option<PathBuf>| path.filter(|path| path.exists());
    let (name, icon) = match site {
        Some(site) => (site.name, site.icon),
        None => (page.host, None),
    };
    LinkPreview {
        title: page.title.into(),
        description: page.description.into(),
        site: name.into(),
        icon: there(icon),
        image: there(page.image),
    }
}

/// The preview from the cache, if it is there and not too old.
pub fn cached(url: &str, images: &Path) -> Option<LinkPreview> {
    Cache::new(images)
        .preview(url)
        .and_then(|(preview, fresh)| fresh.then_some(preview))
}

/// Loads what is missing or too old; blocks until it is there. Without a
/// connection an old preview is better than none.
pub fn load(url: &str, images: &Path) -> Option<LinkPreview> {
    let cache = Cache::new(images);
    fetch(url, &cache).or_else(|| cache.preview(url).map(|(preview, _)| preview))
}

fn fetch(url: &str, cache: &Cache) -> Option<LinkPreview> {
    cache.prepare("pages");
    let file = cache.path("pages", url, "html");
    let address = download(url, &file, PAGE_LIMIT)?;
    let html = String::from_utf8_lossy(&std::fs::read(&file).ok()?).into_owned();
    std::fs::remove_file(&file).ok();
    let found = read_page(&html);
    let picture = |source: &str, folder: &str, key: Option<&str>, size: u32| {
        let source = resolve(&address, source)?;
        cache.prepare(folder);
        let path = cache.path(folder, key.unwrap_or(&source), "png");
        fetch_picture(&source, &path, size)
    };
    let host = host(&address).to_string();
    let page = Page {
        title: found.title?,
        description: found.description.unwrap_or_default(),
        // Another picture has another address.
        image: found.image.and_then(
            |image| match picture(&image, "images", None, PICTURE_SIZE) {
                Some(path) => Some(path),
                None => cache.get::<Page>("pages", url, PAGE_AGE)?.0.image,
            },
        ),
        host: host.clone(),
    };
    let site = match cache.get::<Site>("sites", &host, SITE_AGE) {
        Some((site, true)) => site,
        old => {
            let old = old.map(|(site, _)| site);
            let source = found.icon.unwrap_or_else(|| "/favicon.ico".into());
            // An old icon would keep the new one from being loaded.
            let path = cache.path("sites", &host, "png");
            let kept = path.with_extension("old");
            std::fs::rename(&path, &kept).ok();
            let icon = picture(&source, "sites", Some(&host), ICON_SIZE).or_else(|| {
                std::fs::rename(&kept, &path).ok()?;
                Some(path)
            });
            std::fs::remove_file(&kept).ok();
            let name = found.site.filter(|name| !name.is_empty());
            let site = Site {
                name: name
                    .or(old.map(|site| site.name))
                    .unwrap_or_else(|| host.clone()),
                icon,
            };
            cache.put("sites", &host, &site);
            site
        }
    };
    cache.put("pages", url, &page);
    Some(preview(page, Some(site)))
}

/// Saves `url` to `path` and returns the address it was found at in the end.
fn download(url: &str, path: &Path, limit: &str) -> Option<String> {
    let output = Command::new("/usr/bin/curl")
        .args(["--silent", "--fail", "--location", "--max-redirs", "5"])
        .args(["--proto", "=http,https", "--proto-redir", "=http,https"])
        .args(["--max-time", "10", "--max-filesize", limit])
        .args(["--user-agent", "Mozilla/5.0 (Macintosh) Mukavva"])
        .args(["--write-out", "%{url_effective}", "--output"])
        .arg(path)
        .args(["--url", url])
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Downloads a picture to the PNG file `target`, whatever its format, unless
/// it is there already.
fn fetch_picture(url: &str, target: &Path, size: u32) -> Option<PathBuf> {
    if target.exists() {
        return Some(target.into());
    }
    let raw = target.with_extension("raw");
    if download(url, &raw, PICTURE_LIMIT).is_none() {
        // What arrived of it.
        std::fs::remove_file(&raw).ok();
        return None;
    }
    let done = Command::new("/usr/bin/sips")
        .args(["-s", "format", "png", "-Z", &size.to_string()])
        .arg(&raw)
        .arg("--out")
        .arg(target)
        .output()
        .is_ok_and(|output| output.status.success());
    std::fs::remove_file(&raw).ok();
    (done && target.exists()).then(|| target.into())
}

#[derive(Debug, Default, PartialEq)]
struct Found {
    title: Option<String>,
    description: Option<String>,
    site: Option<String>,
    image: Option<String>,
    icon: Option<String>,
}

fn read_page(html: &str) -> Found {
    let mut found = Found::default();
    let mut plain_title = None;
    let mut plain_description = None;
    let mut icon_rank = 0;
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        rest = &rest[start + 1..];
        let Some(end) = rest.find('>') else { break };
        let (tag, behind) = (&rest[..end], &rest[end + 1..]);
        let name = tag
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let value = |key: &str| attribute(tag, key).filter(|value| !value.is_empty());
        match name.as_str() {
            "body" => break,
            "title" if plain_title.is_none() => {
                plain_title = behind.split('<').next().map(clean);
            }
            "meta" => {
                let key = value("property").or_else(|| value("name"));
                let slot = match key.unwrap_or_default().to_ascii_lowercase().as_str() {
                    "og:title" => &mut found.title,
                    "og:description" => &mut found.description,
                    "og:site_name" => &mut found.site,
                    "og:image" | "twitter:image" => &mut found.image,
                    "description" => &mut plain_description,
                    _ => continue,
                };
                if slot.is_none() {
                    *slot = value("content");
                }
            }
            "link" => {
                let rel = value("rel").unwrap_or_default().to_ascii_lowercase();
                let rank = match rel.as_str() {
                    "apple-touch-icon" | "apple-touch-icon-precomposed" => 3,
                    "icon" | "shortcut icon" => 2,
                    _ => 0,
                };
                // Vector icons cannot be converted.
                let href = value("href").filter(|href| !href.contains(".svg"));
                if rank > icon_rank && href.is_some() {
                    icon_rank = rank;
                    found.icon = href;
                }
            }
            _ => {}
        }
        rest = behind;
    }
    found.title = found
        .title
        .or(plain_title)
        .filter(|title| !title.is_empty());
    found.description = found.description.or(plain_description);
    // Some sites end their name with a separator.
    found.site = found
        .site
        .map(|site| site.trim_end_matches(['|', '-', '–', ' ']).to_string());
    found
}

/// The value of an attribute, in any quotes or none.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(at) = lower[from..].find(name) {
        let at = from + at;
        from = at + name.len();
        let starts = tag[..at].ends_with(|c: char| c.is_whitespace() || c == '"' || c == '\'');
        let Some(value) = tag[from..].trim_start().strip_prefix('=') else {
            continue;
        };
        if !starts {
            continue;
        }
        let value = value.trim_start();
        let value = match value.chars().next()? {
            quote @ ('"' | '\'') => value[1..].split(quote).next()?,
            _ => value.split_whitespace().next()?,
        };
        return Some(clean(value));
    }
    None
}

/// Decodes character references and joins the lines.
fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let known = rest.find(';').filter(|end| *end < 10).and_then(|end| {
            let name = &rest[1..end];
            let ch = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                _ => {
                    let code = name.strip_prefix('#')?;
                    let code = match code.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16),
                        None => code.parse(),
                    };
                    char::from_u32(code.ok()?)?
                }
            };
            Some((ch, end + 1))
        });
        let (ch, len) = known.unwrap_or(('&', 1));
        out.push(ch);
        rest = &rest[len..];
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.strip_prefix("www.").unwrap_or(host)
}

/// The full address of `target` on the page at `base`.
fn resolve(base: &str, target: &str) -> Option<String> {
    if target.starts_with("https://") || target.starts_with("http://") {
        return Some(target.into());
    }
    let (scheme, rest) = base.split_once("://")?;
    if let Some(rest) = target.strip_prefix("//") {
        return Some(format!("{scheme}://{rest}"));
    }
    // `data:` and the like.
    if target.split('/').next()?.contains(':') {
        return None;
    }
    let rest = rest.split(['?', '#']).next()?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    if target.starts_with('/') {
        return Some(format!("{scheme}://{host}{target}"));
    }
    let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
    let slash = if folder.is_empty() { "" } else { "/" };
    Some(format!("{scheme}://{host}/{folder}{slash}{target}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_a_page_says_about_itself() {
        let found = read_page(
            "<head><title>Yedek</title><meta content='A &amp; B&#8217;nin' property=\"og:title\">\
             <meta name=description content=\"Kısa\n açıklama\"><meta property=\"og:site_name\" content=\"Site |\">\
             <link rel=\"icon\" href=\"/i.svg\"><link href=\"/i.png\" rel=\"icon\"><link rel=\"apple-touch-icon\" href=\"/a.png\">\
             <meta property=\"og:image\" content=\"https://a.b/c.jpg\"></head><body><title>Hayır</title>",
        );
        assert_eq!(found.title.as_deref(), Some("A & B’nin"));
        assert_eq!(found.description.as_deref(), Some("Kısa açıklama"));
        assert_eq!(found.site.as_deref(), Some("Site"));
        assert_eq!(found.icon.as_deref(), Some("/a.png"));
        assert_eq!(found.image.as_deref(), Some("https://a.b/c.jpg"));
        assert_eq!(read_page("<title>x</title>").title.as_deref(), Some("x"));
    }

    #[test]
    fn pages_share_their_site_and_get_old_sooner() {
        let folder = tempfile::tempdir().unwrap();
        let cache = Cache::new(folder.path());
        let page = |title: &str| Page {
            title: title.into(),
            description: String::new(),
            image: Some("/yok.png".into()),
            host: "a.b".into(),
        };
        cache.put("pages", "https://a.b/1", &page("Bir"));
        assert!(cached("https://a.b/1", folder.path()).is_none(), "no site");
        let site = Site {
            name: "Site".into(),
            icon: None,
        };
        cache.put("sites", "a.b", &site);
        cache.put("pages", "https://a.b/2", &page("İki"));
        for (url, title) in [("https://a.b/1", "Bir"), ("https://a.b/2", "İki")] {
            let found = cached(url, folder.path()).unwrap();
            assert_eq!((found.title.as_ref(), found.site.as_ref()), (title, "Site"));
            assert_eq!(found.image, None);
        }
        let age = |folder: &str, key: &str, days: u64| {
            let file = std::fs::File::options()
                .write(true)
                .open(cache.path(folder, key, "json"))
                .unwrap();
            let time = std::time::SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60);
            file.set_modified(time).unwrap();
        };
        age("sites", "a.b", 30);
        assert!(cached("https://a.b/1", folder.path()).is_some());
        age("pages", "https://a.b/1", 30);
        assert!(cached("https://a.b/1", folder.path()).is_none());
        // Old, but still there for when the page cannot be loaded.
        assert!(!cache.preview("https://a.b/1").unwrap().1);
    }

    #[test]
    fn resolves_addresses() {
        let base = "https://www.a.b/c/d?e=/f";
        assert_eq!(resolve(base, "/i.png").unwrap(), "https://www.a.b/i.png");
        assert_eq!(resolve(base, "i.png").unwrap(), "https://www.a.b/c/i.png");
        assert_eq!(resolve(base, "//x.y/i").unwrap(), "https://x.y/i");
        assert_eq!(resolve(base, "data:image/png;base64,/"), None);
        assert_eq!(host(base), "a.b");
    }
}
