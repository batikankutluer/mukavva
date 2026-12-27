//! What the app does with documents, independent of where they are stored.
//! Follows the same rules as `packages/core/src/library.ts`.

use crate::backup::Backup;
use crate::document::{Content, DEFAULT_TITLE, Document, Meta, Version, now};
use crate::storage::{DocumentStore, Result, StoreError};

pub struct VersionPolicy {
    /// Shortest time between two automatic versions, in milliseconds.
    pub interval: i64,
    /// Versions kept per document.
    pub keep: usize,
}

impl Default for VersionPolicy {
    fn default() -> Self {
        Self {
            interval: 2 * 60 * 1000,
            keep: 200,
        }
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct ImportResult {
    pub added: usize,
    pub updated: usize,
    pub unchanged: usize,
}

pub struct DocumentLibrary {
    store: Box<dyn DocumentStore>,
    policy: VersionPolicy,
    now: fn() -> i64,
}

impl DocumentLibrary {
    pub fn new(store: impl DocumentStore + 'static) -> Self {
        Self::with_policy(store, VersionPolicy::default(), now)
    }

    pub fn with_policy(
        store: impl DocumentStore + 'static,
        policy: VersionPolicy,
        now: fn() -> i64,
    ) -> Self {
        Self {
            store: Box::new(store),
            policy,
            now,
        }
    }

    pub fn list(&self) -> Result<Vec<Document>> {
        self.sorted(|document| document.deleted_at.is_none())
    }

    pub fn trash(&self) -> Result<Vec<Document>> {
        self.sorted(|document| document.deleted_at.is_some())
    }

    fn sorted(&self, keep: impl Fn(&Document) -> bool) -> Result<Vec<Document>> {
        let mut documents = self.store.list()?;
        documents.retain(keep);
        documents.sort_by_key(|document| std::cmp::Reverse(document.updated_at));
        Ok(documents)
    }

    pub fn open(&self, id: &str) -> Result<Option<Document>> {
        let document = self.store.get(id)?;
        Ok(document.filter(|document| document.deleted_at.is_none()))
    }

    /// The document edited last, or a new one.
    pub fn open_last(&self) -> Result<Document> {
        match self.list()?.into_iter().next() {
            Some(document) => Ok(document),
            None => self.create(DEFAULT_TITLE, Content::markdown(""), Meta::new()),
        }
    }

    pub fn create(&self, title: &str, content: Content, meta: Meta) -> Result<Document> {
        let now = (self.now)();
        let document = Document {
            id: self.store.new_id()?,
            title: title.into(),
            content,
            meta,
            revision: 1,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        let version = self.version_of(&document, now)?;
        self.store.put(&document, Some(&version))?;
        Ok(document)
    }

    fn version_of(&self, document: &Document, saved_at: i64) -> Result<Version> {
        Ok(Version {
            id: self.store.new_id()?,
            document_id: document.id.clone(),
            title: document.title.clone(),
            content: document.content.clone(),
            meta: document.meta.clone(),
            saved_at,
        })
    }

    /// Saves `edited`, which started from the stored revision, and adds a
    /// version when one is due. If the document was changed elsewhere, the
    /// text is saved as a separate copy instead.
    pub fn save(&self, edited: &Document, force_version: bool) -> Result<Document> {
        let now = (self.now)();
        let mut next = edited.clone();
        next.revision += 1;
        next.updated_at = now;
        if let Some(stored) = self.store.get(&edited.id)?
            && stored.revision == edited.revision
        {
            if stored.title == next.title
                && stored.content == next.content
                && stored.meta == next.meta
            {
                next.updated_at = stored.updated_at;
            }
            self.keep_formatting(&stored, &next)?;
        }
        let versions = self.store.versions(&edited.id)?;
        let version = match versions.first() {
            Some(last) if next.same_text(&last.title, &last.content) => None,
            Some(last) if !force_version && now - last.saved_at < self.policy.interval => None,
            _ => Some(self.version_of(&next, now)?),
        };
        match self.store.put(&next, version.as_ref()) {
            Err(StoreError::Conflict) => {
                let title = format!("{} (çakışan kopya)", next.title);
                return self.create(&title, next.content, next.meta);
            }
            result => result?,
        }
        if version.is_some() {
            let old: Vec<_> = versions
                .into_iter()
                .skip(self.policy.keep - 1)
                .map(|version| version.id)
                .collect();
            if !old.is_empty() {
                self.store.delete_versions(&old)?;
            }
        }
        Ok(next)
    }

    /// Editing drops the HTML, so its last state has to be in the history.
    fn keep_formatting(&self, stored: &Document, next: &Document) -> Result<()> {
        if stored.content.html.is_none() || next.content.html.is_some() {
            return Ok(());
        }
        let known = self.store.versions(&stored.id)?.iter().any(|version| {
            version.title == stored.title && version.content.html == stored.content.html
        });
        if !known {
            let version = self.version_of(stored, stored.updated_at)?;
            self.store.add_versions(&[version])?;
        }
        Ok(())
    }

    pub fn versions(&self, id: &str) -> Result<Vec<Version>> {
        self.store.versions(id)
    }

    pub fn move_to_trash(&self, id: &str) -> Result<()> {
        self.set_deleted(id, Some((self.now)()))
    }

    pub fn restore_from_trash(&self, id: &str) -> Result<()> {
        self.set_deleted(id, None)
    }

    fn set_deleted(&self, id: &str, deleted_at: Option<i64>) -> Result<()> {
        let Some(mut document) = self.store.get(id)? else {
            return Ok(());
        };
        document.deleted_at = deleted_at;
        document.revision += 1;
        self.store.put(&document, None)
    }

    /// Deletes a document for good, unless it was taken out of the trash meanwhile.
    pub fn purge(&self, id: &str) -> Result<()> {
        if self.open(id)?.is_some() {
            return Ok(());
        }
        self.store.purge(id)
    }

    pub fn export_backup(&self) -> Result<Backup> {
        let documents = self.store.list()?;
        let mut versions = Vec::new();
        for document in &documents {
            versions.extend(self.store.versions(&document.id)?);
        }
        Ok(Backup::new(documents, versions, (self.now)()))
    }

    /// Merges a backup. The newer text wins and the other one becomes a version.
    /// What is already here stays in or out of the trash.
    pub fn import_backup(&self, backup: Backup) -> Result<ImportResult> {
        let mut result = ImportResult::default();
        for mut incoming in backup.documents {
            match self.store.get(&incoming.id)? {
                None => {
                    incoming.revision = 1;
                    self.store.put(&incoming, None)?;
                    result.added += 1;
                }
                Some(stored)
                    if stored.same_text(&incoming.title, &incoming.content)
                        && !(incoming.updated_at > stored.updated_at
                            && incoming.content.html.is_some()
                            && stored.content.html.is_none()) =>
                {
                    result.unchanged += 1;
                }
                Some(stored) if incoming.updated_at > stored.updated_at => {
                    incoming.revision = stored.revision + 1;
                    incoming.deleted_at = stored.deleted_at;
                    let version = self.version_of(&stored, stored.updated_at)?;
                    self.store.put(&incoming, Some(&version))?;
                    result.updated += 1;
                }
                Some(_) => {
                    let version = self.version_of(&incoming, incoming.updated_at)?;
                    self.store.add_versions(&[version])?;
                    result.unchanged += 1;
                }
            }
        }
        self.store.add_versions(&backup.versions)?;
        Ok(result)
    }
}
