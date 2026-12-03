# ADR-0019 — Phase 09: Automation engine, kapalı düğüm kümesi, çalıştırma başına tek kullanımlık onay ve olay güdümlü zamanlayıcı

**Durum:** Kabul edildi (kullanıcı onayı, 2026-12-03; Phase 09 ACCEPTED / CLOSED). Karar gerçek uygulamayla uyumludur (`crates/s-automation`, `automation_cmd.rs`, SECURITY_MODEL §21).

## Bağlam
Automations ekranı (Phase 01B.3 prototipi) gerçek bir iş akışı motoruna bağlanmalı. Riskler:
- Otomasyonun serbest komut/betik çalıştırıcısına dönüşmesi (shell, PowerShell, URL, HTTP, AI istemi)
- Kullanıcı görmeden bilgisayarda bir şey açılması; bir onayın başka çalıştırmada/sürümde yeniden kullanılması; ön yüzün onay jetonu üretmesi
- Veri yokken `0`/`false` varsayımıyla yanlış dal seçilmesi
- Tetikleyici fırtınası, kendini tetikleyen döngüler, eşzamanlı aynı akış
- Çökme sonrası yan etkili adımların tekrar çalışması; riskli adımın otomatik yeniden denenmesi
- Sahte/yapay AI olaylarının (QA, "testing" oturumları) gerçek iş akışı başlatması
- Windows Görev Zamanlayıcı / servis kurulumu, yönetici yetkisi, arka planda sürekli tarama

## Karar

### 1. Crate ve katman
- **`s-automation`** (katman 4): model, katalog, doğrulama, koşul değerlendirme (Kleene), zamanlama matematiği, kuru çalıştırma, motor (kuyruk, koordinatör, çalıştırma, onay, iptal, geçmiş), şablonlar. Bağımlılıklar: `s-core`, `s-persistence`, `s-security`. Diğer engine'lere bağımlı **değildir**; IPC kabuğu `Probe` (salt okuma) ve `Host` (eylem) arayüzlerini gerçek engine'lerle uygular (bağımlılık tersine çevrimi, döngü yok).
- Kuru çalıştırma yalnız `&dyn Probe` alır: derleme zamanında eylem yapamaz.

### 2. Kapalı düğüm kümesi
- 32 tür: 11 tetikleyici (manual, schedule, interval, cpuHigh, memoryHigh, diskLow, systemAlert, projectOpened, workspaceActivated, aiEvent, focusEvent), condition, delay, approval, success, failure, end ve 15 eylem.
- Bilinmeyen tür/alan serde düzeyinde reddedilir (`deny_unknown_fields`). Serbest metin yalnız S içi bildirim/aktivite metnidir (≤ 120, kontrol/bidi karakteri yok).
- Hedefler yalnız S kayıtlarının kimlikleriyle (proje `p…`, çalışma alanı `w…`, uygulama `k:…`/`c…`, depolama kökü, Knowledge belge kimliği); yol, komut, URL kabul edilmez. AI CLI'ları (`k:claudeCli`, `k:codexCli`) hiçbir zaman başlatılmaz.
- Yasak (katalogda yok): shell/betik, silme, süreç sonlandırma, servis, kayıt defteri, git yazma, docker, AI istemi, HTTP.

### 3. Risk ve onay
- Risk: `read` / `low` (yalnız S içi) / `confirm` (bilgisayarda bir şey açar/başlatır). `confirm` düğümleri ve `approval` düğümü **her çalıştırmada** onay ister.
- Jeton: motor üretir (`random_hex(16)`), yalnız bellekte, çalıştırma + düğüm + akış sürümü + düğüm tanımının parmak izine bağlı, tek kullanımlık, 5 dk (çalıştırma süre sınırıyla kırpılır), iptal edilebilir. SQLite'a, loga, audit'e yazılmaz. Akış kaydedilince bekleyen onaylar geçersizleşir.
- AI olayıyla tetiklenen akış `confirm` veya `approval` düğümü içeremez (`aiRisky`).

### 4. Çalıştırma
- Durumlar: queued, validating, running, waitingForCondition, waitingForApproval, waitingForDelay, completed, partiallyCompleted, failed, cancelled, interrupted.
- Çalıştırma başlarken akış DB'den yeniden okunur ve yeniden doğrulanır; sürüm farkı → `changed`.
- En fazla 2 eşzamanlı çalıştırma, kuyruk 16, akış başına aynı anda 1 (yeniden giriş koruması). Eylem zaman aşımı 30 sn.
- Yeniden deneme yalnız salt okunur + idempotent adımlarda (en çok 2, geçici hata). Yan etkili adım yeniden denenmez.
- S kapanırken/çökerken süren çalıştırmalar açılışta `interrupted` olur; **yeniden çalıştırılmaz**.

### 5. Koşullar
- Tipli alanlar (CPU, bellek, disk, saat, AI oturum sayıları, Focus, proje Git/çalışma durumu, çalışma alanı). Değerlendirme Kleene üç değerli mantıkla; erişilemeyen/eski veri `unknown` olur, asla `0`/`false`. `onUnknown: skip|fail` kullanıcı seçer.

### 6. Tetikleyiciler ve zamanlayıcı
- Tek koordinatör iş parçacığı + condvar; Windows servisi veya Görev Zamanlayıcı yok; yalnız S çalışırken.
- Zaman: yerel saat dilimi (Windows API), yaz saati geçişleri; uyku/gecikme > 120 sn → `missed` kaydı, telafi çalıştırması yok.
- Sistem tetikleyicileri yalnız Phase 03 örnekleyicisinin **önbelleğinden** 30 sn'de bir okunur (yeni toplama başlatmaz).
- Koruma: debounce 2 sn, akış başına bekleme süresi (varsayılan 60 sn), 10 dk'da en çok 6 tetiklenme, dakikada en çok 120 olay, olay anahtarı ile tekrar bastırma, etki alanı özyineleme koruması (bir akışın kendi etkisiyle tetiklenmesi), tümünü duraklatma.
- AI olayları yalnız resmî hook köprüsünden kabul edilmiş, sentetik olmayan olaylardır; test modu ve kullanıcının "testing" işaretlediği oturumlar akış başlatmaz.

### 7. Kalıcılık
- Şema v8: `automation_workflows`, `automation_revisions` (≤ 20), `automation_runs` (≤ 500, 30 gün), `automation_steps` (≤ 96/çalıştırma), `automation_trigger_state`. Jeton saklanmaz. Hasarlı kayıt yüklenir ama `damaged` işaretlenir ve çalışmaz.

### 8. Ön yüz
- Onaylı Automations tasarımı korunur; native'de canlı Studio, tarayıcı prototipi etiketli simülasyon olarak kalır. Ön yüz yalnız çalışma kopyası tutar; doğrulama/kuru çalıştırma/çalıştırma/onay Rust'ta. Etkiler (`automation://effect`) yalnız S içidir: bildirim, aktivite, S ekranına gitme (kapalı rota kümesi), Focus.

## Sonuçlar
- Artı: serbest yürütme yüzeyi yok; her dış etki görünür ve çalıştırma başına onaylı; çökme sonrası tekrar yok; sahte veri yok.
- Eksi: S kapalıyken hiçbir şey çalışmaz; kaçırılan zamanlar telafi edilmez; AI tetikleyicili akışlar yalnız S içi eylem yapabilir.
- Açık: gerçek AI hook olayıyla uçtan uca tetikleme MANUAL; Assistant uyarlayıcısı yalnız okuma (Phase 10+).
