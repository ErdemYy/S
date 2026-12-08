# ADR-0030 — Phase 21 S Backup: yedekleme ve geri yükleme

- **Durum:** Kabul edildi (teknik kapsam, kullanıcı kararı, 2026-12-08). Nihai ürün kabulü değildir; gerçek veriyle geri yükleme yapılmadı (BKP-01)
- **Tarih:** 2026-12-08
- **İlgili:** ADR-0003 (ön yüz güvenilmez), ADR-0004 (SQLite), ADR-0005 (sırlar Credential Manager'da), ADR-0006 (iki adımlı işlemler), ADR-0019 (Automation), ADR-0031 (modüller)
- **Belge:** `docs/BACKUP_ARCHITECTURE.md` · Kullanıcı kılavuzu: `docs/guides/S_BACKUP_GUIDE_TR.md`

## Bağlam
S'nin bütün kullanıcı verisi tek bir SQLite dosyasında (WAL). Phase 22–32 yeni veri türleri ekleyecek; önce güvenilir bir yedek ve geri dönüş yolu gerekiyor. Canlı dosyayı kopyalamak WAL yüzünden tutarsız kopya verebilir. Yedek dosyası kullanıcının elinden geçer, bu yüzden geri okunurken güvenilmez girdidir.

## Karar
1. **Yeni crate `s-backup` + `s-persistence::backup`.** SQL yalnız `s-persistence` içindedir. Kabuk (`backup_cmd.rs`) dialog, zamanlayıcı, bildirim ve yeniden başlatmayı bağlar. Veritabanı şeması değişmez (v12); yedek listesi ve günlük `<veri>/backup/` altındadır, çünkü veritabanı okunamadığında da gereklidir.
2. **Seçilen kayıtlar kopyalanır, dosya değil.** Dışa aktarma tek bir okuma işleminden (WAL anlık görüntüsü) seçilen kategorilerin satırlarını yeni bir veritabanına yazar. SQLite Online Backup API bütün dosyayı kopyalardı: silinmiş sayfalar, önbellekler ve dışarıda kalması gereken tablolar da giderdi.
3. **Sırlar yapısal olarak dışarıda.** Kategoriler bir izin listesidir. Uzak cihaz kayıtları, ses, denetim kaydı, önbellek ve sağlayıcı ayarları hiçbir kategoride yoktur; Credential Manager açılmaz.
4. **Kendi basit kabı `.sbackup`, ZIP değil.** Tek izinli girdi adı vardır ve ad hiçbir zaman yol olarak kullanılmaz. Böylece yol geçişi, mutlak yol, bağlantı ve yinelenen ad sınıfları oluşamaz. Boyut, oran ve süre sınırları açarken uygulanır.
5. **Şifreleme hazır yapı taşlarıyla.** STREAM (BE32) + XChaCha20-Poly1305, 64 KiB parça. Veri anahtarı rastgeledir ve iki yoldan biriyle sarılır:
   - **Windows hesabı:** DPAPI, kullanıcı kapsamı. Varsayılan.
   - **Parola:** Argon2id, RFC 9106'nın ikinci önerisi (t=3, p=4, 64 MiB); en az 10 karakter.
   - Korumasız yedek, kişisel kategori içeriyorsa ayrı bir onay ister.
6. **Geri yükleme yeniden başlatmada uygulanır.** Hazırla (ayrı alanda aç, denetle, farkları çıkar) → tek kullanımlık jetonla onayla (önce güvenlik yedeği) → yeniden başlat → `s.db` açılmadan önce tek SQLite işleminde uygula. Çalışan motorların altından veri değişmez.
7. **Yarım kalan geri yükleme yinelenmez.** Aynı işlemde yazılan işaret, çökmeden sonra ne olduğunu kesin olarak söyler. Uygulanmadıysa durum "karar bekliyor" olur; yeniden deneme veya vazgeçme kullanıcınındır.
8. **Zamanlama Automation koordinatörünün zamanlayıcısını kullanır.** Yeni iş parçacığı veya yoklama yoktur. Varsayılan kapalıdır. Beş dakikadan fazla geciken zaman "kaçırıldı" sayılır ve sonradan alınmaz.
9. **Geri yüklenen veri kendiliğinden eylem başlatmaz.** Otomasyonlar kapalı gelir, elle eklenmiş uygulamalar yeniden onay ister, açık Focus oturumu yarıda kesilmiş sayılır, sağlayıcı seçimi ve dış gönderim onayı geri gelmez.

## Değerlendirilen seçenekler
- **SQLite Online Backup API / `VACUUM INTO`:** tutarlı ama kapsam seçilemez (Karar 2).
- **ZIP + AES:** yaygın araçlarla açılır; buna karşılık ad/yol sınıfı açıkların tamamını denetleme yükü getirir, akış doğrulaması (kesilme, sıra değişimi) sağlamaz.
- **Çalışırken geri yükleme:** 18 motorun önbelleğini ve açık işini yeniden kurmak gerekir; hata yüzeyi büyük.
- **Zamanlanmış yedek için saklanan parola:** parolanın S'de durması gerekir. Reddedildi; zamanlanmış yedekler yalnız Windows hesabıyla korunur.

## Kaynaklar
- SQLite: `sqlite.org/security.html`, `pragma.html`, `c3ref/c_dbconfig_defensive.html`, `isolation.html`. Güvenilmez dosyada önce bütünlük denetimi, `cell_size_check`, `mmap_size=0`, `trusted_schema=OFF`, DEFENSIVE.
- Microsoft Learn, `CryptProtectData`: normalde aynı kullanıcı ve aynı bilgisayar; gezici profil istisnadır.
- RFC 9106 (Argon2), Hoang ve ark. 2015 (STREAM).

## Yeni bağımlılıklar
| Crate | Lisans | Gerekçe |
|---|---|---|
| `chacha20poly1305` 0.11, `aead-stream` 0.6 | MIT/Apache-2.0 | RustCrypto; kimlik doğrulamalı akış şifrelemesi |
| `argon2` 0.6 | MIT/Apache-2.0 | RustCrypto; parola türetme |
| `zeroize` 1 | MIT/Apache-2.0 | Anahtar ve parolayı bellekten silme |

`flate2` ve `sha2` ağaçta zaten vardı.

## Sonuçlar
- Yedek şifrelemesi veritabanı şifrelemesi **değildir**: `s.db` diskte şifresizdir (KN-11 açık kalır).
- Windows hesabıyla korunan yedek, Windows yeniden kurulursa veya bilgisayar değişirse açılamaz. Taşınabilir kopya için parola gerekir.
- Korumasız yedekte sağlama toplamı hasarı bulur, kasıtlı değişikliği bulamaz.
- Sürüm yükseltmesi öncesi alınan `s.vN.bak` kopyaları korumasızdır; aynı yoldan geri yüklenebilir.
