# S — Ürün Vizyonu

> **S, kullanıcının bütün dijital çalışma ortamını tek, hızlı ve güvenilir bir masaüstü merkezinden yönetmesini sağlayan local-first bir Personal Command Center'dır.**

## 1. Problem

Bir geliştiricinin/üreticinin günlük çalışma ortamı dağınıktır: projeler onlarca klasöre, araçlar onlarca pencereye, sistem durumu Görev Yöneticisi'ne, depolama analizi ayrı araçlara, yapay zekâ oturumları farklı CLI ve web arayüzlerine bölünmüştür. Mevcut araçlar ya tek bir işe odaklanır (temizleyiciler, monitörler, launcher'lar) ya da kişisel bağlamı bilmeyen genel dashboard'lardır.

## 2. Çözüm

S, bu parçaları **gerçek verilerle**, **kullanıcının açık izniyle** ve **yerel olarak** birleştirir:

- Bilgisayar ne durumda? → System, Storage
- Ne üzerinde çalışıyorum? → Home, Projects, Timeline
- Çalışmaya nasıl hızlı başlarım? → Workspaces, S Command
- Yapay zekâ araçlarım ne yapıyor? → AI Center
- Bildiklerimi nasıl bulurum? → Knowledge
- Tekrarlayan işleri nasıl otomatikleştiririm? → Automations, S Assistant

## 3. Ürün ilkeleri (bağlayıcı)

| # | İlke | Anlamı |
|---|------|--------|
| P1 | **Gerçeklik** | Hiçbir değer, grafik, ajan aktivitesi veya limit uydurulmaz. Erişilemeyen veri `UNKNOWN` / `UNAVAILABLE` olarak gösterilir. |
| P2 | **Local-first** | Harici sunucu, zorunlu hesap veya bulut yoktur. Veriler kullanıcının diskinde kalır. |
| P3 | **İzin önce gelir** | Klasör tarama, kullanım takibi, AI'a veri gönderimi gibi her hassas yetenek açık izinle çalışır ve geri alınabilir. |
| P4 | **Zarar vermez** | Silme, süreç sonlandırma ve otomasyonlar önizleme + onay ile yapılır; kaydedilmemiş iş tehlikeye atılmaz. |
| P5 | **Hafiftir** | S, bilgisayarı verimli kullanmak içindir; kendisi kaynak canavarına dönüşmez. Bkz. [PERFORMANCE_BUDGET](PERFORMANCE_BUDGET.md). |
| P6 | **Klavye hızında** | Her ana eylem klavyeden erişilebilir; S Command birincil hızlı yol. |
| P7 | **Görsellik işlevin hizmetindedir** | 3D sahneler ve animasyonlar hiçbir zaman zorunlu kullanım yolu değildir; her görsel görünümün verimli liste/tablo alternatifi vardır. |
| P8 | **Özgün kimlik** | Hazır admin dashboard estetiği yoktur. Bkz. [DESIGN_MANIFESTO](DESIGN_MANIFESTO.md). |

## 4. Hedef kullanıcı

**Birincil persona — "Çok şapkalı üretici":** Windows 11 kullanan; yazılım geliştiren (web, Rust/Python, Unity), oyun oynayan, ders çalışan ve yaratıcı işler yapan, birden fazla AI aracını aktif kullanan, Türkçe ve İngilizce çalışan tek kullanıcı. Teknik okuryazarlığı yüksek, arayüz kalitesine duyarlı, gizlilik ve kontrol bekleyen biri.

Kapsam dışı: kurumsal/çok kullanıcılı yönetim, uzaktan izleme, mobil platformlar, macOS/Linux (mimari engellemez ama hedef değildir).

## 5. Başarı ölçütleri

- Günlük ilk açılan uygulama S olur (kullanıcının öz değerlendirmesi).
- Bir çalışma ortamını açmak tek kısayol + tek tuşa iner.
- Kullanıcı S'nin gösterdiği herhangi bir değerin kaynağını sorduğunda yanıt verilebilir (veri kökeni / provenance).
- Performans bütçesi ölçülerek karşılanır.
- Güvenlik modelindeki hiçbir yasak işlem yapılabilir durumda değildir.

## 6. Ne değildir

- Bir "PC optimizer" / kayıt defteri temizleyici değildir.
- Bir gözetim aracı değildir (tuş kaydı yok, gizli ekran görüntüsü yok).
- Sınırsız shell'e bağlanmış bir AI ajanı değildir.
- Bulut senkronizasyon servisi değildir.

İlgili belgeler: [PRODUCT_REQUIREMENTS](PRODUCT_REQUIREMENTS.md) · [MODULE_CATALOG](MODULE_CATALOG.md) · [ROADMAP](ROADMAP.md)
