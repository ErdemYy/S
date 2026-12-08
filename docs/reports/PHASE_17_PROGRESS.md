# Phase 17 — Remote Command Center — İlerleme günlüğü

## 1. Phase 16 kapanışı (2026-12-07)
- Phase 15 doğrulandı: `main` = `1220507`, CI `47693742721` + CodeQL success, açık CodeQL uyarısı 0, `v0.9.0-beta.3` kaynak pre-release (varlık yok). ORC-03 (fail-closed), ORC-10, ORC-11 `QA_OPEN_ITEMS.md`'de çözülmüş.
- Phase 16 kullanıcı tarafından mevcut kapsamıyla kabul edildi. ADR-0026 **Kabul edildi** ve uygulamayla hizalandı (iç crate bağımlılığı yok, kısmi transkript yok, bulut ses yok, VOI-12 kısmi). VOI-01…13 açık; gerçek mikrofon/Whisper/hoparlör/"Hey S" doğrulanmış gösterilmedi.
- Revizyon listesi (ROADMAP Phase 16, ADR-0026 kabul notu, QA_OPEN_ITEMS): kısmi transkript (VOI-05), ducking (VOI-08), bulut ses (VOI-09), eksik ekran entegrasyonları (VOI-10), tam ekranda mikrofon göstergesi (VOI-12).
- Kapanış öncesi kontroller: kaynak kod Phase 16 raporundan sonra değişmedi (cargo test 404, clippy, qa-voice 82/82 son kod üzerinde). Sürüm `0.9.0-beta.4`; `cargo fmt --check`, `check-version`, `cargo deny check` (ok), `pnpm audit --prod` (açık yok), `third-party-notices` (310 crate, 5 npm). Gizlilik taraması (staged, 82 dosya): mutlak kullanıcı yolu, e-posta, anahtar, IP/MAC, ikili dosya yok.
- Commit'ler: `f0f965b` (s-voice) + `a5b2a00` (kapanış). `main` fast-forward (main, temiz `S-main-fix` worktree'sinde checkout'luydu; orada `--ff-only`), `git push origin main`.
- CI `47763770532` **success**, CodeQL `47763770498` **success**, açık uyarı **0**.
- Etiket `v0.9.0-beta.4` (açıklamalı), pre-release "S v0.9.0-beta.4 — Voice Intelligence": https://github.com/ErdemYy/S/releases/tag/v0.9.0-beta.4 — varlık yok, imzasız EXE yok. Eski etiket/release'lere dokunulmadı; force push yok.
- Graphify: ücretli semantik güncelleme yapılmadı (kullanıcı kararı).

## 2. Phase 17 başlangıcı
- Dal: `feature/phase-17-remote-command-center` (taban `a5b2a00`).
- Araştırma (resmî belgeler): Tailscale Serve (yalnız tailnet, yalnız `http://127.0.0.1` hedefi, kimlik başlıkları sahteciliğe karşı temizlenir; `Host` ve akış davranışı belgelenmemiş), WebKit iOS Web Push (yalnız ana ekran uygulaması, kullanıcı etkileşimiyle izin), caniuse/Apple forumları (iOS konuşma tanıma kısmi, ana ekran uygulamasında tutarsız, Apple sunucusu). Sonuç: `docs/REMOTE_ARCHITECTURE.md`, `docs/REMOTE_SECURITY_MODEL.md`, ADR-0027.
- **Değişiklik kapsamı:** yeni `crates/s-remote`; kabukta `remote_cmd.rs` + `remote_gw.rs`, `lib.rs`/`state.rs` kaydı, capability; `s-assistant` (konuşma araç kapsamı), `s-system` (`Client::Remote`), `s-island` (uzak bildirim türleri); ön yüzde Ayarlar › Uzak Erişim ve ayrı `remote.html` PWA girişi.
- **Etkilenen eski paketler (öngörü):** qa-assistant (s-assistant), qa-desktop-island (Island bildirim türleri), qa-native (IPC kabuğu/capability), qa-windows-control ve qa-orchestration yalnız gateway çağrıları üzerinden (motor kodu değişmezse atlanır).

## 3. Durum kaydı — doğrulama ertelendi (2026-12-07, kullanıcı kararı)
- **Durum: IMPLEMENTED — VERIFICATION DEFERRED / NOT CLOSED.** Phase 17 ACCEPTED/CLOSED değildir; `v0.9.0-beta.5` yayınlanmadı; commit/push yapılmadı.
- Kod korunur (silinmedi/geri alınmadı). Uzak dinleyici varsayılan kapalı; dış erişim fail-closed; Phase 18 Remote sınırlarını gevşetmedi.
- Mevcut PASS: `s-remote` birim testleri (`cargo test --workspace`, Phase 18 sırasında 457/457 içinde). `qa-remote.mjs` tamamlanmadı ve çalıştırılmadı (NOT_RUN); gerçek cihaz MANUAL.
- Phase 20'ye taşınan açık maddeler: REM-01…12 (`docs/QA_OPEN_ITEMS.md`) — qa-remote, remote native QA, auth/authz + Host/Origin/CSRF, oturum/cihaz iptali, idempotency/replay, gerçek iPhone/Android, Assistant/Island/native regresyonları, son fmt/clippy/test, güncel release, iPhone rehberi, `PHASE_17_REPORT.md`, GitHub kapanışı.
- Phase 18 workspace clippy'si için `s-remote`'a üç yalnız-lint `#[allow]` eklendi (`result_large_err`, `type_complexity`, `wrong_self_convention`); davranış değişmedi.
- Çalışma alanı yedeği: `S-backup/phase17-wip-20261207/` (55 dosya, `manifest.sha1`) — Phase 17 dosya listesi bu manifesttedir.
