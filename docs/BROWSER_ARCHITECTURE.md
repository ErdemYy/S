# S Browser — Mimari (Phase 24, ADR-0036)

S Browser (`SBrowser.exe`) S ekosistemine ait **ayrı bir programdır**. S açık değilken çalışır; S de tarayıcı olmadan normal çalışır. Motor: Microsoft Edge WebView2 Evergreen Runtime, doğrudan Win32 barındırma (`webview2-com`). Motor seçimi için `docs/BROWSER_ENGINE_EVALUATION.md`, güvenlik sınırları için `docs/BROWSER_SECURITY_MODEL.md`, bellek hedefleri için `docs/BROWSER_PERFORMANCE_BUDGET.md`.

## 1. Bileşenler

| Bileşen | Yer | Görev |
|---|---|---|
| Tarayıcı çekirdeği (saf kurallar) | `crates/s-browser` (katman 4; S crate'i yok; yalnız `rusqlite`, `url`, `idna`, `sha2`, `serde`) | Adres çözümleme ve gezinme politikası (`addr`), sekme modeli (`tabs`), Memory Saver kararları (`memory`), izin modeli (`perm`), indirme adlandırma/risk (`download`), oturum ve çökme koruması (`session`), ayarlar (`settings`), SQLite deposu (`store`), görev yöneticisi atfı (`taskman`), yer imi HTML içe/dışa aktarımı (`bookmarks_html`), S geçidi sözleşmesi (`gateway`) |
| Tarayıcı ana programı | `apps/browser` (`s-browser-app`, ikili `SBrowser`) | Win32 penceresi, WebView2 ortamı, arayüz görünümü, sekme görünümleri, olay kuyruğu, boru hatları, iletişim kutuları |
| Tarayıcı arayüzü | `apps/browser/ui` (`index.html`, `chrome.css`, `chrome.js`, `i18n.js`) | Sekmeler, adres çubuğu, iç sayfalar (yeni sekme, geçmiş, yer imleri, indirmeler, ayarlar, izinler, gizlilik, görev yöneticisi, alanlar, hakkında), AI paneli. Exe'ye gömülüdür. |
| S tarafı geçidi | `apps/desktop/src-tauri/src/browser_cmd.rs` | Bağlantı borusunu dinler. `browser_status` / `browser_launch` IPC komutlarını sunar. Assistant, Vision, Knowledge, Projects, Developer Hub ve Island'a tipli erişim sağlar. |

Bağımlılık yönü: `s-browser` → `s-core`. `apps/browser` → `s-browser`, `s-ai::pipe` (boru kimlik doğrulama yardımcıları). S kabuğu → `s-browser` (yalnız `gateway` sözleşmesi için). Döngü yoktur.

`s-browser` S'nin hiçbir engine'ine bağımlı değildir. Tarayıcı, S'nin veritabanını, ayarlarını veya WebView2 profilini açmaz.

## 2. Süreç modeli

```
SBrowser.exe  (Win32 pencere, olay döngüsü, SQLite)
  └─ msedgewebview2.exe  tarayıcı süreci  (pencere/veri klasörü başına tek ortam)
       ├─ GPU süreci
       ├─ ağ / depolama / ses yardımcıları (motor gerektikçe)
       ├─ işleyici: arayüz görünümü  (https://sbrowser.invalid, InPrivate "sbrowser-ui" profili)
       └─ işleyici(ler): web sekmeleri  (site yalıtımı motorun kararıdır; bir işleyici birden çok sekmeye hizmet edebilir)
```

- Aynı veri klasörünü kullanan ikinci bir pencere (başka profil veya gizli pencere) **aynı WebView2 tarayıcı sürecine katılır.** Bu motorun kuralıdır ve bellek açısından olumludur. Profiller yine de ayrı klasörlerdedir (§5).
- S başlarken tarayıcıya ait hiçbir süreç başlamaz. S içinde yalnız boşta bekleyen tek bir boru dinleyici iş parçacığı vardır. O da yalnız `SBrowser.exe` S'nin yanındaysa başlar.
- Tarayıcı kapanınca bütün `msedgewebview2` ağacı kapanır (QA: `lifecycle.processCleanup`).

## 3. Veri klasörleri

| Ne | Yer |
|---|---|
| Tarayıcı verisi (SQLite `browser.db`, oturum, çökme koruması) | `%LOCALAPPDATA%\S\Browser\` |
| WebView2 kullanıcı veri klasörü (profiller, çerezler, önbellek) | `%LOCALAPPDATA%\S\Browser\` altında, profil başına klasör |
| Test modu | `S_BROWSER_TEST_DATA_DIR` = doğrudan `%TEMP%` altındaki `s-test-*` klasörü; veri `<klasör>\browser`, indirmeler `<klasör>\browser\downloads` |

S'nin kendi verisi (`%APPDATA%\app.s.desktop`) ve S'nin WebView2 profili ayrıdır. Bunlar internet içeriğiyle **hiçbir zaman paylaşılmaz.**

## 4. Olay modeli

WebView2 geri çağrıları yalnız bir `Ev` olayını kuyruğa koyar ve `WM_PUMP` gönderir. Durum yalnız UI iş parçacığında, `App::handle` içinde değişir. `try_borrow_mut` başarısız olursa olay yeniden kuyruğa girer; böylece yeniden giriş olmaz.

Boru iş parçacıkları da (`Remote::Command`, `Remote::Link`) aynı kuyruğa yazar. Her eklenen olay işleyicisinin belirteci tutulur. Görünüm kapanırken hepsi kaldırılır; `LIVE_HANDLERS` / `LIVE_VIEWS` sayaçları sızıntı testinde kullanılır.

## 5. Profiller, gizli pencere, Project Spaces

- **Profil** = WebView2 profili (`ICoreWebView2ControllerOptions::SetProfileName`). Çerezler, site depolaması, önbellek ve izinler profile göre ayrıdır. Tarayıcının kendi geçmişi, yer imleri, indirmeleri ve izin kararları da `browser.db` içinde profil sütunuyla ayrılır. En çok 12 profil olabilir.
  - Profil silme ayrı bir onay ister ve `ICoreWebView2Profile8::Delete` ile yapılır.
  - Etkin profil, `default` profil ve penceresi açık olan profil silinemez.
- **Gizli pencere** = `IsInPrivateModeEnabled`. Ayarları ve yer imlerini okur; geçmiş, oturum ve indirme kaydı yazmaz (indirme listesi yalnız bellekte tutulur). Motorun InPrivate verisi pencere kapanınca silinir. Gizli pencere oturumu geri yüklenmez.
- **Project Space** = görsel bir çalışma alanıdır: ad, renk, simge, sekmeler, gruplar, kayıtlı bağlantılar ve yer imi ilişkisi.
  - **Kendi başına çerez veya giriş yalıtımı sağlamaz.** Kullanıcı isterse bir Space'i gerçek bir profille ilişkilendirebilir (`SpaceProfile`).
  - S projesiyle ilişki yalnız kullanıcı seçimiyle kurulur. Liste S'den gelir, yalnız kayıtlı projelerin kimliği ve adıyla (`Projects`).

## 6. Sekme yaşam döngüsü

`Active` → (gizlenince) `Background` → (`TrySuspend` başarılı ve `IsSuspended` doğrulandı) `Sleeping` → (denetleyici kapatıldı) `Discarded` → (açılınca) `Restoring` → `Active`. İşleyici çökerse `Crashed` olur.

- Sekme görünümü **ilk gösterimde** oluşturulur (tembel oluşturma). Oturum geri yüklemede yalnız etkin sekmenin görünümü oluşur.
- Uyku motorun askıya almasıdır; yalnız arayüzde gizlemek "uyuyor" diye gösterilmez.
- Atma (discard) denetleyiciyi kapatır; sayfa açılınca yeniden yüklenir ve arayüz bunu söyler.
- Medya, ekran yakalama veya indirme nedeniyle uyutulamayan arka plan sekmelerine yalnız `MemoryUsageTargetLevel = LOW` uygulanır. Uyuyan sekmede ayrıca uygulanmaz; belge bunu önermez.

Kararlar `s_browser::memory::decide` içindedir; ayrıntılar `docs/BROWSER_PERFORMANCE_BUDGET.md` §2'de.

## 7. Yerleşim

Yatay veya dikey sekmeler ve bölünmüş görünüm (en çok iki bölme) arayüzün hesapladığı dikdörtgenlerle uygulanır. Yerleşim değişikliği yalnız denetleyici sınırlarını değiştirir; sayfa yeniden yüklenmez, yeni görünüm oluşmaz (QA: `tabs.layout.noReload`).

Menü veya iletişim kutusu açıkken web görünümleri gizlenir (`overlay`), çünkü yerel denetleyiciler HTML katmanının üstünde çizilir.

## 8. S ile tümleşme

Ayrıntı `docs/BROWSER_SECURITY_MODEL.md` §7'de. Özet:

| S yüzeyi | Ne yapar |
|---|---|
| S Command | "S Browser'ı aç", "yeni sekme", "gizli pencere", "son sekmeye dön" (tipli `browser_launch`) |
| Asistan | Kullanıcı panelden seçince sayfa metni veya seçim; plan → yük gösterimi → onay → tek istek (Phase 11/23 onay modeli) |
| Vision | Kullanıcı onayıyla sayfa görüntüsü Vision Studio'ya; yalnız S Vision açıksa |
| Knowledge | Kullanıcı isteğiyle not; adres sorgu parametreleri ayıklanmış olarak |
| Projects | Space ilişkisi için kayıtlı projelerin kimliği ve adı |
| Developer Hub | Profillerde kayıtlı yerel portlar; tarama yok |
| Island | İsteğe bağlı "indirme tamamlandı" bildirimi; dosya adı, adres veya başlık içermez |

Ses komutları: bu fazda S'nin ses niyet sınıflandırıcısına yeni bir niyet eklenmedi. Tipli `BrowserAction` kayıt defteri hazırdır (açık madde BRW-11).
