# ADR-0011 — S Island bağımsız bir native penceredir

- **Durum:** Kabul edildi (ürün kararı, Phase 01B.2). Uygulama: Phase 13c.
- **Tarih:** 2026-11-29
- **İlgili:** ADR-0001 (Tauri), ADR-0003 (tipli IPC), ADR-0007 (veri dürüstlüğü), ADR-0008 (3D ve talep üzerine render), FR-ISL, ARCHITECTURE §4, PERFORMANCE_BUDGET.

## Bağlam
Kullanıcı, S Island'ı MacBook çentiği ve Dynamic Island benzeri bir masaüstü deneyimi olarak istiyor. Bu deneyim ana S penceresi kapalıyken de ekranın üst ortasında yaşamalı.
Phase 01B.1 prototipinde Island, ana pencerenin içindeki bir bileşendi. Bu, görsel dili doğruladı ama ürün davranışını temsil etmez.

Windows'ta donanım çentiği yoktur. Sistem düzeyinde bir "island" API'si de bulunmaz. macOS'teki davranış birebir taşınamaz:
- Menü çubuğuna entegrasyon yoktur.
- Kamera çentiğinin etrafına sarılan bir yerleşim yoktur.
- Sistemin kendi canlı etkinlik çerçevesi yoktur.

## Karar
S Island, ana pencereden **bağımsız bir Tauri penceresidir** (`island`). Rust çekirdeği tarafından yönetilir ve ana pencere kapalıyken çalışır.

| Özellik | Karar | Windows notu ve sınırı |
|---|---|---|
| Konum | Varsayılan olarak etkin monitörün çalışma alanında üst orta. Kullanıcı yatay konumu ve hangi monitörde duracağını seçer. Konum monitör kimliğine göre saklanır. | Görev çubuğu üstteyse çalışma alanının (work area) içine yerleşir. Monitör bağlanıp çıkarıldığında konum yeniden hesaplanır. |
| Pencere | Frameless, görev çubuğunda görünmez (skip taskbar), yeniden boyutlandırılamaz. Boyutu durum makinesi belirler. | WebView2'de şeffaflık destekleniyor. Yuvarlak köşeler şeffaf zemin ve CSS ile yapılır. Windows 11'de DWM köşe tercihi ek olarak kullanılabilir; Windows 10'da köşeler CSS'e düşer. Akrilik veya Mica isteğe bağlıdır ve sürüme bağlıdır. Desteklenmeyen sistemde düz yüzeye geçilir. |
| Üstte kalma | Always-on-top **ayarlanabilir**; varsayılan açık. | Yükseltilmiş (yönetici) pencerelerin ve özel tam ekran yüzeylerin üstüne çıkamaz (UIPI). Bu bir hata değildir, belgelenmiş bir sınırdır. |
| Durumlar | `idle` (yalnız logo veya nokta), `compact` (tek satır etkinlik), `expanded` (ayrıntı ve eylemler). Geçişler token'lardaki yay eğrilerini kullanır; reduced motion'da yalnız saydamlık değişir. | Pencere boyutu her durum için bir kez değişir. Animasyon WebView içinde oynar, pencere kare kare yeniden boyutlandırılmaz. Böylece DWM titremesi önlenir. |
| Fare | Fareyle üzerine gelme genişletebilir (ayar: kapalı / gecikmeli / anında). Tıklama genişletir. Dışarı tıklama veya `Esc` daraltır. | İşlevsel alanın dışında fare olayları yutulmaz: şeffaf kenar boşluğu tıklamayı alttaki pencereye geçirir. Tam piksel hassasiyetinde geçirgenlik yoksa pencere kompakt boyuta küçültülerek aynı sonuç sağlanır. Bu, bir doğrulama spike'ı gerektirir. |
| Klavye | Global kısayol Island'a odak verir. Ok tuşları, `Enter` ve `Esc` çalışır. Odak çalınmaz: bildirim gelince Island odak almaz. | Etkinleştirmeden gösterme (show without activate) kullanılır. Odak yalnız kullanıcı istediğinde alınır. |
| Çoklu monitör ve DPI | Monitör başına DPI farkındalığı. Konum ve boyut mantıksal pikselde tutulur. | Farklı DPI'lı monitörler arasında taşınırken yeniden ölçeklenir. %100, 125, 150 ve 200 için QA zorunludur. |
| Tam ekran ve oyun | Ön plandaki pencere monitörü tamamen kaplıyorsa veya bir exclusive fullscreen uygulaması algılanırsa Island gizlenir. Çıkınca geri gelir. | Algılama `s-window` engine'inde olay tabanlıdır (ön plan değişimi olayı). Sürekli yoklama yapılmaz. Bazı borderless oyunlarda algılama sezgiseldir; kullanıcı istisna listesi tutulur. |
| Başlangıç | İsteğe bağlı olarak Windows başlangıcında çalışır; varsayılan kapalı. | Kullanıcı kapsamlı autostart kullanılır, yönetici yetkisi gerekmez (asInvoker). |
| İçerik | Aktif AI oturumları (yalnız desteklenen yerel kaynaklar), Focus timer, sistem uyarıları, otomasyon durumları, arka plan görevleri (iptal edilebilir) ve medya bilgisi. | Medya bilgisi Windows'un medya oturumu API'sinden (GSMTC) gelir ve yalnız destekleyen uygulamalarda vardır. Desteklenmeyen durumda `Availability::Unavailable` gösterilir (ADR-0007). |
| Kaynak | Boştayken render, zamanlayıcı ve yoklama yoktur. Güncellemeler olayla gelir. Uyarı metrikleri 5 sn aralıkla (ARCHITECTURE §6) ve yalnız Island görünürken alınır. | Hedef: boşta CPU yaklaşık %0. Bellek bütçesi Phase 13'te ölçülecek; ölçülmeden PASS denmez. |
| Güvenlik | Ayrı, en küçük capability seti: yalnız okuma komutları ve onaylı bir eylem alt kümesi. Riskli eylemler (silme, sonlandırma) Island'dan yalnız `plan_*` önizlemesini açar; yürütme ana pencerede onayla yapılır (ADR-0006). | — |

## Sonuçlar
- **Gelecekteki Phase 13c spike'ları:**
  - Tıklama geçirgenliği.
  - Şeffaflık ve köşelerin Windows 10 ile 11'de görünümü.
  - Tam ekran algılamanın doğruluğu (oyun listesiyle).
  - Show-without-activate davranışı.
  - Boştaki bellek ölçümü.
- **Bu fazdaki prototip:** `design/experience/` içindeki Island bileşeni onaylı görsel referanstır. Native davranışı **taklit ettiği iddia edilmez**. Bu fazda native Island geliştirilmez.
- **Reddedilen seçenekler:**
  - Ana pencerenin içinde Island: ana pencere kapalıyken çalışamaz.
  - Windows widget panosu: konum ve etkileşim denetimi yok.
  - Görev çubuğu araç çubuğu (deskband): Windows 11'de desteklenmiyor.
