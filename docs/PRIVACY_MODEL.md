# S — Gizlilik Modeli

Güvenlik mekanizmaları [SECURITY_MODEL](SECURITY_MODEL.md) içindedir; bu belge **hangi kişisel verinin, hangi izinle, ne kadar süre** işlendiğini tanımlar.

## 1. İlkeler

1. **Varsayılan: hiçbir şey toplanmaz.** Her veri kategorisi opt-in'dir (çalışması için zorunlu olan yerel ayarlar hariç).
2. **Yerel kalır.** S hiçbir veriyi geliştiriciye/üçüncü tarafa göndermez. Telemetri ve crash raporlama **varsayılan kapalı**; açılırsa bile içerik gösterilerek ve yalnızca kullanıcının seçtiği hedefe.
3. **Amaçla sınırlı.** Toplanan veri yalnızca kullanıcının etkinleştirdiği özellik için kullanılır.
4. **Görünür ve silinebilir.** Kullanıcı her kategoriyi görüntüler, dışa aktarır ve tek tıkla siler.
5. **Gözetim yok.** Tuş kaydı, gizli ekran görüntüsü, mikrofon/kamera erişimi, pano izleme **yapılmaz** (FORBIDDEN).

## 2. Veri kategorileri

| Kategori | Ne | Varsayılan | İzin | Saklama (varsayılan) |
|---|---|---|---|---|
| Ayarlar | Tema, dil, düzen | Açık (gerekli) | — | Süresiz |
| İzinli kökler | Kullanıcının seçtiği klasör yolları | Boş | Klasör seçimi | Süresiz |
| Proje meta verisi | Ad, yol, teknoloji, git özeti | Kapalı | Proje kökü izni | Süresiz / proje kaldırılınca silinir |
| Sistem metrik geçmişi | CPU/RAM/GPU/disk/ağ toplamları | Kapalı (canlı görüntü açık, kayıt kapalı) | "Geçmişi kaydet" | 30 gün (downsample) |
| Süreç bilgisi | Ad, PID, kaynak; **komut satırı** | Canlı görüntü | Komut satırı ayrı anahtar (token içerebilir) | Kaydedilmez |
| Uygulama kullanımı | Ön plan uygulama adı + süre | Kapalı | Timeline izni | 90 gün |
| Pencere başlıkları | Ön plan pencere başlığı | Kapalı | Ayrı izin (belge adları içerebilir) | 30 gün |
| Depolama tarama sonuçları | Dosya yolları, boyutlar | — | Kök izni + tarama başlatma | Son tarama; kullanıcı silebilir |
| Knowledge indeksi | Dosya metni, parçalar, embedding | Kapalı | Klasör bazında | İndeks silinene kadar |
| AI oturum kayıtları | CLI log okumaları, prompt kütüphanesi, handoff | Kapalı | Sağlayıcı bazında | Kullanıcı tanımlı |
| Harici AI'a gönderilen bağlam | Önizlenen içerik | — | Gönderim başına (§3) | S tarafında yalnız audit özeti |
| Audit log | İşlem özetleri | Açık (güvenlik için gerekli) | — | 180 gün |
| Gizli bilgiler | API anahtarları | — | Kullanıcı girer | Credential Manager'da, silinene kadar |

## 3. Harici AI sağlayıcıları

- Hangi sağlayıcıya, hangi kategoride verinin gidebileceği **İzin Merkezi**'nde açıkça görünür.
- Gönderim öncesi önizleme: içerik, tahmini token, sağlayıcı, sağlayıcının veri politikası bağlantısı.
- Hassas kalıplara (bkz. SECURITY_MODEL §5) uyan dosyalar ve gizli bilgi benzeri dizgiler (yüksek entropi, bilinen anahtar önekleri `sk-`, `ghp_`, `AKIA` vb.) bağlamdan otomatik çıkarılır ve kullanıcıya bildirilir.
- Yerel modeller (Ollama/LM Studio, `localhost`) "harici gönderim" sayılmaz ancak yine görünürdür.

## 4. Kullanıcı hakları (ürün içi)

- **Gizlilik paneli**: kategori başına kayıt sayısı, disk kullanımı, en eski kayıt tarihi.
- **Dışa aktar**: JSON/CSV.
- **Sil**: kategori veya tümü; silme geri alınamaz uyarısıyla; SQLite `VACUUM` ile fiziksel temizlik.
- **Duraklat**: Timeline/Knowledge toplama tek tıkla durdurulur; S Island'da görünür gösterge.

## 5. Geliştirme sürecinde gizlilik

- Graphify ve diğer geliştirme araçları kullanıcının kişisel dosyalarını taramaz; yalnızca `C:\Proje\S` deposu ve `.graphifyignore` hariç tutmaları (bkz. [GRAPHIFY](GRAPHIFY.md)).
- Test verileri sentetiktir; gerçek kullanıcı yolları/fikstürleri depoya girmez.
