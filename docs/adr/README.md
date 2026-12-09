# Mimari Karar Kayıtları (ADR)

Biçim: Bağlam → Karar → Sonuçlar → Değerlendirilen alternatifler. Yeni ADR: sıradaki numara, `Durum: Önerildi`; kullanıcı onayıyla `Kabul edildi`. Bir karar değişirse eski ADR silinmez, `Yerini aldı: ADR-XXXX` olarak işaretlenir.

| No | Başlık | Durum |
|---|---|---|
| [0001](0001-desktop-stack-tauri-rust-react.md) | Masaüstü yığını: Tauri 2 + Rust + React/TS | Kabul edildi |
| [0002](0002-modular-monolith-cargo-workspace.md) | Modüler monolit, Cargo workspace crate'leri | Kabul edildi |
| [0003](0003-typed-ipc-no-generic-plugins.md) | Tipli IPC; genel amaçlı shell/fs/sql eklentileri frontend'e açılmaz | Kabul edildi |
| [0004](0004-persistence-sqlite-rusqlite.md) | Kalıcılık: SQLite (rusqlite, bundled) + FTS5 | Kabul edildi |
| [0005](0005-secrets-windows-credential-manager.md) | Gizli bilgiler: Windows Credential Manager | Kabul edildi |
| [0006](0006-risk-tiered-operations-and-audit.md) | Risk seviyeli işlemler, onay jetonu, audit log | Kabul edildi |
| [0007](0007-data-availability-honesty.md) | Veri erişilebilirliği ve köken (Availability/Provenance) | Kabul edildi |
| [0008](0008-optional-3d-lazy-demand-rendering.md) | 3D isteğe bağlı, lazy, talep üzerine render | Kabul edildi |
| [0009](0009-graphify-development-knowledge-graph.md) | Graphify zorunlu geliştirme bilgi grafiği | Kabul edildi |
| [0010](0010-windows-toolchain-msvc-vs2022.md) | Windows araç zinciri: MSVC (VS 2022 Build Tools), pnpm | Kabul edildi |
| [0011](0011-s-island-native-window.md) | S Island ana pencereden bağımsız native penceredir | Kabul edildi |
| [0012](0012-phase02-host-promoted-prototype-react-per-engine.md) | Phase 02 frontend: onaylı prototip terfi ettirilir; React motor fazlarında ekran ekran | Kabul edildi (2026-12-01) |
| [0013](0013-phase03-system-engine-structure.md) | Phase 03 System Engine: tek örnekleyici, Channel abonelikleri, salt okunur sağlayıcılar | Kabul edildi (2026-12-01) |
| [0014](0014-phase04-projects-engine-git-and-launch.md) | Phase 04 Projects Engine: dosya tabanlı + sabit argümanlı Git okuma, klasör seçici kapsamı, tipli başlatıcı | Kabul edildi (rev. 2, 2026-12-02) |
| [0015](0015-phase05-workspaces-and-window-management.md) | Phase 05 Workspaces engine ve native pencere yönetimi: kimlik doğrulamalı yerleştirme, başlıksız numaralandırma, plan/onay jetonu | Kabul edildi (2026-12-02) |
| [0016](0016-phase06-storage-engine-and-safe-cleanup.md) | Phase 06 Storage engine: izinli metadata taraması, reparse izlenmez, mantıksal/ayrılan boyut, sınırlı bellek/geçmiş; doğrulanmış plan + jeton, yürütme dry-run (kalıcı silme yok) | Kabul edildi (2026-12-02) |
| [0017](0017-phase07-ai-engine-hooks-and-local-bridge.md) | Phase 07 AI engine: resmî hook'lar önizleme + jetonla kurulur, yalnız-kabul eden kullanıcıya özel yerel kanal (sır yok, süreç görüntüsü doğrulaması), yalnız meta veri | Kabul edildi |
| [0018](0018-phase08-knowledge-engine.md) | Phase 08 Knowledge engine: kayıt ≠ içerik izni (önizleme + jeton), reparse/bulut izlenmez, ad + içerik tabanlı sır dışlama, Job Object içinde yalıtılmış ayrıştırıcı, ayrı türetilmiş FTS5 indeksi, yalnız belirtilmiş ilişkiler | Kabul edildi |
| [0019](0019-phase09-automation-engine.md) | Phase 09 Automation engine: kapalı 32 düğüm türü, yol/komut/URL yok, çalıştırma başına bellekte tek kullanımlık onay (sürüm + parametre bağlı), Kleene koşulları, olay güdümlü tek koordinatör, çökme sonrası yeniden çalıştırma yok | Kabul edildi |
| [0020](0020-phase10-activity-and-focus-engine.md) | Phase 10 Activity & Focus engine: monoton süre + UTC damga, uyku/saat değişimi gözlenmemiş, çökme sonrası `interrupted`, aralık birleşimi, gözlenmedi ≠ 0, insan/AI/otomasyon ayrı; uygulama gözlemi varsayılan kapalı (önizleme + jeton), temizleme iki adımlı | Kabul edildi |
| [0021](0021-phase11-assistant-engine.md) | Phase 11 S Assistant engine: `s-assistant` katman 5, `AssistantHost` trait (dosya/shell/SQL/serbest HTTP yok), kapalı 27 tipli araç, Yerel Zekâ (TR/EN, tahmin yok), onay kartları (tek kullanımlık, plana bağlı, canlı yeniden doğrulama), Ollama yalnız loopback, dış sağlayıcılar WinHTTP + SSRF kuralları + onay önizlemesi, anahtarlar yalnız Credential Manager, varsayılan paylaşım kapalı, şema v10. | Kabul edildi |
| [0022](0022-phase12-unified-atlas.md) | Phase 12 Unified System Atlas: saf `s-atlas` çekirdeği + kabukta `AtlasSource` (yeni collector yok, System Engine önbelleği), kanonik kimlikler ve tekilleştirme, kanıt/güven/dayanak sözleşmesi, sınırlı sorgu (20–600, sayılı gruplar), gizlilik (yol/içerik/sohbet yok), izin geri alınınca kaybolma; altı oda paylaşımlı runtime ile gerçek 3D, seçim hiçbir şey başlatmaz | Kabul edildi |
| [0023](0023-phase13-native-island-desktop.md) | Phase 13 Native S Island & Desktop Integration: saf `s-island` (ayarlar, hakem, bildirim politikası, yerleşim, kısayol, tam ekran sınıflandırıcı) + `s-desk` (GSMTC, Core Audio, pil, `RegisterHotKey`, süreç dışı WinEvent, HKCU Run); tek hub, yeni collector yok; pencereye bağlı minimum capability; uygulama/medya/ses yalnız onay kartıyla; mikrofon/kayıt/kanca/enjeksiyon yok; bildirimler yalnız Island | Kabul edildi |
| [0024](0024-phase14-windows-control-engine.md) | Phase 14 Windows Control Engine: `s-control` katman 5, kapalı tipli eylemler + arka uç risk, plana bağlı tek kullanımlık onay + eski hedef reddi, ekran 15 sn geri alma, güç Windows zamanlayıcısı / S geri sayımı (zorlama yok), izinli köklerde opak kimlikli dosya işlemleri (silme/üzerine yazma yok), resmî API yoksa yalnız Ayarlar yönlendirmesi, test modunda sentetik adaptör | Kabul edildi |
| [0025](0025-phase15-ai-task-orchestration.md) | Phase 15 AI Task Orchestration: `s-orchestrator` katman 5, yalnız resmî headless arayüz (Claude `-p --restricted`, her çalıştırmada kendi `init` raporuyla fail-closed doğrulama; Codex otomatik görevi kapalı), atlatma bayrağı yok, oluşturma ≠ çalıştırma (tam istem önizlemesi + tek kullanımlık jeton), yazma yalnız onaylı S worktree'sinde (merge/push yok), Job Object + Ctrl+C, ayrı onaylı Durdur, iddia ≠ kanıt, DAG/kuyruk/limitler, şema v11 | Kabul edildi |
| [0026](0026-phase16-voice-intelligence.md) | Phase 16 S Voice Intelligence: `s-voice` katman 5, WASAPI mikrofon (varsayılan kapalı), sherpa-onnx (Whisper çok dilli + Silero VAD + açık sözlüklü KWS) ayrı yardımcı süreçte, Windows OneCore TTS, model yalnız onayla + SHA-256, ham ses kalıcı yere yazılmaz, transkript Assistant'a metin olarak (ikinci araç kaydı yok), sesle yüksek riskli onay yok | Kabul edildi |
| [0027](0027-phase17-remote-command-center.md) | Phase 17 Remote Command Center (doğrulanmadı, dinleyici kilitli) | Önerildi |
| [0028](0028-phase18-personal-intelligence.md) | Phase 18 Personal Intelligence | Önerildi |
| [0029](0029-phase19-unified-experience.md) | Phase 19 Unified Experience | Önerildi |
| [0030](0030-phase21-backup.md) | Phase 21 S Backup: `s-backup`, satır düzeyinde tutarlı dışa aktarma, `.sbackup` kabı, XChaCha20-Poly1305 STREAM + DPAPI / Argon2id, yeniden başlatmada tek işlemde geri yükleme | Kabul edildi (teknik kapsam, 2026-12-08) |
| [0031](0031-phase21-module-foundation.md) | Phase 21 modül temeli: saf `s-modules`, yetki vermeyen manifest, IPC girişinde kapalı modül reddi, üçüncü taraf kod yok | Kabul edildi (teknik kapsam, 2026-12-08) |
| [0032](0032-phase22-native-terminal.md) | Phase 22 S Terminal: `s-terminal`, ConPTY + Job Object, ayrı pencere ve capability, oturum kirası, çıktı yalnız bellekte | Kabul edildi (teknik kapsam, 2026-12-08) |
| [0033](0033-phase22-developer-hub.md) | Phase 22 Geliştirici Merkezi: `s-developer`, manifest veridir, onaya bağlı çalıştırma profilleri, beş Git yazması, tipli Docker istekleri, `gh` ile salt okuma | Kabul edildi (teknik kapsam, 2026-12-08) |
| [0034](0034-phase23-vision-capture-ocr.md) | Phase 23 S Vision: `s-vision`, `s-control` üzerinden tek kare yakalama, kendi alan seçicisi, ayrı süreçte dosya çözme, Windows.Media.Ocr, varsayılan kapalı | Kabul edildi (teknik kapsam) |
| [0035](0035-phase23-visual-assistant.md) | Phase 23 görüntülü model isteği: gerçek yetenek bilgisi, görüntü SHA-256'sına bağlı tek kullanımlık onay, araçsız tek istek, yeni Asistan motoru yok | Kabul edildi (teknik kapsam) |
