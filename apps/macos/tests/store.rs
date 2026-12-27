use hurriyet::backup::Backup;
use hurriyet::document::{Content, Document, Meta, Version};
use hurriyet::library::{DocumentLibrary, ImportResult, VersionPolicy};
use hurriyet::sqlite::SqliteStore;
use hurriyet::storage::{DocumentStore, StoreError};
use serde_json::json;

fn document(revision: i64) -> Document {
    Document {
        id: "a".into(),
        title: "Şiir".into(),
        content: Content::markdown("İlk"),
        meta: json!({ "authors": ["Ayşe"], "event_year": 1950 })
            .as_object()
            .unwrap()
            .clone(),
        revision,
        created_at: 1,
        updated_at: 1,
        deleted_at: None,
    }
}

fn version(id: &str, saved_at: i64, document_id: &str) -> Version {
    Version {
        id: id.into(),
        document_id: document_id.into(),
        title: "Şiir".into(),
        content: Content::markdown(id),
        meta: Meta::new(),
        saved_at,
    }
}

#[test]
fn stores_documents_and_rejects_stale_writes() {
    let store = SqliteStore::in_memory().unwrap();
    assert_eq!(store.get("a").unwrap(), None);
    store.put(&document(1), None).unwrap();
    store.put(&document(2), None).unwrap();
    let stale = store.put(&document(2), Some(&version("v", 1, "a")));
    assert!(matches!(stale, Err(StoreError::Conflict)));
    assert_eq!(store.list().unwrap(), [document(2)]);
    assert!(store.versions("a").unwrap().is_empty());
}

#[test]
fn keeps_versions_per_document() {
    let store = SqliteStore::in_memory().unwrap();
    store
        .put(&document(1), Some(&version("1", 1, "a")))
        .unwrap();
    let more = [
        version("3", 3, "a"),
        version("2", 2, "a"),
        version("4", 4, "b"),
    ];
    store.add_versions(&more).unwrap();
    store.add_versions(&more[..1]).unwrap();
    let ids: Vec<_> = store
        .versions("a")
        .unwrap()
        .into_iter()
        .map(|v| v.id)
        .collect();
    assert_eq!(ids, ["3", "2", "1"]);
    store.delete_versions(&["2".into()]).unwrap();
    store.purge("a").unwrap();
    assert!(store.versions("a").unwrap().is_empty());
    assert_eq!(store.versions("b").unwrap().len(), 1);
}

#[test]
fn text_survives_reopening_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.db");
    let first = DocumentLibrary::new(SqliteStore::open(&path).unwrap());
    let mut edited = first.open_last().unwrap();
    edited.content = Content::markdown("kalıcı");
    // Never closed, as after a crash.
    first.save(&edited, false).unwrap();
    let second = DocumentLibrary::new(SqliteStore::open(&path).unwrap());
    assert_eq!(second.open_last().unwrap().content, edited.content);
    std::mem::forget(first);
}

#[test]
fn versions_follow_the_policy_and_conflicts_make_copies() {
    let policy = VersionPolicy {
        interval: 100,
        keep: 2,
    };
    let library = DocumentLibrary::with_policy(SqliteStore::in_memory().unwrap(), policy, || 1000);
    let first = library.open_last().unwrap();
    let mut edited = first.clone();
    edited.content = Content::markdown("1");
    edited = library.save(&edited, false).unwrap();
    assert_eq!(library.versions(&first.id).unwrap().len(), 1);
    edited = library.save(&edited, true).unwrap();
    edited = library.save(&edited, true).unwrap();
    edited.content = Content::markdown("2");
    library.save(&edited, true).unwrap();
    let texts: Vec<_> = library
        .versions(&first.id)
        .unwrap()
        .into_iter()
        .map(|v| v.content)
        .collect();
    assert_eq!(texts, [Content::markdown("2"), Content::markdown("1")]);

    let copy = library.save(&first, false).unwrap();
    assert_ne!(copy.id, first.id);
    assert_eq!(library.list().unwrap().len(), 2);

    library.move_to_trash(&copy.id).unwrap();
    assert!(library.open(&copy.id).unwrap().is_none());
    library.restore_from_trash(&copy.id).unwrap();
    assert!(library.open(&copy.id).unwrap().is_some());
}

#[test]
fn reads_and_merges_web_backups() {
    let raw = r#"{"format":"hurriyet-backup","version":1,"exportedAt":5,"documents":[{"id":"w","title":"T","content":{"html":"<p><u>a</u></p>","markdown":"a\n"},"meta":{"slug":"t"},"revision":7,"createdAt":1,"updatedAt":2,"deletedAt":null}],"versions":[{"id":"w1","documentId":"w","title":"T","content":{"markdown":"eski"},"meta":{},"savedAt":1}]}"#;
    let library = DocumentLibrary::new(SqliteStore::in_memory().unwrap());
    let added = ImportResult {
        added: 1,
        ..Default::default()
    };
    assert_eq!(
        library.import_backup(Backup::parse(raw).unwrap()).unwrap(),
        added
    );

    let mut edited = library.open("w").unwrap().unwrap();
    assert_eq!(edited.content.html.as_deref(), Some("<p><u>a</u></p>"));
    edited.content = Content::markdown("yeni");
    library.save(&edited, true).unwrap();
    library.import_backup(Backup::parse(raw).unwrap()).unwrap();
    assert_eq!(library.open("w").unwrap().unwrap().content, edited.content);
    assert!(
        library
            .versions("w")
            .unwrap()
            .iter()
            .any(|v| v.content.html.is_some())
    );

    let json = serde_json::to_string(&library.export_backup().unwrap()).unwrap();
    assert!(json.contains(r#""deletedAt":null"#) && !json.contains(r#""html":null"#));
    assert!(Backup::parse("{}").is_err());
}

const FORMATTED: &str = r#"{"format":"hurriyet-backup","version":1,"exportedAt":5,"documents":[{"id":"w","title":"T","content":{"html":"<p><u>a</u></p>","markdown":"a"},"meta":{},"revision":7,"createdAt":1,"updatedAt":2,"deletedAt":null}],"versions":[]}"#;

#[test]
fn formatting_reaches_the_history_and_newer_formatting_is_merged() {
    let library = DocumentLibrary::new(SqliteStore::in_memory().unwrap());
    let mut backup = Backup::parse(FORMATTED).unwrap();
    library
        .import_backup(Backup::parse(FORMATTED).unwrap())
        .unwrap();
    let mut edited = library.open("w").unwrap().unwrap();
    edited.content = Content::markdown("a");
    library.save(&edited, false).unwrap();
    let formatted = Some("<p><u>a</u></p>".to_string());
    let has_html = |v: &Version| v.content.html == formatted;
    assert!(library.versions("w").unwrap().iter().any(has_html));

    backup.documents[0].updated_at = i64::MAX;
    assert_eq!(library.import_backup(backup).unwrap().updated, 1);
    assert_eq!(library.open("w").unwrap().unwrap().content.html, formatted);
}

#[test]
fn purges_only_the_trash_and_never_revives_a_purged_document() {
    let library = DocumentLibrary::new(SqliteStore::in_memory().unwrap());
    let document = library.open_last().unwrap();
    library.purge(&document.id).unwrap();
    assert!(library.open(&document.id).unwrap().is_some());
    library.move_to_trash(&document.id).unwrap();
    library.purge(&document.id).unwrap();
    let copy = library.save(&document, false).unwrap();
    assert_ne!(copy.id, document.id);
}
