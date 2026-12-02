# Phase 04 — İlerleme (Projects Engine & Project Intelligence)

Dal: `feature/phase-04-projects-engine` (main'e push edilmedi). Başlangıç kapısı: Phase 03S ACCEPTED/CLOSED, `97cc8a5` CI + CodeQL success, 0 açık uyarı, `v0.1.0-alpha.2` yayında.

## 04A — Engine foundation ✅
- `s-security`: `scope` (ScopedPath: kanonik yol + kök içi bileşen karşılaştırması, sürücü kökü reddi, UNC reddi, reparse tespiti), `git` (sabit argümanlı salt okunur `status`/`log -1`; git.exe PATH'ten değil kurulum konumundan), `launch` (tipli ToolId, sabit konumlardan exe çözümü, `.cmd` shim desteklenmez). Testler 13/13 (junction kaçışı dahil).
- `s-persistence`: migration v3 (`project_roots`, `projects`; kullanıcı alanları yeniden taramada korunur; kaldırma yalnız S kaydı). v2→v3 yükseltme testi (yedek + veri korunur). 13/13.
- `s-system`: Compose etiketleri (`project`, `working_dir`) + `RuntimeSnapshot` (sampler önbelleğinin salt okunur kopyası; yeni toplayıcı yok), `Client::Projects`.

## 04B/C/D — Discovery, metadata, Git, runtime (çekirdek) ✅
- `s-projects`: `detect` (19 tür, manifest/imza kanıtı, monorepo bileşenleri, README tek paragraf düz metin), `scan` (BFS, derinlik/dizin/zaman sınırı, iptal, reparse izlenmez, hariç klasörler), `git` (dosya tabanlı + porcelain v2, kimlik redaksiyonu, sağlayıcı/web URL doğrulaması, gitdir kök dışı → Unsupported), `runtime` (Verified/Probable kanıt kuralları). 14/14 (gerçek geçici git deposu dahil).

## Sıradaki
- `engine` (kayıtlar, tarama işi, önbellek) → IPC + native klasör seçici → React Projects/Details → launcher UI → Home/Command/Atlas → native QA → rapor.

## 04A–E ara kayıt (devam)
- `engine` (kayıtlar, tek tarama işi, Git önbelleği + eşzamanlı sorgu engeli, çalışma korelasyonu, launch planı; her kullanımda yol yeniden kapsam denetimi). Testler: s-projects 16/16.
- IPC: 17 komut (`projects_*`; 10 READ_ONLY, 7 LOW_RISK), capability + build manifest + risk tablosu; native klasör seçici (IFileOpenDialog, Rust tarafı); test modunda `S_TEST_PICK_FOLDER` (yalnız `%TEMP%\s-test-*`). s-desktop 28/28. graphify 0 döngü (s-persistence yeniden dışa aktarma döngüsü giderildi).
- React: `screens/projects-live/` (Gallery, Mission), `projects/live.ts` ortak durum, `i18n-projects.ts` (tr+en), `styles/projects-live.css` (yalnız token). Native'de canlı ekranlar, tarayıcı prototipinde etiketli demo korunur. tsc + build OK.

## 04F + final (2026-12-02)
- Launcher UI, Home şeridi, S Command, Atlas, İzin Merkezi `projectFolders`; ADR-0014 (önerildi); IPC_CONTRACTS §11, SECURITY_MODEL §16, QA_OPEN_ITEMS PRJ-01…08; CLAUDE.md test stratejisi.
- Final regresyon: qa-projects 53/53, qa-security 33/33, qa-native 107/107, qa-system 80/80; Rust/TS temiz. Rapor: `PHASE_04_REPORT.md`. Durum: REVIEW_REQUIRED (commit/push yok).
