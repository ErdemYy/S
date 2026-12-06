# ADR-0025 — Phase 15 AI Task Orchestration (`s-orchestrator`)

- **Durum:** Kabul edildi (kullanıcı onayı, 2026-12-06; kapanış koşulları ORC-03/10/11 karşılandı)
- **Tarih:** 2026-12-06
- **İlgili:** ADR-0003 (frontend güvenilmez), ADR-0006 (iki adımlı işlemler), ADR-0007 (uydurma veri yok), ADR-0014 (Git `vet_repo`), ADR-0017 (AI Center hook'ları), ADR-0019 (Automation), ADR-0021 (Assistant onay kartları), ADR-0023 (Island)
- **Araştırma:** `docs/AI_ORCHESTRATION_CAPABILITIES.md`

## Bağlam
Phase 07 AI oturumlarını yalnız gözlemliyordu. Phase 15'te S'nin kullanıcı adına AI kodlama ajanlarına görev verebilmesi, bunları sıraya koyması, bağımlılıklarını yönetmesi, iptal etmesi ve sonuçlarını incelemeye sunması isteniyor. Bunun yanında şu kısıtlar var:
- hiçbir kimlik bilgisi okunmaz;
- özel web servisleri kullanılmaz;
- izin atlatma bayrağı kullanılmaz;
- kullanıcının çalışma ağacına kontrolsüz yazılmaz;
- otomatik merge veya push yapılmaz;
- testlerde gerçek hesap ve kota kullanılmaz.

## Karar
1. **Yeni crate `s-orchestrator` (katman 5).**
   - Bağımlılıkları: `s-ai` (sağlayıcı/departman kimlikleri), `s-security` (`Confirmations`, `ScopedPath`, `git::task_read`/`task_worktree_add`), `s-persistence`.
   - Proje, iş klasörü ve fikstür kabuğun `Host` trait'inden gelir.
   - Modüller:
     - `model`: görev, ajan, ekip, ayarlar
     - `provider`: yetenek kaydı ve tipli argv
     - `events`: stream-json / JSONL ayrıştırıcı
     - `dag`: döngü, derinlik ve kapı kuralları
     - `proc`: Job Object ve Ctrl+C
     - `engine`
2. **Yalnız resmî, belgelenmiş headless arayüzler.**
   - **Claude Code:**
     - `-p --output-format stream-json --verbose --restricted --strict-mcp-config --permission-prompts none`
     - salt okunur: `--permission-mode dontAsk` + okuma araçları
     - yazma: `acceptEdits` + Edit/Write
   - **Codex (fail-closed, ORC-03):** adaptör (`exec --json --sandbox …`, JSONL ayrıştırıcı) kodda durur, ancak **otomatik görev kapalıdır**. Codex'in çıktısı, sandbox'ın bu bilgisayarda etkin olduğunu veya uygulanan politikayı bildirmez; bir argümanın verilmiş olması kanıt değildir. Güvenli alternatif: görevi kopyalayıp Codex'in kendi etkileşimli oturumunda (kendi onay istemleriyle) çalıştırmak.
   - **Diğer sağlayıcılar:** Antigravity ve Gemini yalnız başlatma/kopyalama içindir. Ollama yalnız Asistan içindir.
   - **Çalışma anında erişim doğrulaması (ORC-03):** Claude Code'un kendi `system/init` raporundaki etkin araç listesi, izin kipi, çalışma klasörü ve MCP sunucu sayısı, S'nin istediğiyle birebir karşılaştırılır. Salt okunur görevde yazma aracı bulunamaz. Görev hemen `PolicyViolation` ile durdurulur (yalnız o görevin süreç ağacı) ve hiçbir zaman başarılı sayılmaz; bunun nedenleri şunlardır: doğrulamadan önce gelen bir araç çağrısı veya sonuç, onaysız bir araç çağrısı, eksik ya da farklı bir rapor.
   - Atlatma ve tam erişim bayrakları argv üreticisinde hiç yoktur.
   - Model adı bayrak olamaz.
   - Çalıştırılabilir dosya yalnız bilinen kurulum konumlarından alınır ve parmak izi kaydedilir. Onaydan sonra dosya değişirse `ExecutableChanged` hatası verilir.
3. **Oluşturma ≠ çalıştırma.**
   - Taslak serbestçe düzenlenir.
   - Çalıştırma için plan önizlemesi gösterilir: tam istem, argv, erişim, zorlayan katman, uyarılar, notlar. Ardından tek kullanımlık, süreli (10 dk) jeton üretilir.
   - Onay özeti, görev kimliğinin SHA-256 özetidir. Düzenleme onayı geçersiz kılar.
   - Asistan yalnız salt okunur bir **taslak** oluşturabilir. Çalıştırma planında "Asistan önerdi" uyarısı görünür. İptal aracını model çağıramaz.
4. **Yazma görevleri yalnız S'nin worktree'sinde çalışır.**
   - Ayrı bir onayla, HEAD'den yeni bir `s-task/*` dalında, `data_dir/ai-tasks/worktrees/<id>` altında oluşturulur.
   - `vet_repo` kapısından geçer. Tehlikeli yapılandırma, örneğin `core.fsmonitor`, varsa reddedilir.
   - Kullanıcının ağacına, dalına ve stash'ine dokunulmaz.
   - Değişen dosyalar git'ten okunur, modelin iddiasından alınmaz.
   - Merge, push ve checkout yoktur. Entegrasyon yalnız kopyalanabilir talimattır.
   - Worktree bir sandbox değildir; bu dürüstçe gösterilir.
5. **Süreç denetimi.**
   - Her görev bir Job Object'e (KILL_ON_JOB_CLOSE) bağlıdır. Ortam değişkenleri S'nin test değişkenlerinden arındırılır.
   - İptal önce Ctrl+C'dir. Görev, süreç çıkmadan "iptal edildi" sayılmaz.
   - Bekleme süresinden sonra Durdur seçeneği açılır. Durdur ayrı bir plan ve jeton gerektirir ve yalnız o görevin süreç ağacını sonlandırır.
   - S kapanınca çalışan görev `Interrupted` olur. Hiçbir görev kendiliğinden yeniden çalışmaz.
6. **Doğruluk.**
   - Bir görev ancak sağlayıcının başarı sonucu ve çıkış kodu 0 ile `Completed` sayılır.
   - Sonuç olayı yoksa görev `OutputInvalid` olur.
   - Modelin "testler geçti" gibi iddiaları kanıt sayılmaz (`verifiedTests` boş kalır).
   - Kota ve kalan limit uydurulmaz. Yalnız sağlayıcının bildirdiği token sayıları gösterilir.
   - Hız limitine takılan sağlayıcı yeni görevler için duraklatılır. Yeniden deneme ve sağlayıcı değiştirme yoktur.
7. **DAG ve kuyruk.**
   - Kurallar:
     - en fazla 12 görev/plan, 8 bağımlılık, derinlik 5;
     - afterSuccess / afterFailure / afterReview;
     - manuel kapı;
     - eşzamanlılık: genel 2, sağlayıcı başına 1, ajan başına;
     - günlük görev sınırı.
   - Ajan ve ekip profilleri izinleri hiçbir zaman genişletmez.
8. **Kalıcılık:** şema v11 `orch_*` tabloları. Onay jetonları saklanmaz.
   - Gizlilik anahtarı kapalıysa talimat ve sonuç metni yazılmaz.
   - Olay günlüğü varsayılan olarak kapalıdır. Saklama süresi 30 gündür.
   - Geçmiş temizleme iki adımlıdır.
9. **Entegrasyonlar.**
   - **Island:** yalnız durumlar (başlık, istem ve sonuç yok) ve iptal. Plan, çalıştırma ve diff komutları Island'da yoktur.
   - **Automation:** `aiTaskEvent` tetikleyicisi. AI olayıyla tetiklenen akış Confirm riskli eyleme ve Approval düğümüne ulaşamaz.
   - **Timeline:** isteğe bağlı `ai.task` olayı (AI şeridi). Focus süresine eklenmez.
   - **Atlas:** `aiTask` düğümü ve `runsOn` / `dependsOn` ilişkileri (başlık, durum).
   - **Home, Projects, S Command:** salt okunur özet ve bağlantılar.

## Sonuçlar
- Otomatik QA gerçek sağlayıcı çağırmaz. Sentetik `s-ai-fixture.exe` yalnız test modunda (`S_TEST_AI_FIXTURE`) kullanılır. Gerçek Claude/Codex çalıştırmaları MANUAL'dir (ORC-*).
- Codex sandbox'ının etkinliği doğrulanamadığı için Codex otomatik görevleri fail-closed olarak kapalıdır; yalnız kopyalama ve Codex'in kendi oturumu kalır.
- Doğrulama, Claude Code istemcisinin kendi raporuna dayanır; bu, işletim sistemi düzeyinde bir sandbox değildir. Worktree de bir sandbox değildir.
- ORC-10: S, gönderdiği Ctrl+C'yi yok sayar. Bu öznitelik Windows'ta alt süreçlere miras geçtiği için görev başlatılırken konsol kilidi altında kısa süreliğine kapatılır; böylece görevler iptal ve kapanışta Ctrl+C'yi gerçekten alır. Kapanışta görev izleyicisi UI'ye olay iletmez.
- Yeni dış bağımlılık yoktur. `windows` crate'ine `Win32_System_Console` özelliği eklendi.
