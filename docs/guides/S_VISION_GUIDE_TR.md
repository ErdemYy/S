# S Vision — Kullanım Kılavuzu

S Vision; seçtiğiniz bir ekran alanını, pencereyi, ekranı veya resim dosyasını inceler. Metni **bu bilgisayarda** okur. İsterseniz, gönderilecek her şeyi gördükten ve onayladıktan sonra tek bir soruyu bir yapay zekâ modeline iletir.

## 1. Açma
1. **Ayarlar → Modüller** bölümünde *S Vision* modülü açık olmalıdır (varsayılan: açık ama etkin değil).
2. Sol menüden **Vision**'ı açın ve **S Vision'ı aç** düğmesine basın. Bu anahtar kapalıyken S hiçbir görüntü almaz.

## 2. Görüntü alma
| Yol | Ne olur |
|---|---|
| **Alan seç** | Ekran kararır. Fareyle bir dikdörtgen çizin. Esc veya sağ tık iptal eder. Klavyeyle de seçebilirsiniz: ok tuşları imleci taşır (Ctrl ile 1 piksel), Boşluk bir köşeyi sabitler, Enter seçimi ya da imlecin altındaki ekranı alır |
| **Ekran** | Seçtiğiniz ekranın o anki tek karesi alınır |
| **Pencere** | Program adıyla listelenen bir pencere seçilir. Simge durumundaki pencereler alınmaz |
| **Dosya** | Windows dosya penceresinden PNG, JPEG, WebP veya BMP seçilir |

"Yakalarken S'yi gizle" açıksa S penceresi bir anlığına küçülür ve geri gelir. Korumalı pencereler (ör. DRM'li video, parola yöneticileri) alınmaz veya siyah görünür; S bunu atlatmaz.

## 3. Görüntüyü düzenleme
- **Kırp, Gizle, Kutu, Vurgu, Ok, Yazı** araçları vardır. Ctrl+Z geri alır, Ctrl+Y yineler.
- **Gizle**, seçilen bölgeyi düz siyahla kapatır. Gönderilen veya kaydedilen kopya yeni bir görüntüdür; altındaki pikseller ve dosya bilgileri (EXIF, konum) içinde yer almaz.
- **Gönderilecek kopyayı göster**, modele gidecek görüntünün tam kendisini gösterir.
- **Farklı kaydet** yalnız sizin seçtiğiniz yere yazar. Özgün dosya değişmez.

## 4. Metni okuma
- **Metin** görünümünde *Metni oku*'ya basın. Kurulu Windows dil paketleri kullanılır; bu bilgisayarda yalnız Türkçe tanıyıcı kurulu.
- İngilizce tanıyıcı için: **Windows Ayarlar → Saat ve dil → Dil ve bölge → İngilizce dil paketi** (S bunu sizin yerinize kurmaz).
- Satırlar resmin üzerinde işaretlenir. Satırları kopyalayabilir, arayabilir veya gönderimden çıkarabilirsiniz.
- *Hassas olabilir* işaretleri (e-posta, telefon, kart, IBAN, T.C. kimlik, parola, IP) yalnızca ipucudur. Yanılabilir; görüntünün temiz olduğunu garanti etmez.

## 5. Yapay zekâya sorma
**Sor, Kod, Arayüz** ve **Çeviri** görünümleri aynı adımları izler:
1. **Ayarlar** görünümünde sağlayıcı ve modeli seçin. Model görüntüyü görebiliyorsa "görebilir" yazar. Bilinmiyorsa yalnız okunan metin gönderilebilir.
2. Soruyu yazın, görüntüyü veya metni dahil edip etmeyeceğinizi seçin ve **Hazırla**'ya basın. Bu aşamada hiçbir şey gönderilmez.
3. Onay kartında şunları görürsünüz: alıcı, yerel mi dış mı olduğu, gidecek görüntü, tam metin ve olası ücret. **Gönder** yalnız bu içeriği gönderir. Görüntüyü değiştirirseniz onay geçersiz olur.
4. Yanıtı kopyalayabilir, sesli dinleyebilir, Bilgi'ye not olarak kaydedebilir veya AI Center'da görev taslağına çevirebilirsiniz.

Yanıttaki komutlar hiçbir zaman çalıştırılmaz ve terminale yazılmaz. Arayüz incelemesi bir görüntü yorumudur; erişilebilirlik doğrulaması yerine geçmez.

## 6. Ses, Island ve kısayollar
- Asistan'a "bu hatayı açıkla" ya da "ekrandaki metni çevir" deyin: S yalnız doğru Vision görünümünü açar. Onayı her zaman ekranda siz verirsiniz.
- Island çalışan adımı gösterir; iptal etmenizi veya alan seçmenizi sağlar. Görüntüyü ve metni göstermez.
- **Ayarlar → Masaüstü → Kısayollar** bölümünden dört Vision kısayolu atanabilir. Hepsi varsayılan olarak boştur.

## 7. Geçmiş ve gizlilik
- Geçmiş kapalıdır. Açarsanız analizler `S verisi\vision` klasöründe **şifresiz** saklanır; görüntüler ancak ayrıca izin verirseniz saklanır.
- **Gizlilik** görünümü neyin nerede durduğunu gösterir. *Tümünü sil* onay ister.
- Studio'dan çıktıktan 5 dakika sonra görüntü bellekten atılır. S kapanınca hiçbir şey kalmaz.
- Uzak erişim (iPhone) Vision'a erişemez.

## 8. Sorun giderme
| Mesaj | Anlamı |
|---|---|
| "Bu pencere korumalı" | Program ekran görüntüsünü engelliyor; S bunu atlatmaz |
| "Metin tanıma bu dilde yok" | Dil paketi kurulu değil |
| "Dosya çok büyük" | En çok 40 MB veya 16 384 piksel kenar |
| "Önce bir model seçin" | Ayarlar görünümünde sağlayıcı ve model seçilmemiş |
| "Görüntü değişti" | Onaydan sonra düzenleme yapıldı; yeniden hazırlayın |
