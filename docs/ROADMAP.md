# S — Yol Haritası

Kural: **Her faz kullanıcı onayıyla başlar ve bir faz raporuyla (`docs/reports/PHASE_NN_REPORT.md`) kapanır.** Alt fazlar (a/b/c) ayrı ayrı doğrulanabilir küçük teslimatlardır. Her faz sonunda Graphify grafiği güncellenir.

Her fazın ortak kabul kriterleri (aşağıda tekrar edilmez):
- Testler çalıştırıldı ve sonuçları raporlandı (NOT_RUN/BLOCKED dürüstçe).
- Yeni IPC komutları [IPC_CONTRACTS](IPC_CONTRACTS.md) ile uyumlu; güvenlik kontrol listesi ([SECURITY_MODEL](SECURITY_MODEL.md) §12) tamam.
- Performans etkisi ölçüldü.
- Belgeler ve CLAUDE.md güncel; Graphify güncel.

---

## Phase 00 — Product Foundation & Architecture
- **Amaç:** Ürün, mimari, güvenlik, tasarım temelleri ve geliştirme ortamı.
- **Teslimatlar:** `docs/` belgeleri, ADR'ler, .gitignore/.graphifyignore, Tauri smoke test, Graphify grafiği, faz raporu.
- **Phase 00A (kapanış doğrulaması):** native derleme, Rust testleri, pencere + IPC testi, smoke taban ölçümleri, tasarım kararlarının belgelere işlenmesi, makineye özel ayarların taşınması, Graphify incremental güncellemesi.
- **Durum:** **ACCEPTED / CLOSED** (2026-11-29). Bkz. [PHASE_00_REPORT](reports/PHASE_00_REPORT.md).

## Phase 01 — Brand Identity & Design System
- **Amaç:** S'nin özgün görsel kimliği ve uygulanabilir tasarım sistemi.
- **Phase 01A — Brand Identity & Design Foundation (ACCEPTED / CLOSED; resmi logo A):** üç logo konsepti (A/B/C, 18 SVG), semantik token sistemi (JSON → CSS + kontrast raporu, 52/52 AA), tipografi (Inter / Space Grotesk / JetBrains Mono, OFL, paketli), 22 özgün çekirdek ikon, mekânsal temel ve hareket token'ları, Brand Review Studio + otomatik görsel QA. Bkz. [PHASE_01A_REPORT](reports/PHASE_01A_REPORT.md).
- **Phase 01B.1 — Core Spatial Experience — ACCEPTED / CLOSED (2026-11-29, 9/9 manuel görsel onay):** Logo A final varlıkları + ICO seti; `design/experience/` etkileşimli prototip (Home 5 durum, Projects galerisi, Project Details, Workspaces + Development 3D sahnesi, S Dock, S Command, S Island, TR/EN, açık/koyu, reduced motion). Bkz. [PHASE_01B_1_REPORT](reports/PHASE_01B_1_REPORT.md).
- **Phase 01B.2 — Intelligence Experience — ACCEPTED / CLOSED (2026-11-30, kullanıcı tasarım onayı):** System (Hardware Laboratory, 3D donanım sahnesi), Storage (File Universe: treemap, sunburst), AI Center (Intelligence Office, 3D ofis), Knowledge (bilgi grafiği), System Atlas (operasyonel ekosistem haritası); ortak tip güvenli fixture katmanı. Bkz. [PHASE_01B_2_REPORT](reports/PHASE_01B_2_REPORT.md).
- **Phase 01B.3 — Productivity Experience — READY FOR REVIEW (2026-11-30, manuel görsel onay bekliyor):** Automations (node tabanlı Automation Studio), Timeline (Digital History), Focus (Deep Work Space, ortak oturum durumu: Home + Island + Timeline), Assistant (deterministik demo, onaylı eylem planları), Settings (sürümlü, doğrulanan kalıcı tercihler). Bkz. [PHASE_01B_3_REPORT](reports/PHASE_01B_3_REPORT.md).
- **Phase 01C/D — Design Consolidation, Visual Quality & Native Handoff (aktif, 2026-11-30):** eski 01C (Interactive Design System) ve 01D (Visual QA) birleşti. Yeni modül yok; onaylı ekranlar korunur. Teslimatlar: bileşen/etkileşim envanteri (`DESIGN_SYSTEM.md` §11), erişilebilirlik denetimi (OTO + SİM; ekran okuyucu manuel), **gerçek GPU** performans ölçümü (`tests/perf-gpu.mjs`), uçtan uca senaryolar A–H (`tests/qa-flows.mjs`), `docs/NATIVE_HANDOFF.md` (geçiş planı, adapter sözleşmeleri, S Island Phase 13 taslağı). Bkz. [PHASE_01CD_REPORT](reports/PHASE_01CD_REPORT.md).
- **Phase 01B — ilk öneri (referans):** seçilen logonun rafine edilmesi (dış hat sürümü, 16/24 px ipuçlu varyantlar, ICO/PNG üretimi), renk körlüğü simülasyonu, ikon setinin 40'a genişletilmesi, Home/System/Command statik kompozisyonları, React tasarım sistemi primitiflerine hazırlık.
- **İlk plan (referans):** 01a sembol keşfi · 01b renk/tipografi · 01c token'lar · 01d çekirdek ikonlar · 01e statik kompozisyonlar.
- **Bağımlılık:** Phase 00. (Native derleme gerektirmez.)
- **Teslimatlar:** `design/brand/` (SVG sembol, kullanım kuralları), `design/tokens/tokens.json`, güncellenmiş `DESIGN_SYSTEM.md`, taslak görseller.
- **Testler:** Kontrast otomatik kontrolü (betik), 16/24/32 px sembol okunurluk kontrolü.
- **Kabul:** Sembol ve token'lar kullanıcı tarafından onaylanmış; tüm metin/zemin çiftleri AA.
- **Riskler:** Benzer marka çakışması; Türkçe glif eksikleri.
- **Manuel QA:** Sembolü tepsi/görev çubuğu boyutunda gözle kontrol; açık/koyu tema yan yana.

## Phase 02 — Desktop Shell & Navigation
- **Durum:** **ACCEPTED / CLOSED** (kullanıcı onayı 2026-12-01) — `docs/reports/PHASE_02_REPORT.md`. Sapmalar: React ADR-0012 ile Phase 03'e (kabul edildi); `s-security`, İzin Merkezi, Audit Log, Onboarding ve CI ilgili ilk kullanıcılarına ertelendi (rapor §16).
- **Amaç:** Gerçek uygulama kabuğu ve güvenlik altyapısı.
- **Alt fazlar:** 02a Monorepo iskeleti (pnpm + Cargo workspace), `s-core`, `s-persistence`, `s-security` · 02b Tauri kabuğu, pencere/tepsi/arka plan modu, tipli IPC (tauri-specta) · 02c Tasarım sistemi primitifleri (React) + Dock + boş odalar (gerçek "henüz yok" durumları) · 02d Ayarlar, İzin Merkezi, Audit Log, Onboarding, i18n · 02e CI, ölçüm betiği, E2E altyapı spike'ı.
- **Bağımlılık:** 01. (R-01 Smart App Control engeli Phase 00A'da kapandı; native derleme doğrulandı.)
- **Testler:** ScopedPath proptest, onay jetonu testleri, Vitest bileşen testleri, Playwright klavye akışları, ilk performans ölçümü (PB-01/03/05/06).
- **Kabul:** Uygulama release modunda açılıyor; tepsiye iniyor ve WebView yok ediliyor; dil/tema değişimi; izin ekleme/iptal audit'e düşüyor.
- **Ek kabul kriterleri (Phase 01C/D önerisi, `NATIVE_HANDOFF.md` §7):** Home ve Settings React'te prototip görüntüleriyle eşleşiyor (iki tema × iki dil); tercihler SQLite'ta ve bozuk/eski kayıt testleri Rust'ta geçiyor; `packages/core` birim testleri (Focus zaman damgası, aralık birleşimi, otomasyon döngü/geçersiz bağlantı, tercih doğrulama); dialog odak tuzağı + geri yükleme, Dock roving tabindex, Command klavye akışı Playwright'ta; boşta CPU/bellek **native** olarak ölçülmüş (150–200 MB hedefi yalnız native ölçümle değerlendirilir).
- **Önerilen sıra:** 02a monorepo + `packages/core` (prototip saf modülleri) → 02b Tauri kabuğu + tipli IPC + `PreferencesProvider` → 02c `packages/ui` primitifleri (tek Segmented, tek DetailPanel) + Dock + Command + boş odalar → 02d Ayarlar/İzin/Audit/i18n → 02e CI + Playwright + ölçüm.
- **Riskler:** R-02, R-13, U-01, U-02.
- **Manuel QA:** Pencere kapat/tepsi/geri aç; %150 ölçek; klavye ile tüm odalar.

## Phase 03 — Native System Engine
- **Durum:** **ACCEPTED / CLOSED** (kullanıcı onayı 2026-12-01) — `docs/reports/PHASE_03_REPORT.md`. Kullanıcı kapsamı (Phase 03 talimatı) bu bölümün önceki taslağını daraltır: **03d süreç sonlandırma bu fazda yapılmaz** (tüm sistem erişimi salt okunur; süreç sonlandırma ileri bir faza ve ADR-0006 akışına kaldı). Batarya/güç modu kapsam dışı. Talimattaki sıra: A Telemetry Foundation · B Hardware · C Processes/Services/Ports/Docker/WSL · D React System + canlı UI · E Health & History · F güvenlik/performans/teslim.
- **Alt fazlar:** 03a CPU/RAM/disk/ağ + adaptif örnekleyici · 03b GPU (PDH + NVML), batarya, güç modu · 03c Süreçler, servisler, portlar · 03d Süreç sonlandırma (onaylı, korumalı) · 03e Docker + WSL · 03f System UI (laboratuvar + liste) ve geçmiş.
- **Bağımlılık:** 02.
- **Testler:** Fake sağlayıcılarla birim; `--ignored` gerçek donanım testleri; korumalı süreç negatif testleri; PB-13 ölçümü.
- **Kabul:** Her metrik `Availability` + kaynak gösteriyor; sıcaklık doğru şekilde `Unavailable`; abone yokken örnekleme duruyor (ölçülerek).
- **Riskler:** R-03, R-04, R-21.
- **Manuel QA:** Görev Yöneticisi ile değer karşılaştırması (±%5), Docker kapalı/açık senaryosu.

## Phase 04 — Projects Engine
- **Alt fazlar:** 04a Kök izni + keşif + teknoloji tespiti · 04b Git (dosya okuma + vetted `git.exe`, ADR-0014 rev. 2) · 04c Faz/not/görev · 04d Proje-port eşleşmesi, IDE/terminal açma (SafeCommand) · 04e Projects UI (kütüphane + detay) ve Home'a son projeler.
- **Bağımlılık:** 02, 03 (port eşleme için 03c).
- **Testler:** Fikstür repo'larla git ayrıştırma; manifest tespit tabloları; SafeCommand negatif testleri.
- **Kabul:** `C:\Proje` gibi bir kökte projeler doğru bulunuyor; proje klasörlerine yazılmıyor (doğrulanmış).
- **Manuel QA:** Kendi projelerinizde teknoloji/branch doğruluğu.

## Phase 05 — Workspaces & Native Window Management
- **Alt fazlar:** 05a Workspace modeli + editör · 05b Kontrollü başlatma planı + ilerleme · 05c Pencere düzeni yakalama/geri yükleme · 05d Nazik kapatma.
- **Bağımlılık:** 04.
- **Testler:** Başlatma planı birim testleri; çoklu monitör topoloji değişimi; UIPI senaryosu.
- **Kabul:** Hiçbir akış zorla süreç sonlandırmıyor; taşınamayan pencereler raporlanıyor.
- **Riskler:** R-09.

## Phase 06 — Storage Intelligence
- **Alt fazlar:** 06a Tarayıcı (iptal/duraklat, reparse politikası) · 06b Treemap/sunburst/liste · 06c Büyük + yinelenen dosyalar · 06d Geliştirme önbellek dedektörleri + Docker depolama · 06e Temizlik planı, Geri Dönüşüm Kutusu, geri alma.
- **Bağımlılık:** 02, 04.
- **Testler:** Junction döngü testleri, TOCTOU testi, büyük sentetik ağaç performansı (PB-14).
- **Kabul:** Onaysız silme yolu yok; kalıcı silme ayrı onay; iptal ≤ 500 ms.
- **Riskler:** R-10, R-11, U-04.

## Phase 07 — AI Center
- **Alt fazlar:** 07a Sağlayıcı kaydı + yetenek matrisi + Credential Manager · 07b Prompt kütüphanesi + handoff · 07c CLI oturum okuyucuları (izinli, spike ile) · 07d Resmi kullanım/maliyet API'leri (admin anahtarı varsa).
- **Bağımlılık:** 02, 04.
- **Kabul:** Her alan ya gerçek kaynaklı ya `UNAVAILABLE`; anahtarlar asla SQLite/log'da değil (test).
- **Riskler:** R-05, R-06.

## Phase 08 — Knowledge Engine
- **Alt fazlar:** 08a Kaynak izinleri + kuyruk + MD/kod/metin · 08b PDF/DOCX/PPTX çıkarma · 08c FTS5 arama + UI · 08d İlişki grafiği · 08e (isteğe bağlı) yerel embedding.
- **Bağımlılık:** 02, 04.
- **Testler:** Türkçe normalizasyonlu arama, hassas dosya hariç tutma, indeks duraklatma.
- **Riskler:** R-17, U-05, U-06.

## Phase 09 — Automation Engine
- **Alt fazlar:** 09a Akış modeli + eylem kataloğu + risk birleşimi · 09b Tetikleyiciler (manuel, zaman, dosya, eşik, olay) · 09c Dry-run + yürütme + geçmiş + geri alma · 09d React Flow editörü.
- **Bağımlılık:** 03–06.
- **Kabul:** PRIVILEGED eylem otomasyona eklenemiyor; CONFIRMATION_REQUIRED eylemler onaysız çalışmıyor.

## Phase 10 — Timeline & Focus
- **Alt fazlar:** 10a Odak zamanlayıcı + hedefler + molalar · 10b Opt-in ön plan takibi · 10c Proje aktivitesi · 10d Raporlar + gizlilik paneli (görüntüle/dışa aktar/sil) · 10e Home kişiselleştirme.
- **Bağımlılık:** 02, 04, 05.
- **Kabul:** Takip kapalıyken hiçbir veri yazılmıyor (test); silme fiziksel.

## Phase 11 — S Assistant
- **Alt fazlar:** 11a Sağlayıcıdan bağımsız LLM adapter'ı · 11b Tool registry (engine'lerin RO araçları) · 11c Plan/önizleme/onay akışı · 11d Bağlam gönderim izinleri + prompt injection testleri.
- **Bağımlılık:** 07 ve araç sağlayan engine'ler.
- **Kabul:** Model PRIVILEGED/FORBIDDEN araç göremiyor; enjekte içerik testi onaysız eylem üretemiyor.
- **Riskler:** R-12.

## Phase 12 — System Atlas & 3D Experiences
- **Alt fazlar:** 12a Atlas 2D + ağaç alternatifi · 12b R3F altyapısı (lazy, demand, görünmezken unmount) · 12c 3D Atlas · 12d 3D Workspace ve AI ofisi (isteğe bağlı).
- **Bağımlılık:** 03–07.
- **Testler:** PB-11 (60 FPS, görünmezken 0 frame), bellek ölçümü.
- **Riskler:** R-14.

## Phase 13 — S Command, S Island & Desktop Integration
- **Alt fazlar:** 13a Global kısayol + çakışma yönetimi · 13b Command palette (arama sağlayıcıları) · 13c S Island native penceresi (ADR-0011: bağımsız frameless pencere, idle/compact/expanded, tıklama geçirgenliği, çoklu monitör ve DPI, tam ekran gizleme, medya bilgisi; spike: geçirgenlik, Win10/11 şeffaflık, tam ekran algılama, boş bellek) · 13d Autostart, bildirimler.
- **Bağımlılık:** 02–10.
- **Testler:** PB-07; çakışma senaryoları; tam ekran oyun testi.
- **Riskler:** R-07, R-08, U-03.

- **Gerçekleşen (2026-12-05, ADR-0023):** `s-island` + `s-desk`; native Island (kompakt/önizleme/açık/bildirim/bastırılmış), isteğe bağlı Dock, genel kısayollar (`RegisterHotKey`, çakışma durumu), çoklu monitör/DPI, monitör başına tam ekran bastırması, GSMTC medya, Core Audio ses, pil, isteğe bağlı loopback görselleştirici, Island içi bildirimler, onaylı HKCU başlangıç, Asistandan onaylı uygulama/medya/ses kontrolü. Rapor: `docs/reports/PHASE_13_REPORT.md`.

## Yol haritası revizyonu (2026-12-05, kullanıcı kararı)
Kullanıcı, nihai ürün tamamlama ve stable sürümden **önce** planlanan bütün gelişmiş özelliklerin geliştirilmesini istedi. Yeni sıralama:

| Faz | Ad | Durum |
|---|---|---|
| 14 | Windows Control Engine | ACCEPTED / CLOSED (2026-12-06) — `v0.9.0-beta.2` |
| 15 | AI Task Orchestration | Devam ediyor |
| 16 | S Voice Intelligence | Planlandı |
| 17 | Remote Command Center | Planlandı |
| 18 | Personal Intelligence Pro | Planlandı |
| 19 | Unified Experience & Integration | Planlandı |
| 20 | Final Product Quality, Security, Performance & Stable Release | Planlandı (eski Phase 14 kapsamı) |

**Ürün hedefi:** S yalnız kişisel yönetim paneli değil; Windows kontrolleri, yapay zekâ koordinasyonu, sesli asistan, uzaktan telefon erişimi, kişisel bilgi yönetimi ve güvenli otomasyonları tek merkezde birleştiren bir Personal Command Center olmalıdır.

**Değişmeyen kurallar (bütün yeni fazlar):**
- Local-first; uydurma veri yok; serbest shell yok; frontend güvenilmez.
- Yıkıcı/riskli işlemler iki adımlı ve kullanıcı onaylı; yönetici yetkisi ancak ADR ile.
- Gizlilik varsayılan kapalı paylaşım; gizli bilgi yalnız Credential Manager.
- Risk odaklı minimum test politikası (CLAUDE.md); her faz kendi ADR'si, tehdit modeli notu ve faz raporuyla kapanır.
- Her fazın ayrıntılı geliştirme promptu kullanıcı tarafından sırayla verilir; kapsam o promptla kesinleşir. Kullanıcı onayı olmadan bir sonraki faza geçilmez.

**Kalite erteleme kuralı:** Phase 20 genel optimizasyon ve dağıtım fazıdır, ama **kritik güvenlik sorunları, veri bütünlüğü hataları ve geliştirmeyi engelleyen performans sorunları Phase 20'ye ertelenmez** — bulunduğu fazda düzeltilir. Her faz kendi kalite ve güvenlik kontrollerini (fmt/clippy/test, ilgili native QA, güvenlik kontrol listesi, ölçülmüş performans etkisi) geçmeden kapanmaz. Phase 20'ye yalnız engelleyici olmayan iyileştirmeler (ör. ATL-07, ISL-10) taşınır.

**Sürümler:**
- `v0.9.0-beta.1`: yalnız kaynak kod pre-release; Phase 12 + 13 birlikte kabul edildikten sonra, kullanıcı onayıyla (plan korunuyor).
- Phase 14–19 arasında kaynak kodlu pre-release'ler yalnız kullanıcı onayıyla.
- **`v1.0.0` stable yalnız Phase 20'de** — öncesinde oluşturulmaz. İmzasız EXE/installer yayınlanmaz.

**Eski atıflar:** Phase 13 öncesi belgelerde "Phase 14" olarak geçen paketleme (MSI/NSIS), imzalı güncelleme, kod imzalama, SBOM, düşük profil cihaz ölçümü, tam performans bütçesi ve güvenlik denetimi artık **Phase 20** kapsamındadır. Kabul edilmiş ADR'lerin (ADR-0002, ADR-0006) metni değiştirilmez; oradaki "PRIVILEGED yardımcı (Phase 14 kararı)" ifadesi şöyle okunur: Windows Control Engine (Phase 14) yönetici yetkisi gerektiren bir işlem önerirse karar o fazın ADR'sinde verilir; aksi hâlde Phase 20.

## Phase 14 — Windows Control Engine
- **Gerçekleşen (2026-12-06, ADR-0024 kabul edildi, ACCEPTED / CLOSED — kullanıcı onayı 2026-12-06; `v0.9.0-beta.2` kaynak pre-release):** `s-control` (yetenek kaydı, tipli eylemler, arka uç risk, plana bağlı tek kullanımlık onay, eski hedef reddi), ses karıştırıcısı (`s-desk`), ekran/parlaklık, ağ/radyolar, aygıtlar, güç, uygulama/pencere, güvenli dosya işlemleri, pano parçaları, hızlı yakalama, Ayarlar bağlantıları, Control Center, Akıllı Profiller, Island hızlı kartları, Asistan (10 araç + TR/EN niyetler), Otomasyon (`desktopEvent` + 4 eylem), Atlas/Timeline/Command/Home. Rapor: `docs/reports/PHASE_14_REPORT.md`.
- **Amaç:** Windows ayarlarının ve masaüstü kontrollerinin S'den tipli, doğrulanmış ve onaylı kontrolü (ör. ses ve çıkış aygıtı, parlaklık, ekran, güç planı, ağ bağdaştırıcıları, varsayılan uygulamalar gibi — kesin liste fazın promptunda).
- **Sınırlar:** Belgelenmiş API'ler; serbest shell / betik yok; yıkıcı veya sistem geneli işlem plan → onay → yürütme; yönetici yetkisi gerekirse ayrı ADR. Phase 13'teki `s-desk` hizmetleri temel alınır.
- **Bağımlılık:** 03, 05, 11, 13.

## Phase 15 — AI Task Orchestration
- **Amaç:** AI araçlarına (Claude, Codex vb.) kullanıcı onayıyla görev devri, çoklu ajan izleme, el değiştirme ve sonuç toplama.
- **Sınırlar:** Otomatik istem gönderimi varsayılan kapalı; her gönderim önizleme + onay; resmî arayüzler (hook/CLI) dışında araç sürecine müdahale yok.
- **Bağımlılık:** 07, 09, 11.
- **Durum (2026-12-06):** **ACCEPTED / CLOSED** (ADR-0025 kabul edildi; `docs/reports/PHASE_15_REPORT.md`; `v0.9.0-beta.3`).

## Phase 16 — S Voice Intelligence
- **Amaç:** İsteğe bağlı, yerel öncelikli sesli komut ve yanıt.
- **Sınırlar:** Mikrofon yalnız açık kullanıcı eylemi/onayıyla; kayıt, saklama ve dış gönderim politikası ayrı ADR'de; varsayılan kapalı.
- **Bağımlılık:** 11, 13.
- **Durum (2026-12-07):** **ACCEPTED / CLOSED** (mevcut kapsamıyla; ADR-0026 kabul edildi; `docs/reports/PHASE_16_REPORT.md`; `v0.9.0-beta.4`). Gerçek mikrofon/model/hoparlör MANUAL (VOI-01…13).
- **Revizyon listesi (Phase 20A/20C):** anlık transkripsiyon (VOI-05), ducking (VOI-08), bulut ses sağlayıcıları (VOI-09), Home/Automation/AI Center ses entegrasyonları (VOI-10), tam ekranda mikrofon göstergesi (VOI-12).

## Phase 17 — Remote Command Center
- **Amaç:** Telefondan/uzak cihazdan S'ye güvenli, eşleştirmeli erişim.
- **Sınırlar:** Varsayılan kapalı; uçtan uca kimlik doğrulama ve şifreleme; riskli eylemler yine onaylı; açık ağ dinleyicisi tehdit modeliyle.
- **Bağımlılık:** 11, 14.
- **Durum (2026-12-07):** **IMPLEMENTED — VERIFICATION DEFERRED / NOT CLOSED** (kullanıcı kararı). Kod korunur; dinleyici varsayılan kapalı, dış erişim fail-closed; `v0.9.0-beta.5` yok. Doğrulama Phase 20'ye ertelendi: REM-01…12 (`QA_OPEN_ITEMS.md`).

## Phase 18 — Personal Intelligence Pro
- **Amaç:** Kişisel bilgi, alışkanlık ve proje zekâsının derinleştirilmesi.
- **Sınırlar:** Gizlilik, saklama ve silme denetimleri öncelikli; dış sağlayıcıya paylaşım varsayılan kapalı.
- **Bağımlılık:** 08, 10, 11, 12.
- **Durum (2026-12-07):** **ACCEPTED / CLOSED** (mevcut kapsamıyla). PI-02/04/05/09 Phase 19'da kanıtla kapandı.

## Phase 19 — Unified Experience & Integration
- **Amaç:** Bütün modüllerin tek ve tutarlı deneyimde birleştirilmesi: çapraz modül akışları, tutarlı gezinme/komutlar, Island–Assistant–Automation–Voice–Remote bütünlüğü.
- **Bağımlılık:** 14–18.
- **Durum (2026-12-07):** **READY FOR REVIEW** (ADR-0029 önerildi; `docs/reports/PHASE_19_REPORT.md`). Uzak erişim kapalı kaldı (Phase 17 doğrulanmadı). Açık: UNI-01…09.

## Phase 20 — Final Product Quality, Security, Performance & Stable Release
Revize edilmiş alt fazlar (2026-12-06). Her alt faz ayrı rapor ve kullanıcı onayıyla kapanır; **hiçbiri başlatılmadı**.

| Alt faz | Ad | Kapsam |
|---|---|---|
| **20A** | Detailed Product Inspection | Tüm ekran, akış ve modüllerin uçtan uca envanteri; açık QA maddelerinin (ATL, ISL, WC, ORC, VOI…) sınıflandırılması; tutarsızlık listesi. |
| **20B** | Visual & UX Revision | Tasarım manifestosuna göre görsel/UX düzeltmeleri; erişilebilirlik, reduced motion, i18n, çözünürlük × tema matrisi (yalnız değişen ekranlar). |
| **20C** | Functional Revision | İşlevsel hatalar, kenar durumları, kalıcılık/göç doğruluğu, kullanıcı tarafından bildirilen sorunlar. |
| **20D** | Performance Optimization | Performans bütçesinin tamamının ölçümü, düşük profil cihaz, başlangıç/boşta/bellek; engelleyici olmayan ertelenmiş maddeler (ATL-07, ISL-10). |
| **20E** | Comprehensive Security Review | Tehdit modeli gözden geçirmesi, bağımlılık ve tedarik zinciri denetimi, IPC/capability denetimi, sızma testleri, gizlilik incelemesi. |
| **20F** | Final User Acceptance | Kullanıcının bütün uygulama için manuel kabul testi; MANUAL maddelerin kapanışı veya bilinçli kabulü. |
| **20G** | Installer & Stable Release | MSI/NSIS, kod imzalama kararı, imzalı güncelleme, SBOM, kullanıcı dokümantasyonu, sürüm notları, `v1.0.0`. |

- **Kabul:** bütçe tablosundaki tüm satırlar ölçülmüş (PASS/FAIL gerekçeli). **`v1.0.0` stable yalnız 20G'de ve kullanıcının bütün uygulama için nihai onayıyla** oluşturulur.

---

## Yol haritası revizyonu 2 (2026-12-08, kullanıcı kararı)
Phase 20A kapsamlı tamamlama **PARTIAL** olarak durduruldu. Önce yeni ürün modülleri geliştirilir, sonra bütün açık işler tek seferde ele alınır. Eski 20B–20G alt fazlarının kapsamı Phase 33–37'ye taşındı. Yukarıda "Phase 20" ile ertelenen maddeler bu fazlarda okunur.

| Faz | Ad | Durum |
|---|---|---|
| 20A | Comprehensive Completion | **PARTIAL** (135 açık madde korunuyor) |
| 21 | S Backup & Extension Foundation | Teknik kapsam kabul edildi (2026-12-08); ürün incelemesi Phase 34 |
| 22 | S Developer Hub & Terminal | Teknik kapsam kabul edildi (2026-12-08); ürün incelemesi Phase 34 |
| 23 | S Vision | Teknik kapsam kabul edildi (2026-12-09) |
| 24 | S Browser | Teknik kapsam kabul edildi (2026-12-10) |
| 25 | S Web Intelligence | Teknik kapsam kabul edildi (2026-12-11) |
| 26 | S Session | Uygulandı; kullanıcı incelemesi bekliyor (2026-12-11) |
| 27 | S Note Studio | Planlandı |
| 28 | S Life | Planlandı |
| 29 | S Proactive | Planlandı |
| 30 | S Plugin Studio | Planlandı |
| 31 | S Avatar | Planlandı |
| 32 | S 3D World | Planlandı |
| 33 | Comprehensive Completion & Recovery | Planlandı |
| 34 | Detailed User Inspection | Planlandı |
| 35 | Visual & Functional Revision | Planlandı |
| 36 | Final Performance & Security Verification | Planlandı |
| 37 | Installer & Stable Release | Planlandı (`v1.0.0` yalnız burada) |

- Fazlar sırayla ve kullanıcının vereceği ayrıntılı promptla başlar. Onay olmadan sonraki faza geçilmez.
- **Phase 33** şunları yeniden ele alır: 135 açık madde, 19 "desteklenmiyor" maddesi ve Phase 21–32'den kalanlar (Phase 21 ile 144, Phase 22 ile toplam 156 açık). Durum kaynağı `docs/reviews/open-items.tsv`.
- Uzak dinleyicinin kilidi Phase 33 doğrulamasından önce kaldırılmaz.
- Phase 21–32 modülleri `docs/EXTENSION_FOUNDATION.md` sözleşmesini ve `docs/PERFORMANCE_BUDGET.md` §9 kurallarını uygular.
- Etkin olmayan gelecek özellikler: `docs/FUTURE_BACKLOG.md`.

## Phase 21 — S Backup & Extension Foundation
- **Amaç:** S verisinin güvenli yedeği ve geri yüklenmesi; Phase 22–32 modülleri için ortak kayıt, izin ve yaşam döngüsü.
- **ADR:** 0030 (yedek), 0031 (modüller), teknik kapsamıyla kabul edildi.
- **Durum (2026-12-08):** teknik kapsam kullanıcı tarafından kabul edildi, yalnız yerel commit; rapor `docs/reports/PHASE_21_REPORT.md`. Nihai ürün kabulü değildir. BKP-01…09 açık. Push ve sürüm yok.

## Phase 22 — S Developer Hub & Native Terminal
- **Amaç:** kayıtlı projelerin araç, Git, servis, test ve container durumunu tek yerde göstermek; gerçek bir Windows terminali.
- **ADR:** 0032 (terminal), 0033 (Geliştirici Merkezi), teknik kapsamıyla kabul edildi.
- **Durum (2026-12-08):** teknik kapsam kullanıcı tarafından kabul edildi, yalnız yerel commit; nihai ürün kabulü değildir. Push ve sürüm yok. Rapor `docs/reports/PHASE_22_REPORT.md`. Açık: TRM-01…05, DEV-01…07.

## Phase 23 — S Vision & Visual Intelligence
- **Amaç:** kullanıcının seçtiği tek görüntüyü (alan, ekran, pencere, dosya) yerelde incelemek, metnini bu bilgisayarda okumak, onaylı tek istekle bir modele sormak.
- **ADR:** 0034 (yakalama, görüntü, metin tanıma), 0035 (görüntülü model isteği), teknik kapsamıyla kabul edildi.
- **Durum (2026-12-09):** teknik kapsam kullanıcı tarafından kabul edildi, yalnız yerel commit; nihai ürün kabulü değildir. Push ve sürüm yok. Rapor `docs/reports/PHASE_23_REPORT.md`. Açık: VIS23-01…12.

## Phase 24 — S Browser (teknik kapsam ACCEPTED, 2026-12-10; yalnız yerel commit — `docs/reports/PHASE_24_REPORT.md`, ADR-0036)
- Düşük bellek: uyuyan sekmeler, bellek tasarrufu, sekmelerin tembel geri yüklenmesi, güvenli askıya alma (form, medya, indirme ve görüşme korunur).
- Sekme başına süreç ve bellek izleme.
- AI kenar paneli yalnız istenince yüklenir.
- Tarayıcı kapalıyken S'ye en az ek maliyet; tarayıcının yaşam döngüsü S'den ayrıdır.
- Chrome, Edge ve Firefox ile aynı koşullarda karşılaştırma: aynı sayfalar, aynı süre, aynı makine. Ölçülmeden üstünlük iddiası yok.
- Sandbox ve site yalıtımı bellek için kapatılmaz.

## Phase 25 — S Web Intelligence & Deep Research (teknik kapsam kabul edildi, 2026-12-11 — `docs/reports/PHASE_25_REPORT.md`, ADR-0037)
- **Amaç:** kullanıcının onayladığı, kaynaklı ve sınırlı internet, akademik ve teknik araştırma; koleksiyonlar ve kaynaklı rapor.
- **Yapı:** `crates/s-research` (katman 4), `research_cmd.rs`, Research Studio, şema v13, yedekte `research` kategorisi, Atlas araştırma katmanı.
- **İlkeler:**
  - Plan → plan özetine bağlı tek kullanımlık onay → sınırlı çalıştırma.
  - SSRF-güvenli fetcher: kendi DNS denetimi, sabit IP, rustls ile Windows sertifika doğrulaması.
  - Yalnız resmî sağlayıcı API'leri; Brave sonuçları yalnız bellekte.
  - Model sentezi Assistant'ın tek istek API'siyle yapılır ve atıflar arka uçta denetlenir.
  - Diğer modüller yalnız taslak veya bağlantı üretir.
- **Açık:** WI-01…20 (gerçek sağlayıcılar ve siteler MANUAL, PubMed ve Semantic Scholar yok, proxy yok).

## Phase 26 — S Session Studio & Workspace Continuity (teknik kapsam kabul edildi 2026-12-11, yalnız yerel commit — `docs/reports/PHASE_26_REPORT.md`, ADR-0038)
- **Amaç:** çalışma ortamını referans olarak kaydetmek ve kullanıcının onayladığı planla yeniden hazırlamak.
- **Yapı:** `crates/s-session` (katman 5), `session_cmd.rs`, Session Studio, şema v14, yedekte `sessions` kategorisi.
- **İlkeler:** oturum yetki vermez; tam plan onayı; servisler ayrı onaylı; komut ve AI görevi yinelenmez; hiçbir şey kapatılmaz; yarım kalan iş kendiliğinden sürmez.
- **Açık:** SES-01… (`docs/QA_OPEN_ITEMS.md`).
