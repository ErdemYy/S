# S — Modül Kataloğu

İki tür modül vardır:

- **Native engine'ler** (Rust crate'leri, `crates/`): gerçek kaynaklara erişen, iş kurallarını uygulayan tek doğruluk kaynağı.
- **Ürün yüzeyleri** (React, `apps/desktop/src/modules/`): engine'leri yalnızca IPC sözleşmeleri üzerinden kullanan arayüzler.

Kural: **Bir yüzey hiçbir zaman başka bir yüzeyin iç durumunu okumaz; ortak veri engine'den gelir.** Bir engine yalnızca aşağıdaki "bağımlılıklar" sütunundaki engine'lere bağımlı olabilir (döngü yasak — CI'da `cargo` bağımlılık grafiği ve Graphify `cycles` ile kontrol edilir).

## 1. Native engine'ler

| Engine (crate) | Sorumluluk | Sorumlu DEĞİL | Bağımlılıklar | Faz |
|---|---|---|---|---|
| **s-core** | Ortak tipler: `Availability<T>`, `Provenance`, `RiskLevel`, hata modeli, ID (ULID), zaman, i18n anahtarları. | I/O yapmaz. | — | 02 |
| **Security & Permission** (`s-security`) | İzin kayıtları (grant), kapsam (scope) denetimi, yol kanonikleştirme, risk sınıflandırma, onay akışı jetonları, audit log yazımı, allowlist komut çalıştırıcı (`SafeCommand`). | UI onayı göstermez (yalnızca onay ister ve doğrular). | core, persistence | 02 |
| **Persistence** (`s-persistence`) | SQLite bağlantı havuzu, migration, şema sürümleme, yedekleme, veri silme. | İş kuralı içermez. | core | 02 |
| **System** (`s-system`) | CPU/GPU/RAM/disk/ağ/sensör örnekleme, adaptif örnekleme zamanlayıcısı, geçmiş downsampling, Docker ve WSL okuma; Phase 03'te süreç/servis/port **salt okunur** okuyucuları (ADR-0013). | Süreç sonlandırmaz; sistem durumunu değiştirmez. | core, persistence, security | 03 |
| **Process Manager** (`s-process`) | Korumalı süreç listesi, onaylı süreç sonlandırma; ayrıldığında süreç/servis/port okuyucuları `s-system`'den buraya taşınır. | Uygulama başlatma (bkz. Workspace). | core, security | ilk yazma işlemiyle (Phase 03'te oluşturulmadı, ADR-0013) |
| **Native Window Manager** (`s-window`) | Monitör topolojisi (çalışma alanı, DPI, negatif koordinat, yedek monitör), normalize geometri, hazır düzenler, başlıksız pencere numaralandırma, kimlik doğrulamalı yerleştirme (ADR-0015). | Uygulama başlatma; pencere kapatma/küçültme; başlık/içerik okuma. | — (yalnız `windows`) | 05 |
| **Project** (`s-projects`) | Proje keşfi, teknoloji tespiti, git okuma (dosya + `s-security::git` vetted `git.exe`, ADR-0014), faz/not/görev, proje-port eşleşmesi. | Proje dosyalarını değiştirmez. | core, security, persistence, process (port eşleme) | 04 |
| **Workspace** (`s-workspaces`) | Çalışma alanı kayıtları, şablonlar, uygulama kaydı, plan → onay → başlat/bekle/yerleştir, iptal, düzen kayıtları, geçmiş (ADR-0015). | Süreç öldürmez; uygulama/pencere kapatmaz; Docker/WSL otomasyonu yok (Phase 09). | core, security, persistence, window, projects | 05 |
| **Storage** (`s-storage`) | İzinli kökler (klasör seçici / yerel sürücü / kayıtlı proje), kullanıcı tetiklemeli iptal edilebilir metadata taraması, sınırlı boyut ağacı (mantıksal + ayrılan boyut, sabit bağ ayıklama), sayfalı dosya listesi, geliştirme artığı sınıflandırması, risk/gerekçeli temizlik adayları, sunucu tarafı doğrulanmış plan + jeton, sınırlı geçmiş/karşılaştırma (ADR-0016). | Dosya içeriği okumaz; reparse noktası izlemez; bulut dosyası indirmez; Phase 06'da hiçbir dosyayı taşımaz/silmez (yürütme dry-run); kalıcı silme yok; Docker/WSL dosyalarına dokunmaz. | core, persistence, security | 06 |
| **AI Integration** (`s-ai`) | Phase 07 (ADR-0017): kurulum tespiti (dosya varlığı), yetenek matrisi, Claude Code/Codex resmî hook'larının önizleme + jetonla kurulumu/kaldırılması (kullanıcı hook'ları korunur, yedek), `s-ai-hook.exe` yardımcısı, yalnız-kabul eden kullanıcıya özel yerel kanal, oturum durum modeli, cwd → proje eşleşmesi, süreç atfı (System Engine örneğinden), Ollama loopback okuma (kullanıcı bağlarsa), sınırlı saklama + temizleme. Sonraki fazlar: prompt kütüphanesi, handoff, asistan LLM istemcisi. | AI aracına istem/görev/onay göndermez; araç yürütmez (Assistant → security üzerinden); oturum/transcript/geçmiş dosyası okumaz; kimlik bilgisi/kota okumaz; model indirmez, inference başlatmaz; ağda dinlemez. | core, security, persistence | 07 |
| **Knowledge** (`s-knowledge`, + `s-knowledge-parse`) | Phase 08 (ADR-0018): içerik izni (seçici veya kayıtlı proje → yalnız meta veri önizlemesi → jeton), izinli keşif (reparse/bulut izlenmez, ad + içerik tabanlı sır dışlama), kullanıcı tetiklemeli iptal edilebilir artımlı indeksleme (2 işçi, sınırlar), metin çıkarma (MD/TXT doğrudan; PDF/DOCX/PPTX/XLSX Job Object içindeki `s-knowledge-parse.exe` ile), ayrı türetilmiş `knowledge-index.db` (FTS5, Türkçe katlama), notlar/etiketler/bağlantılar/favoriler, proje bilgisi, ≤ 600 düğümlü grafik (yalnız belirtilmiş ilişkiler), Assistant için yerel geri getirme. | Harici sağlayıcıya içerik göndermez; embedding/LLM yok; kaynak kodunu indekslemez; belge düzenlemez/silmez; OCR yok; bulut dosyası indirmez; başlangıçta taramaz. | core, persistence, security | 08 |
| **Automation** (`s-automation`) | Phase 09 (ADR-0019): kapalı 32 düğüm türü (tetikleyici, koşul, bekleme, onay, bitiş, 15 eylem), doğrulama, Kleene koşulları, kuru çalıştırma (yalnız `Probe`), olay güdümlü tek koordinatör (zaman, sistem önbelleği, proje, çalışma alanı, doğrulanmış AI, Focus), debounce/bekleme/oran/özyineleme koruması, çalıştırma başına bellekte tek kullanımlık onay, iptal, geçmiş + revizyonlar (şema v8). | Shell/betik, yol/URL/HTTP, silme, süreç sonlandırma, servis, kayıt defteri, git yazma, docker, AI istemi — **asla**; yan etkili adım yeniden denenmez, çökme sonrası yeniden çalıştırılmaz. | core, persistence, security; eylemler/veriler kabuğun uyguladığı `Host`/`Probe` trait'leri üzerinden | 09 |
| **Activity** (`s-activity`) | Phase 10 (ADR-0020): native Focus motoru (monoton süre, uyku/saat değişimi, çökme kurtarma), merkezî alım (doğrulama, idempotent, sınırlı kuyruk), Timeline (diğer engine'lerin geçmişini yerinde okur), açıklanabilir özetler (aralık birleşimi, gözlenmedi ≠ 0), günlük hedef/plan, onaylı isteğe bağlı uygulama gözlemi, saklama + iki adımlı temizleme (şema v9). | Tuş kaydı / ekran görüntüsü — **asla**. | core, security, persistence, window | 10 |
| **Assistant** (`s-assistant`) | Phase 11 (ADR-0021): konuşma yöneticisi, TR/EN deterministik Yerel Zekâ, sağlayıcı kaydı (Ollama loopback; OpenAI/Anthropic/Gemini/OpenAI uyumlu WinHTTP), bağlam oluşturucu (bütçe, dış paylaşım politikası), Knowledge geri getirme, 27 tipli araç, onay kartları (tek kullanımlık, plana bağlı, canlı yeniden doğrulama), akış/iptal, konuşma kalıcılığı (şema v10), gizlilik denetimleri, Credential Manager. | Dosya sistemi/shell/SQL/serbest HTTP — **asla**; modelin URL'sini getirmez; model indirmez; ajan başlatmaz; eylemi onaysız yapmaz; yan etkiyi yeniden denemez. | core, persistence, security; S verisi kabuğun uyguladığı `AssistantHost` trait'i üzerinden | 11 |
| **Atlas** (`s-atlas`) | Phase 12 (ADR-0022): saf birleşik grafik çekirdeği — kanonik kimlikler, tekilleştirme, kanıt/güven/dayanak, bayatlık, sınırlı sorgu (katman, arama, komşuluk, proje görev görünümü, sayılı gruplar) | Kendi collector'ı **asla**; dosya/shell/SQL/ağ/Windows API yok; yol, belge gövdesi, istem veya sohbet metni tutmaz | `serde`, `specta`; S verisi kabuğun uyguladığı `AtlasSource` trait'inden (engine okuyucuları) | 12 |
| **Island** (`s-island`) | Phase 13 (ADR-0023): saf masaüstü kuralları — doğrulanmış masaüstü ayarları, deterministik etkinlik hakemi (öncelik, sabitleme, geçici bildirim), bildirim politikası (tür, sessiz saat, tam ekran, tekilleştirme, oran sınırı, redaksiyon), monitör/DPI yerleşimi + geri dönüş, kısayol tanımları, tam ekran sınıflandırıcı | I/O, Windows API, SQL, ağ — **asla**; bildirim saklamaz | `serde`, `serde_json`, `specta`, `s-window` (monitör tipleri) | 13 |
| **Desktop** (`s-desk`) | Phase 13 (ADR-0023): Windows masaüstü hizmetleri — GSMTC medya oturumları + taşıma kontrolleri, Core Audio ses/sessiz/aygıt olayları, isteğe bağlı bellek içi loopback görselleştirici, pil, `RegisterHotKey`, süreç dışı WinEvent ön plan gözlemi, S'nin kendi HKCU Run değeri, S yüzeylerini etkinleştirmeden yerleştirme | Klavye kancası, mikrofon, ses kaydı, başka sürece kanca/enjeksiyon, oyun belleği, hizmet, yönetici yetkisi, ağdan görsel — **asla** | `windows`, `windows-core`, `windows-future`, `windows-registry`, `s-island`, `s-window` | 13 |
| **Control** (`s-control`) | Phase 14 (ADR-0024): Windows Control Engine — yetenek kaydı, kapalı tipli eylemler + arka uç risk sınıflandırması, tek kullanımlık plana bağlı onaylar, eski hedef reddi, ekran geri alma, güç geri sayımı / Windows zamanlayıcısı, izinli köklerde güvenli dosya işlemleri, Akıllı Profiller, Windows adaptörleri (ekran/parlaklık, ağ/Wi-Fi/radyo, aygıtlar, güç, pencere, pano, ekran görüntüsü, Ayarlar URI allowlist'i), test modu sentetik adaptörü | Serbest shell/PowerShell, yol/URI/argüman girdisi, kayıt defteri düzenleme, yönetici yetkisi, zorla kapatma/süreç sonlandırma, kalıcı silme, pano geçmişi, gizli kayıt, güvenlik ayarı değişikliği — **asla** | `s-window`, `s-security`, `windows`; ses/uygulama/kök etkileri kabuğun `Host` trait'inden | 14 |
| **Orchestrator** (`s-orchestrator`) | Phase 15 (ADR-0025): AI görev orkestrasyonu — görev/ajan/ekip modeli, sağlayıcı yetenek kaydı ve tipli argv (Claude `-p`, Codex `exec`), olay ayrıştırıcı, DAG + kuyruk + limitler, plan → tek kullanımlık onay, S worktree'si, Job Object + Ctrl+C iptal / onaylı Durdur, yeniden başlatma kurtarma, inceleme merkezi; `s-ai-fixture.exe` sentetik test sağlayıcısı | Atlatma bayrakları, kimlik bilgisi okuma, özel API, UI otomasyonu, otomatik merge/push, kullanıcı ağacına yazma, otomatik yeniden deneme — **asla** | `s-ai`, `s-security`, `s-persistence`, `windows`; proje/iş klasörü kabuğun `Host` trait'inden | 15 |
| **Voice** (`s-voice`) | Phase 16 (ADR-0026): S Voice — 12 durumlu oturum makinesi, ayarlar, sabit model kataloğu (URL + SHA-256 + lisans), onaylı kurulum (WinHTTP yalnız HTTPS, CNG hash, `tar`/`bzip2` izinli liste ile açma), WASAPI yakalama + sentetik test kaynağı, OneCore TTS (dil etiketiyle), RegisterHotKey bas-konuş (kabukta), `s-voice-worker.exe` yalıtılmış yardımcı (sherpa-onnx C API çalışma anında yüklenir; Job Object; boşta kapanır) | Komut/eylem çalıştırma, ikinci araç kaydı/konuşma motoru, ham sesi diske/SQLite/log'a yazma, izinsiz model indirme, klavye kancası, sesle onay — **asla** | yalnız `serde`, `specta`, `windows`, `tar`, `bzip2` (iç S crate'i yok; kalıcılık, denetim ve Timeline kabuktaki `Host` trait'inden); transkript kabukta Assistant'a metin olarak; Island/Timeline kabuktan | 16 |
| **Personal Intelligence** (`s-intelligence`) | Phase 18 (ADR-0028): kişisel profil (isteğe bağlı), hafıza kayıtları (11 kapalı kategori; yalnız kullanıcının yazdığı/onayladığı), opt-in öneriler (kanıtlı, onaya kadar etkisiz), hassas veri koruması, talimat benzeri metin işareti, bağlam motoru (bütçe, sıralama, kaynak, bayatlık; `external_allowed: false`), devam kartları, dürüst analitik (gözlenmedi ≠ 0, AI süresi ≠ insan süresi), günlük özet, kanıtlı öneriler + otomasyon önerileri (yalnız bağlantı), kişisel hedefler, gizlilik raporu, iki adımlı temizleme, dışa aktarma (şema v12) | Tarama/gözlem/toplayıcı, LLM/embedding/vektör DB, dış gönderim, otomatik çalıştırma/etkinleştirme/başlatma, verimlilik puanı, belge gövdesi/kimlik bilgisi saklama — **asla** | `s-persistence`, `s-security`, `serde`, `specta`; diğer modüllerin verisi kabuğun uyguladığı `IntelSource` trait'inden (salt okunur) | 18 |

| **Web Intelligence** (`s-research`) | Phase 25 (ADR-0037): araştırma planı + bütçe + plan özetine bağlı onay, sağlayıcı adaptörleri (Brave, Tavily, OpenAlex, Crossref, arXiv, GitHub), SSRF-güvenli fetcher (kendi DNS denetimi, doğrulanan IP'ye sabit bağlantı, rustls + Windows sertifika doğrulama, sınırlı HTTP/sıkıştırma), sınırlı HTML/metin çıkarımı, kaynak/kanıt kaydı, açıklanabilir gözlemler, atıf denetimi, deterministik ve model raporu, dışa aktarma, koleksiyonlar, saklama, gelecek fazlar için tip sözleşmeleri (şema v13) | Tarayıcı/WebView açmaz; JavaScript çalıştırmaz; crawler, zamanlayıcı, izleme yok; localhost/yerel ağ/metadata adreslerine bağlanmaz; proxy/çerez yok; model barındırmaz (sentez kabukta Assistant tek istek API'siyle); dosya/terminal/Windows Control yok; arama motoru kazımaz | `s-persistence`, `s-security`; PDF metni, olaylar ve Island kabuğun uyguladığı `Host` trait'inden | 25 |
| **Session** (`s-session`) | Phase 26 (ADR-0038): oturum belgeleri (yalnız referans), sınırlı revizyonlar, salt okunur karşılaştırma, özetine bağlı tek kullanımlık plan onayı, sıralı yürütme, kurtarma günlüğü, gelecek sözleşmeleri. Diğer motorlara yalnız `Host` trait'iyle ulaşır; yol/komut/kapatma yok. |

Assistant Phase 11'de kendi crate'idir (`s-assistant`, ADR-0021). Eski not ("s-ai + tool registry") geçersizdir. `s-ai` yerel AI araçlarını gözlemlemeye devam eder; model istemcisi `s-assistant`'tadır.

### Bağımlılık katmanları

```
Katman 0  s-core
Katman 1  s-persistence · s-modules
Katman 2  s-security
Katman 3  s-system · s-process · s-window · s-terminal
Katman 4  s-projects · s-storage · s-knowledge · s-ai · s-activity · s-island · s-intelligence · s-backup · s-vision · s-browser · s-research
Katman 5  s-workspaces · s-automation · s-assistant · s-atlas · s-desk · s-control · s-orchestrator · s-voice · s-developer · s-session
Katman 6  apps/desktop/src-tauri  (IPC kabuğu: komut kaydı, state, pencereler)
```

Bir crate yalnızca **daha alt** katmana bağımlı olabilir. `s-automation`, katman 4 engine'lerine doğrudan değil, kendi tanımladığı `Host` (eylem) ve `Probe` (salt okuma) trait'leri üzerinden erişir; bunları IPC kabuğu gerçek engine'lerle uygular (bağımlılık tersine çevirme, Phase 09). `s-assistant` aynı yöntemle `AssistantHost` trait'ini kullanır (Phase 11).

## 2. Ürün yüzeyleri (frontend)

| Yüzey | Kullandığı engine'ler | Karakter (bkz. DESIGN_MANIFESTO) |
|---|---|---|
| Home | projects, activity, system (yalnız uyarılar), workspace | Yaşayan çalışma alanı |
| Projects | projects, storage, process | Görsel kütüphane |
| Workspaces | workspace, window | Sahne/oda |
| AI Center | ai | Ofis + verimli liste (native: React `screens/ai-live`, Phase 07) |
| System | system, process | Dijital donanım laboratuvarı |
| Storage | storage | Haritacılık |
| Knowledge | knowledge | İlişkisel evren — native: canlı ekran (`screens/knowledge-live`, Phase 08); tarayıcı prototipi demo evreni korur |
| Automations | automation | Profesyonel workflow editörü |
| Timeline & Focus | activity | Zaman şeridi |
| S Assistant | s-assistant (+ AssistantHost) | Konuşma, akış, onay kartları, kaynaklar, sağlayıcı/gizlilik ayarları |
| S Command | tüm arama sağlayıcıları | Floating palette |
| S Island | activity, system (uyarı), automation, ai | Kompakt kontrol |
| System Atlas | projects, process, system, storage | Harita |
| Settings / Permission Center / Audit | security, persistence | Sade, güven veren |

## 3. Modüller arası olay sözleşmesi

Engine'ler birbirine doğrudan çağrı yerine gerektiğinde tipli **domain olayları** yayınlar (`s-core::events`): `ProjectDiscovered`, `ProjectActivity`, `WorkspaceOpened`, `ThresholdCrossed`, `FileChanged`, `AutomationRunFinished`, `FocusSessionChanged`. Olay veri yolu süreç içidir (tokio broadcast); kalıcılaştırılmaz, Activity engine ilgilendiklerini kendi tablolarına yazar. Frontend'e iletilen olaylar [IPC_CONTRACTS](IPC_CONTRACTS.md) §5'te listelenir.

## Phase 10 — Timeline & Focus Intelligence
- `s-activity` katman 4'tedir; bağımlılıkları yalnız core, persistence ve security'dir. Automation, Focus'a `Host::focus_start/focus_stop` üzerinden erişir; kabuk bunları `s-activity` ile uygular.
- Diğer engine'lerin tabloları yalnız okunur (`src_ai`, `src_workspaces`, `src_storage`, `src_automation`).
- Ön yüz: `core/focus.ts` aynı API'yi korur; native uygulamada `core/focus-native.ts` istemcisini kullanır, tarayıcıda prototip zamanlayıcısını. Live Timeline `screens/timeline-live/` altında React ile yazıldı (ADR-0012). Focus Studio `screens/focus-studio.ts`, gizlilik ayarları `screens/settings-activity.ts` dosyasındadır.

## Phase 19 — Unified Experience (2026-12-07, ADR-0029)
- **Yeni engine yok.** `s-intelligence::unified` modülü saf kuralları taşır (katman 4, bağımlılık değişmedi).
- **Yeni yüzey Merkez (`center`):** Etkinlik, Onaylar, Gizlilik, Çalışma planları. Yalnız gösterir; kararları sahip ekrana bırakır.
- **Sınır kuralı:** Kişisel veri, Kişisel Zekâ ekranları dışında yalnız sayı veya kategori etiketi olarak görünür. Island, Atlas, Home şeridi ve S Command bu kurala uyar.

## Phase 21 — S Backup ve modül temeli (2026-12-08, ADR-0030, ADR-0031)
- **`s-backup` (katman 4):** yedek, doğrulama, geri yükleme, zamanlama, saklama. Bağımlılıkları: persistence, security. Automation'a bağımlı değildir; kabuk zamanlayıcıyı bağlar.
- **`s-modules` (katman 1, saf):** manifest, bağımlılık, yaşam döngüsü, izin. S crate'lerine bağımlı değildir.
- **Yeni yüzeyler:** `backup` (`#/backup`) ve Ayarlar › Modüller, Ayarlar › Yedekleme.

## Phase 22 — Geliştirici Merkezi ve S Terminal (2026-12-08, ADR-0032, ADR-0033)
- **`s-terminal` (katman 3):** ConPTY oturumları, süreç başlatma, sınırlı çıktı, kira. Bağımlılığı: security. Proje, Asistan ve otomasyon bilmez.
- **`s-developer` (katman 5):** araç envanteri, proje ortamı, Git, GitHub, çalıştırma profilleri, test sonucu, portlar, Docker, WSL, Graphify özeti. Bağımlılıkları: persistence, security, system, projects, terminal. Komut satırı alan işlevi yoktur.
- **`s-security`:** `console` (Job Object ve Ctrl+C; `s-orchestrator`'dan taşındı) ve `git_hub` (Git Merkezi'nin kapalı okuma/yazma listesi).
- **Yeni yüzeyler:** `developer` (`#/developer`) ve ayrı `terminal` penceresi.
- **Modül kaydı:** 21 yerleşik modül; `developer` ve `terminal` kapatılabilir.

## Phase 23 — S Vision (2026-12-09, ADR-0034, ADR-0035)
- **`s-vision` (katman 4):** görüntü ve düzenleme, gizleme, Windows metin tanıma, dosya çözme yardımcısı (`s-vision-decode.exe`), alan seçici, istem kurucu, hassas veri ipuçları, geçmiş, Phase 24 sözleşme tipleri. Bağımlılıkları: core, security. Yakalama, sağlayıcı ve proje bilmez.
- **`s-control`:** `capture_frame` (tek kare, korumalı içerik ve güvenli masaüstü denetimi). Phase 14 ekran görüntüsü kodunun parçalara ayrılmış hâli; ikinci yakalama sistemi yok.
- **`s-assistant::visual`:** model görüntü desteği, tek kullanımlık görsel plan, araçsız tek istek; `Intent::Vision` yalnız bağlantı üretir.
- **`s-island`:** `ActivityKind::Vision`, dört boş Vision kısayolu, `VisionDone`/`VisionFailed` bildirimi. **`s-atlas`:** `Visual` düğümü, `Analysed`/`SavedAs`/`Drafted` ilişkileri.
- **Yeni yüzey:** `vision` (`#/vision`, 10 görünüm). **Modül kaydı:** 22 yerleşik modül; `vision` kapatılabilir, varsayılan etkin değil.

## Phase 24 — S Browser (2026-12-10, ADR-0036)
- **`s-browser` (katman 4):** tarayıcının saf çekirdeği:
  - adres çözümleme ve gezinme politikası,
  - sekme modeli,
  - Memory Saver kararları,
  - izinler,
  - indirme adlandırma ve risk,
  - oturum ve çökme koruması,
  - ayarlar,
  - SQLite deposu (`browser.db`),
  - görev yöneticisi atfı,
  - yer imi HTML,
  - S geçidi sözleşmesi (`gateway`).
  S crate bağımlılığı yok (yalnız serde, url, idna, rusqlite, sha2). S'nin engine'lerini, veritabanını veya WebView2 profilini bilmez.
- **`apps/browser` (`SBrowser.exe`):** ayrı program; WebView2 Evergreen'i doğrudan barındırır. S'ye yalnız kimliği doğrulanmış iki boruyla bağlanır (`s-ai::pipe` yardımcıları).
- **S kabuğu:** `browser_cmd.rs` (bağlantı borusu sunucusu; `browser_status`, `browser_launch`). Yeni engine yoktur; Assistant (`visual_plan`/`visual_run`), Vision (`open`), Knowledge (`create_note`), Projects (`list`), Developer Hub (`registered_ports`) ve Island (`BrowserDownload`) yeniden kullanılır.
- **Modül kaydı:** 23 yerleşik modül (Phase 23 `vision`, Phase 24 `browser`); `browser` kapatılabilir. Kapatmak yalnız S ile bağlantıyı keser, tarayıcı çalışmaya devam eder.
