# ADR-0015 — Phase 05: Workspaces engine ve native pencere yönetimi

**Durum:** Kabul edildi (kullanıcı onayı, 2026-12-02).

## Bağlam
Phase 05; çalışma alanı kayıtları, uygulama kaydı, gerçek pencere yerleşimi (Win32), düzen kayıtları ve onaylı etkinleştirme getirir. Riskler: ön yüzden gelen exe/HWND, PID/HWND yeniden kullanımı, kullanıcının seçmediği pencerelere dokunma, sistem/UAC/yükseltilmiş pencereler, bayat plan, yinelenen başlatma, pencere içeriği/başlığı sızıntısı.

## Karar
1. **Crate'ler:** `s-window` (katman 3; yalnız `windows` + serde/specta) — monitör topolojisi, normalize geometri, hazır düzenler, numaralandırma ve `place`. `s-workspaces` (katman 5; core, persistence, security, window, projects) — model, doğrulama, kayıt, plan/onay/yürütme, düzen kayıtları, geçmiş. Katalogdaki `s-workspace` adı `s-workspaces` oldu. Yeni dış bağımlılık yok (yalnız `windows` özellikleri: Gdi, Dwm, HiDpi, Cryptography).
2. **Pencere kimliği:** `WindowKey = (HWND, PID, süreç başlangıç zamanı)`. Her eylemden hemen önce `validate`: pencere yoksa `Gone`; PID veya başlangıç zamanı değiştiyse `Reused` (PID/HWND yeniden kullanımı). Ön yüz HWND görmez; yalnız oturumluk `h`+16 hex jeton (Rust tablosundan çözülür).
3. **Yönetilebilirlik:** görünür, sahipsiz, araç penceresi olmayan, gizlenmemiş (DWM cloak) üst düzey pencereler. Sistem süreçleri/sınıfları (kabuk, UAC `consent.exe`, güvenli masaüstü, giriş, görev çubuğu…) `System`; yükseltilmiş süreç (token elevation, erişim reddi) `Elevated` → "izin yok", dokunulmaz (S `asInvoker`). Yanıt vermeyen `Hung` atlanır. S kendi penceresini numaralandırmaz.
4. **Başlık/içerik yok:** başlık metni hiç okunmaz (yalnız uzunluğu, yardımcı pencere filtresi için); ekran görüntüsü, tuş, içerik yok. Kaydedilen: uygulama kimliği, normalize dikdörtgen, fiziksel çerçeve, monitör anahtarı/sırası, büyütülmüş bayrağı.
5. **Yerleştirme:** `SetWindowPos(SWP_NOACTIVATE|NOZORDER|NOOWNERZORDER)`, DPI farklı monitörler arasında iki geçiş, PMv2 iş parçacığı DPI farkındalığı; simge durumundaki pencere `SetWindowPlacement(SW_SHOWNOACTIVATE)` ile geri getirilir. Sonuç DWM çerçevesiyle ölçülür (±3 px): tam → Done; farklı → Adjusted (+ en küçük boyut nedeni); asla sessiz başarı. Pencere kapatılmaz/küçültülmez. Yalnız düzen kaydında büyütülmüş pencere için `ShowWindow(SW_MAXIMIZE)` kullanılır (Windows bunu etkinleştirebilir — bilinen sınır).
6. **Monitör:** çalışma alanı (görev çubuğu hariç) referans; negatif koordinatlar; kayıtlı monitör yoksa anahtar → aynı sıra → birincil yedeği planda işaretlenir. Topoloji imzası plana bağlanır.
7. **Uygulama kaydı:** kapalı `KnownApp` (18) sabit kurulum yolları + App Paths kayıt anahtarı (yalnız okuma) + Phase 04 araç keşfi; tam disk taraması yok. Kullanıcının seçtiği exe: native dosya seçici → `vet_custom` (yerel .exe, reparse değil, kabuk/betik barındırıcı/LOLBin/%WINDIR%/S reddi) → tek kullanımlık aday jetonu → kullanıcı onayı → `c`+16 hex kimlik + boyut/mtime parmak izi; değişirse "yeniden onay". Başlatma: argümansız, çalışma klasörü exe klasörü, `S_TEST_*`/`GIT_*`/WebView2 ortamı miras alınmaz.
8. **Etkinleştirme:** `plan_*` → sunucu tarafı plan + 120 sn tek kullanımlık jeton → kullanıcı onayı (seçim yalnız planın aday pencerelerinden; AI CLI adımı her seferinde ayrı onay) → `execute`. Yürütmeden önce yeniden doğrulama: kayıt revizyonu, monitör imzası, aday jetonları; değişmişse **stale** (eski onay geçersiz). Başlatma → pencere bekleme (150→600 ms geri çekilme, 20 sn zaman aşımı) → yerleştirme → adım adım rapor + `workspaces://progress` olayı + geçmiş (son 50). İptal adımlar arasında; açılmış uygulamalar kapanmaz. Aynı anda tek etkinleştirme. Açık pencere varsa yeniden başlatılmaz; birden çok pencere → kullanıcı seçer, seçmezse atlanır.
9. **Proje bağlama:** gerçek proje kimliği (yumuşak bağ); proje araçları Phase 04 başlatıcısıyla (`ToolId`, tipli argüman). AI CLI'lara istem gönderilmez; betik çalıştırılmaz.

## Sonuçlar
- Çok monitör/DPI yalnız sentetik birim testlerle doğrulandı; geliştirme makinesi tek monitörlü — gerçek çok monitör MANUAL.
- Konsol araçları (Terminal, Claude/Codex CLI) başlatılır ama yerleştirilmez (penceresi terminal ana sürecine ait).
- Tek örnekli uygulamalarda yeni pencere, başlatma öncesi taban çizgisinde olmayan pencere olarak eşlenir; bu uygulamalar başka bir pencere açarsa yanlış eşleşme yerine "seç" istenir.
