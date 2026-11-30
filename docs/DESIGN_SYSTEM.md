# S — Tasarım Sistemi

Durum: **Phase 01A — aday sistem, kullanıcı onayı bekliyor.** ✅ = karar verildi (kullanıcı veya Phase 00/00A), 🔶 = aday, onay bekliyor.

**Tek doğruluk kaynağı:** `design/tokens/tokens.json`. `node design/tokens/build.mjs` komutu `tokens.css` (CSS değişkenleri) ve `contrast-report.md` dosyalarını üretir. Bir WCAG kontrolü başarısız olursa komut **1 koduyla çıkar**. `--check` bayrağı CI'da üretilmiş dosyaların güncel olup olmadığını doğrular. Ürün kodu renk, boşluk ve süre değerlerini yalnızca bu değişkenlerden alır; elle hex yazılmaz.

**Kullanıcı kararları (Phase 00A, 2026-11-29):** Ana tasarım dili **Spatial Command Center** olarak kalır. Klasik dashboard tasarımı kullanılmaz ([DESIGN_MANIFESTO](DESIGN_MANIFESTO.md) §4). Ana renkler siyah/beyaz/grafit/titanyum. Kontrollü vurgu için başlangıç adayı **Signal Orange `#FF6A3D`**. Marka işareti ve kimlik: [BRAND_IDENTITY](BRAND_IDENTITY.md).

## 1. Marka
Bkz. [BRAND_IDENTITY](BRAND_IDENTITY.md): üç logo konsepti (A/B/C), kullanım kuralları, uygulama ve tepsi simgesi.

## 2. Renk

### 2.1 Primitifler (✅ ana uçlar, 🔶 ara tonlar)
Void `#080809` · Carbon `#151517` · Graphite `#29292D` · Titanium `#A1A1AA` · Pearl `#F5F5F7` · Signal `#FF6A3D`.
Ara tonlar `neutral-925 … neutral-50`, `ink-600/500` (açık tema metinleri), `signal-300 … 700` ve durum renkleri `tokens.json` içindedir.

### 2.2 Semantik roller

| Rol | Token | Koyu | Açık |
|---|---|---|---|
| Primary background | `--s-bg-primary` | Void | Pearl |
| Secondary background | `--s-bg-secondary` | `#0E0E10` | `#EDEDF0` |
| Elevated surface | `--s-surface-elevated` | Carbon | `#FFFFFF` |
| Raised control | `--s-surface-raised` | `#1C1C1F` | `#FAFAFB` |
| Translucent surface (L2) | `--s-surface-translucent` | Carbon %74 | Beyaz %76 |
| Scrim (L3 arkası) | `--s-surface-scrim` | Void %62 | Void %28 |
| Primary text | `--s-text-primary` | Pearl | Void |
| Secondary text | `--s-text-secondary` | Titanium | `#4F4F57` |
| Muted text | `--s-text-muted` | `#85858E` | `#64646C` |
| Disabled text | `--s-text-disabled` | `#4A4A51` | `#B9B9C1` (kontrast şartı yok, bilgi taşımaz) |
| Border | `--s-border-subtle / default / strong` | `#222226 / Graphite / #36363B` | `#E2E2E6 / #D4D4DA / #B9B9C1` |
| Focus | `--s-focus-ring` | Signal | `#E0501F` |
| Selection | `--s-selection-bg` + `--s-selection-indicator` | Signal %14 + Signal | Signal %12 + `#E0501F` |
| Accent (dolgu) | `--s-accent` | Signal | Signal |
| Accent (metin) | `--s-accent-text` | Signal | `#B53C0F` |
| Label on accent | `--s-text-on-accent` | Void | Void |
| Success | `--s-success` | `#3DD68C` | `#0B7442` |
| Warning | `--s-warning` | `#F2B640` | `#875400` |
| Error | `--s-error` | `#FF5A72` | `#C01B3C` |
| Information | `--s-info` | `#8FB3FF` | `#2B57CC` |

Her durumun `-subtle` zemin tonu vardır. Ayrıca `--s-hover-overlay`, `--s-press-overlay` ve `--s-unknown-pattern` (UNAVAILABLE deseni) tanımlıdır.

### 2.3 Kontrast (ölçüldü)
`contrast-report.md`, 26 kombinasyonu iki temada ölçer: **52/52 PASS**, 0 başarısız. Metin için ≥ 4,5:1, metin dışı öğeler için ≥ 3:1 aranır. Yarı saydam yüzeyler `bg-primary` üzerine kompozitlenerek ölçülür. Öne çıkanlar: koyu temada muted metin raised kontrol üzerinde en düşük oran (4,65); açık temada muted metin secondary zemin üzerinde 5,02; Void etiket Signal üzerinde 7,04.

**Yasaklı kombinasyonlar:**

| Kombinasyon | Oran | Neden yasak |
|---|---|---|
| Signal metin, Pearl üzerinde | 2,61 | AA'nın altında; açık temada `#B53C0F` kullanılır |
| Beyaz etiket, Signal üzerinde | 2,85 | AA'nın altında; etiket Void olur |
| Titanium metin, Pearl üzerinde | 2,35 | AA'nın altında; açık temada `#4F4F57` / `#64646C` kullanılır |

### 2.4 Signal Orange kuralları
- Yalnızca şunlar için: **odak halkası, seçim göstergesi, ekrandaki tek birincil eylem, canlı etkinlik noktası, aktif oda noktası**.
- Ekranda aynı anda en fazla bir vurgu bölgesi. Bölüm numarası, token adı veya ikon gibi dekoratif öğeler turuncu **olmaz**. Bu kural Phase 01A stüdyosunda da uygulandı.
- Hata rengi turuncudan ayrışsın diye soğuk kırmızı seçildi (`#FF5A72`). Durumlar ayrıca ikon biçimiyle de ayrılır ([ICONOGRAPHY](ICONOGRAPHY.md) §2).

## 3. Tipografi (🔶 onay bekliyor)

| Rol | Font | Neden |
|---|---|---|
| Arayüz, sayılar | **Inter 4.001** (opsz 14–32, wght 100–900) | Yüksek okunurluk; tabular rakam, `zero`, `case` ve `cv01–cv12` özellikleri; optik boyut ekseni başlıkta otomatik sıkılaşır |
| Editorial başlıklar | **Space Grotesk 2.000** (wght 300–700) | Teknik ve karakterli; "Precise / Intelligent" tonunu taşır, Inter ile kontrast oluşturur |
| Teknik veri, kod | **JetBrains Mono 2.211** (wght 100–800) | Net glifler, sıfır ayrımı; yol, port, PID, hash için |

- **Lisans:** üçü de SIL Open Font License 1.1. `design/fonts/*/OFL.txt` dosyaları depoda; uygulamayla dağıtım serbest. Kaynak: google/fonts resmi deposu. SHA-256 değerleri faz raporunda.
- **Türkçe:** Ç Ğ İ ı Ö Ş Ü ve şapkalı Â Î Û üç fontta da mevcut (fontTools ile doğrulandı).
- **Glif boşlukları:** Space Grotesk'te ⌘ ⌥ ⇧ ⏎ yok; JetBrains Mono'da ₺ ve ⏎ yok. Bu glifler Inter'e düşer; para birimi ve tuş simgeleri Inter ile yazılır.
- **Çalışma anında ağ yok:** fontlar `@font-face` ile yerel dosyadan yüklenir.
- **Büyük harf kuralı:** sayfa `lang="tr"` iken CSS `text-transform: uppercase` İngilizce terimlerde de i → İ dönüşümü yapar ("AVAİLABİLİTY" hatası). İngilizce terimler `lang="en"` ile işaretlenir. JS tarafında `toLocaleUpperCase("tr-TR")` yalnızca Türkçe metne uygulanır.

| Rol | Font · boyut/satır · ağırlık · harf aralığı | Kullanım |
|---|---|---|
| hero | Space Grotesk · 96/0.95 · 500 · −0.04em | Home saati, marka anı |
| display | Space Grotesk · 64/1.0 · 500 · −0.035em | Oda başlığı (büyük) |
| headline | Space Grotesk · 40/1.05 · 500 · −0.025em | Bölüm başlığı |
| title-lg | Inter · 24/1.2 · 600 | Panel başlığı |
| title | Inter · 18/1.3 · 600 | Kart/diyalog başlığı |
| body-lg | Inter · 15/1.5 · 400 | Giriş metni |
| body | Inter · 13/1.5 · 400 | Varsayılan |
| label | Inter · 12/1.34 · 500 | Kontrol etiketi |
| caption | Inter · 11/1.36 · 400 | Açıklama, kaynak bilgisi |
| overline | Inter · 11/1.2 · 600 · +0.08em · BÜYÜK | Grup başlığı |
| metric-xl / metric | Inter · 48 / 24 · 500 · tabular | Sayısal değerler |
| data | JetBrains Mono · 12/1.5 · tabular, slashed zero | Teknik veri |
| code | JetBrains Mono · 13/1.55 | Komut, kod |
| kbd | Inter · 11 · 600 | Klavye kısayolu |

## 4. Boşluk, köşe, yoğunluk, ızgara (✅ yapı)
- **Boşluk:** 4 px tabanı; 0, 2, 4, 6, 8, 12, 16, 20, 24, 32, 40, 48, 64, 80, 96 (`--s-space-*`).
- **Köşe:** xs 4 · sm 6 · md 10 · lg 14 · xl 20 · 2xl 28 · **window 8** (Windows 11 pencere köşesi) · pill. İç içe kural: `iç = dış − boşluk`.
- **Yoğunluk** (🔶 varsayılan "Rahat"):

| | Kontrol | Satır | Yatay iç boşluk | Aralık |
|---|---|---|---|---|
| Sıkı | 28 | 28 | 8 | 6 |
| Rahat | 32 | 36 | 12 | 8 |
| Geniş | 40 | 44 | 16 | 12 |

- **Izgara:** 12 sütun, 24 px oluk, en fazla 1440 px içerik; kenar boşluğu 24/32/48. Kırılım noktaları 1280 / 1920 / 2560.

## 5. Derinlik, malzeme, gölge (✅ kural)

| Katman | Arka plan | Bulanıklık | Gölge | Kullanım |
|---|---|---|---|---|
| L0 Zemin | `bg-primary` | yok | `e0` | İçerik alanı |
| L1 Yüzey | `surface-elevated` | yok | `e1` | Paneller, listeler |
| L2 Yüzen | `surface-translucent` | 20 px (`--s-blur-surface`) | `e2` | Dock, Command, Island, popover, bağlam menüsü |
| L3 Odak | opak `surface-elevated` + `surface-scrim` | arka plan karartılır, palette 28 px | `e3` | Onay, kritik uyarı, palette |

- Ekranda aynı anda **en fazla 2 bulanık yüzey** olabilir. Tam ekran bulanık katman yasak.
- Gölgeler iki temada ayrı tanımlıdır. Açık temada gölge düşük opaklıkta ve 1 px kenarla birlikte kullanılır.
- Windows Mica/Acrylic pencere efekti Phase 02'de performans ölçümüyle değerlendirilecek.

## 6. Mekânsal temel bileşenler

| Bileşen | Kural |
|---|---|
| **Pencere** | Köşe 8 px, başlık çubuğu 40 px (sürükleme alanı + Windows kontrolleri), içerik kenarı 32 px |
| **S Dock** (L2) | Yüzen kapsül, köşe 22 px, öğe 44 × 44 / köşe 14, ikon 22 px. Üzerine gelince ve odakta 3 px yukarı (spring-smooth) + ipucu. Aktif oda altta 4 px Signal nokta. Tek sekme durağı, ok tuşlarıyla gezinme |
| **Context menu** (L2) | Popover ile aynı malzeme; öğe 32 px, sağda kısayol `kbd`, riskli öğe ayraçla ayrılır ve `error` rengini alır |
| **Command Palette** (L2 + L3 scrim) | 640 px genişlik, ekranın %14'ünden açılır. 56 px arama satırı, gruplu sonuçlar, seçili satırda selection-bg + 2 px sol gösterge. Combobox + listbox ARIA, odak tuzağı; Esc ile kapanınca odak açan öğeye döner |
| **S Island** (L2) | Daraltılmış 260 × 48 kapsül, tek bilgi + canlı nokta. Genişlemiş 380 px, satır listesi; spring-gentle. Tam ekranda gizlenir |
| **Dialog / overlay** (L3) | Scrim + opak yüzey. Varsayılan odak güvenli eylemde ("İptal"), Esc ile kapanır, odak geri döner. Yıkıcı eylemler ConfirmPlan kalıbını kullanır ([INTERACTION_MODEL](INTERACTION_MODEL.md) §4) |
| **Seçim** | `selection-bg` + 2 px sol `selection-indicator` (satırlar), dolgu ile seçim yok |
| **Hover** | `hover-overlay` ile renk değişimi; hareket yalnızca Dock'ta |
| **Odak** | 2 px `focus-ring`, 2 px offset. Kırpılan kapsüllerde −3 px (içeride) |
| **AvailabilityValue** | Available · Stale (soluk + yaş) · Unknown ("—") · Unavailable (çapraz desen + neden) · PermissionRequired (izin bağlantısı). Asla 0 veya tahmini değer gösterilmez |

Her sayfaya standart dashboard kartı yerleştirmek **yasaktır**. Kartlar yalnızca içerik doğal olarak ayrık nesnelerden oluşuyorsa kullanılır.

## 7. Hareket (✅ ilke, 🔶 değerler)

| Token | Değer | Kullanım |
|---|---|---|
| `--s-dur-xs` | 90 ms | Hover, mikro |
| `--s-dur-sm` | 140 ms | Basma, seçim, kapanış |
| `--s-dur-md` | 220 ms | Panel girişi, tema geçişi |
| `--s-dur-lg` | 320 ms | Oda geçişi |
| `--s-dur-xl` | 420 ms | Üst sınır; aşılmaz |
| `--s-ease-standard` | `cubic-bezier(0.2, 0, 0, 1)` | Genel |
| `--s-ease-enter` | `cubic-bezier(0.05, 0.7, 0.1, 1)` | Giriş |
| `--s-ease-exit` | `cubic-bezier(0.3, 0, 0.8, 0.15)` | Çıkış |
| `--s-spring-snappy` | k 1100 / c 60 → 213 ms, aşma %0 | Kontroller |
| `--s-spring-smooth` | k 620 / c 44 → 258 ms, aşma %0,1 | Dock, palette, panel |
| `--s-spring-gentle` | k 420 / c 36 → 303 ms, aşma %0,1 | Island, mekânsal kamera |

- Yaylar `build.mjs` içinde simüle edilir ve CSS `linear()` eğrisine çevrilir (24 nokta, %0,5 yerleşme eşiği). React tarafında Motion kütüphanesine aynı stiffness/damping değerleri verilir.
- **Azaltılmış hareket:** OS ayarı veya S ayarı `--s-motion-scale` değerini 0 yapar. Konum, ölçek ve kamera animasyonları **100 ms opaklık** geçişine dönüşür; paralaks ve kamera hareketi kapanır.
- **GPU:** sürekli döngü yok. Belirsiz yükleme göstergesi yalnızca iş sürerken çalışır. Animasyonlar yalnızca `transform` ve `opacity` kullanır (pencere boyutu demosu hariç). Görünmeyen sekmede sayaçlar durur.
- **Geçiş örnekleri** (stüdyoda çalışır): mikro, hover, Dock, oda geçişi, pencere genişleme/daralma, Island, mekânsal kamera (2D önizleme), yükleniyor.

## 8. İkonografi
Bkz. [ICONOGRAPHY](ICONOGRAPHY.md). 20 birim ızgara, 1,5 çizgi, 22 özgün çekirdek ikon.

## 9. Tema
- Token'lar `:root` (koyu, varsayılan), `[data-theme="light"]` ve `@media (prefers-color-scheme: light)` için üretilir. Herhangi bir öğeye `data-theme` verilerek kapsamlı önizleme yapılabilir (stüdyodaki yan yana roller).
- Yüksek kontrast modu (`forced-colors`) Phase 02'de bileşenlerle birlikte test edilecek.

## 10. İnceleme
Tüm bu kararlar Brand Review Studio'da canlı incelenebilir: `design/studio/README.md`.

## 11. Bileşen ve etkileşim envanteri (Phase 01C/D, kanıta dayalı)
Kaynak: `design/experience/` (14 ekran). "Durum" sütunu bu fazdaki denetimin sonucudur; Phase 02c React primitifleri bu tabloyu sözleşme olarak alır (`docs/NATIVE_HANDOFF.md` §3).

| Bileşen | Prototipte | Durum |
|---|---|---|
| Button / Icon Button | `.btn`, `--primary` (tek birincil eylem), `--ghost`, `--danger`, `--sm/--lg`, `--icon` | Tutarlı. Ekranda tek turuncu eylem kuralı Assistant'ta ihlal ediliyordu (01B.3'te düzeltildi). |
| Input / Search / Select | `.field` (+ ikon), `select` aynı kabukta | Tutarlı; odakta `--s-focus-ring`. |
| Toggle / Checkbox | `.switch` (checkbox), `.chk` | Tutarlı; Settings'te kilitli anahtar `disabled` + metin. |
| Radio / Segmented | `.seg[role=radiogroup] > button[role=radio]` | **4 ayrı uygulama** (Home, Dock popover, Settings, Focus/Timeline). Home/Settings/Dock ok tuşlarıyla seçer; Focus ve Timeline segmentlerinde ok tuşu yok (Tab ile erişilir). → 02c: tek `Segmented` (roving tabindex). |
| Slider | Yok | Gereksinim yok (render ölçeği segment ile). |
| Tabs | `.in-tabs` (rota bağlantıları, `aria-current`) | Tutarlı (System…Automations). Settings yan gezinme kullanır (bilinçli). |
| Tooltip | `data-tip` → tek `#tip`, odak + hover, Esc kapatır | Tutarlı; Dock ipuçları tercihe bağlı (açık/gecikmeli/kapalı). |
| Context menu / Dropdown | `openMenu()` (`role=menu`, ok tuşları, Esc/Tab kapatır, odak geri) | Tutarlı (Dock, Projects, Dock "Diğer"). |
| Dialog | `confirmDialog()` (`alertdialog`, odak tuzağı, varsayılan odak İptal, Esc, odak geri) | Tutarlı. **01C/D düzeltmesi:** rota değişince (tarayıcı Geri) iptal edilip kaldırılır. |
| Popover | Dock ayarları (`role=dialog`, modal değil, Esc, dışarı tıklama) | Tutarlı. |
| Toast | `toast()` (`role=status`, 2,6 sn) | Tutarlı. |
| Drawer | Yok | Detay panelleri sabit sütun (Timeline, Automations, Knowledge, Atlas). |
| Breadcrumb | Storage `.crumbs` | Tek kullanım. |
| Status / Availability | `.state`, `av()` (Unknown/Unavailable/Permission ikon + metin, asla 0), `.au-risk`, `.au-rs`, `.tstate` | Renk + ikon/şekil + metin. Kontrast: `.au-risk--read` 4,08:1 → düzeltildi. |
| Progress | `.meter`, Island ilerleme, Focus halkası | Focus halkasının saniyelik geçişi kaldırıldı (ölçülen GPU maliyeti). |
| Load states | `stateView()` (loading/empty/unknown/unavailable/error + retry) | Intelligence ekranları + Timeline. |
| Command result | `.cmd__opt` (listbox/combobox, `aria-activedescendant`) | Tutarlı. |
| Data table | `.dtable` (yapışkan başlık, `num`, yoğunluk tercihi) | Tutarlı. |
| Technical detail panel | `.sheet`, `.au-p`, `.tl-p`, `.as-rail` | Aynı desen, farklı sınıf adları → 02c: tek `DetailPanel`. |

**Token denetimi:** global katmanlar `--s-z-*` (dock 100 < popover 200 < palette 300 < island 400 < dialog 500 < toast 600); bileşen içi 1–5 değerleri yerel istifleme bağlamındadır. Süreler `--t-*` (motion-scale ile); sabit süreler yalnız Focus ortam animasyonları (reduced motion'da kapalı) ve bir reddetme sarsıntısı. Hex değerleri: Settings önizlemeleri ve kapak metinleri palet token'larına bağlandı; kalan 6 hex, 01B.2'de dataviz doğrulayıcısından geçmiş **Storage kategori paletidir** (bilinçli).

**Etkileşim sözleşmesi:** Esc = en üstteki katmanı kapat (dialog → menü → popover → Command → seçim → sade görünüm); Enter = odaktaki öğeyi etkinleştir / Command'da çalıştır; dialog kapanınca odak açan öğeye döner; rota değişimi açık dialogu iptal eder; undo/redo yalnız Automations (Ctrl Z / Ctrl Y, 60 adım); seçim rengi Signal Orange; reduced motion: 100 ms opaklık, 3D tween yok, ortam animasyonu yok. **Forced colors:** odak `CanvasText`, seçim `Highlight` çerçevesi (01C/D).
