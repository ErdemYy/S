# Phase 24 — S Browser & Low-Memory Architecture: Rapor

Tarih: 2026-12-10 · Dal: `feature/phase-24-browser` · Durum: **teknik kapsam ACCEPTED** (kullanıcı kararı, 2026-12-10; nihai ürün/estetik kabulü değil). Yalnız yerel commit `feat: add S Browser with low-memory architecture`; push, birleştirme, etiket ve sürüm yok.

Kapanış notları: gerçek internet sitesiyle yapılan tek doğrulama, arama testinin ilk sürümünde bir kez yüklenen DuckDuckGo sonuç sayfasıdır; gerçek site, medya ve ağır sayfa uyumluluğu MANUAL (BRW maddeleri). Benchmark ve tarayıcı karşılaştırması **tek ölçümlüktür**; kesin tarayıcı sıralaması değildir. BRW-18 kapanış kanıtı (`ui.noInterfaceReload`) korunur; 17 açık + 2 desteklenmiyor BRW kaydı korunur.

İlgili belgeler:
- `docs/BROWSER_ENGINE_EVALUATION.md`
- `docs/BROWSER_ARCHITECTURE.md`
- `docs/BROWSER_SECURITY_MODEL.md`
- `docs/BROWSER_PERFORMANCE_BUDGET.md`
- `docs/reports/BROWSER_BENCHMARK_REPORT.md`
- `docs/guides/S_BROWSER_GUIDE_TR.md`
- ADR-0036
- İlerleme kaydı: `docs/reports/PHASE_24_PROGRESS.md`

## 1. Phase 23 yerel commit sonucu
`c64268f feat: add S Vision and visual intelligence`, yalnız yerel; push, birleştirme ve etiket yok. Commit öncesinde yapılanlar:
- ADR-0034/0035 gerçek durumla hizalandı.
- VIS23-01…12 korundu.
- Vision bellek ölçümlerinin yalnız S.exe kapsamını içerdiği ve `s-vision-decode.exe` bağımlılığı rapora yazıldı.
- Sır ve kişisel veri taraması yapıldı.

## 2. Seçilen motor
**Microsoft Edge WebView2 Evergreen Runtime** (bu bilgisayarda 158.0.4370.61). `webview2-com` 0.39 ile doğrudan Win32'de barındırılır; Tauri/wry kullanılmaz. Yalnız Stable kanal kabul edilir.

## 3. Seçimin gerçek gerekçeleri
1. Güvenlik güncellemeleri Microsoft'un Evergreen kanalından gelir; S eski bir Chromium taşımaz.
2. Ek dağıtım boyutu yok: SBrowser.exe 3,6 MB.
3. Gereken bütün API'ler resmî: sekme başına denetleyici, profil, InPrivate, `TrySuspend`, `MemoryUsageTargetLevel`, indirme, izin, süreç bilgisi, favicon.
4. Sandbox, site yalıtımı ve sertifika doğrulaması motorun varsayılanıdır; ek Chromium bayrağı yoktur.
5. S zaten WebView2 kullanıyor; aynı test sürücüsü (yalnız test modunda CDP) kullanılabildi.

## 4. WebView2 ve CEF değerlendirmesi
Resmî WebView2 belgeleri okundu: askıya alma, bellek hedefi, profiller, süreç modeli, dağıtım, indirme.

CEF Bitbucket wiki'si ve yapı dizini erişilemedi. **CEF ölçülmedi.** Gerekçe: SDK indirme, ikinci derleme hattı ve ikinci bir kabuk gerekirdi; güvenlik güncellemesi ve yüzlerce MB'lık dağıtım yükü de S'ye geçerdi. Bu bir ölçüm değil, mimari gerekçedir (BRW-02). Chromium çatallaması tek kişilik ekip için sürdürülemez. Ayrıntı: değerlendirme belgesi §4–6.

## 5. Bağımsız executable mimarisi
- `SBrowser.exe` (`apps/browser`) ayrı programdır. Saf çekirdek `crates/s-browser` katman 4'tedir ve hiçbir S crate'ine bağlı değildir (yalnız serde, url, idna, rusqlite, sha2).
- Kendi veri klasörü vardır (`%LOCALAPPDATA%\S\Browser`) ve kendi WebView2 kullanıcı veri klasörü. S'nin verisine ve WebView2 profiline dokunmaz.
- **S kapalıyken açılır** (QA `start.independent`, `start.noS.after`). S kapanınca da gezinme sürer (`gateway.sGoneBrowserWorks`).
- **S, tarayıcı süreci başlatmaz.** S içinde yalnız boşta bekleyen bir boru dinleyici iş parçacığı vardır; o da yalnız SBrowser.exe S'nin yanındaysa başlar.
- Profil penceresi başına tek örnek kuralı vardır. İkinci başlatma, adresi açık pencereye iletir.

## 6. Sekme özellikleri
- yeni sekme, kapatma, kapatılanı yeniden açma (25), çoğaltma, sürükle-bırak sıralama, sabitleme, sessize alma
- ses, yükleniyor, uyuyor ve atıldı göstergeleri
- gruplar: ad, 8 renk, daraltma, gruptan çıkarma
- diğerlerini kapat, sağdakileri kapat, sekme arama
- çökme kurtarma: işleyici çökünce sekmede "yeniden yükle"; açılış-çökme döngüsünde son sekmeyi atlama seçeneği
- **Yatay ve dikey düzen** kalıcıdır; geçiş sayfaları yeniden yüklemez ve görünüm oluşturmaz (QA `tabs.layout.noReload`).
- Açılır pencereler merkezi politikadan geçer ve ayrı pencere değil sekme olur.

Sınırlar: en çok 500 sekme ve 64 grup.

## 7. Split View
- İki sekme yan yana, ayrı gezinme ve iki gerçek, görünür web içeriği (QA `split.bothLive`: iki bölme de `visible`).
- Ayırıcıyla boyutlandırma, yer değiştirme, odak bölmesi ve kapatma.
- Maliyet: 2 canlı bölme, diğerleri atılmışken **135,6 MB** (tek canlı sekmeyle 126,5 MB).
- Üçüncü bölme yoktur. Kapatınca ikinci görünüm arka plan kurallarına döner.
- Dikey (üst/alt) bölme yapılmadı; yalnız yan yana.

## 8. Project Spaces
- Ad, renk, simge, sekmeler, gruplar, kayıtlı bağlantılar ve yer imi ilişkisi.
- İsteğe bağlı S projesi eşlemesi: liste S'den yalnız kayıtlı proje kimliği ve adıyla gelir. QA'da 0 proje döndü, hiçbiri uydurulmadı.
- İsteğe bağlı profil ilişkisi.
- **Space tek başına çerez veya giriş yalıtımı sağlamaz.** Bu durum arayüzde ve rehberde yazılıdır.
- S kapalıyken Space'ler çalışır.

## 9. Profiller ve gizli mod
- Profil = WebView2 profili. Çerez, depolama, önbellek ve izinler ayrıdır; tarayıcının geçmişi ve izin kararları profil sütunludur.
  - QA `profile.isolation`: ikinci profilde `localStorage` ve çerez boş.
  - QA `profile.historySeparate`.
- En çok 12 profil. Silme ayrı onay ister. Etkin, varsayılan ve açık profil silinemez (QA `profile.deleteDefaultRefused`).
- Aynı veri klasöründeki pencereler tek WebView2 tarayıcı sürecini paylaşır (motor kuralı; bellek kazancı).
- **Gizli pencere:** InPrivate profil.
  - Geçmiş, oturum ve indirme kaydı yok; normal profil verisiyle karışmaz (QA `private.*`).
  - Timeline, Personal Memory ve AI'ye otomatik aktarım yok.
  - Arayüz ve rehber anonimlik iddiası taşımaz.

## 10. Yer imleri ve geçmiş
- **Yer imleri:** klasörler, düzenleme, silme, arama, sıralama, yer imi çubuğu, Space ilişkisi.
  - HTML içe/dışa aktarma: ayrıştırıcı betik çalıştırmaz, birim testlidir. İletişim kutuları MANUAL (BRW-16).
  - Başka tarayıcıların veritabanları okunmaz.
- **Geçmiş:** URL, başlık, zaman, profil ve isteğe bağlı Space.
  - Arama, tarih filtresi, tek kayıt, dönem ve tümünü silme.
  - Saklama süresi (varsayılan 90 gün) ve geçmişi kapatma (QA `history.disabled`).
  - Sorgu parametreleri kayıtta ayıklanır. Form ve gizli alan değerleri girmez (QA `history.noFormSecrets`).
  - Graphify, Timeline veya Personal Intelligence'a aktarılmaz.

## 11. Download Manager
- Motorun indirme API'si kullanılır. Gösterilenler: ad, köken, hedef, ilerleme, alınan ve toplam bayt, hız, tahmini süre, durum.
- Durumlar: tamamlandı, iptal, kesildi, duraklatıldı, başarısız.
- Kullanıcı klasörü veya "her seferinde sor" (Farklı kaydet, Windows'un üzerine yazma onayıyla).
- İptal; motor izin verirse duraklat/sürdür; aç (açık eylem), klasörde göster, kaydı sil.
- Doğrulananlar:
  - **üzerine yazma yok** (`report (1).txt`),
  - **yol geçişi engellendi** (`..\..\evil.txt` → indirme klasöründe `evil.txt`),
  - **otomatik çalıştırma yok**,
  - yürütülebilir dosya `executable` riskiyle işaretlenir ve açmadan önce ek onay ister (`brw.dl.confirm`),
  - iptalde yarım dosya silinir.
- SmartScreen açıktır; S Browser'ın kendi virüs taraması yoktur ve öyle bir iddia da yoktur.
- Test modunda indirmeler test klasörüne gider. Bu fazda düzeltildi: önce kullanıcının İndirilenler klasörüne gidecekti.

## 12. Site izinleri
- Köken + profil + tür; motorun 14 izin türü gösterilir (dış uygulama izni ayrıca protokol politikasındadır).
- Varsayılan: açılır pencere Engelle, diğerleri Sor. "Hatırla" seçilmezse yalnız o istek için geçerlidir; gizli pencerede kalıcı değildir.
- Doğrulananlar:
  - **bir sitedeki karar başka siteye geçmez** (QA `perm.notShared`),
  - izinler listelenir ve kaldırılır.
- Site mikrofon izni S Voice izni değildir. Kamera, mikrofon ve ekran paylaşımı gerçek aygıtla denenmedi (BRW-17).

## 13. Memory Saver gerçek çalışma biçimi
- **Uyku:** gizli görünümde `TrySuspend`. "Uyuyor" yalnız motor `IsSuspended` ile doğrulayınca gösterilir (QA `saver.sleep.engine`).
- **Atma:** denetleyici kapatılır, açılınca yeniden yüklenir (QA `saver.discard`, `saver.restore`). Atma görünüm sayısını gerçekten düşürür.
- Medya, indirme ve yakalama nedeniyle korunan arka plan sekmesine yalnız `MemoryUsageTargetLevel = LOW` uygulanır.
- Modlar: Dengeli (15 dk uyku, atma kapalı — varsayılan), Maksimum Tasarruf (5 dk / 30 dk atma / 6 canlı), Performans (60 dk), Özel.
- Ayarlar:
  - zaman aşımları, en çok canlı sekme,
  - medya ve indirme koruması,
  - "asla uyutma" siteleri,
  - tembel geri yükleme,
  - arka plan politikası,
  - sekme başına "uyanık tut" ve elle uyutma.
- Otomatik davranış test saatiyle doğrulandı (yalnız test modunda `S_BROWSER_TEST_CLOCK`):
  - arka plan sekmesi uyudu,
  - **ses çalan sekme uyutulmadı** (`saver.auto.protectMedia`),
  - uyanık tutulan sekme yeniden uyutulmadı.
- Gerçek ölçüm: uyku belleği az düşürür (10 sekme: 298,6 → 265,7 MB) ve işlemciyi durdurur; atma belleği bırakır (→ 126,5 MB).
- Güvenli olmayan bayrak yok; sandbox ve site yalıtımı kapatılmadı.

## 14. Browser Task Manager
- Shift+Esc açar. `GetProcessExtendedInfos` ile yalnız bu tarayıcının WebView2 süreçlerini gösterir: tarayıcı, GPU, yardımcı, işleyici.
- Sütunlar: PID, özel bellek, çalışma kümesi, CPU ve ilişkili sekmeler. Paylaşılan işleyicide tüketim sekmelere bölünmez ("paylaşılan" yazar).
- Yalnız sayfa açıkken saniyede bir örnekleme yapar.
- Sekmeyi kapatma ve uyutma var; başka uygulamaların süreçleri sonlandırılamaz.
- Görsel kabul bekliyor (BRW-04).

## 15. S Assistant, Voice ve Vision entegrasyonları
- **Assistant:** yeni sağlayıcı sistemi yok; Phase 23 `visual_plan`/`visual_run` görüntüsüz kullanılır.
  - Panel açılmadan hiçbir şey çalışmaz (benchmark: AI süreci 0; panel açıkken +3,5 MB).
  - Kullanıcı seçili metni veya sayfa metnini ve isteğe bağlı adresi seçer.
  - Plan ekranı sağlayıcıyı, modeli, ana makineyi, dış veya yerel oluşu, ücreti, en çok token'ı ve **gönderilecek metnin tamamını** gösterir.
  - Çalıştırma jeton + SHA-256 özetiyle olur. Sahte jeton veya özet reddedilir (`gateway.ai.consentRequired`). Sağlayıcı yoksa sahte yanıt üretilmez (`gateway.ai.noProviderNoAnswer`).
  - Sayfa metni `<page-content>` çiti içinde güvenilmez veri olarak işaretlenir; istek araçsızdır.
  - **Başarılı yanıt yolu uçtan uca denenmedi** (BRW-14). Gerçek AI kotası kullanılmadı.
- **Vision:** sayfa görüntüsü yalnız S Vision açıkken ve onayla Vision Studio'ya gider; çözümü yalıtılmış yardımcı yapar.
  - Vision kapalıyken görüntü alınmaz. Bu fazda düzeltildi: önce yakalanıp S tarafından reddediliyordu (`gateway.vision.offStaysOff`).
  - Tarayıcı Vision'ı açamaz.
  - Açık Vision yolu denenmedi (BRW-15).
- **Voice:** tipli `BrowserAction` kayıt defteri ve `browser_launch` hazır. **S Voice niyet sınıflandırıcısına bağlanmadı** (BRW-11). Mikrofon ve "Hey S" maddeleri kapatılmadı.
- **Knowledge:** kullanıcı isteğiyle not; adres ayıklanmış (`gateway.saveNote`).
- **S Command:** S Browser'ı aç, yeni sekme, gizli pencere, son sekme (`gateway.command`).
- **Island:** isteğe bağlı (varsayılan kapalı), adsız "indirme tamamlandı" bildirimi; uçtan uca denenmedi (BRW-15).
- **Backup:** tarayıcı verisi girmez (BRW-12).

## 16. Developer Hub entegrasyonu
- Developer Hub profillerinde kayıtlı yerel portlar yeni sekme sayfasında ve Space'lerde bağlantı olur (`gateway.devLinks`). Ağ taraması yoktur.
- DevTools pencere içi açılır ve ayarla kapatılabilir. **Uzaktan hata ayıklama portu açılmaz;** test modu dışında bütün `WEBVIEW2_*` ortam değişkenleri silinir.
- Önbelleği atlayan yenileme var.
- Terminale otomatik komut gönderilmez; web sayfasına localhost vekâleti verilmez.

## 17. Güvenlik sınırları
Ayrıntı `docs/BROWSER_SECURITY_MODEL.md`. QA'daki saldırgan test sayfası şunları doğruladı:
- Web sayfasında Tauri IPC yok; ana makine nesnesi yok (istek reddedildi).
- `chrome.webview.postMessage` hiçbir şeyi değiştirmedi (ayarlar ve sekmeler aynı).
- Arayüz kökeni fetch, çerçeve, bağlantı ve betik gezinmesiyle yüklenemedi. Tek arayüz sayfası var.
- `file:`, `javascript:`, `edge:`, `s-browser:` ve `ms-settings:` bağlantıları gezinmedi. **Windows Ayarları açılmadı.**
- Not: sayfanın kendi `javascript:` bağlantısı gezinme değildir. Chromium onu aynı sayfada, sayfanın kendi betiği gibi çalıştırır; QA bunu gözlemledi. Ek yetki vermez: sekme gezinmedi, köprü yok. Adres çubuğundan ve S Browser'ın başlattığı gezinmelerde `javascript:` engellenir.
- Betikle açılan açılır pencere engellendi.
- Sertifika hatasında sayfa yüklenmedi; atlatma yok.

S geçidi:
- S dışı bir istemci (Node) bağlantı borusundan **yanıt alamadı** (`gateway.s.foreignClientRejected`).
- `browser_launch` `file:` ve tipsiz eylemleri reddetti.

Bu fazda bulunan ve düzeltilen güvenlik hataları:
1. Saldırgan sayfa arayüz kökenini çerçevede yükleyebiliyordu → ana makine engeli + `FrameNavigationStarting` politikası.
2. Adres çubuğuna yazılan arayüz adresi engellense de sekme adresi o adresi gösteriyordu (adres taklidi riski) → çözümleme reddeder; `load()` politikanın izin vermediği adresi yazmaz.
3. Vision kapalıyken sayfa görüntüsü S'ye gönderiliyordu → ön koşul.
4. Test modunda indirme kullanıcının İndirilenler klasörüne gidecekti → test klasörü.

Açık:
- Web sayfasında işlevsiz `window.chrome.webview` nesnesinin varlığı (motor davranışı; BRW-06).
- QA'da görülen arayüz "yeniden yüklenmesi" test yarışı çıktı (DevTools hedefi ilk yüklemeden önce görünüyordu); hazır olduktan sonra yeniden yükleme yok (`ui.noInterfaceReload`). BRW-18 kanıtla kapandı.

## 18. RAM ve CPU benchmark sonuçları
Bütün süreç ağacı, özel çalışma kümesi, yerel hafif sayfalar, tek ölçüm (ayrıntı `BROWSER_BENCHMARK_REPORT.md`):

| Senaryo | Ölçülen | Hedef | Sonuç |
|---|---|---|---|
| Boş yeni sekme | 82,7 MB | 100–200 MB | PASS |
| Tek hafif site | 102,8 MB (statik) / 120,0 MB (JS) | 150–300 MB | PASS |
| 5 sekme | 197,3 MB | 300–600 MB | PASS |
| 10 sekme, uyuyan | 265,7 MB | 400–800 MB | PASS |
| 10 sekme, atılmış | 126,5 MB | 400–800 MB | PASS |
| AI paneli kapalı | 0 AI süreci | — | PASS |
| Tarayıcı kapalı: S'ye ek yük | süreç yok; S'deki bellek farkı ölçülmedi | — | Süreç PASS, bellek NOT_RUN |

Diğer ölçümler:
- 60 s boşta: CPU %1,5 (tek çekirdek).
- 30 aç/kapa: +1,3 MB, işleyici sabit.
- Ağır gerçek siteler ölçülmedi.

## 19. Diğer tarayıcılarla karşılaştırma
Aynı yerel sayfalar, geçici profiller, aynı bekleme, aynı ölçü; tek ölçüm.

| | 1 sekme | 5 sekme | 10 sekme |
|---|---|---|---|
| S Browser | 105,4 MB | 206,0 MB | 340,6 MB |
| Chrome 159.0.8154.58 | 180,0 MB | 255,5 MB | 342,8 MB |
| Edge 158.0.4370.61 | 210,2 MB | 309,4 MB | 419,8 MB |
| Brave 159.1.101.63 | 93,8 MB | 183,1 MB | 288,0 MB |

Firefox kurulu değil, indirilmedi. Kullanıcının açık Edge oturumuna dokunulmadı.

**Sonuç:** S Browser bu koşullarda Chrome ve Edge'den az ya da eşit, **Brave'den fazla** bellek kullandı. "Rakiplerden daha az RAM" iddiası desteklenmiyor. Karşılaştırma genel sıralama için yetersiz (inconclusive).

## 20. Açılış hızı
- Soğuk açılış (yeni profil, arayüz hazır): **827 ms**.
- Ilık açılış: **597 ms**.
- 10 sekmelik oturumun tembel geri yüklenmesi: **593 ms** (1 görünüm).
- İlk web sayfası gezinmesi 3,4 s (ilk işleyicinin açılışı dahil); sonraki gezinme 42 ms (BRW-20).

## 21. Kapanış sonrası kaynak temizliği
Pencere kapanınca bütün WebView2 ağacı sonlandı; hiçbir süreç kalmadı (QA `lifecycle.processCleanup`, benchmark 14). Tüm ağacın bitmesi 4–8 s sürdü (BRW-20).

Diğer gözlemler:
- Sekme kapatılınca olay işleyicileri ve görünümler bırakılıyor: 15 aç/kapa sonrasında görünüm 4 → 4, işleyici 72 → 72; benchmark'ta 30 aç/kapa sonrasında 18 → 18.
- İndirme işleyicileri indirme bitince kaldırılıyor (`download.handlersReleased`).
- Ayrıca, `register` yarıda hata verirse eklenen işleyiciler artık kaldırılıyor.

## 22. Test sonuçları
Hepsi son kod üzerinde; S.exe ve SBrowser.exe son koddan derlendi:

| Kontrol | Sonuç |
|---|---|
| `cargo fmt --check` | PASS |
| `cargo clippy --workspace --all-targets -D warnings` | PASS (4 yeni lint düzeltildi) |
| `cargo test --workspace` | 626 geçti, 0 başarısız, 4 yok sayılan |
| `s-browser` birim testleri | 15/15 |
| `browser_cmd` birim testleri | 3/3 |
| `modules_cmd` birim testleri | 2/2 (modül 23) |
| `pnpm build` | PASS |
| `pnpm test:unit` | 87/87 |
| `tsc --checkJs` SBrowser arayüz betikleri | PASS. Bulunan hata düzeltildi: onay ekranında `null` metni basılıyordu. |
| `node scripts/check-version.mjs` | 0.9.0-beta.4 tutarlı |
| `cargo deny check` | advisories, bans, licenses, sources ok |
| `pnpm audit --prod` | bilinen açık yok |
| `third-party-notices.py` | değişiklik yok (yeni üçüncü taraf paket yok) |
| **`qa-browser`** (native, release, S geçidi dahil) | **118 PASS, 0 FAIL, 1 MANUAL** (119) |
| Benchmark | 17 senaryo + karşılaştırma tamamlandı |

`qa-browser` çalıştırma geçmişi (dürüstlük için):
- 74/77 → 88/89 → 111/119 → 97/104 → 116/118 → 117/118 → 116/118 → 117/119 → 118/119 (son iki tam çalıştırma 0 FAIL).
- Ürün hataları düzeltildi: ACL, modül kaynak adı, adres taklidi, Vision ön koşulu, test klasörü dışına indirme.
- Test hataları düzeltildi: zamanlama beklemeleri, paylaşılan motor portu, yanlış sekmenin kapatılması, sekme başlığının geç okunması, pencerenin ilk yüklemesinin yeniden yükleme sanılması.
- Hiçbir assertion zayıflatılmadı. Klavye testi, sentetik olayların yerel yola ulaşmadığı kanıtlanınca MANUAL yapıldı.

Eski paket kapsam matrisi:

| Paket | Durum | Neden |
|---|---|---|
| qa-backup | Çalıştı: **98/98** | Modül sayısı beklentisi 21 → 23 güncellendi. Gerekçe: Phase 23 `vision` ve Phase 24 `browser` gerçek yerleşik modüller; beklenti Phase 23'ten beri eskiydi. |
| qa-vision | Atlandı | Vision kodu değişmedi; tarayıcıdan Vision'a yalnız mevcut `engine.open` çağrılıyor. Kapalı yol `qa-browser`'da. |
| qa-assistant | Atlandı | Asistan kodu değişmedi; mevcut `visual_plan`/`visual_run` çağrılıyor. Onay sınırı `qa-browser`'da. |
| qa-developer-hub | Atlandı | Yalnız salt okuma `registered_ports()` eklendi. |
| qa-desktop-island | Atlandı | Yalnız yeni bir bildirim türü eklendi; mevcut türlerin davranışı değişmedi. |
| qa-native ve diğer paketler | Atlandı | Etkilenmedi. IPC kabuğu yalnız 2 komut, ACL ve modül girdisi ekledi. Ortak testler (`commands`, `modules_cmd`, ACL/risk tablosu eşlemesi) cargo test'te geçti. |

## 23. Gerçek, sentetik ve manuel doğrulamalar
- **Gerçek:**
  - WebView2 158 motoru;
  - gerçek süreç ağaçları ve bellek;
  - gerçek indirme, izin, askıya alma, atma, profil ve InPrivate davranışı;
  - gerçek adlandırılmış borular ve süreç görüntüsü doğrulaması;
  - gerçek S.exe (test modu) ile geçit;
  - gerçek Chrome, Edge ve Brave (geçici profiller).
- **Sentetik:**
  - yalnız 127.0.0.1 test sayfaları (statik, JS, saldırgan, izin, açılır pencere, indirme, medya);
  - bu çalıştırma için üretilen kendinden imzalı sertifika;
  - test saati hızlandırıcısı;
  - S'de sağlayıcısız Asistan.
- **Manuel (yapılmadı):**
  - gerçek siteler ve medya,
  - klavye ve fare,
  - görsel kabul,
  - iletişim kutuları,
  - gerçek kamera ve mikrofon,
  - DRM.
- Arama testinin ilk sürümü bir kez gerçek DuckDuckGo arama sayfasını yükledi (hesap yok, form yok, kişisel veri yok); test yerel çözümleme kontrolüyle değiştirildi.

## 24. Desteklenmeyen tarayıcı özellikleri
- Tarayıcı uzantıları (BRW-05).
- Parola yöneticisi ve otomatik doldurma (BRW-09).
- Eşitleme.
- Varsayılan tarayıcı kaydı (BRW-07).
- DRM/Widevine ve resim içinde resim garantisi (BRW-08).
- Sesli tarayıcı komutları (BRW-11).
- Dikey (üst/alt) bölünmüş görünüm.
- Reklam/izleyici engelleyici filtre listesi: yalnız motorun izleme önleme seviyeleri var. Kendi filtre motoru lisans, güncelleme ve performans maliyeti nedeniyle eklenmedi; kötü amaçlı yazılım veya kimlik avı koruması iddiası yok.
- Yalnız SBrowser için önbellek sınırı (BRW-10).
- S içinde tarayıcı ayar ekranı (BRW-19).

## 25. Yeni açık maddeler
BRW-01…20 (`docs/QA_OPEN_ITEMS.md` Phase 24 bölümü, `docs/reviews/open-items.tsv`): 17 açık (MANUAL ve kullanıcı incelemesi dahil), 2 desteklenmiyor (BRW-05, BRW-09), 1 kanıtla kapandı (BRW-18).

## 26. Güncel toplam açık madde sayısı
`python scripts/open-items-tracker.py`: **239 satır — 33 kapalı, 185 açık, 21 desteklenmiyor**. Phase 23 sonunda 168 açık + 19 desteklenmiyordu. Phase 20A/33 maddeleri bu fazda ele alınmadı. Uzak Komut Merkezi kilidi (`remote_cmd::may_unlock`) değişmedi (QA `remote.failClosed`).

## 27. Git durumu
- Dal `feature/phase-24-browser`, son commit `c64268f` (Phase 23). **Phase 24 değişiklikleri commit edilmedi;** push, birleştirme, etiket ve sürüm yok.
- Yeni dosyalar:
  - `crates/s-browser/`
  - `apps/browser/`
  - `apps/desktop/src-tauri/src/browser_cmd.rs`
  - belgeler
- Değişen dosyalar: IPC kabuğu, modüller, ACL, risk tablosu, Island bildirimi, Developer Hub, S Command, i18n, `qa-backup.mjs`, `.graphifyignore`.
- Graphify: yalnız `graphify update .` (AST, ücretsiz); semantik çıkarım yok, token maliyeti 0. `.graphifyignore`'a tarayıcı verisi, profil, önbellek ve test klasörleri eklendi.
- Son doğrulama: §22'deki bütün kontroller son kod üzerinde (2026-12-10). Kod değişikliği sonrasında yalnız QA test dosyası değişti; ürün kodu değişmedi.
- `graphify cycles`: 20 kayıt, hepsi önceden var olan crate içi `lib.rs` ↔ modül döngüsü; tarayıcı dosyası yok. `s-browser` hiçbir S crate'ine bağlı değil.

## 28. Güncel executable konumları
- **`C:\Proje\S\target\release\S.exe`**
- **`C:\Proje\S\target\release\SBrowser.exe`** (3,6 MB). Aynı klasörde S.exe ile birlikte durmalıdır; geçit eş program doğrulaması buna dayanır. Tek başına da çalışır.
- Mevcut yardımcılar, değişmedi:
  - `s-vision-decode.exe`
  - `s-ai-hook.exe`
  - `s-knowledge-parse.exe`
  - `s-voice-worker.exe`
- Çalışma zamanı: Microsoft Edge WebView2 Runtime (Evergreen; Windows 11'de kurulu). SBrowser ayrıca bir çalışma zamanı dosyası taşımaz.
- İmzasız ikililer GitHub'a yüklenmedi.

---

**S — PHASE 24 S BROWSER & LOW-MEMORY ARCHITECTURE READY FOR REVIEW**
