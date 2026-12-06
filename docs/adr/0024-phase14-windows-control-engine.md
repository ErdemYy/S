# ADR-0024 — Phase 14 Windows Control Engine (`s-control`)

- **Durum:** Kabul edildi (kullanıcı onayı, 2026-12-06)
- **Tarih:** 2026-12-06
- **İlgili:** ADR-0003 (frontend güvenilmez), ADR-0006 (yıkıcı işlemler iki adımlı), ADR-0007 (uydurma veri yok), ADR-0015 (Workspaces, `s-window`), ADR-0019 (Automation), ADR-0021 (Assistant onay kartları), ADR-0023 (Island, `s-desk`)
- **Araştırma:** `docs/WINDOWS_CONTROL_CAPABILITIES.md`

## Bağlam
S'nin desteklenen Windows işlevlerini gerçekten yönetebilmesi gerekiyordu: ses ve uygulama karıştırıcısı, ekran ve parlaklık, ağ ve radyolar, aygıtlar, güç, uygulama ve pencereler, dosya işlemleri, pano, ekran görüntüsü, Windows Ayarları. Kontroller Control Center'dan, Island'dan, Asistan'dan ve Otomasyon'dan erişilebilir olmalıydı.

Bunlar şu kısıtlar altında yapılmalıydı:
- normal kullanıcı yetkisi;
- yalnız belgelenmiş API;
- serbest komut, yol veya URI yok;
- her riskli işlem için onay;
- testlerde gerçek bilgisayara dokunmama.

## Karar
1. **Yeni crate `s-control` (katman 5).** Bağımlılıkları: `s-window` (pencere kimliği ve yerleştirme), `s-security` (onay jetonları, `ScopedPath`), `windows`.
   - **`model`:** yetenek kaydı sözleşmesi. Her yetenek şunları taşır: kimlik, alan, kullanılabilirlik, işlemler, risk, onay, son doğrulama, neden, Ayarlar yönlendirmesi, `redirectOnly`.
   - **`action`:** kapalı tipli `Action` kümesi (34 tür). Rust doğrulaması, **arka uç risk sınıflandırması** (`readOnly` / `direct` / `confirm` / `highRisk`) ve kaynak kuralları (`User` / `Assistant` / `Automation`).
   - **`engine`:** tek yol: doğrula → kaynak denetimi → risk.
     - `direct` hemen çalışır.
     - `confirm` / `highRisk` için önce bir plan oluşturulur: hedef parmak izi ve önizleme. Ardından tek kullanımlık, süreli ve eyleme bağlı bir jeton üretilir (`s-security::confirm`).
     - Yürütmede parmak izi yeniden hesaplanır; eski hedef reddedilir.
     - Ekran değişikliği 15 sn içinde korunmazsa geri alınır.
     - Uyku ve hazırda bekletme S'nin iptal edilebilir 10 sn geri sayımıyla yapılır.
     - Kapatma ve yeniden başlatma Windows'un kendi zamanlayıcısıyla yapılır (`InitiateShutdownW`, zorlama bayrağı yok) ve `AbortSystemShutdownW` ile iptal edilir.
   - **`files`:** yalnız izinli kökler (kayıtlı proje klasörleri) kullanılır. Ön yüze opak öğe kimlikleri verilir, yol hiç verilmez. Her işlemde şunlar uygulanır:
     - `ScopedPath` ile kök denetimi ve kimliğin yeniden doğrulanması;
     - reparse noktaları izlenmez;
     - `create_new` ile üzerine yazma yok;
     - silme yok;
     - yürütülebilir dosya açılmaz.
   - **`profiles`:** Akıllı Profiller. Yalnız desteklenen alanlardan oluşur. Plan adım adım gerçek desteği gösterir; her adımın sonucu ayrı raporlanır; geri alma garantisi verilmez.
   - **`store`:** tercihler, hızlı kart sırası, kullanıcının açıkça kaydettiği metin parçaları ve sınırlı geçmiş (yalnız tür ve sonuç). Kabuk bunları `app_meta`'ya yazar; şema değişikliği yoktur.
   - **`win`:** gerçek adaptörler (araştırma belgesindeki API'ler).
   - **`synth`:** test modu adaptörü. Okumalar gerçektir, her değişiklik benzetilir ve kaydedilir. Pencere eylemleri yalnız S'nin `testwin.exe` test penceresinde gerçektir.
2. **Ses Phase 13 hizmetindedir.** `s-desk` ses iş parçacığı uygulama oturumlarıyla (her istekte yeniden numaralandırılır, kapanmış oturum reddedilir) ve giriş aygıtı adlarıyla genişletildi. Paralel ses motoru yoktur, yakalama akışı açılmaz.
3. **Kabuk (`control_cmd.rs`) iş mantığı içermez.** Pencere etiketini denetler, girdiyi motora verir ve hataları çevirir. Diğer motorların sahip olduğu etkileri `Host` ile sağlar:
   - ses;
   - uygulama kayıt defteri ve `launcher`;
   - izinli kökler;
   - Focus, medya duraklatma, Island sessiz modu (`Extras`).

   Test modunda bu etkiler de benzetilir: kullanıcının sesi değişmez, program başlatılmaz.
4. **Asistan:** 10 tipli araç (2 okuma + 8 onaylı). Onaylı araçlar `prepare` aşamasında `s-control` planı (`Origin::Assistant`) üretir. Kart jetonu sunucu tarafında saklanır; yalnız kullanıcının onayı onu bir kez kullanır. Yerel Zekâ TR/EN niyetleri sabit kümelerle çalışır: uygulama ve pencere adları yalnız açık oturumlara veya pencerelere göre eşlenir, yol yoktur.
5. **Otomasyon:**
   - **Tetikleyici:** `desktopEvent` (şarj, pil, ses aygıtı, ekran düzeni). Kaynağı Phase 13 hizmetlerinin gözlediği geçişlerdir.
   - **Eylemler:** `setVolume`, `pauseMedia`, `setBrightness`, `lockComputer`. Dördü de S'nin dışında etki yarattığı için ADR-0019 kuralıyla her çalıştırmada onay ister.
   - **Yasak:** iş akışlarında kapatma, yeniden başlatma, uyku, bağlantı kesme, dosya taşıma ve ekran kipi değişikliği yoktur. Hem düğüm kümesinde hem `allowed_from(Automation)` içinde reddedilir.
6. **Island:** hızlı kartlar (parlaklık, Wi-Fi, Bluetooth, ses aygıtı, ekran görüntüsü) ve kısa canlı etkinlikler (parlaklık, ekran görüntüsü, bekleyen güç işlemi, ağ, ekran geri alma).
   - Radyo değişikliği Island içinde onay kartıyla yapılır.
   - Island yalnız okuma ve tipli eylem komutlarını çağırabilir; dosya, pano okuma ve pencere komutları kapalıdır.
7. **Bağlantılar:**
   - Atlas: Bilgisayar → Monitör / Ses çıkışı / Aygıt (gözlenmiş kanıt).
   - Timeline: isteğe bağlı `control.action` (varsayılan kapalı, yalnız tür).
   - S Command: görünümler, Ayarlar sayfaları, ekran görüntüsü.
   - Home: ses çıkışı, güç planı, bekleyen işlem.

## Sonuçlar
- Resmî API'si olmayan kontroller yalnız Windows Ayarları'nı açar ve bu `redirectOnly` olarak dürüstçe gösterilir: varsayılan ses aygıtı, gece ışığı, HDR, Bluetooth eşleştirme/bağlantı kesme, bölge yakalama.
- Windows 11 24H2'de Wi-Fi adları konum izni ister; S izni kendisi açmaz (`permissionRequired`).
- Bluetooth aygıtları PnP düğümlerinden listelenir. AEP sorgusu her seferinde ~30 sn radyo taraması yapıyordu. Bu yüzden bağlantı durumu "bilinmiyor" olarak gösterilir; aygıt pili hiç tahmin edilmez.
- Ekran kipi değişiklikleri yalnız dinamiktir (`CDS_UPDATEREGISTRY` yok); yeniden başlatma kayıtlı yapılandırmayı geri getirir. Çoklu ekran topolojisi geri dönüşü kaydedilen yollarla yapılır.
- Island paketi kontrol sözlüğü verisini içerir; boyutu birkaç on KB büyür.

## Reddedilen seçenekler
- **`IPolicyConfig` ile varsayılan ses aygıtını değiştirmek:** belgelenmemiş COM.
- **Bluetooth için IOCTL ile bağlantı kesmek:** desteklenen kullanıcı modu API'si değil.
- **Zorlamalı kapatma (`SHUTDOWN_FORCE_*`) ve süreç sonlandırma:** veri kaybı riski; yasak.
- **PowerShell veya `shutdown.exe` çağırmak:** serbest kabuk yasak.
- **Pano geçmişi veya sürekli izleme:** gizlilik; yasak.
