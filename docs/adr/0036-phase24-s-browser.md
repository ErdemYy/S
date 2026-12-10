# ADR-0036 — Phase 24 S Browser: WebView2 Evergreen üzerinde bağımsız, düşük bellekli tarayıcı

- **Durum:** Kabul edildi — teknik kapsam (kullanıcı kararı, 2026-12-10; nihai ürün kabulü değil). Uygulanan kapsam `docs/reports/PHASE_24_REPORT.md` ile aynıdır; BRW-01…20 açık/desteklenmiyor kayıtları geçerlidir (BRW-18 kanıtla kapandı).
- **Tarih:** 2026-12-09
- **İlgili:** ADR-0003 (tipli IPC), ADR-0006 (onay jetonu), ADR-0007 (uydurma veri yok), ADR-0012, ADR-0017 (süreç kimliği doğrulamalı boru), ADR-0021 ve ADR-0035 (dış gönderim onayı), ADR-0031 (modül kaydı)
- **Belgeler:** `docs/BROWSER_ENGINE_EVALUATION.md`, `docs/BROWSER_ARCHITECTURE.md`, `docs/BROWSER_SECURITY_MODEL.md`, `docs/BROWSER_PERFORMANCE_BUDGET.md`

## Bağlam
Kullanıcı gerçek bir tarayıcı istiyor: sekmeler, profiller, gizli pencere, indirmeler, izinler ve düşük RAM. Tarayıcı motoru sıfırdan yazılamaz. S'nin kendi WebView2 profili ayrıcalıklıdır (Tauri IPC). İnternet içeriği bu profile ve bu yetkilere asla değmemelidir.

## Karar
1. **Motor:** Microsoft Edge WebView2 Evergreen Runtime, yalnız Stable kanal, `webview2-com` 0.39 ile doğrudan Win32 barındırma. Tauri/wry kullanılmaz. CEF ölçülmedi; gerekçe değerlendirme belgesinde (BRW-02).
2. **Ayrı program:** `SBrowser.exe` (`apps/browser`) ve saf çekirdek `s-browser` (katman 4). Ayrı veri klasörü (`%LOCALAPPDATA%\S\Browser`) ve ayrı WebView2 kullanıcı veri klasörü. S başlarken tarayıcı süreci başlamaz.
3. **Güven sınırı:** Tarayıcı arayüzü ayrı görünümde, ayrı InPrivate profilde ve `https://sbrowser.invalid` kökeninde çalışır, sıkı CSP ile.
   - Web sekmelerinde web mesajı, ana makine nesnesi ve başlatma betiği yoktur.
   - Arayüz kökeni web sekmesinde üst düzeyde ve çerçevede engellidir.
   - Gezinme politikası eşzamanlı ve izin listesiyle (`http`, `https`, `blob`, `about:blank`) uygulanır.
4. **S geçidi:** İki adlandırılmış boru vardır (bağlantı: S sunucu; komut: tarayıcı sunucu).
   - Yalnız aynı kullanıcı ACL'i yetmez. Karşı sürecin görüntü yolu S.exe'nin yanındaki eşiyle karşılaştırılır.
   - Tipli, sınırlı, bağlantı başına tek istek.
   - S'de `browser` modülü (isteğe bağlı) ve `browser_status` (salt okuma) ile `browser_launch` (düşük risk, tipli eylem) IPC komutları.
5. **AI:** Yeni sağlayıcı sistemi yok. Phase 23 `visual_plan`/`visual_run` görüntüsüz kullanılır.
   - Gönderilecek metnin tamamı ve SHA-256 özeti kullanıcıya gösterilir. Çalıştırma, özet tutarsa olur.
   - Sayfa metni güvenilmez veri olarak çitlenir; istek araçsızdır.
6. **Bellek:** Tembel oluşturma ve tembel geri yükleme, gerçek `TrySuspend` uykusu, denetleyiciyi kapatan atma, korumalı sekmelerde `MemoryUsageTargetLevel = LOW`. Muhafazakâr varsayılanlar: uyku 15 dk, atma kapalı. Güvenlik bayrağı yoktur.
7. **Uzantılar kapalı** (BRW-05). Parola yöneticisi ve otomatik doldurma kapalı (BRW-09). Varsayılan tarayıcı değiştirilmez.

## Sonuçlar
- Güvenlik güncellemeleri Microsoft'tan gelir; ek dağıtım boyutu yoktur. WebView2 Runtime yoksa tarayıcı açılmaz ve bunu söyler.
- Aynı veri klasöründeki pencereler tek WebView2 tarayıcı sürecini paylaşır (bellek kazancı). Test aracı bunu hesaba katar.
- Motorun taban süreçleri (tarayıcı, GPU, yardımcılar) her zaman vardır. Boş sayfa bellek hedefi bu tabanla ölçülür.
- WebView2'de sayfa içi bulma (Ctrl+F) motorun kendi arayüzüyle çalışır; Chrome Web Store ve DRM uyumu varsayılmaz.

## Değerlendirilen alternatifler
- **CEF (`cef-rs`):** Güvenlik güncellemesini ve yüzlerce MB'lık dağıtımı S'ye yükler; yeni bir yığın getirir.
- **Chromium çatallaması:** Tek kişilik ekip için bakım yükü sürdürülemez.
- **Tauri/wry penceresi:** Sekme başına denetleyici, profil, InPrivate, askıya alma ve indirme API'leri yok; ayrıca S'nin ayrıcalıklı yapısına fazla yakın.
