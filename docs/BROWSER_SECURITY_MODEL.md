# S Browser — Güvenlik Modeli (Phase 24, ADR-0036)

Temel ilke: **internet içeriği güvenilmezdir ve S'nin hiçbir yerel yetkisine ulaşamaz.** Tarayıcı arayüzü (adres çubuğu, sekmeler, ayarlar) web sayfalarından ayrı bir görünümde, ayrı bir kökende, ayrı bir InPrivate profilde çalışır. S ile iletişim yalnız tipli, sınırlı ve kimliği doğrulanmış borularladır.

## 1. Tehdit tablosu

| Tehdit | Önlem | Doğrulama |
|---|---|---|
| Web sayfasından yerel IPC'ye yükselme | İçerik görünümlerinde `IsWebMessageEnabled = false`, `AreHostObjectsAllowed = false`; `WebMessageReceived` işleyicisi yok; başlatma betiği yok; Tauri yok | QA `trust.noTauri`, `trust.noHostObjects`, `trust.postMessageInert` |
| Arayüz taklidi / arayüz kökenine gezinme | Arayüz `https://sbrowser.invalid` kökeninde, exe'ye gömülü dosyalardan `WebResourceRequested` ile sunulur. Web sekmesinde bu ana makine her düzeyde (üst gezinme + çerçeve) `Block`. Arayüz görünümü kendi kökeni dışına gidemez; yeni pencere açamaz. | `trust.chromeNavBlocked`, `trust.chromeFrameBlocked`, `trust.chromeFetchBlocked`, `trust.link.chrome`, `trust.oneChromeView` |
| Arayüze sahte mesaj | `WebMessageReceived` yalnız arayüz görünümünde ve yalnız kaynak arayüz kökeniyse işlenir; en çok 2 MB; `deny_unknown_fields` ile tipli ayrıştırma | Birim + QA |
| Başlıkla adres taklidi | Adres çubuğu her zaman motorun bildirdiği üst düzey adresi gösterir; ana makine vurgulanır; IDN, karışık yazı veya kullanıcı adı:parola içeren adres uyarı alır | `addr` birim testleri |
| Tehlikeli şemalar | `file:`, `javascript:`, `data:` (üst düzey), `vbscript:`, `view-source:`, `chrome:`/`edge:`/`devtools:`, uzantı şemaları, `s-browser:` → `Block`. Diğer şemalar `External`. | `nav.scheme.*`, `trust.link.*` |
| Sayfanın kendi `javascript:` bağlantısı | Gezinme değildir (`NavigationStarting` yok); Chromium onu aynı sayfanın içinde, sayfanın kendi betikleri gibi çalıştırır. Sayfaya yeni yetki vermez: sekme gezinmez, arayüze ve yerel koda yol yoktur. Adres çubuğuna yazılan veya S Browser'ın başlattığı `javascript:` engellenir. | `trust.link.js`, `nav.scheme.js` |
| Dış protokol kötüye kullanımı | `LaunchingExternalUriScheme`: `ms-*`, `search-ms`, `shell`, betik yorumlayıcıları, `appinstaller` vb. her zaman iptal; kalanlar motorun kendi onay iletişimiyle | `trust.externalRefused` (Windows Ayarları açılmadı) |
| Açılır pencere bombardımanı | `NewWindowRequested` her zaman merkezi politikadan geçer. Kullanıcı hareketiyle açılan pencere tek sekme olur; betikle açılan, site izni yoksa engellenir ve bildirilir. Ayrı WebView penceresi oluşmaz. | `popup.scriptBlocked`, `popup.userInTab` |
| Sertifika atlatma | `ServerCertificateErrorDetected` → varsayılan eylem (engelle); atlatma düğmesi yok | `cert.detected`, `cert.noBypass` |
| İndirme yol geçişi / üzerine yazma | Ad `sanitize_name` ile temizlenir. `unique_path` ile var olan dosyaya ` (1)` eklenir. Sonuç indirme klasörünün içinde değilse iptal edilir. "Farklı kaydet" Windows'un üzerine yazma onayını kullanır. | `download.traversal`, `download.noOverwrite` |
| İndirileni otomatik çalıştırma | Hiçbir indirme açılmaz. "Aç" yalnız kullanıcı eylemiyle; yürütülebilir, makro veya arşiv türü ek onay ister. SmartScreen açık kalır. | `download.noAutoRun`, `download.openNeedsConfirm` |
| Profiller arası sızıntı | Her profil ayrı WebView2 profili; tarayıcı verisi profil sütunlu | `profile.isolation`, `profile.historySeparate` |
| Gizli oturumun kalıcılaşması | InPrivate profil; geçmiş, oturum ve indirme kaydı yok | `private.isolation`, `private.noHistory`, `private.noSession` |
| Uzantıyla yetki yükseltme | `AreBrowserExtensionsEnabled = false`; uzantı yükleme yolu yok (BRW-05) | Kod incelemesi |
| İstem enjeksiyonu | Sayfa metni `<page-content>` çiti içinde "güvenilmez veri" olarak işaretlenir. Sayfa çiti erken kapatamaz. İstek araçsızdır; model bir eylem yapamaz. | `browser_cmd` birim testi |
| İzinsiz AI paylaşımı | §6 | `gateway.ai.*` |
| Yerel hizmet vekâleti | Web sayfasına localhost köprüsü yok. Developer Hub bağlantıları yalnız arayüzde, yalnız kayıtlı portlar. | Kod incelemesi |
| Hata ayıklama portu | Üretimde açılmaz: test modu dışında tüm `WEBVIEW2_*` ortam değişkenleri silinir. Test portu yalnız 127.0.0.1. Kullanıcı DevTools'u yalnız pencere içi araç olarak açabilir (port yok). | Kod incelemesi |
| Bellek tüketme / sınırsız görünüm | En çok 500 sekme, 64 grup, 25 kapalı sekme. İzin istemi taşkını 32 ile sınırlı. Görünüm yalnız gösterilen sekme için oluşur. | `tabs` birim testleri |
| Olay işleyici sızıntısı | Her belirteç saklanır ve kaldırılır | `lifecycle.handlers` (15 aç/kapa sonrası 72 → 72) |

## 2. Motor ayarları (içerik görünümü)
- Web mesajı ve ana makine nesneleri kapalı. Parola kaydetme ve genel otomatik doldurma kapalı (BRW-09).
- SmartScreen (`IsReputationCheckingRequired`) açık. İzleme önleme: varsayılan "Dengeli".
- Motorun kendi tuşları (Ctrl+F bulma, yazdırma) içerik görünümünde açık kalır. SBrowser kendi kısayollarını `AcceleratorKeyPressed` ile önce yakalar; AltGr (Ctrl+Alt) hiçbir zaman kısayol sayılmaz. Arayüz görünümünde motor kısayolları kapalıdır. Genel klavye kancası yoktur.
- **Hiçbir güvenlik bayrağı eklenmez.** Sandbox, site yalıtımı ve sertifika doğrulaması motorun varsayılanıdır. Yalnız kullanıcı ayarlarda donanım hızlandırmayı kapatırsa `--disable-gpu` eklenir.

## 3. Arayüz görünümü
- Kaynak: exe'ye gömülü dosyalar; `nosniff`, `no-store`, `no-referrer` başlıklarıyla. CSP:
  ```
  default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self';
  connect-src 'none'; frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none';
  frame-ancestors 'none'
  ```
- Sayfadan gelen her metin (başlık, adres) `textContent` ile yazılır (`docs/SECURITY_MODEL.md` §15).
- Favicon motorun kendi `GetFavicon` çağrısından PNG olarak alınır; `data:` adresi arayüz tarafında oluşturulur.

## 4. Gezinme politikası
`s_browser::addr::nav_policy`, web sekmesinin her gezinmesinde (üst düzey `NavigationStarting` ve `FrameNavigationStarting`) eşzamanlı uygulanır. `Allow` dışındaki her şey iptal edilir. Kullanıcının yazdığı metin `addr::resolve` ile yerelde adrese veya seçili arama motorunun adresine çevrilir. **Varsayılan olarak hiçbir harf dış öneri hizmetine gönderilmez.** Öneriler yalnız yerel geçmişten ve yer imlerinden gelir.

## 5. Site izinleri
- İzin kararları köken + profil + tür üçlüsüne bağlıdır. Gizli pencerede yalnız oturum boyunca geçerlidir. Varsayılan:
  - açılır pencereler: Engelle,
  - diğerleri: Sor.
- Motorun kendi kalıcı izin deposu kullanılmaz (`SetSavesInProfile(false)`); karar S Browser'ın deposundadır, kullanıcı görür ve kaldırabilir.
- Motorun sunmadığı izin türleri gösterilmez.
- Bir sitenin mikrofon izni S Voice izni değildir ve S Voice izni sitelere verilmez. İki sistem birbirini görmez.

## 6. AI ve içerik paylaşımı
1. Panel açılmadan hiçbir şey çıkarılmaz ve Asistan çalışmaz.
2. Kullanıcı ne paylaşacağını seçer: seçili metin, görünür sayfa metni, isteğe bağlı adres. Çıkarım `innerText` iledir: form alanı değerleri, parola alanları ve gizli DOM girmez. En çok 60 000 karakter. Adresten sorgu parametreleri ve parçası ayıklanır.
3. `AskPlan` hiçbir şey göndermez. S, Asistan'ın seçili sağlayıcısıyla `visual_plan` üretir (görüntüsüz). Arayüz sağlayıcıyı, modeli, ana makineyi, dış veya yerel oluşunu, ücretli oluşunu, en çok yanıt token'ını ve **gönderilecek metnin tamamını** gösterir.
4. `AskRun` jetonla ve yükün SHA-256 özetiyle gelir. S özeti kendi kaydıyla karşılaştırır; uymazsa `brw.ai.consent`. Jeton tek kullanımlıktır.
5. Local Intelligence (dil modeli yok) sayfa sorusu yanıtlayamaz; sahte yanıt üretilmez.
6. Yanıt asla bir eyleme dönüşmez. Not kaydetme ayrı bir kullanıcı eylemidir.

Gizli pencerede AI paneli kendiliğinden bağlam almaz; kullanıcı yine açıkça seçmelidir.

## 7. S geçidi (tipli, kimliği doğrulanmış)
- **Bağlantı borusu** `\\.\pipe\s-browser-link-<hash>`. Sunucu S'dir. Yalnız aynı kullanıcı ACL'i uygulanır, uzak istemci reddedilir (`PIPE_REJECT_REMOTE_CLIENTS`), ilk örnek kuralı geçerlidir.
  - **Aynı kullanıcı olmak yeterli sayılmaz:** istemci sürecinin görüntüsü PID'e sabitlenmiş tutamaçla okunur ve S.exe'nin yanındaki `SBrowser.exe` ile karşılaştırılır.
  - Tarayıcı da sunucunun S.exe olduğunu aynı yöntemle doğrular.
  - Bağlantı başına tek istek; en çok 12 MiB; aynı anda en çok 4 bağlantı; `ToS::valid` sınırları uygulanır.
- **Komut borusu** `\\.\pipe\s-browser-cmd-<hash>`. Sunucu tarayıcıdır, profil penceresi başına bir tanedir. İstemci yalnız S.exe veya SBrowser.exe olabilir. Yalnız tipli `Command`'lar kabul edilir: `Open{http/https}`, `NewTab`, `LastTab`, `Space`, `Summarize`, `TranslateSelection`. En çok 64 KiB.
- S'nin verdiği her şey sınırlıdır:
  - proje kimliği ve adı (≤ 500),
  - kayıtlı portlar (≤ 100),
  - not oluşturma,
  - onaylı Asistan yanıtı (≤ 60 000 karakter),
  - Vision'a görüntü (yalnız S Vision açıksa; tarayıcı Vision'ı açamaz; görüntü yalıtılmış `s-vision-decode.exe` ile çözülür),
  - adsız indirme bildirimi.
- `browser` modülü kapalıysa geçit `brw.s.module` döner. S kapalıysa tarayıcı `brw.s.off` alır ve temel gezinme sürer (`gateway.sGoneBrowserWorks`).
- Uzak Komut Merkezi kilidi (`remote_cmd::may_unlock`) değişmedi; tarayıcı için uzak yol yoktur.

## 8. Yedek, Kişisel Zekâ, Graphify
- S Backup'a tarayıcı verisi girmez: çerez, parola, jeton, profil kimlik doğrulama dosyaları, geçmiş. Gelecekte yalnız ayarlar ve seçilmiş yer imleri için bir sözleşme değerlendirilecek (BRW-12).
- Tarama geçmişi S Timeline'a, Personal Intelligence'a veya Knowledge'a kendiliğinden aktarılmaz.
- `.graphifyignore`, tarayıcı veri klasörlerini ve test çıktılarını dışarıda tutar.

## 9. Motor güncelleme politikası
Evergreen Runtime kullanılır. Microsoft güncellemeyi Edge kanalından dağıtır.

- `NewBrowserVersionAvailable` olayında arayüz "yeniden başlatın" uyarısı gösterir; açık süreç eski sürümü kullanır.
- Çalışma zamanı yoksa SBrowser TR/EN bir iletiyle durur ve WebView2 Runtime'ı kurmayı önerir. Kendisi hiçbir şey indirmez.
- Yalnız kararlı (Stable) kanal kabul edilir.
- Fixed Version seçilmedi. Seçilseydi güvenlik güncellemelerinin bakımı S'ye geçerdi.
