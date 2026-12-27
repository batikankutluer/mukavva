<p align="center"><img src="apps/macos/assets/icon.svg" alt="Mukavva" width="128"></p>

<h1 align="center">Mukavva</h1>

<p align="center">Mac için sade bir yazı uygulaması. Kâğıda yazar gibi.</p>

<p align="center"><a href="https://github.com/batikankutluer/mukavva/releases/latest/download/Mukavva-macos-arm64.zip"><b>Son sürümü indir</b></a> (Apple Silicon, macOS 12 veya üstü)</p>

![Mukavva](apps/macos/bundle/releases/0.3.1.png)

- **Kâğıt gibi:** A4 sayfalar, dipnotlar, içindekiler, PDF ve Word çıktısı.
- **Kaynaklar kolay:** formu doldurun, metin içi atıf ve kaynakça APA 7'ye göre yazılsın.
- **Yazılar sizde:** hesap gerekmez, her şey bilgisayarınızda durur. Otomatik kayıt, sürüm geçmişi ve tek dosyada yedek var.

## Kurulum

1. Zip'i açıp uygulamayı Uygulamalar klasörüne taşıyın.
2. Uygulama Apple tarafından onaylanmış (notarized) değildir. macOS ilk açılışı engellerse Sistem Ayarları → Gizlilik ve Güvenlik → **Yine de Aç** seçeneğini kullanın.

Sonraki sürümleri kendisi indirir ve kapanınca kurar.

## Katılın

Fikirler ve sorular için [Discussions](https://github.com/batikankutluer/mukavva/discussions), hatalar için [Issues](https://github.com/batikankutluer/mukavva/issues). Kod katkısından önce [CONTRIBUTING.md](CONTRIBUTING.md) dosyasına bakın.

Mukavva, merkez sağ, klasik liberal ve liberteryen geleneğin tarihini yazan [Hürriyet Araştırmaları](content) arşivi için başladı. Arşiv ve web sürümü de bu depodadır.

## Yapı

| Klasör | İçerik |
|---|---|
| `apps/web` | React uygulaması. Yazılar IndexedDB'de durur. |
| `apps/macos` | Rust ve GPUI ile yerel uygulama. Yazılar SQLite'ta durur. |
| `packages/core` | Ortak belge modeli, depolama arayüzü, yedek biçimi ve linter'lar |
| `content` | Arşivdeki makaleler ve rehberler (Markdown) |

Parçaların nasıl değiştirileceği [docs/mimari.md](docs/mimari.md) dosyasında, katkı kuralları [CONTRIBUTING.md](CONTRIBUTING.md) dosyasındadır.

## Web

```bash
npm install
npm run dev
```

## macOS

Xcode komut satırı araçları, Rust ve Node 24 gerekir.

```bash
npm install
apps/macos/bundle/build.sh
open apps/macos/target/Mukavva.app
```

Geliştirirken `npm run dev:macos` çalıştırın: kaynak değişince uygulamayı derleyip yeniden açar. Yazıları `apps/macos/target/dev-data` klasöründe tutar, kurulu uygulamanın verisine dokunmaz.

Veritabanı `~/Library/Application Support/Hurriyet Arastirmalari/library.db` dosyasındadır.

Uygulama yeni sürümleri [Sparkle](https://sparkle-project.org) ile arka planda indirir ve kapanınca kurar. **Ayarlar** (⌘,) ekranındaki **Güncellemeleri denetle** butonu hemen bakar; otomatik güncelleme de oradan kapatılır. Güncellenebilmesi için uygulamanın Uygulamalar klasöründe olması gerekir. Güncellemeler bu deponun sürümlerinden iner. Paketler `SPARKLE_PRIVATE_KEY` secret'ı ile imzalanır. Anahtar kaybolursa kurulu uygulamalar yeni sürümleri kabul etmez.

## Web ile Mac arasında geçiş

İki uygulama verisini ayrı tutar. **Dosya → Tüm yazıları yedekle** ile alınan dosya diğerinde **Yedek aç** ile açılır; yeni olan metin kazanır, eskisi geçmişe eklenir.

## Lisans

Kod [AGPL-3.0](LICENSE) ile lisanslıdır: kullanabilir, değiştirebilir ve satabilirsiniz, ama dağıttığınız ya da ağ üzerinden sunduğunuz sürümün kaynağını aynı lisansla açmanız gerekir. Bunu yapamayacaksanız ticari lisans için [yazın](https://github.com/batikankutluer).

- **Mukavva** adı ve logosu lisansa dahil değildir. Kendi sürümünüze başka bir ad ve logo verin.
- `content` klasöründeki makalelerin hakları [yazarlarına aittir](content/LICENSE.md).
- `apps/macos/vendor/gpui-markdown-editor`, Apache-2.0 lisanslı bir projenin değiştirilmiş kopyasıdır.

Telif hakkı © 2026 Batıkan Kutluer
