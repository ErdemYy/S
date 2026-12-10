# Phase 24 — S Browser: İlerleme Kaydı

Dal: `feature/phase-24-browser`. Phase 23 yerel commit'i: `c64268f feat: add S Vision and visual intelligence` (push yok).

## Kapsam ve etkilenen bileşenler (faz başında yazıldı)
- **Yeni:**
  - `crates/s-browser` (saf çekirdek, katman 4),
  - `apps/browser` (SBrowser.exe, arayüz, QA ve benchmark),
  - `apps/desktop/src-tauri/src/browser_cmd.rs` (S geçidi).
- **Değişen ortak altyapı:**
  - IPC kabuğu: 2 yeni komut, modül kaydı, ACL, risk tablosu,
  - `s-island::notify` (yeni bildirim türü),
  - `s-developer` (kayıtlı portların salt okuma erişimi),
  - S Command, simge, i18n.
- **Etkilenen eski QA paketleri:** yalnız `qa-backup` (modül sayısı beklentisi). Island'a yalnız yeni bir bildirim türü eklendi; mevcut türlerin davranışı değişmedi ve `qa-desktop-island` türleri tek tek saymıyor. Diğer paketlerin kodu değişmedi.

## Kronoloji
1. Phase 23 kapanışı:
   - ADR-0034/0035 hizalandı,
   - gizlilik taraması yapıldı,
   - yerel commit `c64268f`.
2. Motor araştırması: resmî WebView2 belgeleri okundu; CEF belgeleri kısmen erişilemedi. Sonuç `docs/BROWSER_ENGINE_EVALUATION.md`'de.
3. `s-browser` çekirdeği ve birim testleri (14/14).
4. SBrowser.exe kabuğu:
   - Win32 + WebView2,
   - arayüz görünümü (gömülü dosyalar, CSP),
   - sekme görünümleri,
   - indirme, izin ve açılır pencere politikası,
   - Memory Saver,
   - görev yöneticisi,
   - oturum ve çökme koruması,
   - profiller ve gizli pencere,
   - boru geçidi.
5. Duman testleri, ilk bulgular ve düzeltmeler:
   - `window.chrome.webview` web sayfalarında tanımlı ama işlevsiz. Mesajlaşma kapalı, işleyici yok, ana makine nesnesi yok. QA etkisizliği doğrular.
   - Saldırgan sayfa `https://sbrowser.invalid` adresini çerçevede yükleyebiliyordu. Arayüz ana makinesi web sekmelerinde engellendi ve `FrameNavigationStarting` politikası eklendi.
   - Serde alan adları: `rename_all_fields = "camelCase"`.
6. S tarafı geçidi: `browser` modülü, `browser_status` / `browser_launch`, S Command girdileri, Island bildirimi.
7. Test modunda indirmeler test klasörüne yönlendirildi; önceden kullanıcının İndirilenler klasörüne gidecekti. Yalnız test modunda Memory Saver saat hızlandırıcısı eklendi (`S_BROWSER_TEST_CLOCK`).
8. `qa-browser`:
   - ilk çalıştırma 74/77; ikinci 88/89; üçüncü 111/119;
   - kalan sorunlar: ACL'e eklenmemiş komutlar, geçersiz modül kaynak adı (`SBrowser` → `sbrowser`), sentetik klavye olaylarının yerel kısayol yoluna ulaşmaması (MANUAL olarak işaretlendi).
   - Test bulgusu: aynı veri klasöründeki ikinci pencere ilk pencerenin WebView2 tarayıcı sürecine katılıyor (beklenen motor davranışı); test aracı uyarlandı.
   - Arama testi ilk sürümde DuckDuckGo'ya gerçekten bağlanmıştı; yerel çözümleme kontrolüyle değiştirildi. Bir kez gerçek bir arama sayfası yüklendi; hesap, form veya kişisel veri yoktu.
9. Belgeler: mimari, güvenlik modeli, performans bütçesi, ADR-0036, rehber.
