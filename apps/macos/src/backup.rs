//! The backup file shared with the web app (`packages/core/src/backup.ts`).

use anyhow::{Context as _, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::document::{Content, Document, Version};

const FORMAT: &str = "hurriyet-backup";

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub format: String,
    pub version: u32,
    pub exported_at: i64,
    pub documents: Vec<Document>,
    pub versions: Vec<Version>,
}

impl Backup {
    pub fn new(documents: Vec<Document>, versions: Vec<Version>, now: i64) -> Self {
        Self {
            format: FORMAT.into(),
            version: 1,
            exported_at: now,
            documents,
            versions,
        }
    }

    pub fn parse(raw: &str) -> Result<Self> {
        let backup: Self = serde_json::from_str(raw).context("damaged backup")?;
        ensure!(
            backup.format == FORMAT && backup.version == 1,
            "not a supported backup"
        );
        let empty = |content: &Content| content.html.is_none() && content.markdown.is_none();
        ensure!(
            !backup.documents.iter().any(|item| empty(&item.content))
                && !backup.versions.iter().any(|item| empty(&item.content)),
            "damaged backup"
        );
        Ok(backup)
    }
}
