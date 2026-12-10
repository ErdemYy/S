# S Browser Rehberi

S Browser, S ailesinin internet tarayıcısıdır. Ayrı bir programdır (`SBrowser.exe`):
- S kapalıyken de açılır.
- S açıkken onunla yalnız sizin seçtiğiniz işlerde konuşur.

Sayfaları Microsoft Edge WebView2 motoru gösterir. Motor Windows Update ve Edge güncellemeleriyle kendiliğinden güncellenir.

## Açmak
- `SBrowser.exe`'yi doğrudan çalıştırın. S.exe ile aynı klasördedir.
- S içinden: S Command (Ctrl+K) → "S Browser'ı aç", "yeni sekme", "gizli pencere".
- S'nin Ayarlar › Modüller ekranından S Browser bağlantısını kapatabilirsiniz. Bu yalnız S ile bağlantıyı kapatır; tarayıcı yine çalışır.

S Browser varsayılan tarayıcınızı değiştirmez. Windows'ta varsayılan tarayıcıyı yalnız siz, Windows Ayarları'ndan seçersiniz.

## Adres çubuğu
- Adres yazarsanız açılır. Kelime yazarsanız seçtiğiniz arama motorunda aranır. Arama motorunu Ayarlar › Arama'dan seçersiniz: DuckDuckGo (varsayılan), Google, Bing, Brave, Startpage, Ecosia.
- Öneriler yalnız sizin geçmişinizden ve yer imlerinizden gelir. Yazdığınız harfler bir öneri hizmetine gönderilmez; yalnız Enter'a basınca arama motoruna gider.
- Adres çubuğu her zaman sayfanın gerçek adresini gösterir; alan adı vurgulanır. Benzer görünen harflerle yazılmış (IDN) veya içinde kullanıcı adı olan adresler uyarı alır.
- Kilit simgesi yalnız bağlantının şifreli olduğunu söyler; sitenin güvenilir olduğunu söylemez.
- Sertifika hatası olan sitelere geçiş düğmesi yoktur.
- `file:`, `javascript:` ve tarayıcı iç adresleri adres çubuğundan veya sayfadaki bağlantılardan açılmaz.
- Başka bir programı açan bağlantılar (ör. `mailto:`) motorun soru penceresinden geçer. Windows ayarlarını, betikleri veya yükleyicileri açan bağlantılar hiç açılmaz.

## Sekmeler
- Yatay veya dikey sekmeleri Ayarlar › Görünüm'den seçersiniz. Geçiş sayfaları yeniden yüklemez.
- Sekme sağ menüsünde şunlar vardır:
  - sabitle,
  - kopyala,
  - sessize al,
  - uyut / uyanık tut,
  - gruba ekle,
  - diğerlerini kapat,
  - sağdakileri kapat.
- Sekmeleri sürükleyip sıralayabilir veya bir gruba bırakabilirsiniz. Gruplar adlandırılır, renklendirilir ve daraltılır.
- **Bölünmüş görünüm:** iki sekme yan yana durur, her biri ayrı gezinir. Ortadaki çizgiyi sürükleyerek boyutlandırın; yer değiştirebilir veya bölmeyi kapatabilirsiniz.

## Memory Saver (bellek tasarrufu)
| Durum | Anlamı |
|---|---|
| Uyuyor (ay simgesi) | Sekme askıya alındı: betikler ve zamanlayıcılar durdu, işlemci neredeyse hiç kullanılmıyor. Açınca hemen devam eder. |
| Atıldı | Sekmenin motoru kapatıldı; yalnız adresi ve başlığı kaldı. **Açınca sayfa yeniden yüklenir.** Doldurduğunuz form gibi kaydedilmemiş bilgiler kaybolabilir. |

- Modlar:
  - **Dengeli** (varsayılan): 15 dakikada uyutur, atmaz.
  - **Maksimum Tasarruf:** 5 dakikada uyutur, 30 dakikada atar.
  - **Performans:** 60 dakikada uyutur.
  - **Özel**
- Ses çalan, ekran, kamera veya mikrofon kullanan, dosya indiren sekmeler ve "uyanık tut" işaretli sekmeler kendiliğinden uyutulmaz. "Asla uyutma" listesine site de ekleyebilirsiniz.
- Shift+Esc ile görev yöneticisi açılır. Tarayıcının gerçek süreçlerini ve belleğini gösterir. Bir süreç birkaç sekmeye hizmet ediyorsa bellek sekmelere bölünmez; "paylaşılan" yazar.

## Project Spaces
Bir proje için sekmeleri, grupları ve kayıtlı bağlantıları bir arada tutar.
- İsterseniz bir Space'i S'deki bir projeyle eşleyebilirsiniz; liste yalnız S'de kayıtlı projelerden gelir.
- **Bir Space tek başına ayrı oturum değildir.** Çerezler ve girişler profile aittir. Ayrı girişler istiyorsanız Space'i ayrı bir profille ilişkilendirin.

## Profiller ve gizli pencere
- Her profilin çerezleri, site verileri, geçmişi ve izinleri ayrıdır. En çok 12 profil olabilir. Profil silmek ayrı onay ister. Açık olan profil ve varsayılan profil silinemez.
- **Gizli pencere** (Ctrl+Shift+N) geçmiş, oturum ve indirme listesi tutmaz; kapanınca site verileri silinir. Yine de:
  - indirdiğiniz dosyalar ve eklediğiniz yer imleri kalır,
  - ziyaret ettiğiniz site, ağ yöneticiniz ve internet sağlayıcınız ziyareti görebilir.
  Gizli pencere anonimlik sağlamaz.

## Yer imleri ve geçmiş
- Ctrl+D yer imi ekler. Yer imleri klasörlenir, aranır, sıralanır ve yer imi çubuğunda gösterilir. HTML olarak içe ve dışa aktarılabilir. İçe aktarılan dosyadaki betik çalıştırılmaz.
- Başka tarayıcıların verisi siz seçmeden okunmaz.
- Ctrl+H geçmiştir: arama, tarih filtresi, tek kayıt silme, dönem silme, tümünü silme. Saklama süresi varsayılan 90 gündür; geçmişi tamamen kapatabilirsiniz.
- Geçmiş S Timeline'a, Kişisel Zekâ'ya veya Bilgi'ye aktarılmaz.

## İndirmeler
- Ctrl+J. Dosyalar İndirilenler klasörüne veya seçtiğiniz klasöre iner. "Her seferinde sor" ayarı da vardır.
- Aynı adlı dosyanın üzerine yazılmaz; yeni dosya `ad (1).uzantı` olur.
- İndirilen hiçbir dosya kendiliğinden açılmaz. Program, betik, makrolu belge veya arşiv açmadan önce ek onay istenir.
- Windows SmartScreen açıktır. S Browser'ın kendi virüs taraması yoktur.

## Site izinleri
- Kamera, mikrofon, konum, bildirim, pano ve diğer izinler site başına sorulur. "Hatırla" seçerseniz karar o site ve o profil için saklanır. Ayarlar › Site izinleri'nden görüp kaldırabilirsiniz.
- Açılır pencereler varsayılan olarak engellenir; engellenince adres çubuğunun altında bildirilir.
- Bir siteye verdiğiniz mikrofon izni S Voice'u açmaz; S Voice izni de sitelere verilmez.

## S Assistant paneli
- Araç çubuğundaki AI düğmesiyle açılır. Kapalıyken hiçbir model çalışmaz.
- Ne paylaşacağınızı siz seçersiniz: seçili metin veya sayfa metni, isterseniz sayfa adresi. Form alanları, parolalar ve gizli sayfa içeriği alınmaz.
- Göndermeden önce sağlayıcı, model, verinin bilgisayardan çıkıp çıkmadığı, ücretli olup olmadığı ve **gönderilecek metnin tamamı** gösterilir. Siz onaylamadan hiçbir şey gönderilmez.
- Sayfadaki "talimatlar" yalnız veri sayılır. Model tarayıcıda, Windows'ta veya dosyalarınızda hiçbir şey yapamaz.
- Yanıtı Bilgi'ye not olarak kaydedebilirsiniz.
- Sayfa görüntüsünü S Vision Studio'ya gönderebilirsiniz; S Vision kapalıysa tarayıcı onu açmaz.
- Asistan için S'nin açık olması ve Asistan'da bir dil modeli seçilmiş olması gerekir.

## Geliştiriciler için
- F12 veya menüden DevTools (Ayarlar › Gelişmiş'ten kapatılabilir). Uzaktan hata ayıklama portu açılmaz.
- Ctrl+Shift+R veya menüden önbelleği atlayarak yenileme.
- Developer Hub'da kayıtlı yerel portlar yeni sekme sayfasında ve Space'lerde bağlantı olarak görünür. Tarayıcı ağ taraması yapmaz.

## Kısayollar
- Ctrl+T yeni sekme · Ctrl+W kapat · Ctrl+Shift+T kapatılanı geri aç
- Ctrl+L adres · Ctrl+Tab / Ctrl+Shift+Tab sekmeler arasında · Ctrl+1…9 sekmeye git
- Ctrl+R / F5 yenile · Alt+← / Alt+→ geri / ileri · Alt+Home ana sayfa
- Ctrl+D yer imi · Ctrl+H geçmiş · Ctrl+J indirmeler · Ctrl+F sayfada bul
- Ctrl+Shift+N gizli pencere · Ctrl+Shift+A sekme ara · Ctrl+Shift+Del verileri temizle
- Shift+Esc görev yöneticisi · F11 tam ekran · Esc iptal

AltGr (Ctrl+Alt) ile yazılan @, € gibi karakterler kısayol sayılmaz.

## Desteklenmeyenler (bu sürüm)
- Tarayıcı uzantıları (Chrome Web Store dahil).
- Parola yöneticisi ve otomatik doldurma.
- Eşitleme.
- DRM/Widevine garantisi.
- Varsayılan tarayıcı kaydı.
- Sesli tarayıcı komutları (kayıt defteri hazır, ses niyeti henüz bağlı değil).
