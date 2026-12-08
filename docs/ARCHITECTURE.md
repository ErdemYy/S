# S — Mimari

Durum: Phase 00 hedef mimari. Kararların gerekçeleri `docs/adr/` altındadır.

## 1. Genel bakış

S bir **modüler monolit**tir: tek bir Tauri 2 masaüstü süreci (Rust) + WebView2 içinde çalışan React arayüzü. Harici backend, mikroservis, zorunlu Docker veya bulut hesabı yoktur.

```
┌──────────────────────── S.exe (Rust, kullanıcı yetkisi) ────────────────────────┐
│                                                                                 │
│  Pencereler (WebView2)            IPC kabuğu (src-tauri)                        │
│  ┌──────────┐ ┌─────────┐        ┌───────────────────────────────────────────┐  │
│  │  main    │ │ command │  ───►  │ tipli komutlar (tauri-specta)             │  │
│  │ (React)  │ │ palette │  ◄───  │ girdi doğrulama → security → engine       │  │
│  └──────────┘ └─────────┘ events │ Channel akışları (metrikler, ilerleme)    │  │
│  ┌──────────┐                    └───────────────┬───────────────────────────┘  │
│  │  island  │                                    │                              │
│  └──────────┘                                    ▼                              │
│        ┌──────────────── Engine'ler (crates/) ───────────────────────┐          │
│        │ system · process · window · projects · workspace · storage  │          │
│        │ knowledge · automation · ai · activity                      │          │
│        ├─────────────────────────────────────────────────────────────┤          │
│        │ s-security (izin, kapsam, risk, onay, audit, SafeCommand)   │          │
│        │ s-persistence (SQLite) · s-core (tipler)                    │          │
│        └─────────────────────────────────────────────────────────────┘          │
│                    │ Win32 / PDH / WMI / NVML / Docker API / git / FS           │
└────────────────────┼────────────────────────────────────────────────────────────┘
                     ▼
               Windows 11
```

## 2. Teknoloji yığını değerlendirmesi

| Aday | Karar | Gerekçe / Not |
|---|---|---|
| **Tauri 2** | ✅ Kabul ([ADR-0001](adr/0001-desktop-stack-tauri-rust-react.md)) | Electron'a göre çok daha düşük bellek/disk; capability tabanlı izin modeli; Rust native erişimi. Risk: WebView2 bellek tabanı (ölçülecek). |
| **Rust** (stable, MSVC) | ✅ Kabul | Güvenli native erişim, `windows` crate ile tam Win32 API. |
| **React 19 + TypeScript (strict)** | ✅ Kabul | Ekosistem (R3F, React Flow), kullanıcı aşinalığı. |
| **Vite** | ✅ Kabul | Tauri resmi şablonu, hızlı HMR. |
| **Tailwind CSS v4** | ✅ Koşullu | Yalnızca tasarım token'larına bağlı tema (`@theme`) ile; hazır bileşen kitleri (shadcn şablonları vb.) olduğu gibi kullanılmaz. |
| **Motion** (motion.dev) | ✅ Kabul | Fizik (spring) tabanlı mikro animasyon; `prefers-reduced-motion` desteği. Lazy import. |
| **Zustand** | ✅ Kabul | Küçük, UI durumu için. Sunucu benzeri (engine) veri için ince bir sorgu katmanı (TanStack Query) Phase 02'de değerlendirilecek. |
| **SQLite** | ✅ Kabul ([ADR-0004](adr/0004-persistence-sqlite-rusqlite.md)) | `rusqlite` (bundled) + FTS5; WAL. `tauri-plugin-sql` **reddedildi** (frontend'e SQL açar). |
| **Three.js + React Three Fiber** | ✅ İsteğe bağlı ([ADR-0008](adr/0008-optional-3d-lazy-demand-rendering.md)) | Sadece 3D görünümler açıldığında lazy yüklenir; `frameloop="demand"`; görünmezken unmount. |
| **React Flow** (`@xyflow/react`) | ✅ Kabul (Phase 09) | Node editörü için olgun, MIT. |
| **Vitest** | ✅ Kabul | Birim/bileşen testleri. |
| **Playwright** | ✅ Sınırlı | WebView2 Tauri penceresini doğrudan sürmez; UI'yı Vite + sahte IPC ile test eder. Gerçek uçtan uca: `tauri-driver` + WebDriver (Phase 02'de doğrulanacak). |
| **Rust test** | ✅ Kabul | `cargo test`, `proptest` (yol doğrulama), `insta` (snapshot) değerlendirilecek. |
| **Graphify** | ✅ Zorunlu geliştirme aracı ([ADR-0009](adr/0009-graphify-development-knowledge-graph.md)) | Ürüne gömülmez; geliştirme sürecinin mimari haritasıdır. |

Ek Rust kütüphane adayları (her biri kullanıldığı fazda ADR/PR notu ile doğrulanır):

| Alan | Aday | Not |
|---|---|---|
| Win32 | `windows` (Microsoft resmi) | Pencere, süreç, IP Helper, Shell API. |
| Metrik | `sysinfo` | CPU/RAM/süreç/disk/ağ temel. Eksikler PDH ile. |
| PDH | `windows` crate `Win32::System::Performance` | GPU Engine, disk I/O, ağ arayüz sayaçları. |
| WMI | `wmi` | Donanım envanteri (düşük frekans, asla sıcak yolda). |
| NVIDIA | `nvml-wrapper` | İsteğe bağlı; NVML DLL yoksa `UNAVAILABLE`. |
| Docker | `bollard` | Named pipe `//./pipe/docker_engine`. |
| Git | Dosya okuma + Git for Windows `git.exe` (yalnız `s-security::git`, ADR-0014 rev. 2) | Salt okunur; dal/HEAD/uzak depolar dosyadan; sayılar sabit argümanlı `git.exe` ile ve yalnız `vet_repo` yapılandırma kapısından geçen depoda (filtre/fsmonitor/include/… → Restricted, git çalışmaz). PATH'ten git alınmaz; `gix` kullanılmaz. |
| Dosya izleme | `notify` | Otomasyon ve Knowledge. |
| Gizli bilgi | `keyring` | Windows Credential Manager. |
| Async | `tokio` | Tauri ile uyumlu. |
| Log | `tracing` + redaksiyon katmanı | Hassas alan filtreleme. |
| Tip köprüsü | `specta` + `tauri-specta` | Rust → TS bindings üretimi. |

## 3. Süreç ve iş parçacığı modeli

- **UI thread (WebView)**: yalnızca render ve etkileşim. Ağır hesap yok; büyük listeler sanallaştırılır.
- **Tauri ana thread**: pencere olayları. Uzun iş **asla** burada çalışmaz.
- **Tokio runtime**: IPC komutları async; I/O ağırlıklı işler (tarama, indeksleme, hash) `spawn_blocking` veya ayrılmış iş kuyruklarında.
- **Job sistemi** (`s-core::jobs`): uzun işler (tarama, indeksleme, workspace açma, otomasyon) `JobId` döner; ilerleme `Channel` üzerinden akar; `cancel(JobId)` ve `pause/resume` desteklenir; her iş bir kaynak bütçesi (thread sayısı, I/O önceliği) taşır.
- **Örnekleyiciler**: System engine tek bir zamanlayıcıyla çalışır; abone yoksa durur (bkz. §6).

## 4. Pencereler

| Pencere | Oluşturma | Not |
|---|---|---|
| `main` | Başlangıçta (veya tepsiden) | Kapatıldığında arka plan modunda WebView **yok edilir** (bellek için), Rust çekirdeği tepside kalır. |
| `command` | İlk global kısayolda lazy, sonra gizli tutulur | Hızlı açılış için önceden ısıtma ayarlanabilir (bellek ↔ gecikme ödünleşimi ölçülecek). |
| `island` | Kullanıcı etkinleştirirse; ana pencereden bağımsız yaşar | Frameless, şeffaf, görev çubuğunda yok, always-on-top (ayarlanabilir), etkinleştirmeden gösterilir. idle/compact/expanded; tam ekranda gizlenir. Ayrı en küçük capability seti (ADR-0011). |

Her pencerenin **ayrı capability dosyası** vardır; island ve command yalnızca ihtiyaç duydukları komutlara erişir.

## 5. Veri akışı ve doğruluk

1. Engine bir kaynaktan okur → `Availability<T>` + `Provenance { source, sampled_at, method }` üretir.
2. IPC kabuğu sonucu serileştirir; frontend tipleri otomatik üretilmiştir.
3. Frontend **hiçbir değeri tahmin etmez veya doldurmaz**; `Unknown/Unavailable` durumları tasarım sisteminde birinci sınıf bileşenlerle gösterilir.

`Availability<T>` (bkz. [DATA_MODEL](DATA_MODEL.md) §2):
`Available(T)` · `Stale(T, age)` · `Unknown(reason)` · `Unavailable(reason)` · `PermissionRequired(permission)`.

## 6. Adaptif örnekleme

| Durum | System örnekleme | Diğer |
|---|---|---|
| System ekranı görünür | 1 sn (CPU/RAM/ağ), 2 sn (GPU/disk) | — |
| Home görünür | 5 sn, yalnızca eşik izlenen metrikler | — |
| Island açık | 5 sn, yalnız uyarı metrikleri | — |
| Arka plan (tepsi) | Yalnızca otomasyon eşikleri varsa 10–30 sn; yoksa **durur** | İndeksleme duraklatılabilir |
| Pil (şarjda değil) | Aralıklar ×2; 3D kapalı; indeksleme durur (ayar) | — |
| Oyun / tam ekran | Arka plan işleri durur; island gizlenir | — |

Örnekleyici **abone sayısına** göre çalışır: hiçbir görünüm/otomasyon bir metriğe abone değilse o metrik örneklenmez.

## 7. Depo yapısı (hedef)

Gereksiz karmaşıklıktan kaçınmak için klasörler **ilgili faz geldiğinde** oluşturulur.

```
S/
├─ apps/desktop/              # Phase 02 — Tauri uygulaması
│  ├─ src/                    # React
│  │  ├─ app/                 # kabuk, router, dock, providers
│  │  ├─ design-system/       # token'lar, primitifler (Phase 01→02)
│  │  ├─ modules/<yüzey>/     # home, projects, system, ...
│  │  ├─ ipc/                 # tauri-specta ÜRETİLMİŞ bindings (elle düzenlenmez)
│  │  └─ i18n/                # tr, en
│  └─ src-tauri/
│     ├─ src/                 # IPC kabuğu: komut kaydı, state, pencereler
│     ├─ capabilities/        # pencere başına izinler
│     └─ tauri.conf.json
├─ crates/                    # Engine'ler (fazlarına göre eklenir)
├─ design/                    # tasarım kaynakları, referans panoları
├─ docs/                      # bu belgeler + adr/ + reports/
├─ spikes/                    # izole teknik denemeler (ürün kodu değildir)
├─ Cargo.toml                 # Cargo workspace (Phase 02)
└─ package.json / pnpm-workspace.yaml (Phase 02)
```

## 8. Yapılandırma ve yerel veri konumları

| Veri | Konum |
|---|---|
| Veritabanı | `%APPDATA%\S\s.db` (Tauri `app_data_dir`) |
| Loglar | `%LOCALAPPDATA%\S\logs\` (döner, redakte) |
| Önbellek (küçük resimler, indeks parçaları) | `%LOCALAPPDATA%\S\cache\` |
| Gizli bilgiler | Windows Credential Manager (`S/<provider>`) |
| Karantina (temizlikte geri alınabilir taşıma) | Varsayılan: Geri Dönüşüm Kutusu; alternatif `%LOCALAPPDATA%\S\quarantine\` |

## 9. Hata ve dayanıklılık

- Engine hataları `SError { code, message_key, details(redacted), retryable }` olarak döner; panik yakalanır ve modül `Degraded` durumuna geçer.
- Bir engine başlatılamazsa ilgili yüzey açıklayıcı durum gösterir; uygulama çalışmaya devam eder.
- Veritabanı migration'ı başarısız olursa uygulama salt okunur güvenli moda geçer ve yedekten geri dönüş önerir.

## 10. Bilinen teknik belirsizlikler

[RISK_REGISTER](RISK_REGISTER.md) içinde takip edilir: WebView2 bellek tabanı, sıcaklık sensörleri, AMD GPU ayrıntıları, Playwright/WebDriver ile Tauri E2E, global kısayol çakışmaları, tam ekran algılama doğruluğu.

## 11. Phase 02 gerçekleşen yapı (2026-11-30)

```
S/
├─ Cargo.toml                    # workspace: crates/s-core, crates/s-persistence, apps/desktop/src-tauri
├─ crates/s-core                 # SError, Availability, tercih şeması doğrulaması (I/O yok)
├─ crates/s-persistence          # SQLite (rusqlite bundled), migration v1, tipli depolar
├─ apps/desktop/
│  ├─ src/                       # terfi ettirilmiş onaylı prototip (ADR-0012) + platform/ (kv, shell, runtime) + ipc/bindings.ts
│  ├─ src-tauri/                 # IPC kabuğu: commands, lifecycle, geometry, tray, keys, theme
│  └─ tests/                     # native QA (release S.exe + WebView2 CDP), performans, görsel regresyon
└─ design/experience/            # dondurulmuş referans prototip (silinmez)
```
- **Frontend:** React henüz yok (ADR-0012, önerildi): ekranlar `mount/update/destroy` sözleşmesiyle; React ilk canlı veri ekranında (Phase 03) ekran içinde devreye girer. Zustand/Tailwind/Motion kullanılmadı (gerek olmadı).
- **Pencereler:** yalnız `main` (özel başlık çubuğu, `decorations: false`, gölgeli). `command` ve `island` pencereleri Phase 13.
- **Kalıcılık:** `%APPDATA%\app.s.desktop\s.db` (§8'deki `%APPDATA%\S` yerine Tauri tanımlayıcısı `app.s.desktop`). Tablolar: `schema_migrations`, `app_meta`, `preferences` (tek doğrulanmış belge, şema 2), `window_state`, `local_state` (`user`/`demo` kapsamı).
- **Yaşam döngüsü:** kapat → "Sor / Tepside çalış / Çık" (varsayılan Sor); tepside ana WebView yok edilir; tek örnek; çıkışta geometri kaydı.
- **Island durum sınırı:** Focus oturumu zaman damgasıyla `local_state` (`user`) içinde; Phase 13'te Island penceresi aynı kaydı Rust olayıyla paylaşır (`NATIVE_HANDOFF.md` §5).

## 12. Phase 03 gerçekleşen yapı (2026-12-01)
```
crates/s-core        + metric.rs (Metric, MetricStatus, Unit, Source, Quality), prefs.system
crates/s-persistence + v2: metric_history (5 dk kovalar), audit_log
crates/s-security    command (SafeCommand) · policy · audit · redact                  [katman 2]
crates/s-system      model · calc · sampler · history · health · docker ·
                     win/{cpu,memory,gpu,nvml,disk,net,procs,services,ports,smbios,docker_pipe,wsl,pdh}   [katman 3]
apps/desktop/src-tauri            + system_cmd.rs (10 komut); yaşam döngüsü → Engine görünürlüğü
apps/desktop/src/system           telemetry (paylaşılan durum + abonelik), format, procs, merge, glance, atlasLive
apps/desktop/src/screens/system   React 19 canlı System ekranı (index, Hardware, Tables, Infra, ui)
```
- **Veri akışı:** collector → örnekleyici önbelleği (konu başına sıra no.) → abone başına yalnız değişen konular → `Channel<Frame>` → `telemetry.ts` paylaşılan `LiveState` → React görünümü / Home satırı / Command / Atlas canlı katmanı / Island uyarısı.
- **Görünürlük:** `lifecycle.rs` küçültme, geri yükleme, odak ve yok etme olaylarını `Engine::set_visibility`'e iletir. Küçültülmüşken UI aboneliklerine örnekleme ve gönderim yok; tepside WebView ile birlikte tüm UI abonelikleri düşer.
- **3D:** onaylı `three/hardware.ts` sahnesi değiştirilmeden React içinde zorunlu (imperative) bir adaptörle kullanılır; canlı değerler yalnız HTML etiket metnini ve veri sayfasını günceller.
- **Ayrıntı:** ADR-0013, `SYSTEM_DATA_SOURCES.md`.

## 13. Phase 18 gerçekleşen yapı (2026-12-07, ADR-0028)
- `crates/s-intelligence` (katman 4): `model` (tipler, sınırlar), `guard` (hassas veri, talimat benzeri metin, katlama, kimlik biçimleri), `engine` (ayarlar, profil, hafıza CRUD, geçmiş, hedefler, kapatmalar, gizlilik, iki adımlı temizleme, dışa aktarma), `derive` (devam, analitik, öneriler, otomasyon önerileri, opt-in hafıza önerileri, özet, bağlam, recall), `source` (`IntelSource` trait'i).
- Kabuk: `intel_cmd.rs` (`ShellIntelSource` — Projects, Activity/Focus, Orchestrator, Automation, Workspaces, System uyarıları, Knowledge referans durumu; hepsi mevcut salt okunur API'ler) + 27 komut; `intel_assistant.rs` (Assistant köprüsü).
- `s-assistant`: `intent/personal.rs` (TR/EN kişisel komutlar, diğer niyetlerden önce), 6 yeni araç (model çağıramaz), kişisel komutlar için gönderimde yerel sağlayıcı.
- Ön yüz: `screens/intelligence-live.ts` (9 görünüm, yalnız masaüstü), `screens/home-intel.ts` (Home kartları, tembel), `core/i18n-int.ts`, `styles/intelligence.css`.
- Şema v12 (`s-persistence`): `intel_memories`, `intel_history`, `intel_goals`, `intel_dismissals`, `intel_settings`.

## 14. Phase 19 gerçekleşen yapı (2026-12-07, ADR-0029)
- **Saf kurallar:** `s-intelligence::unified`: aktif proje, akış, onay sıralaması, gizlilik, `valid_href`, kişisel arama.
- **Kabuk:** `unified_cmd.rs` bu kurallara yalnız mevcut motorların salt okunur API'lerini bağlar. Yeni crate, toplayıcı veya şema yoktur; yalnız `unified.activity_seen` meta anahtarı eklendi.
- **Ön yüz:** tek bağlam deposu `core/context.ts` (olaylarla debounce, görünmezken iş yok). Yeni ekran `screens/center.ts` (`#/center/{activity|approvals|privacy|plans}`), proje devam kartı `ProjectResume.tsx` ve sesli giriş bileşeni `components/voice-entry.ts`.
- **Island:** Assistant oturumu Hub belleğinde tutulur. "Kişisel" sekmesi yalnız sayıları gösterir.
- **Atlas:** `Layer::Personal`.

## 15. Phase 21 gerçekleşen yapı (2026-12-08, ADR-0030, ADR-0031)
- **`s-backup`:** kap, şifreleme, motor, günlük, zamanlama, saklama. SQL `s-persistence::backup` içindedir. Durum `<veri>/backup/` altında, veritabanının dışındadır; şema v12 değişmedi.
- **Açılış sırası:** `s_backup::boot()` → `Db::open` → motorlar. Onaylanmış geri yükleme yalnız burada uygulanır.
- **`s-modules`:** saf modül kaydı. Kabuktaki `modules_cmd.rs` yerleşik 19 modülü tanımlar ve IPC girişinde kapalı modülün komutlarını reddeder.
- **Zamanlayıcı:** yeni iş parçacığı yok; Automation koordinatörü bir ek zamanlayıcıya hizmet eder (`set_timer`, `wake`).
- **Ön yüz:** `screens/backup.ts`, `screens/settings-modules.ts` (tembel parçalar), `core/backup.ts`, `core/modules.ts`.

## 16. Phase 22 gerçekleşen yapı (2026-12-08, ADR-0032, ADR-0033)
- **`s-terminal`, `s-developer`:** `docs/DEVELOPER_HUB_ARCHITECTURE.md`. Şema v12 değişmedi; kayıtlar `app_meta` içindedir.
- **Pencere:** `terminal` ilk kullanımda oluşturulur, kapanınca yok edilir; ayrı `terminal.html` sayfası ve `capabilities/terminal.json`.
- **Çıkış sırası:** çalışan iş varsa soru → profiller ve konsollar kapatılır → diğer motorlar.
- **Ön yüz:** `screens/developer/` (tembel parça), `src/terminal/`, `core/developer.ts`.
