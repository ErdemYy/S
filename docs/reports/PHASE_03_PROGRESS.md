# Phase 03 — İlerleme (Native System Engine & Live Hardware Intelligence)

**Başlangıç:** 2026-12-01 · Phase 02 kapanış commit'i: `a5633c7`
**Durum:** ACCEPTED / CLOSED (kullanıcı onayı 2026-12-01). Rapor: `PHASE_03_REPORT.md`.

| Alt faz | Durum | Not |
|---|---|---|
| Ön koşul: Phase 02 kapanışı | Tamam | CLAUDE.md, rapor, ADR-0012 (kabul), ROADMAP, QA_OPEN_ITEMS (PERF-10/11, VIS-02); commit `a5633c7` |
| A. Telemetry Foundation | Tamam | `s-core::metric` (7 durum), `s-security`, `s-persistence` v2, `s-system::sampler` (tek örnekleyici, 2 iş parçacığı, Channel abonelikleri, görünürlük) |
| B. Hardware Intelligence | Tamam | CPU, RAM (+SMBIOS modülleri), GPU (DXGI + PDH + NVML), disk (birim + PDH + IOCTL sağlık), ağ (GetIfTable2); 3D sahne gerçek envantere bağlı (şematik) |
| C. Processes / Services / Ports / Docker / WSL | Tamam | salt okunur; PID + başlangıç zamanı kimliği; Docker yerel boru (GET); WSL kayıt + SafeCommand |
| D. React System + canlı UI | Tamam | React 19 yalnız System'de; Home satırı, Command girdileri, Atlas canlı katmanı, Island uyarısı, Settings › Sistem + İzin Merkezi |
| E. Health & History | Tamam | 15 dk / 24 sa bellek, 5 dk kovalar SQLite (7 gün varsayılan, üst sınırlı); histerezis + süre + cooldown kuralları; içgörüler |
| F. Güvenlik, performans, regresyon, teslim | Tamam | qa-system 79/79, qa-native 108/108, perf-system, tarayıcı regresyonu, rapor |

## Güvenli devam noktası
- Derleme: `cd apps/desktop; $env:CARGO_BUILD_JOBS="4"; pnpm tauri build --no-bundle`. Bindings: `cargo test -p s-desktop export_bindings`.
- Testler: `cargo test --workspace` · `node --test apps/desktop/tests/unit/` · `node apps/desktop/tests/qa-system.mjs` · `node apps/desktop/tests/qa-native.mjs` · `node apps/desktop/tests/perf-system.mjs`.
- Gerçek donanım probu: `cargo test -p s-system probe -- --ignored --nocapture`.
