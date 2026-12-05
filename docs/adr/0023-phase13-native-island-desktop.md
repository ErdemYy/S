# ADR-0023 — Phase 13 Native S Island & Desktop Integration (`s-island`, `s-desk`)

- **Durum:** Kabul edildi (kullanıcı onayı, 2026-12-05)
- **Tarih:** 2026-12-05
- **İlgili:** ADR-0003 (frontend güvenilmez), ADR-0005 (gizli bilgi), ADR-0006 (yıkıcı işlemler), ADR-0007 (uydurma veri yok), ADR-0011 (S Island native pencere kararı), ADR-0012 (native kabuk), ADR-0013 (sistem okuyucuları), ADR-0015 (Workspaces / uygulama kaydı), ADR-0020 (Focus), ADR-0021 (Assistant onay modeli)

## Bağlam
ADR-0011 S Island'ı ana pencereden bağımsız, frameless, üst-orta konumlu bir native pencere olarak tanımladı. Phase 01B.1'de onaylanan Island ise yalnız ana pencere içindeki bir prototipti.

Phase 13 ihtiyaçları:
- Gerçek Island penceresi: kompakt, önizleme, açık, bildirim, bastırılmış ve gizli durumları.
- Etkinlikler arasında deterministik öncelik.
- Medya oturumları, sistem sesi, pil ve aygıt olayları.
- İsteğe bağlı ses görselleştirici.
- Genel kısayollar.
- Tam ekranda gizleme.
- İsteğe bağlı Dock.
- Windows ile başlatma.
- Asistandan uygulama, medya ve ses kontrolü.

Bunlar şu kısıtlar altında yapılmalıydı:
- Yeni collector yok.
- Başka süreçlere kanca veya enjeksiyon yok.
- Klavye kaydı yok.
- Mikrofon yok.
- Yönetici yetkisi yok.
- Island'a ana pencerenin izinleri kopyalanmaz.

## Karar
1. **İki yeni crate.**
   - **`s-island` (katman 4, saf):** I/O ve Windows API içermez. Kapsamı:
     - doğrulanmış masaüstü ayarları (`normalized()`: sınırlar, tekilleştirme, kısayolların kanonik biçimi; geçersiz kısayol → boş/kapalı);
     - etkinlik hakemi (`arbiter`);
     - bildirim politikası (`notify`);
     - monitör/DPI yerleşimi ve geri dönüş (`place`);
     - kısayol tanımları (`keys`);
     - tam ekran sınıflandırıcısı (`fullscreen`).
   - **`s-desk` (katman 5, Windows hizmetleri):** yalnız belgelenmiş API'ler. Kapsamı:
     - GSMTC medya oturumları (okuma ve oturumun bildirdiği yeteneklerle taşıma kontrolleri);
     - Core Audio uç nokta sesi, sessize alma ve aygıt olayları;
     - pil durumu;
     - `RegisterHotKey`;
     - süreç dışı WinEvent ile ön plan gözlemi;
     - S'nin kendi HKCU `Run` değeri;
     - S'nin kendi yüzeylerini etkinleştirmeden yerleştirme (`SWP_NOACTIVATE`, tool window).
   - Windows dışı derlemede `stub` modülü vardır; her şey "kullanılamıyor" döner.
2. **Kabukta tek hub (`desktop_cmd.rs`).** Tek bir işçi iş parçacığı olayları toplar:
   - mevcut engine olayları (Focus, AI, Assistant, Automation, Workspaces);
   - masaüstü olayları;
   - kullanıcı girdisi;
   - ayar değişikliği.

   İşçi olayları 30 ms birleştirir ve `IslandView` anlık görüntüsünü yeniden hesaplar. Görüntüyü yalnız `island` ve `main` pencerelerine yayar. Island hiçbir öncelik veya bildirim kararını kendisi vermez; yalnız çizer.
   - Bayat durum tutulmaz: biten etkinlik girdiden düşer.
   - Zamanlayıcı yalnız bildirim süresi dolması ve daralma animasyonu içindir.
   - Ön yüzde 1 sn'lik sayaç yalnız gerçek bir sayaç ekrandayken çalışır (Focus çalışırken veya medya çalarken).
3. **Öncelik:** onay bekleyen işlem > önemli sistem uyarısı > kullanıcının sabitlediği etkinlik > kullanıcı sırası (Focus / Otomasyon / AI / Medya) > boşta. Geçici bildirim birincil etkinliğin üstüne çizilir ve süresi dolunca aynı etkinliğe dönülür.
4. **Yeni collector yok.**
   - Sistem uyarıları System Engine önbelleğinden (`active_alerts()`) okunur.
   - Island görünürken `Client::Island` aboneliği mevcut örnekleyiciyi yavaş hızda tutar. Ana pencere gizliyken bile yalnız Island görünür olduğu sürece çalışır.
   - Medya, ses ve pil Windows'un kendi bildirimleridir; S örnekleme yapmaz.
5. **Pencereler ve yetenekler.**
   - **Ayrı sayfalar:** Island `island.html`, Dock `dock.html`. Ana uygulama paketi yüklenmez (Island ≈ 28 KB JS).
   - **Pencere özellikleri:**
     - aynı WebView2 kullanıcı veri klasörü, yani tek tarayıcı süreci;
     - çerçevesiz, şeffaf (kapsül opaktır, sahte cam yok);
     - görev çubuğu ve Alt+Tab dışı (`WS_EX_TOOLWINDOW`);
     - her zaman üstte (ayarlanabilir);
     - odak almadan gösterilir;
     - navigasyon koruması açık.
   - **Yaşam döngüsü:** Kullanıcı gizleyince pencere yok edilir. Bastırıldığında yalnız gizlenir.
   - **Capability'ler pencereye bağlıdır** (`capabilities/island.json`, `dock.json`). Island yalnız şunları çağırabilir:
     - kendi masaüstü komutları;
     - Asistanın `assistant_send`, `assistant_approve` ve `assistant_reject` komutları;
     - `listen`/`unlisten`.

     Her masaüstü komutu ayrıca `window.label()` denetler.
6. **Asistandan uygulama, medya ve ses kontrolü.**
   - Üç yeni tipli araç vardır: `launch_application` (Confirm), `control_media` (Low), `set_system_volume` (Low). Hepsi onay kartı ister.
   - **Uygulama kimliği:** Uygulama yalnız Workspaces kayıt defteri kimliğiyle (`k:<bilinen>` veya `c` + 16 hex) çözülür. Yol, komut satırı veya URL kabul edilmez.
   - **Başlatma:** `s_workspaces::launcher` özel uygulamanın parmak izini başlatmadan hemen önce yeniden doğrular.
   - **Doğrulama:** Başlattıktan 1,2 sn sonra sürecin yaşayıp yaşamadığı dürüstçe raporlanır.
   - **Yasaklar:** Araca istem gönderilmez, kurulum yapılmaz.
   - Yerel Zekâ (model gerekmez) TR ve EN niyetleri tanır. Belirsiz adda sorar.
7. **Genel kısayollar** yalnız `RegisterHotKey` ile alınır; klavye kancası yoktur.
   - Durum dürüstçe raporlanır: kayıtlı / kapalı / geçersiz / başka uygulama kullanıyor / AltGr çakışması / kullanılamıyor.
   - Win tuşu ve tek tuş reddedilir.
   - Kayıt ayar kaydıyla eşzamanlı yapılır, yanıt gerçek durumu taşır.
   - Varsayılanlar: Ctrl+Alt+Space (S Command), Ctrl+Alt+Shift+A (Asistan), Ctrl+Alt+Shift+I (Island), Ctrl+Alt+Shift+S (ana pencere). Shift içeren birleşim AltGr değildir; ilk sürümdeki Ctrl+Alt+A/I/S Türkçe-Q düzeninde AltGr karakterleriyle çakışıyordu. Değiştirilmemiş eski varsayılanlar `shortcuts.rev` ile bir kez taşınır, kullanıcının kendi seçimi korunur.
   - S kapanınca kayıtlar kaldırılır.
8. **Tam ekran** yalnız şu bilgilerle sınıflandırılır:
   - ön plan penceresinin dikdörtgeni ve monitörü;
   - pencerenin kabuğa veya S'ye ait olup olmadığı;
   - yürütülebilir adı (kullanıcı istisnaları için);
   - Windows'un `SHQueryUserNotificationState` değeri.

   Oyun sürecine dokunulmaz. Windows'un bildirmediği bazı özel (exclusive) tam ekran kipleri algılanamayabilir; bu belgelenmiş bir sınırdır.
9. **Ses görselleştirici** isteğe bağlıdır ve onay ister.
   - **Kaynak:** varsayılan çıkış aygıtının WASAPI loopback'i; mikrofon kullanılmaz.
   - **İşleme:** örnekler bellekte FFT ile banda indirgenir ve atılır. Disk, SQLite, Timeline veya ağa hiçbir şey gitmez.
   - **Ne zaman çalışır:** iş parçacığı yalnız Island görünür, bastırılmamış ve medya çalarken vardır.
   - **Sessizlik:** tek bir sessiz kare gönderilir ve çizim durur; sahte animasyon yoktur.
   - **Çizim:** Canvas2D, yalnız gerçek kare geldikçe yapılır.
10. **Bildirimler** yalnız Island'da gösterilir. Windows bildirim merkezi kullanılmaz (imzasız, paketlenmemiş uygulama); bu `nativeToasts: false` olarak dürüstçe raporlanır.
    - Politika: tür anahtarları, sessiz saatler, tam ekran bastırması, tekilleştirme, dakika başı sınır.
    - Redaksiyon: yol, belge içeriği, istem ve anahtar bildirimlere yazılmaz.
11. **Windows ile başlatma** kullanıcı onayıyla yalnız `HKCU\…\Run` altına S'nin kendi değerini (`"…\S.exe" --autostart`) yazar.
    - Test modunda bu değer izole `HKCU\Software\S-test-<etiket>\Run` anahtarına gider.
    - Hizmet ve yönetici yetkisi yoktur.
12. **Ayarlar** `app_meta`'da `desktop.settings` olarak saklanır. Varsayılanlar:
    - Island açık, küçük, minimal, üzerine gelince büyür;
    - Dock kapalı;
    - görselleştirici kapalı;
    - başlangıç kapalı;
    - kısayollar açık.

## Sonuçlar
- **Tepsi davranışı değişti.** Ana pencere tepsideyken Island açıksa paylaşılan WebView2 tarayıcısı Island için yaşar (ölçülen ≈ 124–147 MB, S süreç ağacı). Island kapalıyken Phase 02 garantisi aynen geçerlidir: tepside WebView yoktur (qa-native doğruladı).
- **Odak çalınmaz.** Island görev çubuğu ve Alt+Tab'da görünmez. Asistan hızlı girişi için tıklamayla klavye odağı alabilir; bu yüzden `WS_EX_NOACTIVATE` kullanılmaz. Önizleme ve yerleştirme hiçbir zaman etkinleştirmez.
- **Antigravity bilinen uygulama değildir.** Yalnız kullanıcının Workspaces'te kaydettiği özel uygulama olarak başlatılabilir.
- **Test yardımcıları değişti.** .NET'in `MainWindowHandle` sezgisi artık Island'ı seçebiliyor. Native test yardımcıları ana pencereyi `EnumWindows` ile başlığa göre bulur.
- **Bilinen WebView2 kısıtı.** Senkron bir IPC komutundan yeni WebView oluşturmak kilitlenir. Island'dan ana pencereyi yeniden oluşturan `desktop_open` bu yüzden async'tir.

## Reddedilen seçenekler
- **Island'ı ana pencerenin sahiplendiği (owned) pencere yapmak:** Ana pencere küçültülünce Island da gizlenirdi.
- **Düşük seviyeli klavye kancası (`WH_KEYBOARD_LL`):** Klavye kaydı yasak.
- **Oyun içi algılama için DLL / DirectX kancası:** Yasak (anti-cheat ve güvenlik).
- **Windows toast bildirimleri:** Kimliksiz, paketlenmemiş uygulamada güvenilir değil. Phase 20'de (ROADMAP revizyonu) kod imzalama ve paketlemeyle yeniden değerlendirilir.
- **Albüm görselini ağdan indirmek:** Yalnız oturumun verdiği yerel küçük resim kullanılır (`data:` URL).
