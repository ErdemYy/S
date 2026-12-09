# S Vision — Gizlilik ve Güvenlik Modeli (Phase 23)

Mimari: `docs/VISION_ARCHITECTURE.md` · ADR-0034, ADR-0035 · Genel kurallar: `docs/SECURITY_MODEL.md`

## 1. İlkeler
1. **Görüntüyü kullanıcı başlatır.** Arka planda, zamanlanmış veya sesle kendiliğinden yakalama yoktur. Kısayol yalnız görünür bir adım açar.
2. **Varsayılan kapalı.** Modül açık olsa bile S Vision ayrı bir anahtarla açılmadıkça komutlar `errors.vision.off` ile reddedilir.
3. **Varsayılan olarak hiçbir şey diske yazılmaz.** Görüntü bellektedir. Geçmiş kapalıdır; görüntü saklama ayrı bir izindir.
4. **Dışarı çıkış yalnız görülmüş ve onaylanmış bir planla olur.** Bu kural metin için de geçerlidir: okunan metni göndermek de paylaşımdır.
5. **Görüntüdeki içerik veridir.** Görüntüdeki talimatlar, dosya meta verisi ve modelin yanıtı S için komut değildir.

## 2. Onay ekranında gösterilenler
- Gönderilecek görüntünün kendisi: maskeler işlenmiş yeni PNG/JPEG, boyutu, piksel ölçüsü ve kaç gizleme içerdiği.
- Gönderilecek istem ve sistem talimatı (birebir).
- Okunan metin, kullanıcı tarafından düzenlenmiş hâliyle.
- Varsa proje bilgisi (yalnız ad ve teknolojiler).
- Sağlayıcı, model ve alıcı adres. Dış veya yerel olduğu açıkça yazar.
- Ücret: ücretli sağlayıcıda, yayımlanmış formülü olan sağlayıcılar için görüntü token üst tahmini ve en çok yanıt token'ı. S fiyatı bilmez ve bunu söyler.

## 3. Onayın bağlı olduğu şeyler
Jeton tek kullanımlıktır ve 5 dakika geçerlidir. Şunlara bağlıdır: sağlayıcı, model, uç nokta, sistem metni, istem ve görüntü SHA-256'sı.

Şu durumlarda jeton geçersiz olur:
- görüntüde yeni bir düzenleme,
- ayar veya metin değişikliği (ön yüz planı geri çeker),
- iptal,
- ikinci kullanım.

Gönderimden hemen önce görüntü yeniden üretilir ve SHA-256 karşılaştırılır.

Ses, Island, otomasyon ve uzak cihazlar plan oluşturamaz ve onaylayamaz. Island yalnız alan seçiciyi açabilir ve iptal edebilir.

## 4. Gizleme
- Gizleme düz siyah ve opaktır; her zaman en son boyanır. Kırpma görüntünün kendisini küçültür.
- Gönderilen ve kaydedilen kopya yeni bir görüntüdür: gizlenen piksellerin özgün değerlerini, meta veriyi (EXIF, konum, metin parçaları) veya katmanları taşımaz.
- Hassas veri ipuçları:
  - Kapsananlar: e-posta, telefon, kart (Luhn), IBAN, T.C. kimlik (sağlama), anahtar/parola/jeton, IP adresi.
  - Bunlar basit kalıplardır. Arayüz bunun yanılabileceğini ve görüntünün temiz olduğunu garanti etmediğini her seferinde söyler. Hiçbir şey otomatik gizlenmez.

## 5. Yakalama sınırları
- Korumalı içerik (`SetWindowDisplayAffinity`), DRM ve güvenli masaüstü atlatılmaz. Kare "korumalı" veya "tek renk" olarak işaretlenir ya da yakalama reddedilir.
  - `WDA_*` bayrakları bir güvenlik garantisi değildir; S bunu yalnız "Windows bu pencereyi vermedi" bilgisi olarak kullanır.
- Pencereler program adıyla listelenir; başlıkları okunmaz.
- Alan seçici yalnız açık olduğu sürece fare ve klavye girdisi alır. Genel klavye kancası ve sürekli fare kancası yoktur.
- Uzak erişim Vision'a yol açmaz: uzaktan izleme, video veya ekran görüntüsü yoktur.

## 6. Geçmiş
- Kapalıdır. Açılırsa şunlar saklanır: başlık, okunan metin, yanıt, sağlayıcı, model, zaman ve kullanıcının bağladığı proje, not veya görev.
- Görüntü saklama ayrı bir izindir; düzenlenmiş görüntü PNG olarak saklanır.
- Sınırlar: 200 kayıt, 200 MB görüntü, 1–365 gün saklama.
- Yer: `<veri>/vision/`, **şifresiz**. S Backup'a girmez.
- Silme dosyayı kaldırır; fiziksel güvenli silme garantisi yoktur.

## 7. Yerel modeller
S model indirmez veya kurmaz. Ollama modeli için gösterilen bilgiler (aile, parametre, niceleme, lisans) modelin kendi `/api/show` yanıtından gelir. Model yalnız istek sırasında yüklenir; S açılışta model yüklemez.

## 8. Risk incelemesi (brief §24)
| Risk | Önlem |
|---|---|
| Yetkisiz veya gizli yakalama | Yalnız ana pencereden veya görünür seçiciden; varsayılan kapalı; Island ve kısayol yalnız görünür adım; uzak yol yok |
| Pencereler arası sızıntı | Pencere karesi yalnız o pencerenin dikdörtgeni; üstteki başka pencereler görünür. Bu yüzden önizleme gösterilir |
| Korumalı içeriği atlatma | Display affinity ve güvenli masaüstü denetimi; tek renk karede uyarı |
| Sınırsız yakalama boyutu | 16 384 kenar ve 40 MP; paylaşım 2048 ve 4 MB |
| Sıkıştırma bombası, bozuk dosya | Ayrı yardımcı süreç, Job Object 640 MB, başlık denetimi, ayırma sınırı, 20 sn |
| Zararlı OCR metni, görsel istem enjeksiyonu | Metin `<image_text>` içinde ve "güvenilmez malzeme" kuralıyla; araç yok; yanıt düz metin |
| Ekran görüntüsü sızıntısı, geçici dosya | Görüntü bellekte; geçici dosya yok; geçmiş isteğe bağlı |
| Yetkisiz sağlayıcıya aktarım, eski onay | SHA-256'ya ve uç noktaya bağlı tek kullanımlık jeton; kendiliğinden başka sağlayıcıya geçiş yok |
| Sınırsız GPU kullanımı | GPU dokusu yok; GDI tek kare |
| Uzaktan yakalama, eklenti kötüye kullanımı | Uzak geçitte Vision yok (birim testi); üçüncü taraf eklenti yok (ADR-0031) |
| Terminal komutu enjeksiyonu | Studio terminal veya kontrol komutu çağıramaz (birim testi); görev taslağı salt okunur |
