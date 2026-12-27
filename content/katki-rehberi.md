---
title: "Katkı Rehberi"
subtitle: "Markdown dosyalarını düzenleyerek Hürriyet Araştırmaları arşivine nasıl katkı sağlayabilirsiniz?"
---

## Nasıl Çalışır?

Arşivin gizli bir veritabanı veya yönetim paneli yoktur. Kütüphanede gördüğünüz tüm makaleler, metodoloji metni ve rehberler doğrudan bu Git deposundaki **Markdown (`.md`) dosyalarından** okunur.

Depo yapısı son derece sadedir:

```text
hurriyetarastirmalari/
├── content/
│   ├── arastirmalar/
│   │   ├── 1947-mont-pelerin-cemiyeti-kurulusu.md
│   │   ├── 1950-turkiye-cok-partili-hayat-ve-serbest-tesebbus.md
│   │   └── <yil>-<kisa-konu-adi>.md
│   ├── metodoloji.md
│   └── katki-rehberi.md
├── apps/          # web ve macOS uygulamaları
└── packages/core/ # ortak kod
```

---

## Adım Adım Yeni Araştırma Ekleme

1. **Depoyu Fork Edin veya Dal (Branch) Açın:**
   `git checkout -b arastirma/1960-konu-adi`
2. **Markdown Dosyanızı Oluşturun:**
   `content/arastirmalar/` dizinine `yil-kisa-baslik.md` formatında yeni bir dosya ekleyin. Mevcut bir makalenin üst verisini örnek alabilirsiniz. Uygulamadaki editörde yazdıysanız **Dosya → .md indir** ile dosyayı alın (görsel varsa `.zip` iner, içindekileri repo klasörüne açın) ve boş kalan üst veri alanlarını doldurun.
3. **YAML Üst Verisini (Frontmatter) Doldurun:**
   - `title`, `subtitle`, `slug`, `authors`, `date`, `event_year`, `period`, `tradition`, `status`
   - `ai_assistance`: Yapay zekanın yalnızca hızlandırıcı olarak hangi aşamada kullanıldığını açıkça yazın.
   - `abstract`, `keywords`, `references` (APA 7 formatında)
4. **Lokal Önizleme Yapın:**
   `npm install && npm run dev` komutunu çalıştırarak makalenizin uygulamada nasıl göründüğünü, içindekiler tablosunu ve APA 7 kaynakça görünümünü kontrol edin.
5. **APA 7 Denetimini Çalıştırın:**
   `npm run lint:apa` komutu atıfları ve kaynakçayı denetler. Hatalar düzeltilmeden PR kontrolü geçmez; uyarılara siz karar verirsiniz. DOI'leri Crossref'te doğrulamak için `npm run lint:apa -- --doi` kullanın.
   - Parantez içinde `&`, cümle içinde `ve` yazın: `(Mirowski & Plehwe, 2009)`, `Mirowski ve Plehwe (2009)`.
   - Kaynakçada kitap ve dergi adlarını `*italik*` yazın.
   - Atıf olmayan bir parantez hata verirse üst veriye ekleyin:

     ```yaml
     apa_ignore:
       - "(Ankara, 1950)"
     ```
6. **Pull Request Gönderin:**
   Değişikliğinizi PR olarak açın. Açıklamada yararlandığınız birincil kaynakları kısaca belirtin.

---

## Mevcut Bir Makaleyi Geliştirme

Yeni bir makale yazmak zorunda değilsiniz. Aşağıdaki katkılar da en az yeni makale yazmak kadar değerlidir:

- Birincil arşiv kaynağı veya eksik APA 7 referansı eklemek
- Tarihsel bir veriyi veya alıntıyı doğrulamak / düzeltmek
- "Taslak" aşamasındaki bir araştırmayı genişletmek
- Yazım, anlatım veya terminoloji tutarlılığını iyileştirmek

Her makale sayfasında bulunan **.md kaynağı** düğmesinden ilgili dosyanın yolunu ve ham içeriğini doğrudan görebilirsiniz.
