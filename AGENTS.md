# Sürüm kuralları

- Depo hep bir sonraki sürümün numarasını taşır. Yenilikler penceresi development'ta o sürümü gösterir (`HURRIYET_SHOW_NEWS=1 npm run dev:macos`).
- Kullanıcının göreceği her değişikliği aynı anda `apps/macos/bundle/releases/<sürüm>.md` dosyasına yaz.
- Sürüm görseli (`<sürüm>.png`) o sürümün gösterilebilecek en güzel yeniliğini gösterir. Gösterilecek bir şey yoksa önceki görsel kalabilir.
- Minor sürümleri (0.4.0, 0.5.0…) Batıkan notları ve görseli onaylamadan yayınlama. Onaydan sonra `apps/macos/src/news.rs` içindeki `Hazırlanıyor` yerine tarihi yaz, sonra etiketi gönder.
