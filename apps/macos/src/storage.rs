use std::fmt;

use crate::document::{Document, Version};

#[derive(Debug)]
pub enum StoreError {
    /// The stored document is newer than the one being written.
    Conflict,
    Backend(anyhow::Error),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Conflict => f.write_str("the document was changed elsewhere"),
            Self::Backend(error) => write!(f, "{error:#}"),
        }
    }
}

impl std::error::Error for StoreError {}

pub type Result<T> = std::result::Result<T, StoreError>;

/// Owns the stored documents. The same contract as `DocumentStore` in
/// `packages/core/src/storage.ts`; `tests/store.rs` checks it.
pub trait DocumentStore {
    fn list(&self) -> Result<Vec<Document>>;
    fn get(&self, id: &str) -> Result<Option<Document>>;
    /// Writes the document, and the version if given, in one transaction.
    /// Fails with [`StoreError::Conflict`] unless the stored revision is
    /// `document.revision - 1`, where a missing document counts as 0.
    fn put(&self, document: &Document, version: Option<&Version>) -> Result<()>;
    /// Removes the document and its versions for good.
    fn purge(&self, id: &str) -> Result<()>;
    /// Newest first.
    fn versions(&self, document_id: &str) -> Result<Vec<Version>>;
    fn add_versions(&self, versions: &[Version]) -> Result<()>;
    fn delete_versions(&self, ids: &[String]) -> Result<()>;
    fn new_id(&self) -> Result<String>;
}
