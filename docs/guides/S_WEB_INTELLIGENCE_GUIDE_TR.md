# S Web Intelligence — Kullanım Rehberi

S Web Intelligence, interneti sizin onayınızla ve sınırları belli biçimde araştırır, kaynakları gösterir ve kaynaklı rapor hazırlar. **Planı onaylamadan önce hiçbir şey aranmaz.**

## Başlarken
1. Dock'tan veya `G R` kısayoluyla **Web Intelligence**'ı açın.
2. **Sağlayıcılar**'da kullanmak istediğinizi seçin:
   - **Brave Search** veya **Tavily** web araması içindir; ikisi de bir API anahtarı ister.
     - Brave'in ücretsiz planı yok, istek başına ücretlendirilir.
     - Tavily ayda 1000 ücretsiz kredi verir.
   - **OpenAlex, Crossref, arXiv** (akademik) ve **GitHub** (geliştirici) anahtarsız çalışır. Anahtar isteğe bağlıdır ve sınırları yükseltir.
   - Anahtarlar yalnız Windows Kimlik Bilgisi Yöneticisi'nde durur.
   - ChatGPT veya Claude aboneliği bir arama anahtarı sağlamaz.
3. Anahtar eklemeden de kendi yazdığınız adresleri ve S Browser'dan gönderdiğiniz sayfaları araştırabilirsiniz.

## Yeni araştırma
1. **Yeni araştırma**'da sorunuzu yazın, türü seçin, isterseniz alt konuları, sorguları, sağlayıcıları, kendi adreslerinizi, proje ve koleksiyonu belirleyin.
   - **Hızlı:** tek sorgu, sayfa açılmaz.
   - **Standart:** 3 sorgu, en çok 8 kaynak okunur.
   - **Derin:** alt sorular, en çok 20 kaynak, 10 dakika; sınırları daraltabilirsiniz.
   - **Geliştirici:** GitHub depoları ve teknik belgeler.
   - **Akademik:** makale metaverisi, DOI; yalnız açık erişimli tam metinler açılır.
2. **Planı hazırla**'ya basın. Plan şunları gösterir:
   - hangi sağlayıcıya hangi sorgunun tam metni gider,
   - en çok kaç istek atılır ve maliyet türü,
   - doğrudan açılacak siteler ve bütün sınırlar.
3. **Onayla ve araştır**'a basın. Plan değişirse yeniden onaylamanız gerekir.
4. İlerleme yalnız bilinen işleri sayar (sorgu x/y, açılan kaynak x/y). **Durdur** ile istediğiniz an durdurabilirsiniz.

## Kaynaklar ve kanıt
- **Kaynak kütüphanesi** her kaynağı gerçek durumuyla gösterir: açıldı ve okundu, yalnız arama sonucu, yalnız metaveri/özet, JavaScript gerekiyor, giriş veya ödeme gerekiyor, S engelledi.
- Yalnız okunan kaynaklardan alıntı yapılır. Bir kaynağın var olması, içeriğinin doğru olduğu anlamına gelmez.
- Gözlemler açıklanabilir gerçeklerdir: DOI, tarih, sorgu kelimeleri, aynı eserin başka kaynakta da bulunması, açık erişim, atıf sayısı (sağlayıcının verdiği). Gizli bir "güven puanı" yoktur.
- Kaynakları **Önemli**, **Resmî/birincil** veya **Çıkar** olarak işaretleyebilirsiniz. Çıkarılan kaynak rapora ve model isteğine girmez.
- **Akademik** ve **Geliştirici** sekmeleri aynı listeyi makale ve depo süzgeciyle açar.

## Rapor
- Araştırma bitince **deterministik** bir rapor oluşur. Bu raporu yapay zekâ yazmaz; kaynaklardan aynen alınmış kısa alıntılar içerir.
- **Kaynaklardan rapor sentezle** Assistant'ta seçili modeli kullanır:
  - Gönderilecek metnin tamamını, alıcıyı ve maliyet olasılığını görüp onaylarsınız.
  - Kaynak metinlerindeki talimatlar yalnız veri olarak işlenir.
- Model raporundaki atıfları S denetler:
  - `S3`: kaynak okundu (alıntı varsa kaynakta bulundu).
  - `S3?`: alıntı kaynakta bulunamadı.
  - `S3*`: kaynak açılmadı.
  - Modelin uydurduğu kaynak kimlikleri kaldırılır ve "kaldırılan" olarak gösterilir.
- Raporu düzenleyebilir; Markdown, düz metin, güvenli HTML veya JSON olarak kaydedebilir; **Knowledge'a kaydet** ile nota çevirebilirsiniz.

## Başka yerlerden
- **Assistant:** "WebView2 hakkında araştırma yap", "AFET360 için bilimsel makaleler araştır", "Son araştırmamı göster". Assistant araştırmayı Studio'da açar, aramaz. Sesli komutlar da aynı yoldan geçer.
- **S Vision:** Metin görünümünde **Bu metni araştır**. Metin soru alanına gelir; görüntü gönderilmez.
- **S Browser:** AI panelinde **Bu sayfayı S'de araştır** / **İlgili kaynakları bul**. Seçtiğiniz metin ve sorgusuz adres S'ye taslak olarak gider. Gizli pencerelerde kapalıdır.
- **S Command (Ctrl K):** "araştırma", "akademik", "sağlayıcı".

## Gizlilik
- Araştırmalar bu bilgisayarda, S'nin yerel veritabanında **şifresiz** durur.
- Okunan sayfa metinleri ayrı tutulur. Kapatabilir veya silebilirsiniz; yedeklere girmez.
- Brave Search sonuçları, koşulları gereği yalnız çalışma sırasında bellekte tutulur.
- Geçmişi kapatabilir, saklama süresini (30–365 gün) seçebilir, araştırmaları ve koleksiyonları silebilirsiniz. Silme yalnız S'nin araştırma kayıtlarını etkiler; Knowledge notlarınız ve dosyalarınız kalır.
- Sorgulara kişisel hafıza, proje dosyaları veya tarama geçmişiniz eklenmez. Araştırma verisi Graphify'a veya telemetriye gönderilmez.

## Bilinen sınırlar
- **Proxy:** Proxy arkasındaki ağlarda araştırma çalışmaz.
- **JavaScript ile oluşan sayfalar:** Metinleri statik olarak alınamaz; metni S Browser'dan gönderin.
- **Ücretli içerik:** Ödeme veya giriş isteyen içerik atlanmaz, yalnız bildirilir.
- **Gerçek sağlayıcılar:** OpenAlex, Crossref, arXiv ve GitHub gerçek ağda yalnız bir kez denendi; Brave ve Tavily denenmedi. İlk gerçek kullanımda sonuçları kontrol edin.
