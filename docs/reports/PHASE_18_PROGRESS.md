# Phase 18 — Personal Intelligence Pro — İlerleme günlüğü

## 1. Başlangıç koşulları (2026-12-07)
- Phase 15 ve 16 kapanışı yalnız kayıtlardan doğrulandı (`PHASE_17_PROGRESS.md` §1: `main` = `a5b2a00`, CI + CodeQL success, `v0.9.0-beta.4`).
- Phase 17 kullanıcı kararıyla **IMPLEMENTED — VERIFICATION DEFERRED / NOT CLOSED** olarak kaydedildi (`PHASE_17_PROGRESS.md` §3, REM-01…12). Remote dinleyici varsayılan kapalı; beta.5 yok.
- Çalışma alanı korundu: mevcut değişiklikler silinmedi/resetlenmedi/stash'lenmedi; dal `feature/phase-17-remote-command-center` üzerinde devam edildi. Yedek: `S-backup/phase17-wip-20261207/` (manifest 55 dosya).

## 2. Değişiklik kapsamı ve etkilenen bileşenler
- Yeni: `crates/s-intelligence`, `crates/s-persistence/src/intel.rs` (şema v12), kabukta `intel_cmd.rs` + `intel_assistant.rs`, ön yüzde Personal Intelligence Center + Home kartları.
- Değişen: `s-assistant` (kişisel niyetler, 6 araç, yerel yönlendirme), `assistant_cmd.rs` (köprü), IPC kaydı (`lib.rs`, `state.rs`, `commands.rs`, `build.rs`, capability), `router.ts`, `main.ts`, `home.ts` (yalnız kart kabı), `ui.ts` (ikon), `i18n-prod.ts` (gezinme etiketi), `i18n-asl.ts`.
- Etkilenen eski paketler: qa-assistant (s-assistant), qa-native (IPC kabuğu/capability/Home). Şema sürümü beklentisi tek satır: qa-ai, qa-timeline-focus (motor kodu değişmedi → çalıştırılmadı).

## 3. Akış
1. Motor + kalıcılık + birim testleri (s-intelligence 17, s-persistence 23).
2. IPC kabuğu (27 komut, risk etiketi, doğrulama, negatif testler) + bindings.
3. Assistant (TR/EN kişisel komutlar; s-assistant 28 test).
4. Ön yüz (9 görünüm, Home kartları, i18n TR/EN; birim testi `intelligence.test.ts`).
5. Workspace clippy: `s-intelligence` 3 lint düzeltildi; `s-remote`'ta 3 yalnız-lint `allow` (Phase 17 davranışı değişmedi).
6. QA ilk koşu 74/76 → bulgular: (a) kontrol karakterleri reddedilmiyor, temizleniyordu → IPC sınırında ret (`errors.input.not_allowed`) + birim testi; (b) "tedavi" sağlık sınıfına eklendi + birim testi; (c) motor kapalıyken özet/bağlam boş döner (tasarım) → QA beklentisi düzeltildi. Yeniden derleme → **76/76**.
7. Regresyon: qa-assistant 68/68, qa-native 108/108 + 3 MANUAL (şema beklentisi v12'ye güncellendi).
8. Belgeler, açık maddeler, graphify AST güncellemesi.
