# S Session Studio Kılavuzu

Session Studio, çalışma ortamınızı hatırlar: hangi uygulamalar nerede duruyordu, hangi sekmeler, hangi terminal, sıradaki iş neydi. Açmak için Dock'taki **Session Studio** veya `G` ardından `J`.

## Oturum kaydetme
1. **Oturum kaydet** sekmesini açın.
2. Ad verin; isterseniz proje ve çalışma alanı seçin.
3. Kaydedilecekleri işaretleyin. Açık pencereler ve S terminalleri işaretli gelir; kalanı siz seçersiniz.
4. Sekme eklemek için **Açık sekmeleri oku** deyin ve tek tek işaretleyin. Adreslerin `?` sonrası silinir; gerekiyorsa "Adreslerin tamamını sakla"yı açın.
5. **Kaydet**.

Listede "S'nin tanımadığı uygulama" yazıyorsa önce Workspaces › Uygulamalar'dan ekleyin. Simge durumundaki pencerenin yeri kaydedilemez.

## Oturumu hazırlama
1. Oturumda **Hazırla** deyin. Önizleme ne olacağını gösterir; henüz hiçbir şey açılmaz.
2. İstemediğinizi çıkarın. Aynı uygulamanın birden çok penceresi açıksa hangisi olduğunu seçin.
3. **Onayla ve hazırla**.
4. Geliştirme servisleri kendiliğinden başlamaz: her birinde **Gözden geçir** → **Onayla ve başlat**.

- Açık pencere, terminal, servis veya sekme ikinci kez açılmaz.
- Yalnız etkin sekme yüklenir; diğerleri siz tıklayana kadar bellek harcamaz.
- Terminal boş açılır; eski komutlar yinelenmez.
- AI görevleri ve araştırmalar bağlantı olarak gösterilir; devam etmek ayrı onaydır.
- **İptal** başlamamış adımları durdurur; açılmış hiçbir şeyi kapatmaz.

"Kısmen hazır" bazı kaynakların açılamadığını söyler; nedeni adımın altında yazar.

## Revizyon ve karşılaştırma
Oturum ayrıntısında **Revizyon kaydet** o anki içeriği saklar; **Buna dön** eski içeriği geri getirir (şimdiki de saklanır). **Karşılaştır** iki oturum veya revizyon arasındaki farkı gösterir. Revizyon, dosyalarınızın yedeği değildir.

## Şablonlar
Altı hazır şablon vardır. Şablon bir şey kurmaz; kurulu olmayan uygulamayı "kurulu değil" diye gösterir. Kendi oturumunuzu **Şablon yap** ile şablona çevirebilirsiniz.

## Yarıda kalırsa
S hazırlama sırasında kapanırsa **Kurtarma** sekmesinde görünür. **Kalanı önizle** yalnız tamamlanmamış adımları seçer; hiçbir şey kendiliğinden yinelenmez.

## Asistan ve ses
"Son çalışma ortamımı göster", "AFET360 projesinin çalışma oturumunu hazırla", "Çalışma oturumumu kaydet" gibi istekler ilgili ekranı açar. Onayı her zaman ekranda siz verirsiniz.

## Gizlilik
Kaydedilmeyenler: ekran görüntüsü, pencere başlığı, pano, terminal çıktısı, komut geçmişi, çerez, parola, belge içeriği, gizli pencere. Oturumlar bu bilgisayarda S'nin **şifresiz** veritabanındadır; notlara parola yazmayın. Yedeklemede "Çalışma oturumları" kategorisi vardır.

## Sınırlar
- Uygulamanın içindeki açık dosya veya imleç yeri geri gelmez; yalnız uygulama ve pencere yeri.
- Windows sanal masaüstleri desteklenmez.
- Diğer tarayıcıların sekmeleri okunmaz.
- Docker Compose oturumla başlatılmaz; Geliştirici Merkezi'nden başlatın.
