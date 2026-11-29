# S — Tasarım Manifestosu: Spatial Command Center

> S bir pano değildir. S, çalışma ortamının **mekânıdır**: katmanları, derinliği, ışığı ve sessizliği olan bir komuta odası.

## 1. Dokuz ilke

1. **Önce sessizlik.** Varsayılan ekran sakindir. Hareket, renk ve ses yalnızca bir şey *anlam* taşıdığında ortaya çıkar. Normal durum gösterilmez; sapma gösterilir.
2. **Mekân, sayfa değil.** Bölümler birbirinin yerine geçen sayfalar değil, aynı uzayın farklı odalarıdır. Geçişler yön ve derinlik taşır (Home merkezdedir; modüller ondan "uzaklaşarak" açılır).
3. **Katmanlar anlam taşır.** Z ekseni bir hiyerarşidir: *Zemin* (Void, içerik alanı) → *Yüzey* (Carbon, çalışma panelleri) → *Yüzen* (Dock, Command, Island) → *Odak* (onay, kritik uyarı). Her katmanın kendi gölge, bulanıklık ve kontrast kuralı vardır; katman atlanmaz.
4. **Monokrom gövde, kontrollü sinyal.** Arayüzün %95'i Void→Pearl gri skalasıdır. Vurgu rengi bir *sinyaldir*: odak, seçim, canlı aktivite. Dekorasyon için renk kullanılmaz.
5. **Gerçeklik estetiği.** Bilinmeyen veri boş bırakılmaz ve doldurulmaz; `UNKNOWN`/`UNAVAILABLE` tasarlanmış, onurlu durumlardır (desenli doku + kısa neden). Sahte canlılık (rastgele dalgalanan sayılar, süs grafikleri) yasaktır.
6. **Klavye birinci vatandaştır.** Her ekran fare olmadan kullanılabilir; her eylemin kısayolu ya da S Command karşılığı vardır.
7. **Fizik, süs değil.** Animasyonlar yay (spring) fiziğiyle, kesintiye uğratılabilir ve kısa. Bir animasyon kullanıcıyı bekletiyorsa yanlıştır. `prefers-reduced-motion` ve pil modunda anında yerini opaklık geçişlerine bırakır.
8. **Her odanın karakteri, tek bir dil.** Her modülün kendine özgü bir görsel metaforu vardır (§3), fakat tipografi, ızgara, hareket ve renk kuralları ortaktır.
9. **Görsel yol isteğe bağlıdır.** Her 3D/uzamsal görünümün aynı işi daha hızlı yapan yoğun bir liste/tablo eşi vardır ve kullanıcının tercihi hatırlanır.

## 2. Referanslardan alınan *özellikler* (kopya değil)

| Referans | Aldığımız özellik | Almadığımız |
|---|---|---|
| Apple | Piksel düzeyinde işçilik, optik hizalama, malzeme hissi | Görsel kimlik, ikonlar, SF fontları |
| Raycast | Klavye-önce akış, anında arama, eylem panelleri | Liste görünümünün birebir düzeni |
| Linear | Tutarlılık, yoğun ama okunur bilgi, sakin renk | Mor marka rengi, yan menü düzeni |
| Nothing OS | Güçlü, özgün marka; nokta-matris/teknik karakter cesareti | Kırmızı nokta, Ndot fontu, glif arayüzü |
| visionOS | Katmanlı derinlik, ortama tepki veren yüzeyler | Şeffaf cam her yerde; göz/el etkileşimi |

## 3. Odaların karakteri

| Oda | Metafor | Görsel karakter | Verimli eş görünüm |
|---|---|---|---|
| **Home** | Yaşayan çalışma alanı | Sakin, saat ve bağlam merkezde; günün saatine göre çok hafif ışık değişimi (renk sıcaklığı, animasyon değil) | — (kendisi özet) |
| **Projects** | Kütüphane rafı | Kapak görselli proje "ciltleri", teknoloji izleri, git nabzı | Yoğun tablo |
| **Workspaces** | Sahneler / odalar | Her workspace bir sahne kartı; isteğe bağlı 3D masa | Liste + öğe önizleme |
| **AI Center** | Ofis | Departman masaları yalnız gerçek olaylarla yanar; olay yoksa karanlık | Oturum tablosu |
| **System** | Donanım laboratuvarı | Teknik çizim estetiği: ince çizgiler, ölçüm etiketleri, bileşen şeması | Profesyonel metrik listesi + grafikler |
| **Storage** | Haritacılık | Treemap/sunburst "arazi"; topografik ton skalası | Sıralı klasör/dosya listesi |
| **Knowledge** | Evren | Düğüm takımyıldızları, ilişkiler ince ışık çizgileri | Arama sonuç listesi |
| **Automations** | Devre tahtası | Hassas node editörü, risk seviyeli bağlantılar | Akış listesi + çalıştırma geçmişi |
| **Timeline & Focus** | Zaman şeridi | Yatay zaman bantları, odak oturumu "derin" katman | Günlük rapor tablosu |
| **S Command** | Komut ışını | Ekranın üstünde tek, net, yüzen yüzey | — |
| **S Island** | Ada | Küçük, kapsül, genişleyince bağlamsal | — |
| **System Atlas** | Atlas | 2D harita varsayılan, 3D isteğe bağlı | Ağaç görünümü |

## 4. Kesin yasaklar

- Hazır admin dashboard şablonları ve bileşen kitlerinin varsayılan görünümü.
- Her sayfada tekrarlanan "4 istatistik kartı" satırı.
- Mor/mavi "AI gradyanları", neon kalabalığı, dekoratif parıltılar.
- Aşırı glassmorphism: bulanıklık **yalnızca** Yüzen ve Odak katmanlarında, sınırlı yarıçapla.
- İşlevsiz butonlar, sahte değerler, uydurma grafikler.
- Kullanıcıyı bekleten animasyonlar; arayüz gizliyken çalışan render döngüleri.
- Gereksiz metin: açıklama metni yerine iyi etiket + isteğe bağlı ipucu.

## 5. Kalite çıtası (her ekran için "bitti" tanımı)

- Boş, yükleniyor, hata, izin gerekli, erişilemez durumları tasarlanmış.
- Açık ve koyu temada kontrast WCAG AA (metin), AAA hedefi gövde metni için.
- Klavye ile baştan sona tamamlanabiliyor; odak halkası görünür.
- Türkçe ve İngilizce metinlerle taşma yok (Türkçe ~%30 daha uzun varsayılır; `İ/ı` büyük-küçük harf dönüşümü doğru).
- Reduced motion modunda anlam kaybı yok.
- Gösterilen her sayının kaynağı (tooltip/inspector) görülebiliyor.
