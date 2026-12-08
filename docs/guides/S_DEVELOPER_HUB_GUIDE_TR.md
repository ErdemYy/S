# Geliştirici Merkezi ve S Terminal — Kullanım Kılavuzu

Açmak için: Dock › **Geliştirici Merkezi**, `G` sonra `V`, ya da `Ctrl K` ile "terminal", "git", "port" yazın. Merkez yalnız S'ye kaydettiğiniz projeleri okur.

## Görünümler
| Görünüm | Ne işe yarar |
|---|---|
| Genel bakış | Seçili projenin dalı, araçları, çalışan işleri, son sonucu |
| Proje ortamı, Çalışma ortamları, Bağımlılıklar | Gereken sürümler, betikler, sanal ortamlar, paketler |
| Git | Değişiklikler, dallar, commit'ler; hazırlama ve commit |
| GitHub | PR, issue, Actions, sürümler (izin verirseniz) |
| Çalıştırma profilleri, Test ve derleme | Sunucu, test ve derleme başlatma; sonuçlar |
| Yerel servisler | Hangi program hangi portu dinliyor |
| Docker, WSL | Container'lar ve Linux sistemleri |
| Araçlar, Graphify, Terminal | Kurulu araçlar, kod grafiği özeti, terminaller |

## Terminal açmak
1. **Terminal** görünümünde kabuğu ve klasörü seçip **Terminal aç**'a basın. Terminal ayrı pencerede açılır.
2. Kurulu olmayan kabuklar listede nedeniyle birlikte soluk görünür.

| Tuş | İşlev |
|---|---|
| `Ctrl+Shift+T` / `Ctrl+Shift+W` | Yeni terminal / oturumu kapat |
| `Ctrl+Shift+D` | Ekranı ikiye böl veya bölmeyi kaldır |
| `Ctrl+Shift+F` | Ara |
| `Ctrl+Shift+P` | Bütün komutlar |
| `Ctrl+Tab` | Sonraki oturum |
| `Ctrl+Shift+C` / `Ctrl+V` | Kopyala / yapıştır |
| `Ctrl` `+` / `Ctrl` `-` | Yazı boyutu |

- Birden çok satır yapıştırırsanız S önce metni gösterir; çünkü her satır sonu bir komutu çalıştırabilir.
- Pencereyi kapatırken programların arka planda sürmesini isteyebilirsiniz. Merkezdeki Terminal görünümü bunları gösterir.
- S yazdıklarınızı ve ekrandaki çıktıyı kaydetmez. Bir bölümü Asistan'a sormak için metni seçip `Ctrl+Shift+P` › **Seçimi Asistan taslağına ekle**'yi kullanın; metin yalnız yazma kutusuna gelir.

## Bir test veya sunucu başlatmak
1. **Çalıştırma profilleri**'nde bir öneri seçin veya **Yeni profil**'e basın.
2. Parametreleri her satıra bir tane yazın. `|`, `>` ve `&&` çalışmaz; arada kabuk yoktur.
3. **İncele ve başlat**: S hangi programı, hangi klasörde, hangi parametrelerle çalıştıracağını gösterir. Onayladığınızda proje kodu **sizin Windows haklarınızla** çalışır; yalnız güvendiğiniz projelerde onaylayın.
4. Sonuç **Test ve derleme**'dedir. Test aracı özet vermezse sonuç "geçti" değil "bitti" olur.

Proje betiği veya program değişirse S yeniden sorar. Profile parola veya anahtar yazmayın; S sır adı taşıyan değişkenleri reddeder.

## Git
Dosyaları seçin → **Seçilenleri hazırla** → commit mesajını yazın → planı onaylayın. S dal oluşturur, dala geçer, hazırlar ve commit yapar. Push, reset, merge, rebase ve stash yapmaz; bunlar için terminali kullanın. S ile yapılan commit'te deponun kancaları çalışmaz ve imza atılmaz.

## GitHub
Varsayılan kapalıdır. İzin verirseniz bilgiler yalnız siz **GitHub bilgisini getir**'e basınca, resmî `gh` programıyla alınır. Giriş gerekiyorsa **Terminalde giriş yap**'ı kullanın. S GitHub'da hiçbir şeyi değiştirmez.

## Docker
Docker Desktop'ı siz başlatırsınız. S container'ı onayınızla başlatır, durdurur veya yeniden başlatır; silmez, indirmez, oluşturmaz.

## Asistan'a sorabilecekleriniz
"Hangi geliştirme araçlarım kurulu?", "Hangi portlar kullanılıyor?", "(proje adı) için terminal aç", "S projesinin kayıtlı test profilini hazırla", "Son build sonucunu göster". Asistan terminale komut yazamaz.

## Sorun olursa
| Durum | Yapılacak |
|---|---|
| "Deponun kendi Git ayarları program çalıştırabilir" | Deponun ayarında program başlatan bir satır var. S bu depoda Git çalıştırmaz; terminalden inceleyin |
| Araç "kurulu değil" görünüyor | Yeni kurduysanız Araçlar'da **Yenile**; gerekirse S'yi yeniden başlatın (PATH açılışta okunur) |
| Program durmuyor | S birkaç saniye bekler, sonra zorla sonlandırmak için ayrıca sorar |
| Modülü kapatamıyorum | Önce açık terminalleri ve çalışan servisleri kapatın |
