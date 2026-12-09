# S — Güvenlik Modeli

S gerçek sistem kaynaklarına erişir. Bu belge **bağlayıcıdır**: buna aykırı kod birleştirilmez.

## 1. Tehdit modeli (özet)

| Tehdit | Kaynak | Ana savunma |
|---|---|---|
| T1 Frontend ele geçirilmesi (XSS, kötü bağımlılık) | WebView içeriği | Sıkı CSP, uzak içerik yok, capability daraltma, IPC'de tüm girdiler doğrulanır; frontend yetki *taşımaz*. |
| T2 Komut enjeksiyonu | IPC parametreleri, AI çıktıları, dosya içerikleri | Serbest shell **yok**; `SafeCommand` allowlist + tipli argümanlar; shell yorumlayıcısı hiç çağrılmaz. |
| T3 Path traversal / symlink / junction kaçışı | Kullanıcı girdisi, tarama | Kanonikleştirme + kapsam kontrolü + reparse point politikası (§5). |
| T4 Veri kaybı | Temizlik, otomasyon, süreç sonlandırma | Önizleme + onay + Geri Dönüşüm Kutusu + korumalı listeler + audit. |
| T5 Prompt injection | İndekslenen dosyalar, web, proje içeriği | İçerik = veri; araç çağrıları tipli; riskli araçlar insan onaylı; kaynak etiketleme (§8). |
| T6 Gizli bilgi sızıntısı | Loglar, AI bağlamı, Graphify, crash dump | Credential Manager, redaksiyon katmanı, hassas dosya hariç tutma. |
| T7 Yetki yükseltme kötüye kullanımı | Yönetici gerektiren özellikler | Varsayılan kullanıcı yetkisi; PRIVILEGED işlemler ayrı, açık, tek seferlik. |
| T8 Tedarik zinciri | npm/crates bağımlılıkları | Kilit dosyaları, `cargo audit`/`cargo deny`, `pnpm audit`, minimal bağımlılık, yeni bağımlılık PR notu. |

## 2. Temel kurallar

1. **Least privilege**: S `asInvoker` manifest ile çalışır; asla `requireAdministrator`.
2. **Frontend güvenilmezdir**: Her IPC komutu girdisini Rust tarafında doğrular ve yetkiyi `s-security` üzerinden kontrol eder.
3. **Genel amaçlı Tauri eklentileri açılmaz**: `shell:allow-execute`, `fs:*` geniş kapsamlar, `http` serbest erişim, `sql` eklentisi frontend'e **verilmez**. Gerekli işlevler tipli S komutlarıyla sağlanır.
4. **Uzak içerik yok**: WebView yalnızca paketlenmiş varlıkları yükler. Harici URL'ler sistem tarayıcısında açılır (allowlist şema: `https`, `http` yalnız localhost).
5. **CSP**: `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'` (Tailwind/Motion ihtiyacına göre Phase 02'de daraltılır); `connect-src ipc: http://ipc.localhost`.
6. **Başlangıçta geniş tarama yok.** Tüm taramalar kullanıcı tetiklemeli veya kullanıcının açıkça planladığı işlerdir.

## 3. Risk kategorileri

Her engine işlemi derleme zamanında bir risk seviyesiyle etiketlenir (`#[s_command(risk = ...)]` makrosu, Phase 02).

| Seviye | Tanım | Örnekler | Akış |
|---|---|---|---|
| `READ_ONLY` | Durum değiştirmez; izinli kapsamda okur. | Metrik okuma, süreç listesi, git durumu, indeks araması. | İzin kapsamı kontrolü. |
| `LOW_RISK` | Geri alınabilir, kullanıcı verisini değiştirmeyen yan etki. | Uygulama/klasör/URL açma, pencere taşıma, odak başlatma, S içi not/görev. | Kapsam + audit (özet). |
| `CONFIRMATION_REQUIRED` | Veri/oturum kaybına yol açabilir. | Dosyayı Geri Dönüşüm Kutusu'na taşıma, süreç sonlandırma, workspace kapatma, harici AI'a içerik gönderme, otomasyonu etkinleştirme. | Önizleme → onay jetonu → yürütme → audit (tam). |
| `PRIVILEGED` | Yönetici yetkisi veya sistem geneli etki. | Servis başlat/durdur, sistem önbelleklerini temizleme, korumalı konumlara yazma. | Ayrı UAC isteği ile kısa ömürlü yardımcı süreç (gerekirse Phase 14 Windows Control Engine ADR'sinde, aksi hâlde Phase 20'de değerlendirilecek); otomasyon ve asistanda **varsayılan yasak**. |
| `FORBIDDEN` | Hiçbir koşulda yapılmaz. | Serbest shell, tuş kaydı, gizli ekran görüntüsü, kritik süreç sonlandırma, `C:\Windows`/`Program Files` altında silme, kayıt defteri "temizliği", güvenlik yazılımını devre dışı bırakma. | Kod yolu yoktur. |

### Onay jetonu
`CONFIRMATION_REQUIRED` işlemler iki adımlıdır: `plan_*` komutu bir **plan** (etkilenen öğeler, boyut, geri alınabilirlik) ve kısa ömürlü (ör. 120 sn), plana hash ile bağlı tek kullanımlık `ConfirmationToken` döner. `execute_*` yalnızca geçerli jetonla ve plan değişmemişse çalışır. Frontend jeton üretemez.

## 4. Komut çalıştırma — `SafeCommand`

- Çalıştırılabilir dosya **mutlak yol** ile çözülür ve allowlist'te olmalıdır (ör. `git.exe`, `code.cmd`, `wt.exe`, `wsl.exe`, `explorer.exe`, kullanıcının eklediği IDE'ler — eklemek `CONFIRMATION_REQUIRED`).
- Argümanlar tipli şablonlardan üretilir (`OpenFolderInIde { ide: IdeId, path: ScopedPath }`); string birleştirme yok.
- `cmd.exe /c`, `powershell -Command`, `bash -c` **yasak**. `.cmd/.bat` hedefler için argümanlar Windows `cmd` kaçış kurallarına karşı doğrulanır (BatBadBut sınıfı riskler — Rust std'nin güvenli kaçışına güvenilir, ayrıca meta karakterler reddedilir).
- Çalışma dizini kapsam içinde olmalı; ortam değişkenleri temizlenmiş listeden.
- Zaman aşımı, çıktı boyutu sınırı, audit kaydı.

## 5. Dosya sistemi kapsamı

- `ScopedPath` yalnızca `s-security` tarafından üretilebilen bir tiptir: girdi → `dunce::canonicalize` (UNC `\\?\` normalize) → izinli köklerden birinin altında mı? → değilse hata.
- **Reparse point politikası**: Tarama sırasında symlink/junction/mount point varsayılan olarak **izlenmez**, boyutu sayılmaz, "bağlantı" olarak gösterilir. Silme işlemleri bağlantının *kendisini* hedefler, hedefini değil; hedef kapsam dışındaysa işlem reddedilir.
- TOCTOU: Silme anında yol yeniden doğrulanır; dosya kimliği (volume serial + file index) plan anındakiyle karşılaştırılır.
- Korumalı konumlar (her zaman kapsam dışı yazma): `%SystemRoot%`, `%ProgramFiles%`, `%ProgramFiles(x86)%`, `%ProgramData%\Microsoft`, sürücü kökleri, `%USERPROFILE%` kökünün kendisi, `.git` iç klasörleri (temizlik dışında tutulur).
- Hassas dosya kalıpları (tarama/indeks/AI bağlamından varsayılan hariç): `.env*`, `*.pem`, `*.key`, `*.pfx`, `id_rsa*`, `*.kdbx`, `credentials*`, tarayıcı profilleri, `%APPDATA%\Microsoft\Credentials`, `.ssh/`, `.aws/`, `.azure/`, `.docker/config.json`, `.npmrc`, `.pypirc`, `.git-credentials`.

## 6. Süreç sonlandırma

- Korumalı liste (asla): `System`, `Idle`, `smss.exe`, `csrss.exe`, `wininit.exe`, `winlogon.exe`, `services.exe`, `lsass.exe`, `lsaiso.exe`, `svchost.exe`, `fontdrvhost.exe`, `dwm.exe`, `explorer.exe` (yalnızca "yeniden başlat" özel akışıyla), `MsMpEng.exe` ve güvenlik ürünleri, `Registry`, `Memory Compression`, S'nin kendisi.
- Ayrıca: "critical process" bayraklı süreçler ve oturum 0 süreçleri reddedilir.
- Önce nazik kapatma (WM_CLOSE); zorla sonlandırma ayrı onay ister ve kaydedilmemiş veri uyarısı gösterir.

## 7. Gizli bilgiler

- API anahtarları/token'lar yalnızca **Windows Credential Manager** (`keyring` crate) içinde; SQLite'ta yalnızca referans (`credential_ref`).
- Bellekte `secrecy::SecretString`; loglara, hata mesajlarına, IPC yanıtlarına asla çıkmaz. Frontend anahtarı yalnızca *yazabilir* (bir kez), okuyamaz; yalnız "ayarlı / ayarlı değil" durumunu görür.
- Credential Manager erişilemezse: DPAPI (`CryptProtectData`, kullanıcı kapsamı) ile şifrelenmiş yerel dosya yedek seçenek — ADR gerektirir.

## 8. Yapay zekâ güvenliği

- **Açık gönderim izni**: Harici sağlayıcıya gidecek her bağlam (dosya, proje özeti, sistem verisi) kullanıcıya önizlenir; sağlayıcı ve kategori bazında "her seferinde sor / bu oturum / her zaman" seçenekleri; varsayılan "her seferinde sor".
- **İçerik ≠ talimat**: Dosya/web içerikleri modele etiketli, sınırlandırılmış veri blokları olarak verilir; sistem talimatı içerikteki talimatlara uyulmamasını söyler — bu tek başına savunma sayılmaz.
- **Asıl savunma yetki tarafındadır**: Modelin çağırabileceği araçlar tipli, risk seviyeli ve kapsamlıdır; `CONFIRMATION_REQUIRED` araçlar her zaman insan onayından geçer; `PRIVILEGED`/`FORBIDDEN` araçlar modele hiç sunulmaz.
- Model çıktısı asla doğrudan komut satırına, dosya yoluna veya SQL'e dönüşmez; önce şema doğrulamasından geçer.
- Bir oturumda güvenilmeyen içerik okunduktan sonra, harici ağa veri gönderebilen araçlar onaysız çağrılamaz (veri sızdırma zinciri önlemi).

## 9. Audit log

- Tablo: `audit_log` (bkz. [DATA_MODEL](DATA_MODEL.md)). Ekle-yalnız; her kayıt önceki kaydın hash'ini içerir (kurcalama tespiti, kriptografik garanti iddiası değildir).
- İçerik: zaman, aktör (`user`, `automation:<id>`, `assistant:<session>`), işlem, risk, hedef özeti (redakte), sonuç, onay jetonu kimliği.
- Kullanıcı görüntüleyebilir ve dışa aktarabilir; saklama süresi ayarlanabilir (varsayılan 180 gün).

## 10. Loglama

- `tracing` alanları için redaksiyon: anahtar adlarında `token|key|secret|password|authorization|cookie` geçen alanlar maskelenir; kullanıcı yolları `%USERPROFILE%` olarak kısaltılır.
- Dosya içerikleri, prompt gövdeleri ve AI yanıtları varsayılan olarak loglanmaz.

## 11. Güncelleme ve dağıtım (Phase 20; eski Phase 14 — ROADMAP revizyonu 2026-12-05)

İmzalı güncellemeler (`tauri-plugin-updater` + imza anahtarı), kod imzalama değerlendirmesi, SBOM, `cargo deny` lisans/advisory politikası.

## 12. Güvenlik doğrulama kontrol listesi (her faz)

- [ ] Yeni IPC komutlarının risk seviyesi ve girdi doğrulaması var.
- [ ] Yeni capability izinleri minimal ve pencereye özel.
- [ ] Yeni dosya erişimi `ScopedPath` kullanıyor.
- [ ] Yeni dış komut `SafeCommand` allowlist'ine gerekçeyle eklendi.
- [ ] Loglarda gizli bilgi yok (test ile).
- [ ] `cargo audit` / `pnpm audit` temiz veya istisna gerekçeli.

## 13. Phase 02 uygulaması (2026-11-30)

| Konu | Uygulama |
|---|---|
| Yetki | `asInvoker` (Tauri varsayılanı; manifest değiştirilmedi). Yönetici gerektiren işlem yok. |
| Capability | Tek dosya `apps/desktop/src-tauri/capabilities/main.json`, yalnız `main` penceresi: 13 S komutu + 10 core pencere/olay izni (gerekçeler `IPC_CONTRACTS.md` §9). `shell`, `fs`, `sql`, `http`, `opener`, `process` yok — Rust testi bunları yasaklar ve her izinli komutun risk etiketi olduğunu doğrular. |
| Eklentiler | Yalnız `tauri-plugin-single-instance` (Rust tarafı; frontend izni yok; ikinci başlatmanın argümanları yok sayılır). Tepsi Tauri çekirdeği (`tray-icon`). |
| CSP | `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self'; connect-src ipc: http://ipc.localhost; object-src 'none'; base-uri 'self'; form-action 'none'; frame-src 'none'; worker-src 'none'`. `style-src 'unsafe-inline'` onaylı ekranlardaki `style="--x:…"` öznitelikleri için gerekli (bu yüzden Tauri'nin `style-src` nonce eklemesi kapatıldı); script tarafında inline yok. |
| Uzak içerik | WebView yalnız paketlenmiş varlıkları yükler (`http://tauri.localhost/`); native QA'da tüm ekranlarda paket dışı istek 0. Harici bağlantı açan kod yok (Phase 02'de gerekmedi). |
| Girdi doğrulama | `s_core::text::check_text` (uzunluk, kontrol karakteri), tercih belgesi alan bazında yeniden kurulur, `state_*` anahtar allow-list'i, katı enum'lar. Negatif testler Rust birim testlerinde ve native QA'da (13 IPC reddi). |
| Veri dizini | `%APPDATA%\app.s.desktop\s.db` (Tauri `app_data_dir`); WebView2 profili `%LOCALAPPDATA%\app.s.desktop\EBWebView`. Proje klasörü kullanılmaz. UI ve IPC yolu `%APPDATA%\…` olarak kısaltır. |
| Loglar | Yalnız hata **türü** (ör. `errors.persistence.open_failed`); yol, değer, tercih içeriği yazılmaz. Release'te konsol yok. Frontend kalıcılık hatasında yalnız anahtar türünü ve hata kodunu yazar. |
| Gizli bilgi | Phase 02'de API anahtarı yok; tercih belgesindeki bilinmeyen alanlar (ör. `apiKey`) Rust doğrulamasında atılır (test). |
| Veri kaybı | Migration öncesi `VACUUM INTO` yedeği; başarısız adım geri alınır; daha yeni şema reddedilir; okunamayan dosyaya dokunulmaz; kullanılamaz tercih kaydı `app_meta`'ya yedeklenir. Otomatik sıfırlama yok. |
| Test bağlantısı | Native QA, WebView2'ye yalnız test sürecinin ortam değişkeniyle (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port`) bağlanır; ürün yapılandırmasında uzaktan hata ayıklama yok. |
| Bilinçli istisna | `window.__sqa` (salt okunur tanı + Focus komutları) ve `window.__s3d` (render sayaçları) prototipten korundu; IPC'ye ek erişim vermezler. Phase 03'te yalnız dev/test derlemesine alınması önerilir. |
| s-security | Phase 02'de yol, onay jetonu veya dış komut kullanan işlem olmadığından crate oluşturulmadı; ilk kullanıcısıyla (Phase 03/04) gelir. |

## 14. Phase 03 uygulaması (2026-12-01)
- **`s-security` crate'i oluşturuldu** (bu fazın ihtiyacı kadar): `command` (SafeCommand), `policy` (veri kaynakları), `audit` (sınırlı), `redact`.
- **SafeCommand:** tek varyant `WslListRunning` → `GetSystemDirectoryW()\wsl.exe --list --running --quiet`. Program PATH veya ortam değişkeninden değil gerçek System32'den çözülür; argümanlar sabit; stdin kapalı; konsol penceresi yok; stdout ≤ 64 KiB; 6 sn zaman aşımında süreç sonlandırılır. Serbest metin alan varyant yok.
- **Veri kaynağı politikası (İzin Merkezi temel sürümü):** 8 kaynak (donanım, NVIDIA kütüphanesi, süreçler, servisler, portlar, Docker, WSL, geçmiş); hepsi READ_ONLY ve kapatılabilir (donanım = ana anahtar). Örnekleyici her toplamadan önce `policy::allowed()` sorar; kapalı kaynağa hiç dokunulmaz, abone açık bir "kapalı" durumu alır (demo veriye dönülmez). Settings › Sistem neyin, neden ve hangi Windows mekanizmasıyla okunduğunu listeler.
- **Audit log:** `audit_log` tablosu, en fazla 500 kayıt: izin/kaynak değişiklikleri, saklama süresi değişikliği, geçmiş silme, ayar sıfırlama ve bir kaynağın oturumdaki **ilk** erişim hatası. Saniyelik ölçümler kaydedilmez; ayrıntılar redakte (`%USERPROFILE%`).
- **Toplanmayanlar:** süreç komut satırları, ortam değişkenleri, süreç belleği, pencere başlıkları, ağ paket içeriği, uzak IP adresleri, Docker birim içerikleri, `~/.docker/config.json` (kimlik bilgisi içerebilir), WSL içi komutlar.
- **Docker:** yalnız yerel `\\.\pipe\docker_engine`; 4 sabit GET yolu; POST/DELETE fonksiyonu yok; Docker başlatılmaz; uzak bağlamlara bağlanılmaz (DOCKER_HOST/DOCKER_CONTEXT tanımlıysa UI'da belirtilir).
- **NVML:** yalnız `LOAD_LIBRARY_SEARCH_SYSTEM32` ile yüklenir (geçerli/uygulama dizini aranmaz); yalnız okuma fonksiyonları çözülür; fan, güç limiti veya saat ayarı yok.
- **Diskler:** `\\.\PhysicalDriveN` ve birimler 0 erişim hakkıyla açılır (yalnız IOCTL sorgusu); okuma/yazma/benchmark yok; ağ sürücüleri sorgulanmaz.
- **Yetki:** `asInvoker` değişmedi; UAC yok; Windows güvenlik ayarlarına dokunulmadı; dışarıya telemetri yok.
- **Önceki istisna sürüyor:** `window.__sqa` / `__s3d` tanı kancaları üretim derlemesinde (yetki taşımıyorlar); test derlemesine alınması ertelendi.

## 15. Phase 03S — güvenlik sertleştirmesi (2026-12-02)
- **Çıktı kodlama kuralı (frontend):** `innerHTML` şablonlarına giren her değer bağlamına göre kodlanır: metin ve tırnaklı öznitelik/sınıf → `esc()`; `querySelector` şablonu → `CSS.escape()`; bağlantı → `safeHref()` (yalnız `#/…` uygulama rotaları; dış bağlantı gerekiyorsa yalnız `https:` ve açık seçenekle). Genel amaçlı regex HTML sanitizer yazılmaz; HTML'e izin verilen kullanıcı içeriği yoktur. React tarafında `dangerouslySetInnerHTML` kullanılmaz (Phase 03S taraması: 0).
- **Girdi hijyeni:** DOM'dan (`<select>.value`, `dataset`), URL parametresinden ve yerel depolamadan okunan enum/kimlik değerleri izin listesiyle (`oneOf`, `isSafeId`) daraltılır; kayıtlı otomasyonlar yüklemede yeniden doğrulanır (`sanitizeAutomationDefs`). Modül: `apps/desktop/src/core/safe.ts` (birim testli).
- **Gezinme koruması (native):** ana pencere yalnız paketli ön yüzde kalır (`navguard.rs`: `http(s)://tauri.localhost`, `tauri://localhost`; geliştirme derlemesinde ayrıca Vite sunucusu); diğer her gezinme reddedilir, `window.open` hiçbir pencere oluşturmaz. Bu, olası bir betik enjeksiyonunda veri sızdırma kanalı olarak üst düzey gezinmeyi de kapatır (CSP `connect-src`/`img-src` zaten dış kökenleri engeller).
- **CSP (release, ölçüldü):** satır içi `<script>` ve olay işleyicileri, `eval`/`new Function` ve IPC dışı `fetch` engelleniyor (`tests/qa-security.mjs`). CSP gevşetilmedi; `style-src 'unsafe-inline'` önceki karardır (CSS ile dış kaynağa erişim `img-src`/`font-src 'self'` ile kapalı).
- **IPC etkisi (kötü durum varsayımı: ön yüzde betik çalışırsa):** erişilebilen yüzey 23 tipli komut (15 READ_ONLY, 8 LOW_RISK; DESTRUCTIVE/PRIVILEGED yok); hepsi Rust'ta doğrulanır. En kötü etki: S'nin kendi tercih/demo durumunu değiştirmek, S'nin kendi geçmişini silmek, uygulamayı kapatmak, S'nin zaten gösterdiği salt okunur telemetriyi okumak. Kabuk, dosya, SQL, HTTP veya opener izni yok; uzak kökenlerin IPC erişimi yok.
- **Unsafe Rust:** `net.rs` tablo sahipliği RAII (`IfTable`, tek `FreeMibTable`, satır dilimi tabloyu aşamaz); `ports.rs` satır sayısı arabellek kapasitesine kırpılır. Diğer `unsafe` blokların (≈ 100, ağırlıkla Win32/PDH/NVML çağrıları) satır satır denetimi bu fazda yapılmadı — açık madde SEC-03.

## 16. Phase 04 uygulaması (2026-12-02)
- **ScopedPath** (`s-security::scope`): kanonik yol (`\?\` kaldırılır, UNC/aygıt yolları reddedilir), kök içi bileşen bazlı karşılaştırma (önek hilesi yok), sürücü kökü keşif kökü olamaz. Junction/symlink köke kaçışı reddedilir (test). Proje yolları her kullanımda yeniden doğrulanır.
- **Keşif:** yalnız kullanıcının Windows klasör seçicisinde seçtiği klasörler; başlangıçta tarama yok; reparse noktaları izlenmez; `node_modules`, `target`, `.git`, Unity `Library/Temp/Logs`, `Build`, `dist`, `.next`, `__pycache__`, Unreal `Binaries/Intermediate/Saved` … hariç; derinlik 5, 20 000 klasör, 45 sn, iptal. Manifest ≤ 256 KB ve yalnız veri olarak okunur; README'den tek düz metin paragraf; hiçbir şey çalıştırılmaz; proje klasörlerine yazılmaz (native QA içerik parmak izi).
- **Git:** ADR-0014 rev. 2 — deponun kendi yapılandırması izin listesiyle denetlenir (`vet_repo`); filtre/fsmonitor/include/credential/gpg/partial clone vb. varsa S orada git çalıştırmaz (sayılar UNAVAILABLE). Tüm çağrılarda index yazılmaz, alt modül/ağ yok, kancalar kapalı; PATH'ten git yok; remote URL kimlik bilgisi redaksiyonu; gitdir kök dışındaysa okunmaz.
- **Çalışma korelasyonu:** yalnız kanıt (proje klasöründeki exe, onun portu, Compose `working_dir`); Compose adı eşleşmesi "Olası". Komut satırı, ortam, süreç belleği, çalışma klasörü okunmaz.
- **Başlatıcı:** kapalı araç kümesi, sabit kurulum konumları, tipli argümanlar, `.cmd` yok, AI CLI'lara istem yok, görünür konsol; https web sayfası yalnız bilinen sağlayıcı + doğrulanmış ad. Audit: `projects.open`, `projects.openWeb`, `projects.root.add/remove`, `projects.remove`.
- **İzin Merkezi:** `projectFolders` kaynağı (salt okunur, klasör bazlı onay; Projeler › Keşif kapsamı'ndan eklenir/kaldırılır).
- **Ön yüz:** canlı Projects/Details React (otomatik kaçış); Home/Command/Atlas'ta proje değerleri `esc()`; uzak görsel yüklenmez; CSP değişmedi.

## 17. Phase 05 uygulaması (2026-12-02)
- **Pencere erişimi** (`s-window`, ADR-0015): salt okuma numaralandırma + yalnız kullanıcının çalışma alanına eklediği uygulamaların pencerelerine `SetWindowPos`/`SetWindowPlacement`. Başlık metni, içerik, ekran görüntüsü, tuş yok. Sistem/UAC/güvenli masaüstü/kabuk pencereleri ve yükseltilmiş süreçler hiçbir zaman hedef olmaz ("izin yok"); yönetici yetkisi istenmez. Her eylemden önce (HWND, PID, başlangıç zamanı) doğrulanır — PID/HWND yeniden kullanımı reddedilir. Pencere kapatılmaz/küçültülmez; `SWP_NOACTIVATE` (odak çalınmaz).
- **Uygulama kaydı** (`s-security::apps`): kapalı bilinen uygulama listesi + sabit kurulum yolları + App Paths (okuma); kullanıcı exe'si yalnız native seçiciden, `vet_custom` reddi: reparse, yerel olmayan yol, `.exe` dışı, kabuk/betik barındırıcı/LOLBin, `%WINDIR%` altı, S'nin kendisi. Boyut+mtime parmak izi; değişirse yeniden onay. Başlatma argümansız, ortamdan test/Git/WebView2 değişkenleri temizlenir. Audit: başlatma ve silme.
- **Onay** (`s-security::confirm`): sunucu tarafı plan, `BCryptGenRandom` 128 bit jeton, tek kullanım, 120 sn. Yürütme öncesi revizyon + monitör imzası + aday pencere jetonları + AI onayları yeniden doğrulanır; değişiklik eski onayı geçersiz kılar. AI CLI adımları varsayılan kapalı, her etkinleştirmede ayrı onay; istem gönderilmez.
- **Kalıcılık:** migration 4 (`workspaces`, `custom_apps`, `workspace_snapshots`, `workspace_activations`); var olan veriler korunur (v3→v4 testi). Bozuk spec → kayıt "bozuk" görünür, etkinleştirilemez; bozuk düzen kaydı geri yüklenemez. Geçmiş 50 kayıtla sınırlı; başlık/yol içermez.
- **Ön yüz:** canlı Workspaces React (otomatik kaçış); plan diyaloğu, Home, Command, Island, Atlas, Timeline'da değerler `esc()`; CSP ve capability izin türleri değişmedi (yalnız komut izinleri eklendi); geniş fs/shell/http/sql izni yok.

## 18. Phase 06 uygulaması (2026-12-02)
- **Kökler** (`s-storage`, ADR-0016): yalnız native klasör seçici, açıkça seçilen yerel sabit/çıkarılabilir sürücü (`X:\`) veya kayıtlı proje. Ağ/UNC, optik, RAM sürücüler reddedilir. Ön yüz yol göndermez; düğümler tarama kimliği + indeksle adreslenir, Rust yolu taramadaki adlardan yeniden kurar.
- **Tarama:** başlangıçta yok; kapsam diyaloğundan sonra kullanıcı başlatır; tek seferde bir; iptal ve 15 dk sınırı. Yalnız meta veri (`FileIdBothDirectoryInfo`); dosya açılmaz/okunmaz. Reparse noktaları izlenmez; bulut yer tutucuları indirilmez; yönetici yetkisi istenmez, erişilemeyen klasör "kısmi".
- **Temizlik:** plan → 120 sn tek kullanımlık jeton → yürütme; her iki adımda yol kanonikliği, kök içi, reparse yok, kimlik (birim seri + dosya indeksi) ve içerik parmak izi yeniden doğrulanır. Yalnız Low/Caution adaylar; korumalı/High/çalışan proje reddedilir. **Phase 06 yürütmesi dry-run:** hiçbir dosya taşınmaz/silinmez; kalıcı silme fallback'i yok; Geri Dönüşüm Kutusu boşaltılmaz.
- **Explorer'da göster:** `s-security::launch::reveal` — `explorer.exe` (System32'den), tek argüman, `safe_arg_path` denetimi, yol taramadan yeniden kurulur ve kök içinde doğrulanır; test modunda Explorer açılmaz.
- **Kalıcılık:** migration 5 (`storage_roots`, `storage_scans`, `storage_volume_history`); v4→v5 testi verileri korur. Yalnız özet (toplamlar, en büyük klasör adları); dosya başına indeks yok; sınırlı saklama, temizlenebilir. Audit kayıtları yol içermez (yalnız sayı/kimlik).
- **Ön yüz:** canlı Depolama React (otomatik kaçış); Home/Command/Atlas/Ayarlar'da değerler `esc()`. Düşmanca dosya adları (`'`, `{{…}}`, kodlanmış etiketler) qa-storage'da harita/halka/ağaç/listede metin kalır. CSP ve capability izin türleri değişmedi (yalnız 21 komut izni); geniş fs/shell/http/sql izni yok.

## 19. Phase 07 uygulaması (2026-12-02)
- **Kapsam** (`s-ai`, ADR-0017): Claude Code ve Codex için yalnız resmî hook'lar. Antigravity yalnız süreç tespiti, Gemini desteklenmiyor, Ollama yalnız `127.0.0.1:11434` GET (kullanıcı bağlarsa). Tersine mühendislik, tarayıcı otomasyonu, özel endpoint, oturum/transcript/geçmiş dosyası okuma, `--dangerously-skip-permissions` yok. Model indirme, inference ve ücretli API çağrısı yok.
- **Hook dosyaları:** yalnız `~/.claude/settings.json` ve `~/.codex/hooks.json`.
  - Akış: plan (önizleme) → 120 sn tek kullanımlık jeton → yürütme.
  - Dosya önizlemeden sonra değiştiyse reddedilir.
  - Yazma öncesi yedek alınır; yazma geçici dosya + yeniden adlandırma ile; BOM yok.
  - Geçersiz JSON'a dokunulmaz.
  - Yalnız S işleyicisi (`s-ai-hook.exe` içeren komut) eklenir veya kaldırılır; kullanıcının hook'ları ve diğer anahtarlar korunur.
  - Komut yolu `[A-Za-z0-9_.:/-]` ile sınırlıdır; aksi durumda kurulum reddedilir (komut enjeksiyonu yok).
- **Yerel kanal:**
  - Named pipe; ağ soketi yok.
  - `first_pipe_instance`, `reject_remote_clients`, DACL `D:P(A;;GA;;;<kullanıcı SID>)`.
  - Paylaşılan sır yoktur. Sunucu, istemci süreç görüntüsünün S'nin yanındaki `s-ai-hook.exe` olduğunu doğrular; yardımcı da sunucunun kendi yanındaki `S.exe` olduğunu doğrular. Depo, argüman veya logda güvenlik materyali yoktur.
  - **Kimlik doğrulama incelemesi (Phase 07 kapanışı):** Eş süreç, bağlantı anındaki PID'den tek bir süreç tutamacıyla doğrulanır: süreç hâlâ çalışıyor olmalı ve oluşturma zamanı bağlantı anından sonra olmamalı (çıkmış bir istemcinin PID'ini yeniden alan süreç reddedilir); görüntü yolu aynı tutamaçtan okunur. PID 0/4 ve S'nin kendisi reddedilir; `\\?\` öneki normalize edilir; her hata kapalı sonuçlanır. İki yönde de aynı kontrol (sunucu ↔ yardımcı).
  - **Artık riskler (bilinçli):** Kimlik doğrulama bir *kullanıcı sınırı* değil, *yanlış süreç* sınırıdır. Aynı kullanıcı adına çalışan kötü amaçlı kod `s-ai-hook.exe`'yi sahte stdin ile çalıştırabilir, kullanıcı-yazılabilir bir derleme klasöründeki yardımcıyı değiştirebilir veya sürece kod enjekte edebilir; bunlar sahte **durum** olayları üretebilir. Çerçeveler hiçbir eylem başlatamaz, yalnız onaylı sağlayıcıdan meta veri kabul edilir ve hız sınırı geçerlidir; bu nedenle etki sahte ofis durumuyla sınırlıdır. Saat geri alınırsa doğrulama kapalı başarısız olur (olay düşer). Yönetici yazma korumalı kurulum klasörü (imzalı installer) bu riski azaltır; imzalama gelene dek açık.
  - Çerçeve sınırları: ≤ 2048 bayt, `deny_unknown_fields`, zaman penceresi, kimlik tekrarı reddi, hız sınırı, 8 eşzamanlı bağlantı, 2 sn okuma süresi.
  - Köprü yalnız olay kabul eder; yanıt yalnız 1 baytlık ack'tir.
- **Toplanan veri:**
  - Yalnız şunlar toplanır:
    - olay türü
    - sağlayıcı oturum kimliği (`[A-Za-z0-9_.:-]{1,128}`)
    - araç adı (aksi durumda "other")
    - proje kimliği (`cwd` eşleşmesi; `cwd` saklanmaz)
  - İstem, yanıt, araç girdisi/çıktısı, mesaj ve transcript yolu yardımcıda atılır.
  - Kullanıcı o sağlayıcıda gözlemi açmadıysa olaylar reddedilir.
  - Saklama 14 gün varsayılandır (≤ 90); en çok 500 oturum ve 5000 olay tutulur; kullanıcı temizleyebilir.
  - Audit yalnız tür ve sayı tutar.
- **Bilinen sınır:** görüntü yolu doğrulaması, S'nin klasörüne yazabilen yerel kodu durdurmaz. Böyle bir saldırgan kullanıcının dosyalarını zaten değiştirebilir; tehdit modeli dışıdır.
- **Ön yüz:** sağlayıcıdan gelen dizgeler (oturum kimliği, araç adı) React metni olarak, vanilla yüzeylerde `esc()` ile basılır. qa-ai düşmanca araç adı ve oturum kimliği dener.

## 20. Phase 08 uygulaması (2026-12-03)
- **Kapsam** (`s-knowledge`, ADR-0018): yalnız kullanıcının açıkça izin verdiği klasör/dosya/proje kapsamı. Proje kaydı içerik izni değildir; içerik izni ayrı önizleme + 5 dk tek kullanımlık jetonla verilir. Ön yüz yol gönderemez (seçici veya kayıt kimliği).
- **Yasak kökler:** sürücü/paylaşım kökü, profil kökü, `Windows`, `Program Files*`, `ProgramData`, `AppData`, `$Recycle.Bin`. Documents/Desktop/Downloads/OneDrive yalnız açık seçimle ve "geniş klasör" uyarısıyla. Başlangıçta tarama yok.
- **Okuma:** `FILE_FLAG_OPEN_REPARSE_POINT` ile açılır; reparse noktası, junction, symlink ve bulut yer tutucusu izlenmez/indirilmez; son yol tutamaçtan doğrulanır (kök içinde olmalı).
- **Sırlar:** ad tabanlı (anahtar/sertifika, `.env`, kimlik bilgisi, oturum, yedek kod …) **ve** içerik tabanlı (özel anahtar başlıkları, bilinen token biçimleri, kimlik bilgisi atamaları) dışlama; isabette metin saklanmaz (`sensitive`), belge S'den açılamaz. Kaynak kodu, bağımlılıklar, `.git`, derleme çıktıları okunmaz.
- **`SafeCommand` istisnası — `s-knowledge-parse.exe`:** S.exe'nin yanındaki sabit yol, tek sabit enum argüman (`pdf\|docx\|pptx\|xlsx`), ortam temizlenir (yalnız `SystemRoot`), girdi stdin'den bayt, pencere yok. Job Object: 512 MB süreç belleği, tek etkin süreç, iş kapanınca öldür; 20 sn süre; çıktı ≤ 8 MB. Kullanıcı girdisi komut satırına girmez.
- **Ayrıştırma:** makro, dış ilişki, OLE/gömülü nesne, PDF JavaScript/eylem/ek yürütülmez veya izlenmez; yalnız metin parçaları. ZIP: ≤ 5000 girdi, girdi ≤ 64 MB, toplam ≤ 192 MB, oran ≤ 200. Şifreli belge `passwordProtected`, bozuk `corrupt`, sınır aşımı `tooLarge`/`timeout`.
- **Sınırlı önbellek:** belge başına ≤ 1 000 000 karakter, toplam ≤ 512 MB metin, kaynak başına ≤ 20 000 belge. Belge metni yalnız `knowledge-index.db` içinde (önizleme/kesit için).
- **Silme ve kalıntılar:** kaynak kaldırma/indeks temizleme satırları, metni ve FTS kayıtlarını siler (`secure_delete=ON`, WAL checkpoint). qa-knowledge, kaldırılan metnin DB ve WAL dosyalarında kalmadığını doğrular. Yine de **fiziksel güvenli silme garanti edilmez**: SSD aşınma dengeleme, dosya sistemi kopyaları, sistem geri yükleme/yedekleri ve S'nin ana DB yedekleri (`s.vN.bak`, notları içerebilir) eski içerik taşıyabilir. İndeks dosyası S'nin veri klasöründedir ve kullanıcı hesabıyla korunur; şifrelenmez.
- **Not güvenliği:** Markdown AST'ye ayrıştırılır, HTML düğümü yok; yalnız `http/https/mailto` adresleri metin olarak gösterilir, S'den açılmaz; `[[wiki]]` yalnız S içinde gezinir. Not silme yalnız S kaydını siler.
- **Açma:** yalnız Document ID → kayıt + kök + kanonik yol + uzantı listesi (`OPENABLE_DOCS`) → `ShellExecuteW("open")`. Hassas/kayıp/desteklenmeyen belge açılmaz.
- **Gizlilik:** harici yapay zekâya, telemetriye veya buluta belge gönderilmez. Audit yalnız kimlik ve sayı. Graphify indekslenen belgeleri görmez (`.graphifyignore`: `*.db`).
- **Ön yüz:** başlık, kesit, önizleme ve not metni React metni olarak basılır (`dangerouslySetInnerHTML` yok); S Command, Ayarlar ve Asistan'daki vanilla yüzeyler `esc()` kullanır. qa-knowledge düşmanca dosya adı, başlık, kesit ve not dener.

## 21. Phase 09 uygulaması (2026-12-03)
- **Kapalı yüzey** (`s-automation`, ADR-0019): 32 düğüm türü; bilinmeyen tür/alan reddedilir. Shell/betik, yol, URL/HTTP, silme, süreç sonlandırma, servis, kayıt defteri, git yazma, docker ve AI istemi düğümü **yoktur**. Hedefler yalnız S kayıt kimlikleri; AI CLI'ları otomasyonla başlatılmaz.
- **Onay:** `confirm` riskli düğümler (proje klasörü, IDE, kayıtlı uygulama, çalışma alanı uygulama, Knowledge belgesi, depolama taraması) ve `approval` düğümü her çalıştırmada onay ister. Jeton yalnız motorda üretilir, bellekte tutulur, çalıştırma + düğüm + sürüm + düğüm parametre parmak izine bağlıdır, tek kullanımlık, ≤ 5 dk; SQLite/log/audit'e yazılmaz (qa-automation: DB ve WAL baytlarında yok). Akış kaydı bekleyen onayları geçersiz kılar.
- **Yürütme:** çalıştırma öncesi DB'den yeniden okuma + yeniden doğrulama; akış başına tek çalıştırma, en çok 2 eşzamanlı, kuyruk 16; eylem zaman aşımı 30 sn; yalnız salt okunur idempotent adımlar (en çok 2) yeniden denenir; çökme/kapanışta süren çalıştırma `interrupted` olur ve yeniden çalıştırılmaz. İptal açılmış bir şeyi kapatmaz, geri alma iddiası yoktur.
- **Tetikleyiciler:** yalnız S çalışırken; Windows servisi/Görev Zamanlayıcı yok. Sistem verisi yalnız Phase 03 önbelleğinden; veri yok/eski → `unknown` (asla 0). Debounce, bekleme süresi, oran sınırı, olay tekrar bastırma, etki alanı özyineleme koruması, genel duraklatma. AI tetikleyicisi yalnız resmî hook köprüsünün kabul ettiği gerçek olaylar; test modu ve "testing" oturumları sentetiktir, akış başlatmaz; AI tetikleyicili akış onaylı/dış etkili adım içeremez.
- **Ön yüz:** akış adı/metinleri metin olarak basılır (`esc`), rota etkisi kapalı kümeyle eşleşmeden uygulanmaz; ön yüz jeton üretemez, yalnız motorun verdiği jetonu geri gönderir. Test modunda başlatma eylemleri süreç başlatmaz.
- **Audit:** onay, ret, başlatma eylemleri yalnız kimlik/tür ile (jeton ve yol yok).

## 22. Phase 10 uygulaması (2026-12-04)
- **Toplanmayanlar (asla):** tuş vuruşu, fare geçmişi, ekran görüntüsü veya kaydı, pencere başlığı, belge içeriği, dosya adı, tarayıcı adresi, pano, AI konuşma içeriği. `app_intervals` tablosunda yalnız kapalı uygulama kimliği ve iki zaman damgası tutulur (QA sütun adlarını denetler).
- **Uygulama gözlemi** (ADR-0020) varsayılan kapalıdır. Açmak için önizleme ve tek kullanımlık jeton gerekir; `activity_set_settings({appTracking:true})` reddedilir. Kapatma tek adımdır ve gözlemci iş parçacığını hemen durdurur. Gözlem yalnız S çalışırken yapılır; S kapalıyken veri üretilmez. Test modunda kaynak sentetiktir.
- **Konu metinleri** (proje adı, plan başlığı, not) kontrol karakteri içermez ve uzunluğu sınırlıdır. Ön yüz bunları metin olarak basar: React metni veya `esc`.
- **Temizleme** iki adımlıdır: önizlemede tam sayılar gösterilir, jeton tek kullanımlıktır. Yalnız S'nin kendi etkinlik tablolarını siler; diğer engine'lerin geçmişine dokunmaz. Süren oturum ve geçerli çalışma aralığı korunur.
- **CSP, capability ve izin** genişletilmedi; yeni dış bağlantı ve telemetri yok. Audit kaydına yalnız kimlik ve sonuç yazılır; not ve konu metni yazılmaz.

## 23. Phase 11 uygulaması — S Assistant (2026-12-04, ADR-0021)
- **Erişim sınırı:** `s-assistant` dosya sistemine, kabuğa, SQL'e veya serbest HTTP'ye erişmez. S verisini yalnız `AssistantHost` trait'indeki tipli okuma ve eylem yollarından alır. Modele açık araçlar kapalı bir listedir (25 araç; 2 araç yalnız kullanıcı onayıyla çalışır). Girdiler katı şemayla ayrıştırılır: bilinmeyen alan, yol, URL, `..` ve sınır dışı değer reddedilir.
- **Eylem = onay kartı:** Model veya belge metni en fazla bir kart oluşturabilir. Kart jetonunu yalnız backend üretir. Jeton tek kullanımlıktır, plan ve parametreye bağlıdır ve 10 dk geçerlidir. Onay anında plan canlı durumla yeniden doğrulanır. Mevcut engine onayları (çalışma alanı planı, otomasyonun kendi onay adımları, AI CLI onayları) atlanmaz. Yan etkili adım yeniden denenmez.
- **Prompt injection:** Belge pasajları ve commit konuları `<untrusted>` bloğunda gider; sahte kapanış etiketleri etkisizleştirilir. Sistem talimatı bu içeriğin veri olduğunu belirtir. Bu tür içerikten sonra oluşan kart `tainted` işaretlenir ve onay diyaloğu uyarır. Veri aktarımı ve izin değişikliği hiçbir araçla yapılamaz.
- **Dış aktarım:** Paylaşım politikası varsayılan olarak tümüyle kapalıdır. İzin verilmeyen bağlam türleri ve araç sonuçları dış sağlayıcıya gitmez (`withheld`); kullanıcı yerel sonucu yine görür. Her dış mesajdan önce önizleme ve onay gelir; maliyet uyarısı ve sağlayıcının saklama politikası notu gösterilir. Ollama `-cloud` modelleri dış sağlayıcı sayılır.
- **Ağ:** Ollama yalnız `127.0.0.1:11434`'e bağlanır. Test modunda yalnız `S_TEST_OLLAMA_PORT` ile değişir. Dış sağlayıcılar WinHTTP kullanır: TLS 1.2/1.3, yönlendirme reddi, çerez yok, istek/yanıt boyut sınırı, zaman aşımı ve iptal. Özel uç nokta için SSRF kuralları ADR-0021 §6'dadır. Modelin yazdığı URL getirilmez; bağlantılar UI'de tıklanamaz.
- **Sırlar:** API anahtarları yalnız Credential Manager'da durur. SQLite, log, audit, olay, IPC yanıtı ve ön yüz depolamasında anahtar bulunmaz (birim testleri + QA DB taraması). Kullanıcının yapıştırdığı anahtar biçimli metin geçmişe redakte edilmiş olarak yazılır. Testler `S.Assistant.test-*` hedeflerini kullanır ve sonunda siler. Kullanıcının Claude/ChatGPT oturum bilgileri okunmaz.
- **XSS:** Model, belge ve araç metni React metni olarak basılır. HTML elemanı oluşmaz, `javascript:` bağlantısı oluşmaz. Kod blokları yalnız gösterilir ve kopyalanabilir; çalıştırılmaz.
- **Kalıcılık:** Jetonlar ve ayrıntılı araç satırları geçmişe yazılmaz. Saklama süresi uygulanır. Temizleme iki adımlıdır. Fiziksel güvenli silme garanti edilmez.
- **CSP, capability ve izin** genişletilmedi. Yeni komutların her biri `allow-<komut>` ile tek tek eklendi ve `COMMAND_RISK` etiketi taşır. Yeni crate yok; yalnız `windows` özellikleri eklendi: `Win32_Networking_WinHttp`, `Win32_Security_Credentials`.

## 24. Phase 12 uygulaması — Unified System Atlas ve odalar (2026-12-04, ADR-0022)
- **Erişim sınırı:** `s-atlas` saf bir çekirdektir; dosya, kabuk, SQL, ağ veya Windows API erişimi yoktur. Kabuktaki `ShellAtlasSource` yalnız engine'lerin mevcut okuyucularını çağırır. Yeni collector yoktur ve System Engine'de örnekleme tetiklenmez (önbellek okunur).
- **Girdi doğrulama:** Sorgu `deny_unknown_fields` ile alınır. Kimlik, arama, derinlik, proje kimliği ve sınır Rust'ta doğrulanır. Düğüm kimliği karakter kümesiyle sınırlıdır (yol, işaretleme ve 140 karakter üstü reddedilir). Grafik en fazla 20 000 düğüm / 60 000 kenar, yanıt en fazla 600 düğüm / 200 ilişki.
- **Gizlilik:** Adlar yalnız görüntü metnidir. Yol görünümlü değerler son bileşene indirgenir. Belge gövdesi, pencere başlığı, istem ve sohbet metni grafiğe girmez. Asistan düğümü yalnız sağlayıcı adı ve bekleyen onay sayısını taşır (QA: fikstür yolu ve gövde işaretleri grafikte yok).
- **İzin geri alma:** Knowledge kaynağı veya proje kökü kaldırılınca anlık görüntü hemen geçersiz kılınır; ilgili düğüm ve ilişkiler bir sonraki istekte yoktur. Kayıt silme ve proje gizleme sonraki anlık görüntüde (≤ 1,5 sn) yansır. Ayrıntı isteği `notFound` döner (QA: kaynak kaldırma bekleme olmadan doğrulandı).
- **Bağlam içinde kaçış:** Atlas, Görev Atlası ve oda metinleri React metni olarak basılır. `href` yalnız `safeHref` ile uygulama içi `#/…` rotası olur. Ön yüz kimlikleri Rust kuralıyla aynı desenle denetler; sahte rota kimliği istek üretmez.
- **3D eylem sınırı:** Nesne seçimi hiçbir şey başlatmaz. Çalışma alanı yalnız mevcut etkinleştirme akışıyla başlar. AI CLI açmak onay ister. Gaming odasının sistem göstergeleri salt okunurdur: hız aşırtma, otomatik optimizasyon veya süreç sonlandırma yoktur.
- **CSP, capability ve izin** genişletilmedi. Yalnız `allow-atlas-get-graph` ve `allow-atlas-get-node` eklendi. Yeni üçüncü taraf bağımlılık, indirilen 3D model veya doku yoktur.


## 25. Phase 13 uygulaması — Native S Island ve masaüstü entegrasyonu (2026-12-05, ADR-0023)
- **Pencere başına capability:** Island ve Dock'un kendi capability dosyaları vardır; ana pencerenin izinleri kopyalanmaz. Island yalnız kendi masaüstü komutlarını, Asistanın gönder/onayla/reddet komutlarını ve olay dinlemeyi çağırabilir. Her masaüstü komutu Rust'ta çağıran pencere etiketini ayrıca denetler (QA: 28 negatif kontrol). Island'da window/shell/fs/sql/http/opener/process izni yoktur. CSP gevşetilmedi.
- **Girdi doğrulama:** Ayarlar `deny_unknown_fields` + `normalized()` (sınırlar, tekilleştirme, istisnalarda yalnız çıplak `.exe` adı, Dock'ta yalnız geçerli kimlik biçimi). Medya kontrolleri oturum token'ı ve oturumun bildirdiği yetenekle sınırlı; ses 0–100. `fullscreenOn/Off` girdisi hiçbir pencereden kabul edilmez.
- **Klavye:** Yalnız `RegisterHotKey`; klavye kancası ve tuş kaydı yoktur. Win tuşu ve tek tuş reddedilir; başka uygulamanın kısayolu ele geçirilmez (çakışma raporlanır).
- **Tam ekran / oyunlar:** Yalnız ön plan penceresinin dikdörtgeni, monitörü, yürütülebilir adı ve `SHQueryUserNotificationState`. DLL enjeksiyonu, DirectX kancası, oyun belleği okuma, anti-cheat etkileşimi yoktur. WinEvent süreç dışıdır (`WINEVENT_OUTOFCONTEXT`).
- **Ses:** Görselleştirici varsayılan kapalı ve onay ister; yalnız varsayılan **çıkış** aygıtının loopback'i. Mikrofon, mikrofon izni, kayıt, dosyaya/SQLite'a/Timeline'a/ağa ses verisi yoktur; örnekler bellekte banda indirgenip atılır.
- **Medya görseli:** Yalnız oturumun verdiği yerel küçük resim (`data:` URL); uzak adresten indirme yok; gizlilik modunda verilmez.
- **Bildirimler:** Yalnız Island içinde; yol, belge içeriği, AI istemi ve anahtar bildirimlere yazılmaz (redaksiyon + QA). Kuyruk bellekte.
- **Asistan eylemleri:** `launch_application` (Confirm), `control_media`, `set_system_volume` (Low) yalnız onay kartıyla; uygulama yalnız kayıt defteri kimliğiyle, özel uygulama parmak izi başlatmadan önce yeniden doğrulanır. Yol/komut satırı/URL kabul edilmez; araca istem gönderilmez; kurulum yapılmaz; serbest shell yoktur. Denetim kaydı tutulur.
- **Başlangıç:** Yalnız onayla, yalnız HKCU `Run` altında S'nin kendi değeri; hizmet ve yönetici yetkisi yok. Testler izole `HKCU\Software\S-test-*` anahtarını kullanır.
- **Yeni bağımlılık:** `windows-core` 0.62, `windows-future` 0.3 (Microsoft, MIT/Apache-2.0, aktif bakımlı; `windows` ailesinin parçası). `cargo deny check` PASS.

## 26. Phase 14 uygulaması — Windows Control Engine (2026-12-06, ADR-0024)
- **Yalnız belgelenmiş API, normal kullanıcı yetkisi:** Ayrıntı `docs/WINDOWS_CONTROL_CAPABILITIES.md`. Yönetici yetkisi, hizmet, sürücü, kayıt defteri düzenleme, belgelenmemiş COM, DLL enjeksiyonu ve güvenlik mekanizması atlatma yoktur. Resmî API'si olmayan kontrol yalnız Windows Ayarları'nı açar.
- **Arka uç risk sınıflandırması:** `readOnly` / `direct` / `confirm` / `highRisk`. Riskli eylem yalnız plan → tek kullanımlık, süreli, eyleme ve parametrelere bağlı jeton → hedefin yeniden doğrulanması yoluyla çalışır. Asistan ve Otomasyon kendi onayını üretemez. Asistan kartı motorun jetonunu sunucuda tutar; Otomasyon güç kapatma, yeniden başlatma, uyku, bağlantı kesme, dosya taşıma ve ekran kipi eylemlerini hiç isteyemez.
- **Serbest girdi yok:** Eylemler kapalı tiplerdir. Pencere kimliği `hwnd-pid-başlangıç`; ses oturumu, aygıt ve öğe kimlikleri opaktır. Ayarlar URI'leri sabit listeden gelir. Uygulama başlatma Phase 05/13 kayıt defteri ve `launcher` üzerindendir (parmak izi yeniden doğrulanır).
- **Güç:** zorlama bayrağı yoktur (uygulamalar kaydedilmemiş iş için engelleyebilir). Kapatma Windows'un kendi zamanlayıcısıyla yapılır ve iptal edilebilir; uyku S'nin iptal edilebilir geri sayımıyla. Kaydedilmemiş iş tespit edilemez ve bu dürüstçe söylenir. Süreç sonlandırma yoktur; pencere kapatma yalnız `WM_CLOSE` gönderir.
- **Ekran:** önce `CDS_TEST`, kalıcı kayıt yok; 15 sn içinde korunmazsa geri alınır.
- **Ağ:** Wi-Fi'ye yalnız kayıtlı profille bağlanılır; parola okunmaz, paket yakalanmaz, güvenlik duvarı değiştirilmez. Konum izni yoksa `permissionRequired` gösterilir.
- **Dosyalar:** yalnız izinli kökler, `ScopedPath`, reparse izlenmez, kimlik yeniden doğrulanır, `create_new` ile üzerine yazılmaz, silme yoktur, yürütülebilir dosya açılmaz. Genel dosya sistemi API'si yoktur.
- **Pano ve ekran görüntüsü:** pano yalnız açık istekle okunur; geçmiş, sürekli izleme ve audit'e içerik yoktur. Ekran görüntüsü yalnız kullanıcı tetiklediğinde alınır, bellekte işlenir, kullanıcının seçtiği yere veya panoya gider ve bir modele gönderilmez. Korumalı içerik atlatılmaz.
- **Kalıcı veri** (`app_meta`): tercihler, kullanıcının kaydettiği parçalar, profiller, sınırlı geçmiş (tür ve sonuç). Pano içeriği, ekran görüntüsü, pencere başlığı, yol, aygıt kimliği ve ağ adı saklanmaz.
- **Test modu:** sentetik adaptör kullanılır (gerçek okuma, benzetilmiş değişiklik). Kabuk etkileri de benzetilir: ses, uygulama başlatma, medya duraklatma. Pencere eylemleri yalnız S'nin `testwin.exe` test penceresinde gerçektir.
- **Capability:** main penceresine `control_*` izinleri eklendi. Island yalnız okuma ve tipli eylem komutlarını alır; dosya, pano okuma, pencere listesi, profil ve kayıt komutları kapalıdır. CSP gevşetilmedi.
- **Yeni doğrudan bağımlılık:** `windows-collections` 0.3 (Microsoft `windows` ailesi, MIT/Apache-2.0; zaten `Cargo.lock`'ta transitif).

## 27. Phase 15 uygulaması — AI Task Orchestration (2026-12-06, ADR-0025)
- **Yalnız resmî headless arayüzler:** Claude Code `-p` (stream-json, `--restricted`, `--strict-mcp-config`, `dontAsk`/`acceptEdits`) ve Codex `exec --json --sandbox`. `--dangerously-*`, `bypass`, `danger-full-access` ve `--add-dir` argv üreticisinde yoktur ve testle reddedilir. İstem yalnız stdin'den gider, argv'de yer almaz.
- **Kimlik bilgisi yok:** CLI kimlik/oturum dosyaları, ChatGPT/Claude token'ları ve kullanıcının Claude ayarları, MCP ayarları ve hook'ları okunmaz, değiştirilmez. CLI kurulmaz. Özel API veya UI otomasyonu kullanılmaz.
- **Onay:** oluşturma ve çalıştırma ayrıdır. Plan tam istemi ve argv'yi gösterir. Jeton tek kullanımlıktır ve süresi 10 dk'dır. Düzenleme veya çalıştırılabilir dosyanın değişmesi onayı geçersiz kılar. Asistan ve Otomasyon çalıştırma onayı üretemez.
- **Fail-closed erişim doğrulaması (ORC-03):** bir görev, ancak sağlayıcı istemcisinin kendi bildirdiği etkin erişim (araçlar, izin kipi, cwd, MCP) onaylananla birebir eşleşirse çalışmaya devam eder. Eşleşmezse S yalnız o görevin süreç ağacını durdurur (`PolicyViolation`). Etkin erişimini bildirmeyen sağlayıcıya (Codex) otomatik görev verilmez.
- **Yazma izolasyonu:** yalnız S'nin `data_dir/ai-tasks/worktrees` altındaki, ayrı onayla oluşturulan `s-task/*` worktree'sinde yazılır. `vet_repo` kapısı uygulanır. Kullanıcının ağacına dokunulmaz. Merge, push, checkout ve stash yoktur. Worktree bir sandbox değildir; bu uyarıyla gösterilir.
- **Süreç:** Job Object kullanılır. Test ortam değişkenleri çocuk sürece geçmez. Önce Ctrl+C gönderilir. Zorla sonlandırma yalnız ayrı plan ve jetonla ve yalnız o görevin süreç ağacında yapılır.
- **Çıktı veridir:** sağlayıcı metni sanitize edilir (kontrol karakterleri ve sınır uygulanır) ve React metni olarak gösterilir. Çıktı yeni görev, komut veya dosya açma tetikleyemez. Dosya açma yalnız git'ten okunan değişen dosya dizinine göre, worktree kapsamında yapılır.
- **Island:** yalnız `orch_get_briefs` (durum) ve `orch_cancel_task`. CSP gevşetilmedi. Capability'ler minimumda.

## 28. Phase 16 uygulaması — S Voice (2026-12-07, ADR-0026)
- **Mikrofon yalnız açık kullanıcı eylemiyle açılır:** Assistant/Island/S Command düğmesi, kullanıcının atadığı bas-konuş kısayolu (varsayılan atanmamış) veya kullanıcının açtığı uyandırma sözcüğü. Ses varsayılan **kapalı**; kapalıyken mikrofon, yardımcı süreç ve model yüklenmez. Windows mikrofon izni okunur, atlanmaz (`voi.e.permission`). Tam ekran uygulamada uyandırma sözcüğü dinlenmez.
- **Klavye kancası yok:** genel kısayol yalnız `RegisterHotKey`. Basılı tut kipinde yalnız kayıtlı tuşun durumu (`GetAsyncKeyState`) ve yalnız o oturum dinlerken sorgulanır. Tuş vuruşları kaydedilmez.
- **Ham ses kalıcı yere yazılmaz:** PCM yalnız bellekte, sınırlı arabellekte tutulur ve oturum bitince sıfırlanır. SQLite, log, audit, Timeline, Graphify ve çökme raporunda ses yoktur. Audit yalnız sonuç anahtarı tutar. Timeline (isteğe bağlı, varsayılan kapalı) yalnız süre ve sonuç tutar; söz/metin tutmaz. qa-voice veritabanında `RIFF`/`WAVE` baytı ve S'nin yazdığı ses dosyası olmadığını doğrular.
- **Sesle onay yok:** "evet/tamam" gibi sözler yüksek riskli onay sayılmaz. Plan kartları yalnız ekrandaki düğmeyle onaylanır (`spoken_approval_allowed() == false`). Eylem sözcüğü içeren, uyandırma sözcüğüyle başlayan veya kullanıcının "her zaman kontrol et" dediği transkript Assistant'a gitmeden düzenlenebilir panelde gösterilir. Uyandırma sözcüğü kimlik doğrulama değildir.
- **Ses motoru eylem çalıştırmaz:** transkript Assistant'a sıradan metin olarak gider; araçlar, izinler ve onay kartları Phase 11/14 yollarıdır. İkinci araç kaydı yoktur.
- **Model ve çalışma zamanı:** S.exe'de ağırlık yoktur. Sabit katalog (kaynak, lisans, boyut, SHA-256 veya git blob SHA-1). İndirme plan → tek kullanımlık jeton (5 dk) → yürütme; yalnız HTTPS, HTTPS'ten HTTP'ye yönlendirme reddedilir, boyut sınırı vardır, iptal edilebilir. Hash uyuşmazlığında hiçbir dosya kalmaz; geçici klasör → atomik taşıma. Arşivden yalnız izinli düz dosya adları açılır (bağlantı, yol, yinelenen ad reddedilir). Silme iki adımlıdır (jeton 2 dk). Yerel sağlayıcı başarısız olunca ücretli/bulut sağlayıcıya otomatik geçiş yoktur (bulut ses sağlayıcısı bu fazda yok — VOI-09).
- **Yardımcı süreç:** `s-voice-worker.exe` S'nin yanından başlatılır; ortam temizlenir (yalnız `SystemRoot`), konsol penceresi yok, Job Object (bellek sınırı 4 GiB, tek süreç, S kapanınca sonlanır). DLL'ler yalnız `data_dir/voice/runtime/...` klasöründen `LoadLibraryExW(LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | SYSTEM32)` ile yüklenir. Satır sınırı 64 KiB; test modunda `--fixture` dışında tanıyıcı metni kabul edilmez.
- **TTS:** yalnız Windows'un kurulu sesleri, Windows'un bildirdiği dil etiketiyle. Türkçe ses yoksa Türkçe yanıt reddedilir (`voi.e.noVoice.tr`); İngilizce ses Türkçe diye kullanılmaz. Ses klonlama yoktur.
- **Ducking uygulanmadı:** ayar `true` olarak kaydedilemez (`voi.e.unsupported`) — VOI-08.
- **Island:** yalnız `voice_start`, `voice_stop`, `voice_cancel`, `voice_stop_speaking`; ayar, transkript ve model komutları Island'dan reddedilir (capability + Rust `only()` denetimi). CSP gevşetilmedi.

## 29. Phase 18 uygulaması — Personal Intelligence (2026-12-07, ADR-0028)
- **Yalnız açık kayıt:** hafıza kullanıcının yazdığı veya onayladığı kayıttır. S'nin önerileri varsayılan kapalıdır, yalnız S'nin kendi kayıtlarından türetilir ve onaylanana dek bağlamda, özette veya Assistant'ta kullanılmaz. Tarama, gözlem, tuş kaydı, ekran takibi yoktur.
- **Hassas veri:** kimlik bilgisi etiketleri ve biçimleri (`sk-`, `ghp_`, `AKIA`, uzun opak dizgiler, PEM) her zaman reddedilir. Finans/sağlık/kimlik no./özel mesaj yalnız kullanıcı kendisi yazıp açıkça onaylarsa saklanır; Assistant'tan gelen kayıtlarda onay yolu yoktur. Profil alanları da aynı denetimden geçer.
- **Hafıza talimat değildir:** talimat benzeri kayıtlar işaretlenir ve bağlam paketinden çıkarılır. Bağlam paketi `external_allowed: false`; kişisel komutlar dış sağlayıcı seçili olsa bile Local Intelligence ile yanıtlanır, kişisel araçlar `model_callable: false`, yerel turlar model geçmişine girmez. Phase 11 dış gönderim onayı değişmedi. Hafıza izin vermez; mevcut istek saklı tercihten önce gelir.
- **Otomatik eylem yok:** devam planı, öneri ve otomasyon önerileri yalnız ilgili ekrana bağlantıdır; S uygulama başlatmaz, AI görevi çalıştırmaz, otomasyon etkinleştirmez, dosya düzenlemez.
- **Depolama:** şema v12, boyut CHECK'li 5 tablo; geçmiş metni tutmaz; audit yalnız araç adı (`intel:remember_memory`). SQLite şifresiz, silme fiziksel silmeyi garanti etmez — Gizlilik görünümünde açıkça yazılı (PI-03). Temizleme plan → jeton → yürütme.
- **Ön yüz:** tüm kullanıcı metni `esc()` ile; birim testi kaçışsız içerik alanı enterpolasyonunu yakalar; QA `<img onerror>` içerikli kaydın çalışmadığını doğrular.
- **Remote:** kişisel araçlar ve `intel_*` komutları uzak kapsamda yok; Phase 17 doğrulanmadığı için dinleyici varsayılan kapalı kalır.
- **Graphify:** `.graphifyignore` kullanıcı verisini zaten dışlar; Phase 18 yalnız kaynak kodu AST güncellemesi.

## 30. Phase 19 uygulaması — Unified Experience (2026-12-07, ADR-0029)
- **Onay dizini jeton taşımaz.** Karar, sahip ekranda ve sahip motorun tek kullanımlık planıyla verilir. Toplu onay yoktur; ses yüksek riskli işlemi onaylayamaz. Uzak onay kapalıdır (Phase 17 doğrulanmadı).
- **Derin bağlantılar** Rust `valid_href` ve ön yüz `safeRoute` ile yalnız `#/` rotalarıdır. Island → ana pencere geçişi kapalı `Route` enum'udur; dosya yolu, URL ve biçimlendirme taşınamaz.
- **İzin kaldırıldığında** kişisel arama, Atlas kişisel katmanı ve Island sayıları aynı anda kesilir (qa-unified "revocation").
- **Island oturumu** yalnız bellektedir ve diske yazılmaz. Island kişisel sekmesi yalnız sayı gösterir; kompakt kapsül kişisel veri okumaz.
- **Etkinlik akışına** uygulama/pencere başlığı, ses ve mesaj içeriği girmez.
- **Graphify:** yalnız AST güncellemesi; kişisel veri, belge, prompt ve ses kapsam dışı (`.graphifyignore` değişmedi).

## 31. Phase 20A ekleri (2026-12-08)
- **Ön yüz:** `freezePrototype: true` (SEC-05). Test kancaları `__sqa` ve `__s3d` yalnız test modunda tanımlanır (SEC-06).
- **Sır taraması:** `node scripts/secret-scan.mjs` çalışma ağacını ve tüm yerel Git geçmişini 11 kuralla tarar; bulunan değeri yazmaz (SEC-04).
- **Ham bellek okuma:** EXE sürüm kaynağı, bildirilen uzunluğa değil gerçek ara bellek sınırına göre okunur (SEC-03).
- **Dış konuşma tanıma:** kapalı gelir, ayrı onay jetonu ister, yalnız ana pencereden açılır ve Gizlilik Merkezi'nde görünür. Ses yalnız bellekte tutulur; istek gövdesi gönderimden sonra sıfırlanır. Sağlayıcının hata metni gösterilmez ve loglanmaz (ADR-0026 ekleri).
- **Asistan:** `draft_automation` yalnız S'nin kendi şablonlarından, onay kartıyla ve **kapalı** otomasyon oluşturur. Sorulan soruya verilen kısa yanıt 120 saniye ve aynı sohbetle sınırlıdır; hafıza silmede kullanılmaz.
- **Uygulama seçimi:** pencere komutu birden fazla farklı programla eşleşirse S tahmin etmez, reddeder.

## 32. Phase 21 uygulaması — S Backup ve modüller (2026-12-08, ADR-0030, ADR-0031)
- **Yedek dosyası güvenilmez girdidir.** Girdi adı yol değildir ve izin listesindedir. Boyut, oran, süre ve manifest sınırları açarken uygulanır. İçindeki veritabanı sertleştirilmiş bağlantıyla okunur ve canlı veritabanına hiçbir zaman bağlanmaz.
- **Sırlar yedeğe girmez:** API anahtarı, parola, oturum jetonu, uzak cihaz kaydı, sağlayıcı kimlik dosyası. Dışa aktarma izin listesiyle çalışır.
- **Parola** tek çağrıyla gelir; saklanmaz, loglanmaz, geri döndürülmez. Anahtarlar bellekten silinir.
- **Yollar ön yüzden gelmez:** hedef ve eklenen dosya native dialogdan seçilir, gerisi yedek kimliğiyle adreslenir.
- **Geri yükleme:** hazırla → tek kullanımlık jeton → güvenlik yedeği → yeniden başlatma → tek işlem. Assistant, S Command, Automation, Island ve uzak yüzeyin onay yolu yoktur.
- **Geri yüklenen veri yetki taşımaz:** otomasyonlar kapalı gelir, uygulama onayları sıfırlanır, dış gönderim onayı geri gelmez.
- **Kaldırma** yalnız S'nin oluşturduğu ve değişmemiş dosyayı Geri Dönüşüm Kutusu'na taşır. Kullanıcının eklediği dosya yalnız listeden çıkar.
- **Modül kapısı:** kapalı modülün komutu IPC girişinde reddedilir. Manifest yetki vermez, izin devralınmaz, kod yüklenmez.
- **Uzak dinleyici** kilitli kalır; modül ekranından açılamaz.
- **Kalan risk:** hazırlanan geri yükleme ve `s.vN.bak` kopyaları kullanıcının profilinde şifresizdir (canlı veritabanıyla aynı koruma düzeyi).

## 33. Phase 22 uygulaması — Geliştirici Merkezi ve S Terminal (2026-12-08, ADR-0032, ADR-0033)
Ayrıntı ve tehdit tablosu: `docs/TERMINAL_SECURITY_MODEL.md`.
- **§4 ile ilişki:** S'nin kendisi serbest komut çalıştırmaz; bu kural değişmedi. Terminal, kullanıcının kendi yazdığı kabuktur ve S'nin hiçbir modülüne giriş vermez.
- **Terminal girişi** yalnız `terminal` penceresinden, geçerli oturum kirasıyla kabul edilir.
- **Proje dosyaları güvenilmez girdidir.** Manifest ve betikler veri olarak okunur. Çalıştırma, kullanıcının tam program + parametre + klasör onayına bağlıdır; biri değişirse onay düşer.
- **Git:** beş yazma işlemi, plana ve depo durumuna bağlı jeton. Geçmişi veya uzak depoyu değiştiren işlem türü yoktur.
- **GitHub:** resmî `gh`, varsayılan kapalı, salt okuma. Jeton ve kimlik dosyası okunmaz.
- **Docker:** yerel Engine'e kapalı istek listesi; üç onaylı eylem. Container ortam değişkenleri ön yüze gitmez.
- **Asistan, otomasyon, uzak cihaz:** dil modeli üç yeni aracı görmez; otomasyon yalnız onaylanmış profil kimliği taşır; uzak cihazın bu araçlara kapsamı yoktur.
- **Kalan risk:** onaylanan profil ve terminaldeki programlar kullanıcının Windows haklarıyla çalışır; S bunları yalıtmaz.

## 34. Phase 23 uygulaması — S Vision (2026-12-09, ADR-0034, ADR-0035)
Ayrıntı ve risk tablosu: `docs/VISION_PRIVACY_MODEL.md`.
- **Yakalama yalnız kullanıcı eylemiyle**, tek kare; varsayılan kapalı. Arka planda, zamanlanmış, sesli veya uzaktan yakalama yoktur. Island ve kısayol yalnız görünür seçiciyi açar.
- **Korumalı içerik atlatılmaz:** display affinity, güvenli masaüstü, simge durumundaki pencere reddedilir veya işaretlenir.
- **Dosyalar güvenilmez girdidir:** ayrı süreçte, Job Object bellek ve süre sınırıyla çözülür; SVG/HTML çözülmez; meta veri paylaşılan kopyaya girmez.
- **Dış gönderim §11 ile aynı kural:** plan → kullanıcının gördüğü tam görüntü ve metin → tek kullanımlık, görüntü SHA-256'sına bağlı jeton. Araç sunulmaz; yanıt düz metindir ve çalıştırılmaz.
- **Görüntü ve metin varsayılan olarak diske yazılmaz.** Geçmiş isteğe bağlı ve şifresizdir (VIS23-07).
- **Kalan risk:** pencere karesi üstteki pencereleri içerebilir (VIS23-06); hassas veri ipuçları yanılabilir (VIS23-08).
