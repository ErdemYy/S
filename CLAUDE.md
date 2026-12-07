# CLAUDE.md — S geliştirme kuralları

S: Windows 11 için local-first Personal Command Center. Tauri 2 (Rust) + React/TS. Modüler monolit. Bu dosya **bağlayıcıdır**; ayrıntılar `docs/` altında, buraya kopyalanmaz.

## Mevcut durum
- Phase 00 (+00A): **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-11-29).
- Phase 01A: **ACCEPTED / CLOSED**. **Resmi logo: A — Geometric Precision** (kesin; yeni logo alternatifi üretme, onaylı kimliği değiştirme). Varlıklar: `design/brand/final/`. B ve C yalnız arşiv (`design/brand/logos/`).
- Phase 01B.1: **ACCEPTED / CLOSED** (kullanıcı 9/9 manuel görsel QA onayı, 2026-11-29). Onaylı ekranlar (Home, Projects, Project Details, Workspaces, Dock, Command, Island, temalar) yeniden tasarlanmaz; 3D sahneler iki temada da koyu "fotoğraf stüdyosu".
- Phase 01B.2: **ACCEPTED / CLOSED** (kullanıcı manuel tasarım onayı, 2026-11-30). Onaylı ekranlar: System, Storage, AI Center, Knowledge, System Atlas. QA: 173/173 (01B.2) + 142/142 (01B.1).
- Phase 01B.3 — Productivity Experience: **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-11-30; QA 201/201). Onaylı ekranlar: Automations, Timeline, Focus, Assistant, Settings.
- Phase 01C/D — Design Consolidation & Native Handoff: **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-11-30; senaryolar 41/41). Ayrıntı: `docs/NATIVE_HANDOFF.md`.
- Phase 02 — Native Windows Desktop Application: **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-12-01; native QA 108/108 + 3 MANUAL). ADR-0012 **kabul edildi**. 14 onaylı ekran yeniden tasarlanmaz; `design/experience/` görsel referans + regresyon kaynağıdır, silinmez.
- Phase 03 — Native System Engine & Live Hardware Intelligence: **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-12-01; qa-system 79/79, qa-native 108/108). ADR-0013 **kabul edildi**: salt okunur süreç/servis/port okuyucuları şimdilik `s-system` içinde; Docker kaynak tüketimi metrikleri yok (DOCKER-01). Sistem erişimi salt okunur.
- Phase 03R — GitHub Public Launch & Open Source Foundation: **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-12-02). Depo https://github.com/ErdemYy/S (public, Apache-2.0), `v0.1.0-alpha.1` kaynak pre-release. Rapor: `docs/reports/PHASE_03R_REPORT.md`.
- Phase 03S — Security Hardening & CodeQL Triage: **ACCEPTED / CLOSED** (2026-12-02). CodeQL 0 açık uyarı (44 fixed, 13 gerekçeli dismiss); `v0.1.0-alpha.2` kaynak pre-release. Ön yüz çıktı kodlama kuralı: `docs/SECURITY_MODEL.md` §15. Rapor: `docs/reports/PHASE_03S_REPORT.md`.
- Phase 04 — Projects Engine & Project Intelligence: **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-12-02). ADR-0014 rev. 2 **kabul edildi** (Git: dosya okuma + `vet_repo` kapısından geçen sabit argümanlı `git.exe`; gix yok). Açık: PRJ-01/02 manuel, PRJ-03 büyük kök. Rapor: `docs/reports/PHASE_04_REPORT.md`.
- Phase 05 — Workspaces Engine & Native Window Management: **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-12-02). ADR-0015 **kabul edildi**. Açık: WS-01…06. Phase 04+05 birlikte `v0.2.0-alpha.1` kaynak pre-release. Rapor: `docs/reports/PHASE_05_REPORT.md`.
- Phase 06 — Storage Intelligence Engine: **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-12-02; qa-storage 69/69). ADR-0016 **kabul edildi**; temizlik preview-only (dry-run). Açık: STO-01…09 (tam disk, tepe RAM, manuel). `v0.3.0-alpha.1` kaynak pre-release. Rapor: `docs/reports/PHASE_06_REPORT.md`.
- Phase 07 — AI Center & Intelligence Office: **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-12-03; qa-ai 77/77). ADR-0017 **kabul edildi** (resmî hook'lar + kullanıcıya özel, sırsız, süreç kimliği doğrulamalı kanal; PID yeniden kullanımı kapalı). Açık: AI-01…12 (gerçek Claude/Codex MANUAL, Codex doğrulanmadı, AI Center 234 MB aday). `v0.4.0-alpha.1` kaynak pre-release. Rapor: `docs/reports/PHASE_07_REPORT.md`.
- Phase 08 — Knowledge Engine & Local Knowledge Graph: **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-12-03; qa-knowledge 92/92). ADR-0018 **kabul edildi**. Açık: KN-01…14 (gerçek Office/PDF MANUAL, indeks şifresiz KN-11, fiziksel güvenli silme yok KN-06, imzasız yardımcı KN-07). `v0.5.0-alpha.1` kaynak pre-release. Rapor: `docs/reports/PHASE_08_REPORT.md`.
- Phase 09 — Automation Engine & Visual Workflow Studio: **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-12-03; qa-automation 70/70). ADR-0019 **kabul edildi**. Açık: AU-01…08. `v0.6.0-alpha.1` kaynak pre-release. Rapor: `docs/reports/PHASE_09_REPORT.md`.
- Phase 10 — Timeline & Focus Intelligence: **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-12-04; qa-timeline-focus 87/87). ADR-0020 **kabul edildi**. Açık: TF-01…08 (uyku/DST/gerçek masaüstü gözlemi MANUAL, görsel MANUAL). `v0.7.0-alpha.1` kaynak pre-release. Rapor: `docs/reports/PHASE_10_REPORT.md`.
- Phase 11 — S Assistant & Personal Intelligence: **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-12-04; qa-assistant 68/68). ADR-0021 **kabul edildi** (dış gönderim onayı paylaşım politikası + uç noktaya bağlı). Açık: AS-01…10 (gerçek bulut sağlayıcıları / gerçek Ollama modeli MANUAL, OpenAI uyumlu araç çağrısı UNVERIFIED). `v0.8.0-alpha.1` kaynak pre-release. Rapor: `docs/reports/PHASE_11_REPORT.md`.
- Phase 12 — Unified System Atlas & Spatial Experiences: **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-12-05; qa-atlas-spatial 96/96). ADR-0022 **kabul edildi** (`s-atlas` saf çekirdek + kabukta `AtlasSource`, yeni collector yok). Açık: ATL-01…08 (ATL-07 oda geçişi geçici bellek → Phase 20 adayı). Ayrı sürüm yok — `v0.9.0-beta.1` Phase 12+13 birlikte kabul edilince. QA: `node apps/desktop/tests/qa-atlas-spatial.mjs`. Rapor: `docs/reports/PHASE_12_REPORT.md`.
- Phase 13 — Native S Island & Desktop Integration: **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-12-05; qa-desktop-island 106/106 + kullanıcı manuel QA 12/12). Phase 12+13 birlikte `v0.9.0-beta.1` kaynak pre-release. ADR-0023 **kabul edildi** (`s-island` saf kurallar + `s-desk` Windows hizmetleri; Island/Dock pencereye bağlı ayrı capability; mikrofon/kanca/enjeksiyon yok; bildirimler yalnız Island). Açık: ISL-01…13. QA: `node apps/desktop/tests/qa-desktop-island.mjs` (izole HKCU `S-test-*` başlangıç anahtarı; gerçek tam ekran Island'ı bastırırsa yalnız test DB'sinde gevşetir). Rapor: `docs/reports/PHASE_13_REPORT.md`.
- Phase 14 — Windows Control Engine: **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-12-06; qa-windows-control 99/99). `v0.9.0-beta.2` kaynak pre-release. ADR-0024 **kabul edildi** (`s-control` katman 5: tipli eylemler + arka uç risk, plana bağlı tek kullanımlık onay, eski hedef reddi; test modunda sentetik adaptör — okumalar gerçek, değişiklikler benzetilir; pencere eylemi yalnız `testwin.exe`). Açık: WC-01…13. QA: `cargo build -p s-window --example testwin --release` + `node apps/desktop/tests/qa-windows-control.mjs` (sentetik `%TEMP%\s-test-*` proje ağacı; kullanıcının ekranı, panosu, sesi, gücü ve ağı değişmez). Rapor: `docs/reports/PHASE_14_REPORT.md`.
- Phase 15 — AI Task Orchestration & Multi-Agent Intelligence: **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-12-06; qa-orchestration 116/116). `v0.9.0-beta.3` kaynak pre-release. ADR-0025 **kabul edildi** (yalnız resmî headless arayüz; Claude her çalıştırmada kendi `init` raporuyla fail-closed doğrulanır; Codex otomatik görevi kapalı — ORC-03). Açık: ORC-01…09 (gerçek CLI MANUAL). Rapor: `docs/reports/PHASE_15_REPORT.md`.
- Phase 16 — S Voice Intelligence & Natural Language Control: **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-12-07; mevcut kapsamıyla; qa-voice 82/82). `v0.9.0-beta.4` kaynak pre-release. ADR-0026 **kabul edildi**. Revizyon listesi (Phase 20): kısmi transkript, ducking, bulut ses, eksik ekran entegrasyonları. Açık: VOI-01…13 (gerçek mikrofon/model/ses çıkışı MANUAL, ducking ve bulut ses yok). QA: `cargo build -p s-voice --bin s-voice-worker --release` (yardımcı S.exe'nin yanında olmalı) + `node apps/desktop/tests/qa-voice.mjs` (sentetik WAV + fikstür motoru; gerçek mikrofon açılmaz, ağa çıkılmaz). Rapor: `docs/reports/PHASE_16_REPORT.md`. Mikrofon yalnız açık kullanıcı eylemiyle; model izinsiz indirilmez.
- **S Island (native):** ana pencereden bağımsız, frameless, üst-orta native pencere (Phase 13, ADR-0023). Island açıkken ana pencere .NET `MainWindowHandle` ile bulunmaz — native test yardımcıları `mainHwnd`/`mainTitle` (EnumWindows, başlık) kullanır.
- **Yol haritası revizyonu (2026-12-05):** 14 Windows Control Engine · 15 AI Task Orchestration · 16 S Voice Intelligence · 17 Remote Command Center · 18 Personal Intelligence Pro · 19 Unified Experience & Integration · 20 Final Product Quality, Security, Performance & Stable Release (eski Phase 14 kapsamı: installer, imzalama, genel optimizasyon). Kritik güvenlik/veri bütünlüğü/engelleyici performans sorunları Phase 20'ye ertelenmez. `v0.9.0-beta.1` Phase 12+13 kabulünden sonra; `v1.0.0` yalnız Phase 20'de. Ayrıntı: `docs/ROADMAP.md`.
- Kullanıcı açıkça onaylamadan bir sonraki faza geçme. Her faz `docs/reports/PHASE_NN_REPORT.md` ile kapanır.
- Ürün kodu: `apps/desktop` (Tauri; frontend = terfi ettirilmiş prototip, ADR-0012), `crates/s-core`, `crates/s-persistence`, `crates/s-security`, `crates/s-system`, `crates/s-projects`, `crates/s-window`, `crates/s-workspaces`, `crates/s-storage`, `crates/s-ai` (+ `s-ai-hook.exe` yardımcısı), `crates/s-knowledge`, `crates/s-knowledge-parse` (+ `s-knowledge-parse.exe` yalıtılmış ayrıştırıcı), `crates/s-automation`, `crates/s-activity` (Phase 10), `crates/s-assistant` (Phase 11), `crates/s-atlas` (Phase 12), `crates/s-island` + `crates/s-desk` (Phase 13), `crates/s-control` (Phase 14), `crates/s-orchestrator` (Phase 15; + `s-ai-fixture.exe` yalnız test sağlayıcısı), `crates/s-voice` (Phase 16; + `s-voice-worker.exe` yalıtılmış yardımcı). Derleme: `cd apps/desktop; pnpm tauri build --no-bundle` (CARGO_BUILD_JOBS=6). Native QA: `node apps/desktop/tests/qa-native.mjs` (kullanıcı DB'sini yedekler/geri yükler); Phase 05: `cargo build -p s-window --example testwin --release` + `node apps/desktop/tests/qa-workspaces.mjs` (yalnız zararsız test pencereleri). Phase 06: `node apps/desktop/tests/qa-storage.mjs` (yalnız sentetik `s-test-*` ağaçları). Phase 07: `cargo build -p s-ai --bin s-ai-hook --release` + `node apps/desktop/tests/qa-ai.mjs` (sentetik hook stdin'i gerçek yardımcı → gerçek köprü; sentetik home; gerçek Claude/Codex çalıştırılmaz, kullanıcının gerçek hook dosyaları parmak iziyle doğrulanır). Phase 08: `cargo build -p s-knowledge-parse --release` (yardımcı S.exe'nin yanında olmalı; yoksa PDF/Office `unsupported`) + `node apps/desktop/tests/qa-knowledge.mjs` (yalnız sentetik `%TEMP%\s-test-*` fikstürleri; kullanıcının belgeleri okunmaz). Phase 09: `node apps/desktop/tests/qa-automation.mjs`. Phase 10: `node apps/desktop/tests/qa-timeline-focus.mjs` (yeni izole DB; uygulama gözlemi test modunda sentetik kaynak, gerçek etkinlik kaydedilmez). Phase 11: `node apps/desktop/tests/qa-assistant.mjs` (yeni izole DB; yalnız 127.0.0.1 üzerindeki sentetik Ollama sunucusu — `S_TEST_OLLAMA_PORT` yalnız test modunda; gerçek/ücretli sağlayıcı çağrılmaz; sahte anahtarlar yalnız `S.Assistant.test-*` Credential Manager hedeflerine yazılır ve silinir). Phase 15: `cargo build -p s-orchestrator --bin s-ai-fixture --release` + `node apps/desktop/tests/qa-orchestration.mjs` (yalnız sentetik fikstür sağlayıcı — gerçek Claude/Codex çalıştırılmaz; worktree yalnız `%TEMP%\s-test-*` sentetik git deposunda). **Tüm native QA**, test dışı bir S çalışıyorsa başlamaz (`tests/native.mjs` koruması; tek-örnek eklentisi testi üretim verisine yönlendirirdi) — çalışan S'yi kapatma, kullanıcıya bildir. `spikes/` ürün kodu değildir.

## Önce oku
`docs/ARCHITECTURE.md` (yapı) · `docs/MODULE_CATALOG.md` (sınırlar) · `docs/SECURITY_MODEL.md` (yasaklar) · `docs/IPC_CONTRACTS.md` · ilgili fazın `docs/ROADMAP.md` bölümü.

## Mutlak kurallar
1. **Uydurma veri yok.** Erişilemeyen değer `Availability::Unknown/Unavailable/PermissionRequired` olur; UI varsayılan 0 göstermez. Mock IPC yalnız "MOCK DATA" rozetiyle. (ADR-0007)
2. **Serbest shell yok.** Dış komutlar yalnızca `SafeCommand` allowlist + tipli argümanlar; `cmd /c`, `powershell -Command` yasak. (SECURITY_MODEL §4)
3. **Frontend güvenilmez.** Her IPC girdisi Rust'ta doğrulanır; yollar `ScopedPath` ile kapsam kontrolünden geçer. Tauri `shell`/`fs`/`sql`/serbest `http` izinleri capability'lere eklenmez. (ADR-0003)
4. **Yıkıcı işlemler iki adımlı:** `plan_*` → onay jetonu → `execute_*`; silme varsayılan Geri Dönüşüm Kutusu; korumalı süreç/konum listeleri. (ADR-0006)
5. **Yönetici yetkisi yok** (`asInvoker`). PRIVILEGED işlem eklemek ADR gerektirir.
6. **Gizli bilgi** yalnız Windows Credential Manager'da; log/IPC/SQLite'a düz metin girmez. (ADR-0005)
7. **Başlangıçta tarama yok**; tüm taramalar izinli köklerde, kullanıcı tetiklemeli, iptal edilebilir.
8. **Performans bütçesi** (`docs/PERFORMANCE_BUDGET.md`): ölçülmeden PASS deme; ağır modüller lazy; görünmezken render yok.
9. **Tasarım:** hazır dashboard estetiği, mor/mavi AI gradyanı, aşırı cam, sahte canlılık yasak (`docs/DESIGN_MANIFESTO.md`). Renk/tipografi/boşluk/hareket yalnız token'lardan: kaynak `design/tokens/tokens.json` → `node design/tokens/build.mjs` (kontrast başarısızsa exit 1). Signal Orange yalnız odak/seçim/tek birincil eylem/canlı nokta. `lang="tr"` sayfada İngilizce terimleri `lang="en"` ile işaretle (CSS uppercase i→İ hatası). Final logo kullanıcı onayı olmadan seçilmez.
10. **Dürüst raporlama:** çalıştırılmayan test NOT_RUN, ortamın engellediği BLOCKED olarak raporlanır.

## Kod düzeni (Phase 02+)
- Engine'ler `crates/s-*`; yalnız alt katmana bağımlı (MODULE_CATALOG §1). Döngü yasak.
- IPC kabuğu `apps/desktop/src-tauri` iş mantığı içermez.
- `apps/desktop/src/ipc/bindings.ts` üretilmiştir — elle düzenleme.
- Komut adları `<modül>_<eylem>`; ön ek risk seviyesini yansıtır (IPC_CONTRACTS §2).
- Her yeni IPC komutu: risk etiketi + girdi doğrulama + en az bir negatif test.
- Metinler i18n anahtarlarıyla (tr + en birlikte eklenir).
- Yeni bağımlılık: gerekçe + lisans + bakım durumu PR/rapor notunda.

## Ortam notları (Windows)
- Kabuk: PowerShell 5.1 → `Set-Content -Encoding utf8` **BOM ekler** ve sonradan yeniden yazmak BOM'u kaldırmayabilir. JSON/TOML dosyalarını PowerShell ile yazma; yazdıktan sonra ilk baytları kontrol et (serde_json BOM'u reddeder; docs/ENVIRONMENT.md §5).
- Yeni kabukta `cargo` PATH'te yoksa: `$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"`.
- Smart App Control açıksa Rust derlemesi `os error 4551` ile engellenir (docs/ENVIRONMENT.md §4). Bunu kod sorunu sanma; kullanıcıya bildir, ayarı kendin değiştirme. Windows güvenlik ayarlarına (SAC, Defender, SmartScreen, güvenlik duvarı) dokunma.
- Makineye özel Claude ayarları (mutlak yollu hook'lar) yalnız `.claude/settings.local.json` içine (gitignore'lu). `graphify claude install` yeniden çalıştırılırsa `.claude/settings.json` oluşturup oluşturmadığını kontrol et ve içeriği local'e taşı.
- Git: global ayarları değiştirme; kimlik yalnız depo kapsamında. Otomatik push yok; commit yalnız kullanıcı isteyince (bkz. "Faz akışı, commit ve push").

## Geliştirme ve doğrulama politikası (kalıcı, bağlayıcı) — "Minimum tekrar, maksimum doğrulama"
- Önce değişiklik kapsamını ve risklerini belirle; her yeni temel işlev için yeterli doğrulama sağla.
- Geliştirme sırasında yalnız ilgili hedefli testler + erken derleme/tip kontrolü. Etkilenmeyen eski paketler yeniden çalıştırılmaz.
- Faz sonunda gerekli regresyonlar **bir kez**: fmt/clippy/cargo test, tsc + build + birim testler, yeni modülün native QA'sı, etkilenen native regresyonlar. Ortak altyapı (IPC kabuğu, persistence, s-security, ortak UI bileşeni) değiştiyse etkilenen kapsam genişletilir ve gerekçesi rapora yazılır.
- Aynı davranış farklı test katmanlarında gereksiz tekrar edilmez; test sayısı kalite göstergesi değildir; sayı yapay artırılmaz.
- Test sonucu son kod üzerinde alınmadıysa bunu açıkça belirt. Yapılmayan doğrulama NOT_RUN/MANUAL olarak açık bırakılır.
- Güvenlik, izinler, kullanıcı verisi ve riskli eylemlerin test kapsamı azaltılmaz. Testleri geçirmek için gereksinim veya assertion zayıflatılmaz. Eski paketler silinmez.
- Görsel QA yalnız yeni/değişen ekranlar; her fazda tüm çözünürlük × tema × dil kombinasyonu yok.
- CI'da koşan ağır kontroller yerelde defalarca tekrarlanmaz. Ağır test/derlemeler aynı anda çalıştırılmaz (RAM).
- Graphify: deterministik AST güncellemesi (`graphify update .`); pahalı semantik analiz, gereksiz alt ajan ve uzun rapor yok.
- **Sıkılaştırma (Phase 09+):** fazın başında değişiklik kapsamı ve etkilenen bileşenler yazılır. Eski native paket yalnız kodu/beklentisi gerçekten değişen bir bileşeni kapsıyorsa çalışır; ortak şema sürümünün artması tek başına tüm eski QA paketlerini yeniden çalıştırma gerekçesi **değildir** (şema sürümü beklentisi tek satırlık güncellemedir). Faz raporu her eski suite için "çalıştı / atlandı + neden" kapsam matrisi içerir. Kararsız sistem geneli CPU ölçümleri tekrar tekrar koşulmaz; S süreç ağacına ait per-process ölçüm kullanılır. Ekran görüntüsü yalnız yeni/değişen ekran için ve gerektiğinde.
- Hedefli testler yeterli güveni vermiyorsa ek testler gerekçelendirilerek eklenir. Tamamlanmış iş yeni oturumda baştan yapılmaz.

## Faz akışı, commit ve push (Phase 03R+; public depo `ErdemYy/S`)
- Depo **public**: her commit dünyaya açıktır. Commit/push yalnız kullanıcı isteyince veya faz kapanış onayıyla.
- Faz başına mantıksal commit'ler; kapanış commit'i `S: Phase NN <ad> — accepted and closed` biçiminde, ancak kullanıcı fazı **ACCEPTED** dedikten sonra.
- Commit öncesi zorunlu: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `pnpm build` + `pnpm test:unit` (apps/desktop), `node scripts/check-version.mjs`; bağımlılık değiştiyse `cargo deny check` + `pnpm audit --prod` + `python scripts/third-party-notices.py`.
- Commit öncesi gizlilik taraması (staged): sır/token/özel anahtar, kişisel e-posta, makine/kullanıcı adı, mutlak `C:\Users\...` yolları, seri no./MAC/UUID/IP, gerçek kullanıcı verisi, ekran görüntüsünde kişisel veri yok. Commit kimliği yalnız noreply (`164405649+ErdemYy@users.noreply.github.com`).
- Push: yalnız `git push origin main` (ve etiket için `git push origin <tag>`) — ref'ler açıkça adlandırılır. `--all`, `--mirror`, `--force`/`--force-with-lease` **yasak**. `backup/*` dalları yereldir, asla push edilmez.
- Push sonrası gerçek CI sonucu (`gh run list/watch`) doğrulanır ve faz raporuna yazılır; kırmızı CI ile faz kapanmaz.
- Sürümler: tek kaynak Cargo workspace `version`; etiket `vX.Y.Z[-pre]`, `node scripts/check-version.mjs <tag>` geçmeli. İmzasız EXE/installer yayınlanmaz; kod imzalama gelene dek release'ler yalnız kaynak koddur.

## Graphify (zorunlu)
- Mimari/ilişki sorularında önce grafiği sorgula: `graphify query "<soru>"`, `graphify explain "<düğüm>"`, `graphify path "A" "B"`, `graphify cycles`. Ayrıntı: `docs/GRAPHIFY.md`.
- **Maliyet politikası (bağlayıcı, docs/GRAPHIFY.md §4):**
  - Kod değişikliği: `graphify update .` (AST, LLM'siz, ücretsiz). Bunu serbestçe çalıştır.
  - Belge değişikliği: semantik çıkarımı **otomatik çalıştırma**. Yalnızca faz kapanışında, mimari belgeler değiştiyse ve kullanıcı onayıyla tek bir incremental çalıştırma yap. Rutin raporlar ve türetilmiş belgeler zaten hariç.
  - Faz raporuna gerçekte ne çalıştığını ve token maliyetini yaz (0 ise 0).
- Hassas içerik taranmaz: `.graphifyignore` güncel tutulur; yeni gizli dosya türü eklenirse önce oraya ekle.
- `graphify-out/` Git dışında; commit'e girmez.

## graphify

This project has a knowledge graph at graphify-out/ with god nodes, community structure, and cross-file relationships.

Rules:
- When graphify-out/graph.json exists, run `graphify query "<question>"` before your first grep, search or source-file read for a codebase question, and put this rule in every subagent prompt that explores code. Read raw files only for lines the graph or an earlier read already located. Use `graphify path "<A>" "<B>"` for relationships and `graphify explain "<concept>"` for focused concepts. When the answer is under a Markdown heading, `graphify section "<heading>"` prints that section's text, so the .md need not be opened. These return a scoped subgraph, usually much smaller than GRAPH_REPORT.md or raw grep output.
- If graphify-out/wiki/index.md exists, use it for broad navigation instead of raw source browsing.
- Read graphify-out/GRAPH_REPORT.md only for broad architecture review or when query/path/explain do not surface enough context.
- After modifying code, run `graphify update .` to keep the graph current (AST-only, no API cost).
- A committed graphify-out/graph.json is rewritten whole on every build, so a large diff to it in a pull request is expected. Do not flag it as churn or suggest skipping the graph rebuild or its hooks.
