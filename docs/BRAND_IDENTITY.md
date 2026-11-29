# S — Marka Kimliği

Durum: **Onaylandı (Phase 01A ACCEPTED, 2026-11-29). Resmi logo: A — Geometric Precision.** Kesin karardır; renk, tipografi ve ikonografi token'ları da onaylıdır.
- **Final logo varlıkları:** `design/brand/final/` (ayrıntı §7).
- **Arşiv:** B ve C konseptleri `design/brand/logos/` klasöründe tasarım arşivi olarak korunur ve üründe kullanılmaz.
- **Token'lar:** `design/tokens/`.
- **İnceleme:** Brand Review Studio (`design/studio/`, tarihsel kayıt) ve Core Experience Studio (`design/experience/`).

## 1. Marka özü

| | |
|---|---|
| Ad | **S** — tek harf, her zaman büyük, nokta/süs yok |
| Ürün | Personal Command Center |
| Konsept | Spatial Command Center |
| Vaat | Kişisel dijital dünyanın **sakin** komuta merkezi |
| Karakter | Intelligent · Precise · Calm · Powerful · Minimal · Personal · Premium |

Karakterin tasarıma çevirisi:

| Özellik | Tasarımdaki karşılığı |
|---|---|
| Intelligent | Bilgiyi gösterir, gürültüyü saklar; sapmayı öne çıkarır |
| Precise | 4 px ızgara, sabit çizgi kalınlıkları, tabular rakamlar, mono teknik veri |
| Calm | Monokrom gövde, tek vurgu, sürekli animasyon yok |
| Powerful | Klavye-önce akış, yoğun ama okunur listeler |
| Minimal | Her katmanın bir amacı var; dekoratif öğe yok |
| Personal | Kullanıcının projeleri, odak durumu ve tercihleri merkezde |
| Premium | Optik dengeli işaret, özenli tipografi, fizik tabanlı hareket |

Referans ürünlerden (Apple, Raycast, Linear, Nothing OS, visionOS) yalnızca **nitelikler** alınır; görsel öğe kopyalanmaz. Ayrıntı: [DESIGN_MANIFESTO](DESIGN_MANIFESTO.md) §2.

## 2. Logo konseptleri

Üçü de 24 birimlik ızgarada, optik sınırları ~2..22 olacak şekilde çizildi. Yazılım üreticisi: `design/brand/build-logos.mjs` (geometri burada, düzenlenebilir). Her konsept için 6 SVG: ana (`currentColor`), `-on-dark`, `-on-light`, `-mono`, `-signal`, `-appicon`.

| | A — Geometric Precision | B — Spatial Continuity | C — Signal Identity |
|---|---|---|---|
| Fikir | Mühendislik kesinliği | İki katman, tek hareket | S + ayrık sinyal noktası |
| Geometri | Tek çizgi, 4 birim, yalnız 90°/45°; sol üst ve sağ alt pah; 180° dönme simetrisi | 3,5 birim yuvarlak çizgiler; üst şerit omurgada önden geçer, alt kase arkasından maskeyle ayrılarak çıkar | Eliptik S (rx 5, ry 4), 3,5 birim; üst uç yerine r 2,15 nokta |
| Karakter | Precise, Powerful | Spatial, Premium, Calm | Intelligent, Personal |
| Ürünle bağı | Teknik araç, sistem laboratuvarı | Katmanlı arayüz (L0–L3), mekânsal geçişler | Canlı etkinlik noktası (Island, tepside durum) |
| 16 px | **En iyi** — net, pahlar hafif yumuşar | S okunur; katman boşluğu (~0,8 px) kaybolur | S okunur; nokta 2–3 piksele iner |
| 24–32 px | Çok iyi | Katman etkisi görünür | Nokta belirgin |
| ≥ 48 px | Güçlü, sert | En karakteristik | En karakteristik |
| Renk | Tek renk | Tek renk (katman maskeyle) | İki ton mümkün: gövde + Signal nokta |
| Risk | Kare S ailesi genel; "5" çağrışımı (pahla azaltıldı) | Maske bağımlı; kazıma/baskı için dış hat sürümü gerekir | Dar oran; çok küçükte nokta gövdeye yaklaşır |

### Ortak kurallar (seçilen konsepte uygulanacak)
- **Koruma alanı:** işaretin her yanında en az 0,25 × işaret yüksekliği.
- **Minimum boyut:** 16 px (dijital). Tepsi ve favicon için seçilen konseptin 16 px'e özel ipucu (hinting) sürümü Phase 01B'de hazırlanır.
- **Renk:** zemin üzerinde Pearl/Void; Signal Orange yalnızca tam işaret (`-signal`) veya C'nin noktası için.
- **Yasak:** gradyan, gölge, kontur, döndürme, oran bozma, işaretin içine metin, AI yıldızı/parıltı eklemek.
- **Uygulama simgesi:** Carbon kare (256 tuvalde 240, köşe 56) + ince %10 Pearl kenar + işaret %62. Windows 11 simge diliyle uyumlu, tek başına okunur.
- **Tepsi simgesi:** tek renk (koyu görev çubuğunda beyaz, açıkta siyah). Durum gerekiyorsa yalnızca C'nin noktası renk alabilir.

### Değerlendirme
Seçim kullanıcıya aittir. Gözlemler (Phase 01A render'larına dayanır, karar değildir):
- Küçük boyut ve sistem araçları önceliğiyse **A** en güvenilir seçenek.
- "Spatial Command Center" fikrini işaretin kendisi taşısın isteniyorsa **B**.
- Markanın ürün içinde tekrar eden bir öğeye (canlı nokta) bağlanması isteniyorsa **C**.

## 3. Renk
Ana renkler: Void `#080809`, Carbon `#151517`, Graphite `#29292D`, Titanium `#A1A1AA`, Pearl `#F5F5F7`. Kontrollü vurgu: **Signal Orange `#FF6A3D`** (açık temada metin tonu `#B53C0F`). Semantik roller ve kontrast sonuçları: [DESIGN_SYSTEM](DESIGN_SYSTEM.md) §2 ve `design/tokens/contrast-report.md`.

## 4. Tipografi
Inter (arayüz, sayılar) · Space Grotesk (editorial başlıklar) · JetBrains Mono (teknik veri). Hepsi SIL OFL 1.1 lisanslı ve uygulamayla birlikte paketlenir. Ayrıntı: [DESIGN_SYSTEM](DESIGN_SYSTEM.md) §3.

## 5. Ses tonu (yazım)
Kısa, net, yargısız. Türkçe birincil, İngilizce eşit. Teknik terimler gerektiğinde İngilizce kalır (S Command, Dock, Island). Belirsizlik açıkça söylenir: "Bilinmiyor", "Erişilemez — yönetici izni gerekir". Ünlem işareti yok, pazarlama dili yok.

## 6. Onay bekleyen kararlar
1. Logo: A / B / C (veya bir konseptin revizyonu).
2. Signal Orange `#FF6A3D` ve açık tema metin tonu `#B53C0F`.
3. Tipografi üçlüsü.
4. Hata rengi: turuncudan ayrışan soğuk kırmızı (`#FF5A72` koyu / `#C01B3C` açık).
5. Varsayılan yoğunluk: Rahat.
