# S Backup — Kullanım Kılavuzu

S Backup, S'nin kendi verilerini tek bir dosyaya (`.sbackup`) kaydeder ve gerektiğinde geri yükler. Açmak için: Dock › **S Backup**, `G` sonra `B`, ya da Ayarlar › Yedekleme.

## Neler yedeklenir?
Ayarlar, görünüm, Dock, Island, proje listesi, çalışma alanları, otomasyonlar, Focus ve Timeline geçmişi, Asistan tercihleri ve sohbetleri, AI görev bilgileri, profil, hafıza, hedefler, bilgi kaynağı adresleri ve S notları. Hangilerinin gireceğini siz seçersiniz; sohbetleri ve notları tek tek de seçebilirsiniz.

## Neler yedeklenmez?
- Proje klasörleriniz, belgeleriniz, fotoğraflarınız. **S Backup bilgisayar yedeği değildir.**
- API anahtarları, parolalar, oturumlar, telefon eşleşmeleri. Geri yüklemeden sonra AI sağlayıcılarına yeniden giriş yaparsınız.
- Ses modelleri. Gerekirse yeniden indirilir.

## Yedek almak
1. **Yedek oluştur**'u açın ve kapsamı seçin (hepsi, yalnız yapılandırma veya tek tek).
2. Klasör seçin. Başka bir disk veya USB bellek en güvenlisidir.
3. Korumayı seçin:

| Koruma | Ne zaman | Dikkat |
|---|---|---|
| Windows hesabım | Aynı bilgisayarda geri dönmek için | Windows yeniden kurulursa veya bilgisayar değişirse **açılamaz** |
| Parola | Başka bilgisayara taşımak veya uzun süre saklamak için | Parolayı kaybederseniz **kimse açamaz**, S de |
| Korumasız | Yalnız gizli olmayan veriler için | Dosyayı alan herkes okuyabilir |

4. **Yedeği oluştur**'a basın. S dosyayı yazdıktan sonra baştan sona okuyup doğrular. "Doğrulandı" yazısını görmeden yedeğe güvenmeyin.

Öneri: önemli değişikliklerden önce bir de **parolalı** yedek alın ve başka bir diskte saklayın.

## Geri yüklemek
1. **Geri yükle** görünümünde yedeği seçin. Listede yoksa **Yedek dosyası ekle**.
2. S yedeği ayrı bir alanda açar ve farkları gösterir: neler eklenecek, değişecek, silinecek. Bu sırada verileriniz değişmez.
3. Geri yüklenecek kategorileri seçip onaylayın. S önce şu anki verilerinizin güvenlik yedeğini alır.
4. **S'yi şimdi yeniden başlat**'a basın. Değişiklik açılışta, tek seferde uygulanır. 15 dakika içinde yeniden başlatmazsanız iptal olur.

Sonrasında otomasyonlarınız **kapalı** gelir; gözden geçirip açın. Elle eklediğiniz uygulamalar yeniden onay ister.

**Vazgeçmek isterseniz:** Yedekler'de "Geri yükleme öncesi" türündeki yedeği aynı yoldan geri yükleyin. S bunların en yeni 5 tanesini saklar.

## Zamanlanmış yedek
Varsayılan olarak kapalıdır. Yalnız **S açıkken** çalışır; S kapalıyken kaçırılan zamanlar ekranda gösterilir ve sonradan alınmaz. Zamanlanmış yedekler Windows hesabınızla korunur. Fazla olanlar, en eskiden başlayarak Geri Dönüşüm Kutusu'na taşınır; elle aldıklarınıza dokunulmaz.

## Sorun giderme
| Mesaj | Ne yapmalı |
|---|---|
| Klasöre ulaşılamıyor | Disk veya USB takılı mı? Ağ klasörü ve S'nin kendi klasörü kullanılamaz |
| Yeterli boş alan yok | Yer açın veya başka klasör seçin. Yarım dosya bırakılmaz |
| Yedek hasarlı veya değiştirilmiş | Bu dosyayı kullanmayın; başka bir yedek deneyin |
| Başka bir Windows hesabına bağlı | Yalnız oluşturulduğu hesap ve bilgisayarda açılır |
| Geri yükleme yarıda kesildi | Verileriniz eski hâlinde. Yeniden deneyin veya vazgeçin; S kendiliğinden yinelemez |

Yedeğin şifreli olması, S'nin bilgisayarınızdaki veritabanının şifreli olduğu anlamına gelmez. Disk şifrelemesi için Windows'un cihaz şifrelemesini kullanın.
