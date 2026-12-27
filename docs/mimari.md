# Mimari

Uygulamalar arayüzlere bağlıdır; somut sınıflar tek bir yerde seçilir. Web'de bu yer `apps/web/src/storage/library.ts` ve `apps/web/src/formats/index.ts`, macOS'ta `apps/macos/src/main.rs` içindeki `services()` fonksiyonudur.

| Sorumluluk | Web | macOS |
|---|---|---|
| Verinin saklanması | `DocumentStore` → `IndexedDbStore` | `DocumentStore` → `SqliteStore` |
| Kurallar: sürüm, çöp, çakışma, yedek | `DocumentLibrary` | `DocumentLibrary` |
| Metnin yorumlanması | `Linter`, `Importer`, `Exporter` | `TextEngine` → `JsEngine` |
| Güncelleme | Sayfa yenilenir | `Updater` → Sparkle |
| Düzenleme | Tiptap | `TextEditor` → `GpuiMarkdownEditor` |

## Depolama eklemek

`DocumentStore` arayüzünü uygulayın ve testlerden geçirin: web için `packages/core/tests/storeContract.ts`, macOS için `apps/macos/tests/store.rs`. `put` belgeyi ve sürümü tek işlemde yazmalı, eski revizyonla gelen yazmayı reddetmelidir.

## Linter eklemek

`packages/core/src/linter.ts` içindeki `Linter` arayüzünü uygulayıp `linters.ts` listesine ekleyin. macOS uygulaması aynı TypeScript kodunu gömülü QuickJS ile çalıştırır, bu yüzden linter iki uygulamada da görünür. Linter'lar DOM veya ağ kullanamaz.

## Belge biçimi

Bir belge `html`, `markdown` ya da ikisini birden taşır. Web `html` yazar, yedek alırken `markdown` ekler. macOS `markdown` düzenler ve metin değişince `html` alanını bırakır; önceki biçimli hâl geçmişte kalır.

SQLite şeması `apps/macos/src/sqlite.rs` içindeki `MIGRATIONS` listesindedir. Yayımlanmış bir adım değiştirilmez, sona yenisi eklenir.
