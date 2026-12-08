# S Voice — kurulum ve ilk deneme

Ses varsayılan olarak kapalıdır. Mikrofon yalnız sen başlattığında açılır. S ses kaydını diske, veritabanına veya günlüğe yazmaz.

## 1. Kur
1. **Ayarlar › Ses** bölümünü aç ve **Sesli komutlar** anahtarını aç.
2. **Modeller** listesinden sırayla kur:
   1. Konuşma çalışma zamanı
   2. Konuşma algılama (Silero)
   3. Whisper small (indirme yaklaşık 375 MB, çalışırken yaklaşık 720 MB bellek)
3. Her kurulumda boyutu ve kaynağı gösteren bir pencere çıkar. **İndir ve doğrula** demeden indirme başlamaz. Kısa kopmalarda indirme kendiliğinden kaldığı yerden sürer. S'yi kapatır veya indirmeyi iptal edersen o öğe baştan iner.
4. Whisper small satırında **Bu modeli kullan** seçili olmalı.

Whisper base daha küçüktür (160 MB indirme, yaklaşık 320 MB bellek) ve daha hızlıdır, ama kısa Türkçe komutları çoğunlukla yanlış yazar. Aynı beş test cümlesinde base 17 sözcüğün 12'sini, small 4'ünü yanlış yazdı. Ölçüm Windows'un Türkçe sesiyle yapıldı; gerçek konuşmada sonuç farklı olabilir.

## 2. Mikrofonu dene
1. **Windows mikrofon izni** satırı "İzin veriliyor" göstermeli. Göstermiyorsa Windows Ayarları › Gizlilik › Mikrofon bölümünden masaüstü uygulamalarına izin ver. S bu ayarı değiştirmez.
2. **Mikrofonu test et** düğmesine bas ve konuş. Düzey çubuğu 5 saniye hareket eder; bu sırada hiçbir şey tanınmaz veya gönderilmez.
3. Çubuk kıpırdamıyorsa **Mikrofon** listesinden doğru aygıtı seç.

## 3. Konuş
1. **Asistan** ekranında **Sesle sor** düğmesine bas.
2. Aşağıdaki cümlelerden birini söyle ve sus. S sessizliği algılayınca dinlemeyi bitirir.
   - "Bugün ne kadar çalıştım?"
   - "Bilgisayarımın durumunu göster."
   - "S projesinde nerede kalmıştım?"
   - "Claude'u aç." (önce metni kontrol etmen istenir)
   - "Sesi yüzde otuz yap." (önce metni kontrol etmen istenir)
   - "What is my CPU usage?"
   - "Show my active AI tasks."
3. Değişiklik isteyen cümlelerde duyulan metin ekrana gelir. Düzeltip **Gönder** diyebilir veya **Vazgeç**'e basabilirsin.
4. Onay kartları yalnız ekrandan onaylanır. Mikrofona "evet" demek onay sayılmaz.
5. Dinlemeyi iptal etmek için Esc'e bas.

## 4. İsteğe bağlı özellikler
| Özellik | Nerede | Bilmen gereken |
|---|---|---|
| Genel bas-konuş kısayolu | Ayarlar › S Island | Başka uygulamadayken de çalışır. |
| Sesli yanıt | Ayarlar › Ses › Sesli yanıtlar | Windows'ta kurulu sesleri kullanır. **Sesi dene** ile dinle. |
| Sohbet kipi | Ayarlar › Ses | Sesli yanıttan sonra yeniden dinler. S konuşurken dinlemez. |
| Geçici metin | Ayarlar › Ses | Konuşurken metni gösterir; daha çok işlemci kullanır. |
| Dinlerken diğer sesleri kısma | Ayarlar › Ses | Ne kadar kısılacağını Windows'un Ses › İletişim ayarı belirler. |
| "Hey S" (deneysel) | Ayarlar › Ses | Ayrı model ister. Model İngilizcedir. Windows'un Türkçe sesiyle yapılan denemelerde algılanmadı; gerçek sesle denenmedi. Bas-konuş kısayolunu kullan. |
| OpenAI ile tanıma | Ayarlar › Ses | Kapalı gelir. Asistan ayarlarında kayıtlı bir OpenAI anahtarı ve ayrı onay ister. Sesin OpenAI'a gider ve hesabından ücret alınır. |

## 5. Sorun olursa
| Gördüğün | Yapılacak |
|---|---|
| "Önce çalışma zamanını ve bir modeli kur" | 1. bölümdeki üç öğenin hepsi kurulu olmalı. |
| "Konuşma yardımcısı başlatılamadı" | `s-voice-worker.exe`, `S.exe` ile aynı klasörde olmalı. |
| Cümle yarıda kesiliyor | **Bitirme sessizliği** süresini artır. |
| Yanlış dil | **Tanıma dili**ni Otomatik yerine Türkçe yap. |

Sesi tamamen kapatmak için **Sesli komutlar** anahtarını kapat. Mikrofon, model ve yardımcı süreç kapanır. Modelleri aynı listeden kaldırabilirsin.
