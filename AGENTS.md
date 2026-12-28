# Sürüm kuralları

- Depo hep bir sonraki sürümün numarasını taşır. Yenilikler penceresi development'ta o sürümü gösterir (`HURRIYET_SHOW_NEWS=1 npm run dev:macos`).
- Kullanıcının göreceği her değişikliği aynı anda `apps/macos/bundle/releases/<sürüm>.md` dosyasına yaz.
- Sürüm görseli (`<sürüm>.png`) o sürümün gösterilebilecek en güzel yeniliğini gösterir. Gösterilecek bir şey yoksa önceki görsel kalabilir.
- Sürüm PR'ını (`surum/<sürüm>`) yalnızca Batıkan birleştirir. Birleşince Release iş akışı uygulamayı kendisi yayınlar. Etiket gönderme, elle yayınlama.
- Sürüm çıkınca yeni işe başlarken numarayı yükselt ve `news.rs` listesine tarihi `Hazırlanıyor` olan satırı ekle.
