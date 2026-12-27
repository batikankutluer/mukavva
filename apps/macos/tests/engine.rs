use hurriyet::document::Meta;
use hurriyet::engine::{JsEngine, TextEngine as _};

const ARTICLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/arastirmalar");

#[test]
fn lints_like_the_web_app() {
    let engine = JsEngine::new().unwrap();
    let linter = &engine.linters().unwrap()[0];
    assert_eq!(linter.id, "apa7");
    let text = "Metin (Hayek, 1944).\n\n## Kaynakça\n\nİnce, A. (2001). *Kitap*. Yayın.\n\nÇelik, B. (2000). *Kitap*. Yayın.\n";
    let issues = engine.lint(&linter.id, text, &Meta::new()).unwrap();
    assert!(issues.iter().any(|issue| issue.excerpt.contains("Hayek")));
    assert!(
        issues
            .iter()
            .any(|issue| issue.message.contains("alfabetik")),
        "{issues:?}"
    );
}

#[test]
fn round_trips_the_articles_of_the_repository() {
    let engine = JsEngine::new().unwrap();
    for entry in std::fs::read_dir(ARTICLES).unwrap() {
        let raw = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        let imported = engine.parse_article(&raw, "x").unwrap();
        assert!(
            engine
                .lint("apa7", &imported.markdown, &imported.meta)
                .unwrap()
                .is_empty()
        );
        let article = engine
            .to_article(
                &imported.title,
                &imported.markdown,
                &imported.meta,
                "2026-01-01",
            )
            .unwrap();
        let again = engine.parse_article(&article.text, "x").unwrap();
        assert_eq!(again.markdown, imported.markdown);
        assert_eq!(again.meta, imported.meta);
    }
}

#[test]
fn exports_images_next_to_the_file() {
    let engine = JsEngine::new().unwrap();
    let mut meta = Meta::new();
    meta.insert("slug".into(), "../../x".into());
    let text = "![a](data:image/png;base64,AAAA) [b](/images/x-1.png.html)";
    let article = engine.to_article("T", text, &meta, "2026-01-01").unwrap();
    let dir = tempfile::tempdir().unwrap();
    article.write(&dir.path().join("bir #1.md")).unwrap();
    let written = std::fs::read_to_string(dir.path().join("bir #1.md")).unwrap();
    assert!(
        written.contains("![a](<bir -1-gorseller/x-1.png>) [b](/images/x-1.png.html)"),
        "{written}"
    );
    assert!(dir.path().join("bir -1-gorseller/x-1.png").exists());
}

#[test]
fn exports_the_cover_as_a_file() {
    let engine = JsEngine::new().unwrap();
    let mut meta = Meta::new();
    meta.insert("cover".into(), "data:image/jpeg;base64,AAAA".into());
    let article = engine
        .to_article("Kapak", "Metin", &meta, "2026-01-01")
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    article.write(&dir.path().join("yazi.md")).unwrap();
    let written = std::fs::read_to_string(dir.path().join("yazi.md")).unwrap();
    assert!(
        written.contains("cover: \"yazi-gorseller/kapak-1.jpg\""),
        "{written}"
    );
    assert!(dir.path().join("yazi-gorseller/kapak-1.jpg").exists());
}
