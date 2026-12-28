use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::Result;
use serde::{Deserialize, Serialize};

fn on() -> bool {
    true
}

#[derive(Serialize, Deserialize)]
pub struct Settings {
    /// Ids of the linters the user switched on.
    #[serde(default)]
    pub linters: Vec<String>,
    /// Whether the list of documents is open.
    #[serde(default)]
    pub sidebar: bool,
    /// Whether the headings below that list are open.
    #[serde(default = "on")]
    pub outline: bool,
    /// Ids of the documents in the tabs, and of the one on screen.
    #[serde(default)]
    pub tabs: Vec<String>,
    #[serde(default)]
    pub open: Option<String>,
    #[serde(default = "on")]
    pub spelling: bool,
    /// Where the caret was in each document.
    #[serde(default)]
    places: BTreeMap<String, (usize, usize)>,
    /// The version whose changes the user was told of.
    #[serde(default)]
    version: Option<String>,
    /// Left, top, width and height of the window.
    #[serde(default)]
    pub window: Option<[f32; 4]>,
    #[serde(skip)]
    path: PathBuf,
}

impl Settings {
    pub fn load(path: PathBuf) -> Self {
        let stored = std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_else(|| serde_json::from_str("{}").expect("every setting has a default"));
        Self { path, ..stored }
    }

    pub fn toggle_linter(&mut self, id: &str) -> Result<()> {
        if self.linters.iter().any(|item| item == id) {
            self.linters.retain(|item| item != id);
        } else {
            self.linters.push(id.into());
        }
        self.write()
    }

    pub fn toggle_sidebar(&mut self) -> Result<()> {
        self.sidebar = !self.sidebar;
        self.write()
    }

    pub fn toggle_outline(&mut self) -> Result<()> {
        self.outline = !self.outline;
        self.write()
    }

    pub fn set_tabs(&mut self, tabs: &[String], open: &str) -> Result<()> {
        if self.tabs == tabs && self.open.as_deref() == Some(open) {
            return Ok(());
        }
        self.tabs = tabs.to_vec();
        self.open = Some(open.into());
        self.write()
    }

    pub fn toggle_spelling(&mut self) -> Result<()> {
        self.spelling = !self.spelling;
        self.write()
    }

    pub fn place(&self, id: &str) -> Option<(usize, usize)> {
        self.places.get(id).copied()
    }

    pub fn set_place(&mut self, id: &str, place: (usize, usize)) -> Result<()> {
        if self.places.insert(id.into(), place) == Some(place) {
            return Ok(());
        }
        self.write()
    }

    /// Remembers that `version` runs. Returns the one before, if it was
    /// another, which is empty where it was not remembered yet.
    pub fn update_to(&mut self, version: &str) -> Option<String> {
        if self.version.as_deref() == Some(version) {
            return None;
        }
        let before = self.version.replace(version.into());
        // It is told again if this fails, that is all.
        self.write().ok();
        Some(before.unwrap_or_default())
    }

    pub fn set_window(&mut self, window: [f32; 4]) -> Result<()> {
        self.window = Some(window);
        self.write()
    }

    fn write(&self) -> Result<()> {
        std::fs::write(&self.path, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }
}
