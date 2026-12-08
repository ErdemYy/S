# Phase 21 — S Backup & Extension Foundation — Rapor

**Durum: teknik kapsam kabul edildi** (kullanıcı kararı, 2026-12-08). Bu, nihai ürün kabulü değildir; manuel inceleme bütün geliştirmelerden sonra yapılacak. Yalnız yerel commit onaylandı; push, merge, etiket veya sürüm yok.

Kabulde açık kalanlar: BKP-01…09. Gerçek kullanıcı verisiyle geri yükleme **yapılmadı**. Phase 21 öncesi derlemeyle boşta kaynak karşılaştırması **NOT_RUN**.

## 1. Checkpoint
- Phase 17–20A yerel commit: `05ed093` (`chore: checkpoint phases 17-20A before product expansion`). Kabul veya faz kapanışı değildir.
- Çalışma dalı: `feature/phase-21-backup-extension`. Push yok; `origin/main` hâlâ `a5b2a00`.

## 2. Phase 20A maddeleri
135 açık ve 19 "desteklenmiyor" maddesi kanıtlarıyla korunuyor (`docs/reviews/open-items.tsv`; hiçbir satır silinmedi veya değiştirilmedi). Phase 21 maddeleri ayrı sayılır.

## 3. Uzaktan erişim kilidi
Normal çalıştırmada dinleyici hiçbir ayar veya komutla açılamaz. Yalnız yalıtılmış test verisi ve test değişkeni birlikte kilidi açar. Son EXE üzerinde qa-remote 125/125 ve qa-backup "remote stays fail-closed" geçti. Gerçek cihaz bağlanmadı.

## 4. Yedekleme
- 18 kategori, hazır "tümü" ve "yalnız yapılandırma" seçimleri; notlar ve sohbetler tek tek seçilebilir.
- Dosya, yazıldıktan sonra baştan sona okunup doğrulanmadan başarılı sayılmaz.
- Zamanlama varsayılan kapalı; yalnız S açıkken çalışır, kaçırılan zamanlar gösterilir.
- Saklama kuralı yalnız S'nin oluşturduğu, doğrulanmış zamanlanmış yedekleri kaldırır.
- API anahtarı, parola, jeton, cihaz eşleşmesi ve ses modeli hiçbir yedeğe girmez.
- Home, S Command, Asistan, Etkinlik Merkezi, Timeline (isteğe bağlı), Island ve Ayarlar bağlantıları çalışıyor. Island ve Etkinlik Merkezi yol, ad veya içerik göstermez.

## 5. Geri yükleme
- Önce farklar gösterilir, sonra onay istenir, sonra güvenlik yedeği alınır. Değişiklik yeniden başlatmada tek işlemde uygulanır; hata olursa geri alınır.
- Yarıda kalan geri yükleme yinelenmez; yeniden deneme veya vazgeçme kararı kullanıcınındır.
- Otomasyonlar geri yüklemeden sonra kapalı gelir.
- Gerçek kullanıcı verisi geri yüklenmedi (BKP-01).

## 6. Koruma ve taşınabilirlik sınırları
| Koruma | Sınır |
|---|---|
| Windows hesabı (varsayılan) | Başka bilgisayarda veya Windows yeniden kurulunca açılmaz |
| Parola | Taşınabilir; parola kaybolursa açılamaz. İkinci bilgisayarda denenmedi (BKP-02) |
| Korumasız | Kişisel veri varsa ayrı onay ister; dosyayı alan herkes okur |

Geri yükleme hazırlanırken içerik S'nin klasöründe geçici olarak şifresiz durur (BKP-06).

## 7. Extension temeli
- `s-modules`: bildirim, izin, bağımlılık ve yaşam döngüsü kuralları. 19 yerleşik modül kayıtlı.
- Ayarlar › Modüller: Depolama, Atlas, Ses ve Kişisel Zekâ kapatılabilir. Kapalı modülün komutları arka uçta reddedilir, verisi silinmez. Uzaktan erişim kilitli.
- Üçüncü taraf kod yüklenmez ve çalıştırılmaz (BKP-09).

## 8. Performans (son EXE, sentetik veri)
| Ölçüm | Sonuç |
|---|---|
| Boşta Home, zamanlama kapalı, 20 sn | S.exe 16,2 MB; süreç ağacı 194,9 MB; bir çekirdeğin %1,56'sı |
| Küçük yedek (oluşturma + doğrulama) | 108 ms |
| ~150 MB veri, yedek | 6,9 sn; 7,3 sn CPU; S.exe en çok 24,9 MB; dosya 42,6 MB |
| Aynı yedeği doğrulama | 0,9 sn; en çok 21,1 MB |
| Geri yükleme hazırlığı | 2,2 sn; en çok 25,3 MB |
| Yazarken iptal | 99 ms; geride dosya kalmadı |
| İşlemler sırasında en yavaş arayüz yanıtı | 2 ms |

- **Düzeltilen sorun:** geri yükleme hazırlığı aynı büyüklükte veride 115,7 sn sürüyordu; not karşılaştırması her çift için bütün not gövdesini okuyordu.
- Üç koşuda boşta ağaç 187–195 MB, CPU %0,94–1,56 arasında değişti; büyük yedek bir koşuda 13,9 sn sürdü.
- Yedekleme ve modül temeli yeni iş parçacığı veya yoklama eklemez. Phase 21 öncesi derlemeyle yan yana boşta karşılaştırma **NOT_RUN**; ek boşta maliyet ayrı bir sayı olarak bilinmiyor.

## 9. Test sonuçları
| Kontrol | Sonuç |
|---|---|
| fmt, clippy (`-D warnings`), `cargo test --workspace` | temiz; 536 geçti, 0 hata, 4 ignored |
| TypeScript, production build, birim testleri | temiz; 70/70 |
| cargo deny, pnpm audit, sürüm tutarlılığı | temiz |
| Graphify | Yalnız AST güncellemesi, 0 token. 20 döngü kaydının tamamı crate içi; crate'ler arası döngü yok |
| Gizlilik taraması (93 değişen/yeni dosya) | bulgu yok |

### Native kapsam matrisi
| Paket | Sonuç | Derleme / neden |
|---|---|---|
| qa-backup (yeni) | 98/98 | Son EXE (12:10) |
| qa-voice | 92/92 | Son EXE; ses servisi ve modül anahtarı değişti |
| qa-assistant | 68/68 | Son EXE; yeni yedek sorusu |
| qa-unified | 97/97 | Son EXE; Etkinlik Merkezi |
| qa-desktop-island | 106/106 | Son EXE; yeni bildirimler |
| qa-timeline-focus | 87/87 | Son EXE; yeni olay türü |
| qa-knowledge | 92/92 | Son EXE; geri yükleme sonrası indeks |
| qa-remote | 125/125 | Son EXE; kilit |
| qa-security | 33/33 | Son EXE; IPC izinleri değişti |
| qa-automation | 71/71 | Bir önceki derleme. Sonrasında yalnız ses durumu bildirimi ve Etkinlik Merkezi satırları değişti |
| qa-native | 108/108 + 3 MANUAL | Bir önceki derleme, aynı gerekçe |
| qa-storage, qa-atlas-spatial, qa-personal-intelligence | Atlandı | Motor kodu değişmedi; aç/kapa davranışı qa-backup içinde |
| qa-system, qa-projects, qa-workspaces, qa-ai, qa-windows-control, qa-orchestration | Atlandı | Bileşen kodu değişmedi |
| qa-voice-real, qa-walkthrough | Atlandı | Phase 20A kapsamı |

### Testlerin bulduğu ve değişen beklentiler
- **Ürün hatası (Phase 20A'dan), düzeltildi:** OpenAI anahtarı kaydedildikten sonra Ses ayarlarındaki anahtar devre dışı kalıyordu; ses durumu artık yenileniyor.
- **Ürün hatası (Phase 21), düzeltildi:** aynı milisaniyede oluşmuş iki farklı not geri yüklemede birbirinin üzerine yazılabilirdi. Artık ayrı not olarak eklenir.
- **qa-assistant:** araç sayısı 50 → 51 (yalnız kullanıcıya açık yedek durumu).
- **qa-voice:** yanlış tablo adı düzeltildi (`app_meta`).
- **qa-security:** Home artık testin kaydettiği düşmanca Focus başlığını düz metin gösteriyor. İşaretin yalnız metin olduğu, öğe veya betik oluşturmadığı sayfada doğrulandı. Denetim URL işaretlerini her yerde, genel işareti öznitelik, öğe ve betikte arıyor.

## 10. Yeni açık maddeler
BKP-01…09 (`docs/QA_OPEN_ITEMS.md`): gerçek veriyle ilk geri yükleme, ikinci bilgisayar, ikinci Windows hesabı, USB bellek, gerçek uyku, geçici şifresiz alan, görsel ve ekran okuyucu kabulü, eski 100 ms ses iş parçacığı, üçüncü taraf eklenti.

## 11. Git
Kabul sonrası tek yerel commit: `feat: add backup engine and extension foundation` (dal `feature/phase-21-backup-extension`). Push, merge, etiket, sürüm, reset ve stash yok.

## 12. EXE
`target/release/S.exe` (2026-12-08 12:10, 25.904.640 bayt, imzasız). Yardımcı EXE'ler aynı klasörde.

## Belgeler
ADR-0030, ADR-0031, `BACKUP_ARCHITECTURE.md`, `EXTENSION_FOUNDATION.md`, `guides/S_BACKUP_GUIDE_TR.md`, `FUTURE_BACKLOG.md`. Yeni bağımlılıklar ve lisansları ADR-0030'da.
