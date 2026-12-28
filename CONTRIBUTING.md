# Katkı

Makale eklemek için [content/katki-rehberi.md](content/katki-rehberi.md) dosyasına bakın. Bu dosya kod katkısı içindir.

## Denetimler

```bash
npm run lint && npm run build && npm test
npm run build:macos-core && cd apps/macos && cargo fmt --check && cargo clippy --all-targets && cargo test
```

macOS uygulaması geliştirme için Linux'ta da derlenir.

## Commit ve sürüm

Sürümler [SemVer](https://semver.org/lang/tr/) kullanır ve web ile macOS aynı numarayı taşır. Commit başlıkları [Conventional Commits](https://www.conventionalcommits.org/tr/) biçimindedir:

- `fix:` yama sürümü
- `feat:` ara sürüm
- `feat!:` veya `BREAKING CHANGE:` ana sürüm (1.0 öncesinde ara sürüm)

Depo hep bir sonraki sürümün numarasını taşır ve her değişiklik o sürümün notlarına (`apps/macos/bundle/releases`) yazılır. Release iş akışı bu sürüm için bir PR açar ve `main` değiştikçe yeniler. **PR birleşince** uygulama derlenir, test edilir, imzalanır ve yayınlanır.

Sürüm çıktıktan sonra yenisine başlamak için numarayı `package.json`, `package-lock.json`, `apps/macos/Cargo.toml` ve `apps/macos/Cargo.lock` dosyalarında yükseltin, notlarını ve görselini koyun, `apps/macos/src/news.rs` listesine tarihi `Hazırlanıyor` olan bir satır ekleyin.

## Neyin ekleneceğine kim karar veriyor?

Fikirler topluluktan gelir, son kararı projenin sahibi verir. Büyük bir değişikliğe başlamadan önce [Discussions](https://github.com/batikankutluer/mukavva/discussions) bölümünde konuşun, emeğiniz boşa gitmesin. Hataları [Issues](https://github.com/batikankutluer/mukavva/issues) bölümüne yazın.

## Katkınızın lisansı

Pull request göndererek şunları kabul edersiniz:

- Katkı size aittir ya da onu gönderme hakkınız vardır.
- Katkınız projeyle aynı lisansla, [AGPL-3.0](LICENSE) ile yayınlanır.
- Proje sahibi Batıkan Kutluer'e, katkınızı başka lisanslarla da (ticari lisanslar dahil) kullanma, değiştirme ve dağıtma için kalıcı, dünya çapında, ücretsiz ve münhasır olmayan bir izin verirsiniz. Telif hakkı sizde kalır.
