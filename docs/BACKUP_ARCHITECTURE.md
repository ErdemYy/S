# S Backup — Mimari (Phase 21, ADR-0030)

S'nin kendi verisini yedekler. Bilgisayarın, diskin, proje klasörlerinin veya belgelerin yedeği değildir.

## 1. Parçalar
| Parça | Yer | Görev |
|---|---|---|
| Veri | `crates/s-persistence/src/backup.rs` | Kategoriler, tutarlı dışa aktarma, güvenli içe aktarma, fark, tek işlemde uygulama |
| Kap | `crates/s-backup/src/archive.rs` | `.sbackup` yazma, okuma, sınırlar |
| Şifreleme | `crypto.rs` | STREAM/XChaCha20-Poly1305, DPAPI, Argon2id |
| Motor | `engine.rs` | İşlemler, iptal, zamanlama, saklama, geri yükleme, açılış |
| Durum | `store.rs` | `state.json`, `op.json` (atomik yazma) |
| Kabuk | `apps/desktop/src-tauri/src/backup_cmd.rs` | IPC, dialoglar, Island, Timeline, yeniden başlatma |
| Ekran | `apps/desktop/src/screens/backup.ts` | `#/backup/<görünüm>` |

## 2. Yerel dosyalar (`<veri klasörü>/backup/`)
- `state.json`: ayarlar, hedef, yedek listesi (en çok 500), geçmiş (en çok 200). Parola ve içerik yoktur; dosya konumu vardır. Okunamazsa kenara alınır ve kullanıcıya söylenir.
- `op.json`: süren işlemin günlüğü. Açılışta ilk buna bakılır.
- `staging/`: geçici alan. İşlem bitince ve her açılışta temizlenir. Hazırlanan geri yüklemede içerik burada geçici olarak **şifresizdir**.
- `safety/`: geri yükleme öncesi yedekler (Windows hesabıyla korumalı, en yeni 5).
- `restore.db`: onaylanmış, uygulanmayı bekleyen geri yükleme (en çok 15 dakika geçerli).

## 3. Kap biçimi (sürüm 1)
```text
"SBACKUP1" | u32 LE başlık uzunluğu | başlık JSON | yük | öncesindeki her şeyin SHA-256'sı
yük (korumasız değilse tamamı şifreli):
  u32 LE manifest uzunluğu | manifest JSON | DEFLATE (data.db)
```
- **Açık başlık:** biçim, kimlik, zaman, anahtar sarma bilgisi, nonce. Başlık şifrelemeye ek veri olarak bağlıdır.
- **Manifest (şifrenin içinde):** uygulama sürümü, şema sürümü, tür, kategoriler ve kayıt sayıları, girdinin boyutu ve SHA-256'sı.
- **Genişletme:** yeni biçim numarası ve izin listesine yeni girdi adı. Eski S, yeni biçimi "daha yeni sürüm" diyerek reddeder.

### Sınırlar
| Sınır | Değer |
|---|---|
| Başlık / manifest | 16 KiB / 64 KiB |
| Açılmış veri | 4 GiB |
| Açılma oranı | 200:1 + 64 MiB pay |
| Süre | 30 dakika |
| Girdi | yalnız `data.db`, bir kez |

## 4. Oluşturma
`planned → running → verifying → completed | cancelled | failed`

1. Hedefte ve S'nin diskinde boş alan denetlenir.
2. Seçilen satırlar tek okuma işleminden geçici veritabanına kopyalanır.
3. Hedefe `.S-<kimlik>.partial` adıyla yazılır.
4. Dosya baştan sona geri okunur, çözülür ve özeti karşılaştırılır.
5. Ancak bundan sonra `.sbackup` adını alır ve listeye girer. Yarım dosya hiçbir zaman başarılı görünmez.

## 5. Kategoriler ve geri yükleme yöntemi
18 kategori vardır; her birinin yöntemi sabittir ve ekranda yazar:
- **Değiştir:** kategori yedektekiyle değişir.
- **Eksikleri ekle:** var olan kayıtlara dokunulmaz.
- **Birleştir (notlar):** iki tarafta da olan not yedekteki hâline döner, yalnız burada olan not kalır. Aynı milisaniyede oluşmuş farklı notlar birbirinin üzerine yazılmaz, eklenir.

Genel bir "akıllı birleştirme" yoktur.

**Hiçbir kategoride olmayanlar:** API anahtarı, parola, oturum jetonu, uzak cihaz eşleşmesi, ses modeli, denetim kaydı, önbellek, bilgi dosyalarının kendisi, proje klasörleri, AI görev sonuçları ve çalışma kopyaları.

## 6. Geri yükleme
1. **Hazırla:** dosya baştan sona doğrulanır. İçindeki veritabanı güvensiz sayılır ve sertleştirilmiş bağlantıyla açılır. Satırlar S'nin kendi oluşturduğu boş veritabanına aktarılır (bütün CHECK kuralları çalışır), gerekiyorsa orada yükseltilir. Yabancı dosya hiçbir zaman canlı veritabanına bağlanmaz.
2. **Farklar:** kategori başına eklenecek, değişecek ve silinecek kayıt sayısı.
3. **Onay:** tek kullanımlık jeton (10 dakika). Önce tüm verinin güvenlik yedeği alınır.
4. **Yeniden başlatma:** `s_backup::boot()` veritabanı açılmadan önce çalışır, hazır dosyanın özetini denetler ve tek işlemde uygular. Hata olursa işlem geri alınır.
5. **Çökme:** aynı işlemde yazılan `backup.last_restore` işareti sonucu belirler. İşaret yoksa durum `recoveryRequired` olur.

Canlı veritabanı okunamıyorsa `s.damaged-<zaman>.db` adıyla kenara alınır, silinmez.

## 7. Zamanlama ve saklama
- Günlük, haftalık veya 2–30 günde bir. Yalnız S açıkken çalışır. Her zaman Windows hesabıyla korunur.
- 5 dakikadan fazla geciken zaman kaçırılmış sayılır.
- Saklama yalnız şunları kaldırır: S'nin oluşturduğu, doğrulanmış, zamanlanmış ve dosyası hâlâ aynı olan yedekler.
- Kaldırma Geri Dönüşüm Kutusu'na gider. Kutusu olmayan sürücüde dosya silinir; ekran bunu önceden söyler.

## 8. Entegrasyonlar
| Yüzey | Ne yapar | Ne yapamaz |
|---|---|---|
| Home | Son yedek, hata, kaçırılan, bekleyen karar | – |
| S Command | Görünümleri açar | Yedek veya geri yükleme başlatmaz |
| Assistant | Son yedek ve durum sorularını yerelde yanıtlar, ekrana bağlantı verir | Oluşturma ve geri yükleme aracı yoktur; modele açık değildir |
| Island | Kısa "tamamlandı / başarısız / ilginizi bekliyor" | Yol, ad, içerik yok |
| Etkinlik Merkezi | Oluşturma, hata, kaçırılan, geri yükleme ve yarıda kalan geri yükleme sonuçları | Yol, ad, içerik yok; ayrı kayıt tutmaz, `state.json` geçmişini okur |
| Timeline | İsteğe bağlı: yalnız yedek zamanı | Varsayılan kapalı |
| Automation | Zamanlayıcısı yedek zamanını da bekler | Otomasyon adımı olarak yedek veya geri yükleme yoktur |

## 9. Bilinen sınırlar
Açık maddeler: `docs/QA_OPEN_ITEMS.md`, BKP bölümü.
