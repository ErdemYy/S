# iPhone'dan S'ye bağlanma (S Remote)

> **Doğrulama durumu:** Sunucu, eşleştirme ve telefon ekranları gerçek S.exe ile, telefon yerine Edge emülasyonu ve yerel bir HTTPS vekili kullanılarak sınandı. **Gerçek bir iPhone ve gerçek Tailscale bağlantısı henüz denenmedi** (REM-06). Aşağıda "gerçek telefonda kontrol et" yazan adımlar sizin kontrolünüzü bekler.

## Nasıl çalışır?
- S yalnız bilgisayarın içinden (`127.0.0.1`) dinler. İnternete veya ev ağına port açmaz.
- Telefon, sizin kurduğunuz özel Tailscale ağı ve onun HTTPS adresi üzerinden gelir.
- Tailscale'e bağlı olmak yetki vermez: her telefon ayrıca S'de eşleştirilir ve yalnız verdiğiniz izinleri kullanır.
- S, Tailscale'i kurmaz, çalıştırmaz ve ayarlarını değiştirmez.

## Gerekenler
- S açık ve oturumunuz açık bir Windows 11 bilgisayar (uykudaki bilgisayara bağlanılamaz).
- Bilgisayarda ve iPhone'da **aynı hesapla** açılmış Tailscale.
- Tailscale yönetim panelinde MagicDNS ve HTTPS sertifikaları açık. HTTPS açılınca bilgisayarın adı herkese açık sertifika kayıtlarında görünür; adında kişisel bilgi olmasın.

## 1. Bilgisayarda S
1. **Ayarlar › Uzaktan erişim** ekranını açın. Üstte "Doğrulama bekliyor" yazıyorsa o sürümde uzaktan erişim kilitlidir ve kurulum yapılamaz.
2. **Özel HTTPS adı** alanına bilgisayarınızın Tailscale adını yazın: `pc-adi.tailnet-adi.ts.net`. `https://` veya port eklemeyin. Kaydedin.
3. **Uzaktan erişimi aç** anahtarını açın. Durum "çalışıyor" olmalı.

## 2. Tailscale Serve (bir kez, siz çalıştırırsınız)
S ekranındaki komutu kopyalayıp PowerShell'de çalıştırın. Varsayılan port için:

```
tailscale serve --bg --https=443 http://127.0.0.1:47615
```

- **Funnel'ı açmayın.** Funnel adresi tüm internete açar.
- S'de yerel portu değiştirirseniz komutu yeni portla yeniden çalıştırın.
- Daha önce Serve ile başka bir şey yayınlıyorsanız önce `tailscale serve status` ile bakın; bu komut 443'teki ayarın yerine geçebilir.

## 3. Eşleştirme
1. S'de **Telefon eşleştir**'e basın. QR kod 2 dakika geçerlidir ve tek kullanımlıktır; ekran paylaşırken göstermeyin.
2. iPhone'da Tailscale'in bağlı olduğundan emin olun, Kamera ile kodu okutun ve bağlantıyı **Safari**'de açın.
3. Cihaz adını onaylayın. Telefonda 6 haneli bir kod görünür.
4. Bilgisayardaki kod **aynıysa** izinleri seçip **Onayla ve eşleştir**'e basın. Farklıysa reddedin.

Yeni telefon yalnız şunları görür: sistem durumu, AI görevleri, Focus, bildirimler. Diğer izinleri tek tek siz verirsiniz.

## 4. Ana ekrana ekleme (gerçek telefonda kontrol et)
1. Safari'de **Paylaş › Ana Ekrana Ekle**.
2. Simgeden açın. iOS, ana ekran uygulamasının verisini Safari'den ayrı tutabilir. Eşleştirme ekranı gelirse bilgisayarda yeni bir kod oluşturup uygulama içinden yeniden eşleştirin; Safari kaydını cihaz listesinden kaldırın.

## Telefondan neler yapılır?
| Yapılır | Onay |
|---|---|
| Sistem, proje, görev, Focus durumunu görme | İzin yeterli |
| Medya, ses, Focus duraklatma | İzin yeterli |
| Uygulama başlatma, çalışma alanı, otomasyon, AI görevi, Asistan planı | Telefonda ikinci dokunuş (2 dk geçerli) |
| Kapatma, yeniden başlatma, uyku, kilit, izin değiştirme | **Telefondan yapılamaz** |

Bildirimler yalnız uygulama açıkken görünür (Web Push yok).

## Sorun giderme
| Belirti | Bakılacak yer |
|---|---|
| Sayfa hiç açılmıyor | Tailscale iki cihazda bağlı mı, bilgisayar uyanık mı, S'de erişim açık mı? |
| 502 hatası | S kapalı veya Serve başka portu gösteriyor |
| "host" hatası | S'deki özel ad, telefonun açtığı adresle birebir aynı olmalı |
| "Bilgisayara ulaşılamıyor" | Telefonu yeniden eşleştirmeyin; bağlantı gelince **Yeniden dene**'ye basın |
| Cihazın erişimi kendiliğinden kalktı | Eski bir kimlik yeniden kullanılmış olabilir; S bunu hırsızlık sayar. Denetim kaydına bakın ve yeniden eşleştirin |

## Kapatma ve kayıp telefon
- **Kayıp telefon:** Ayarlar › Uzaktan erişim › cihaz › **Erişimi kaldır**. Bağlantı, oturumlar ve bekleyen onaylar hemen düşer.
- **Tamamen kapatma:** S'de anahtarı kapatın; açık port kalmaz. Serve ayarını da kaldırmak için `tailscale serve --https=443 off`.

## Gerçek telefon kontrol listesi (REM-06)
- [ ] Eşleştirme ve kod karşılaştırma
- [ ] Ana ekran uygulaması; kapatıp açınca oturum sürüyor
- [ ] Canlı sistem değerleri akıyor
- [ ] Wi-Fi'den hücreseye geçince kendiliğinden yeniden bağlanıyor
- [ ] Uçak modunda "ulaşılamıyor" ekranı; eski değerler canlı görünmüyor
- [ ] Bir uygulama başlatma isteği onay istiyor ve onaysız çalışmıyor
- [ ] Bilgisayardan erişim kaldırılınca telefon hemen düşüyor
