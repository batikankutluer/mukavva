use std::path::Path;

use rusqlite::{Connection, OptionalExtension as _, Row, params};
use serde_json::Value;

use crate::document::{Content, Document, Meta, Version};
use crate::storage::{DocumentStore, Result, StoreError};

/// One entry per schema version. Only ever append.
const MIGRATIONS: &[&str] = &["
    CREATE TABLE documents (
        id TEXT PRIMARY KEY,
        title TEXT NOT NULL,
        html TEXT,
        markdown TEXT,
        meta TEXT NOT NULL,
        revision INTEGER NOT NULL,
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL,
        deleted_at INTEGER
    ) STRICT;
    CREATE TABLE versions (
        id TEXT PRIMARY KEY,
        document_id TEXT NOT NULL,
        title TEXT NOT NULL,
        html TEXT,
        markdown TEXT,
        meta TEXT NOT NULL,
        saved_at INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX versions_by_document ON versions (document_id, saved_at DESC);
"];

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Backend(error.into())
    }
}

pub struct SqliteStore {
    connection: Connection,
}

impl SqliteStore {
    pub fn open(path: &Path) -> Result<Self> {
        Self::prepare(Connection::open(path)?)
    }

    pub fn in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(connection: Connection) -> Result<Self> {
        connection.busy_timeout(std::time::Duration::from_secs(5))?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        // Written text survives a power cut, not only a crash of the app.
        connection.pragma_update(None, "synchronous", "FULL")?;
        connection.pragma_update(None, "fullfsync", true)?;

        let tx = connection.unchecked_transaction()?;
        let version: u32 = tx.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        let latest = MIGRATIONS.len() as u32;
        if version > latest {
            return Err(StoreError::Backend(anyhow::anyhow!(
                "the database was written by a newer version of the app"
            )));
        }
        for migration in &MIGRATIONS[version as usize..] {
            tx.execute_batch(migration)?;
        }
        tx.pragma_update(None, "user_version", latest)?;
        tx.commit()?;
        Ok(Self { connection })
    }
}

fn read_meta(row: &Row<'_>) -> rusqlite::Result<Meta> {
    match row.get("meta")? {
        Value::Object(meta) => Ok(meta),
        _ => Ok(Meta::new()),
    }
}

fn read_content(row: &Row<'_>) -> rusqlite::Result<Content> {
    Ok(Content {
        html: row.get("html")?,
        markdown: row.get("markdown")?,
    })
}

fn read_document(row: &Row<'_>) -> rusqlite::Result<Document> {
    Ok(Document {
        id: row.get("id")?,
        title: row.get("title")?,
        content: read_content(row)?,
        meta: read_meta(row)?,
        revision: row.get("revision")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
        deleted_at: row.get("deleted_at")?,
    })
}

fn read_version(row: &Row<'_>) -> rusqlite::Result<Version> {
    Ok(Version {
        id: row.get("id")?,
        document_id: row.get("document_id")?,
        title: row.get("title")?,
        content: read_content(row)?,
        meta: read_meta(row)?,
        saved_at: row.get("saved_at")?,
    })
}

fn write_version(connection: &Connection, version: &Version) -> Result<()> {
    connection.execute(
        "INSERT OR REPLACE INTO versions (id, document_id, title, html, markdown, meta, saved_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            version.id,
            version.document_id,
            version.title,
            version.content.html,
            version.content.markdown,
            Value::Object(version.meta.clone()),
            version.saved_at,
        ],
    )?;
    Ok(())
}

impl DocumentStore for SqliteStore {
    fn list(&self) -> Result<Vec<Document>> {
        let mut query = self.connection.prepare_cached("SELECT * FROM documents")?;
        let rows = query.query_map([], read_document)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn get(&self, id: &str) -> Result<Option<Document>> {
        let mut query = self
            .connection
            .prepare_cached("SELECT * FROM documents WHERE id = ?1")?;
        Ok(query.query_row([id], read_document).optional()?)
    }

    fn put(&self, document: &Document, version: Option<&Version>) -> Result<()> {
        let tx = self.connection.unchecked_transaction()?;
        let changed = tx.execute(
            if document.revision == 1 {
                "INSERT INTO documents
                    (id, title, html, markdown, meta, revision, created_at, updated_at, deleted_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT (id) DO NOTHING"
            } else {
                "UPDATE documents SET
                    title = ?2, html = ?3, markdown = ?4, meta = ?5, revision = ?6,
                    created_at = ?7, updated_at = ?8, deleted_at = ?9
                 WHERE id = ?1 AND revision = ?6 - 1"
            },
            params![
                document.id,
                document.title,
                document.content.html,
                document.content.markdown,
                Value::Object(document.meta.clone()),
                document.revision,
                document.created_at,
                document.updated_at,
                document.deleted_at,
            ],
        )?;
        if changed == 0 {
            return Err(StoreError::Conflict);
        }
        if let Some(version) = version {
            write_version(&tx, version)?;
        }
        Ok(tx.commit()?)
    }

    fn purge(&self, id: &str) -> Result<()> {
        let tx = self.connection.unchecked_transaction()?;
        tx.execute("DELETE FROM documents WHERE id = ?1", [id])?;
        tx.execute("DELETE FROM versions WHERE document_id = ?1", [id])?;
        Ok(tx.commit()?)
    }

    fn versions(&self, document_id: &str) -> Result<Vec<Version>> {
        let mut query = self.connection.prepare_cached(
            "SELECT * FROM versions WHERE document_id = ?1 ORDER BY saved_at DESC, rowid DESC",
        )?;
        let rows = query.query_map([document_id], read_version)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn add_versions(&self, versions: &[Version]) -> Result<()> {
        let tx = self.connection.unchecked_transaction()?;
        for version in versions {
            write_version(&tx, version)?;
        }
        Ok(tx.commit()?)
    }

    fn delete_versions(&self, ids: &[String]) -> Result<()> {
        let tx = self.connection.unchecked_transaction()?;
        for id in ids {
            tx.execute("DELETE FROM versions WHERE id = ?1", [id])?;
        }
        Ok(tx.commit()?)
    }

    fn new_id(&self) -> Result<String> {
        Ok(self
            .connection
            .query_row("SELECT lower(hex(randomblob(12)))", [], |row| row.get(0))?)
    }
}
