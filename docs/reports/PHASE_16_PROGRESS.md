# Phase 16 — S Voice Intelligence & Natural Language Control — İlerleme

- **Dal:** `feature/phase-16-voice-intelligence` (taban `1220507`, `v0.9.0-beta.3`). Commit/push yok; yeni beta yok.
- **Başlangıç:** 2026-12-06

## Phase 15 kapanışı (önkoşul) — TAMAM
- ORC-11 (qa-ai 77/77), ORC-10 (miras Ctrl+C yok sayma özniteliği; çıkış 3,4 sn → ~0,5 sn), ORC-03 (Claude `init` raporu fail-closed; Codex otomatik görevi kapalı), eksik performans ölçümleri → qa-orchestration 116/116.
- `cargo test --workspace` 380 geçti; fmt/clippy temiz; birim 44/44; cargo deny OK.
- main `1220507` push; CI success; CodeQL 4 dil, açık uyarı 0; `v0.9.0-beta.3` kaynak pre-release.

## Değişiklik kapsamı ve etkilenen bileşenler (plan)
| Bileşen | Değişiklik | Etkilenen eski QA |
|---|---|---|
| `crates/s-voice` (yeni, katman 5) | durum makinesi, ayarlar, model kataloğu, WASAPI yakalama, OneCore TTS | — (yeni `qa-voice`) |
| `s-voice-worker.exe` (yeni yardımcı) | sherpa-onnx STT/VAD/KWS, yalıtılmış | — |
| `apps/desktop/src-tauri` | `voice_*` IPC, Assistant'a metin köprüsü, kısayol | qa-assistant (yalnız araç/oturum etkilenirse), qa-desktop-island (Island durumları) |
| `s-persistence` | ses ayarları (ham ses yok) | şema sürümü beklentisi tek satır |
| UI | Assistant ses düğmesi, Island ses durumları, Voice Settings, model yönetimi, S Command | — |

## 16A Araştırma — TAMAM
- `docs/VOICE_ENGINE_CAPABILITIES.md`; ADR-0026 (önerildi).
- Bu makine: OneCore tanıyıcı **yok**; TTS yalnız **Microsoft Tolga (TR)**.
- Seçim: WASAPI + sherpa-onnx (Whisper çok dilli + Silero VAD + KWS, ayrı yardımcı süreç) + Windows OneCore TTS. Bulut isteğe bağlı.

## 16B–16F Uygulama — TAMAM (2026-12-07)
- `s-voice` çekirdeği, yardımcı süreç (`s-voice-worker.exe`), onaylı model/çalışma zamanı kurulumu, servis (bas-konuş, inceleme, TTS, konuşma kipi, uyandırma sözcüğü, boşta çıkarma).
- Kabuk: 20 `voice_*` komutu, olaylar, kısayol, Island ses yuvası, Timeline (isteğe bağlı).
- UI: Asistan ses denetimleri, Island ses kapsülü/sekmesi, Ayarlar › Ses, S Command "Sesle sor", Timeline etiketi.
- Doğrulama: cargo test 404, fmt/clippy temiz, birim 45/45, qa-voice 82/82, qa-desktop-island 106/106, qa-timeline-focus 87/87, qa-assistant 68/68, qa-native 108/108 + 3 MANUAL; cargo deny / pnpm audit temiz.
- Belgeler: MODULE_CATALOG, SECURITY_MODEL §28, IPC_CONTRACTS §23, QA_OPEN_ITEMS VOI-01…13, ADR-0026 uygulama notları.
- Rapor: `docs/reports/PHASE_16_REPORT.md` — **READY FOR REVIEW**.
