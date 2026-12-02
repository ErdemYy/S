# Phase 05 — ilerleme (kısa)

Dal: `feature/phase-05-workspaces-engine` (main `3d18ebf`'ten).

| Adım | Durum |
|---|---|
| Phase 04 kapanışı: belgeler (gix → vetted git.exe), ADR-0014 kabul, 2 commit, main ff + push | tamam |
| Phase 04 CI / CodeQL | success; CodeQL 0 açık uyarı |
| 05A `s-window` (monitör, DPI, pencere envanteri, doğrulamalı yerleştirme) | tamam (birim testleri) |
| 05B uygulama kaydı (`s-security::apps`, `confirm`) | tamam |
| Persistence v4 | tamam |
| 05A/E `s-workspaces` (CRUD, şablon, plan, aktivasyon, snapshot) | tamam |
| IPC + risk etiketleri + negatif testler | tamam (25 komut) |
| 05D Layout Studio + 05F canlı Workspaces (React) | tamam |
| Home / Projects / Command / Island / Atlas / Timeline | tamam |
| qa-workspaces.mjs + hedefli regresyon | tamam (68/68; regresyon yeşil) |
| Rapor | tamam — `PHASE_05_REPORT.md` |

## Kararlar
- Katmanlar MODULE_CATALOG'a göre: `s-window` (katman 3, yalnız `windows`), `s-workspaces` (katman 5).
- Pencere başlıkları toplanmaz (ne bellek ne DB); eşleştirme exe yolu + PID + süreç başlangıç zamanı.
- Aktivasyon/geri yükleme: `plan_*` → sunucu tarafı tek kullanımlık jeton (120 sn) → `execute_*`; yürütmeden önce plan yeniden doğrulanır (workspace sürümü, monitör topolojisi, pencere kimliği).
