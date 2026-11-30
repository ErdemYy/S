# Açık QA maddeleri

Bu liste, otomatik araçlarla doğrulanamayan ya da bu ortamda henüz yapılmamış kontrolleri izler. Her madde yapılana kadar **NOT_RUN** veya **BLOCKED** kalır. Hiçbiri PASS sayılmaz.

| # | Madde | Kapsam | Durum | Not |
|---|---|---|---|---|
| A11Y-01 | Ekran okuyucu testi (NVDA ve Windows Narrator) | Home, Projects, Project Details, Workspaces, Dock, Command, Island | NOT_RUN | ARIA rolleri koda eklendi: radiogroup, listbox/combobox, dialog, application, aria-current ve aria-pressed. Gerçek okuyucuyla dinlenmedi. |
| A11Y-02 | Renk körlüğü simülasyonu (protanopi, döteranopi, tritanopi, akromatopsi) | Signal Orange ile ifade edilen seçim, durum noktaları, 3D seçim halkası ve faz çizgisi | NOT_RUN | Phase 01A'dan devralındı. Durum bilgisi metinle de veriliyor; bunun yeterli olup olmadığı simülasyonla doğrulanmadı. |
| A11Y-03 | Windows Yüksek Karşıtlık / Forced Colors | Bütün ekranlar | NOT_RUN | `forced-colors` için özel stil eklenmedi. |
| A11Y-04 | 3D sahnenin sözel alternatifi | Workspaces / Development | KISMİ | 2D liste görünümü ve nesne listesi var. Sahnenin kendisi `role="application"` ve açıklayıcı bir etiketle sunuluyor. Okuyucu deneyimi A11Y-01 kapsamında doğrulanmadı. |
| A11Y-05 | %200 tarayıcı yakınlaştırması ve 1100 px altı genişlik | Bütün ekranlar | NOT_RUN | Yalnızca %125 ve %150 ölçek test edildi. |
| PERF-01 | Gerçek GPU'da kare süresi ve bellek ölçümü | Development 3D sahnesi | NOT_RUN | QA yazılım WebGL (SwiftShader) ile çalıştı. Kare süresi ölçülmedi, yalnızca kare sayısı (render-on-demand) doğrulandı. PERFORMANCE_BUDGET'e göre PASS denemez. |
| PERF-02 | Gerçek sekme arka plana alındığında render'ın durması | Development 3D sahnesi | KISMİ | `document.hidden` değeri QA'da simüle edildi, çünkü headless sekmeler gizlenemiyor. Gerçek pencere küçültmesiyle elle doğrulanmadı. |
| VIS-01 | Konsept oda görsellerinin açık tema varyantı | Workspaces, Home "Nötr" | KAPANDI — kullanıcı onayı (Phase 01B.1, 9/9) | Sahne her iki temada da koyu "fotoğraf stüdyosu" olarak gösteriliyor (`data-theme="dark"` kapsamı). Kullanıcı incelemesinde onaylanmalı. |

## Phase 01B.2 — Intelligence Experience

| # | Madde | Kapsam | Durum | Not |
|---|---|---|---|---|
| A11Y-06 | Ekran okuyucuyla grafik ve 3D alternatifleri | Knowledge, Atlas, System donanım, AI ofis | NOT_RUN | Her görselleştirmenin liste veya 2D alternatifi ve klavye gezinmesi var: ok tuşları, Enter, Esc. NVDA veya Narrator ile dinlenmedi. |
| A11Y-07 | Renk körlüğü: depolama kategorileri ve AI görev durumları | Storage, AI Center | KISMİ | Depolama paleti dataviz validator ile all-pairs doğrulandı (iki mod). Açık modda kontrast uyarısına karşılık hücre etiketleri ve tablo görünümü var. AI durumları metin ve nokta ile birlikte gösteriliyor. Simülasyon görsel olarak yapılmadı. |
| PERF-03 | Gerçek GPU: donanım ve ofis sahneleri | System, AI Center | NOT_RUN | Yalnız yazılım WebGL ile ölçüldü (çizim çağrısı ve üçgen sayısı, boşta 0 kare, ofis animasyonu ≤ 12 fps). Kare süresi, GPU belleği ve güç tüketimi ölçülmedi. |
| PERF-04 | Ofis çizim çağrısı sayısı | AI Center | AÇIK RİSK | Statik mesh'ler malzemeye göre birleştirildi (`mergeStatic`, 877 → 472 çizim çağrısı); istasyonlar arası instancing yok. Gerçek GPU ölçümünde bütçeyi aşarsa istasyonlar instancing ile birleştirilecek. |
| PERF-05 | 3D ekrandan çıkış gecikmesi | AI Center ofis → diğer ekranlar | AÇIK İNCELEME | Yazılımsal WebGL'de (SwiftShader) ofis sahnesinden çıkış 1600 ms'yi aşabildi (`G K` testi). Test sabit bekleme yerine koşul yoklamasına çevrildi; bu bir **test düzeltmesidir, performans iyileştirmesi değildir**. Gerçek GPU'da sahne kapatma (`destroy` + `forceContextLoss`) süresi ölçülmedi. |
| UX-01 | Pano erişimi | Prompt kütüphanesi, Devir | KISMİ | `navigator.clipboard` desteklenmiyorsa `execCommand` geri dönüşü var. Native üründe Tauri pano izni gerekir; Phase 02+ kararı. |
| UX-02 | Atlas yoğun sektör etiketleri | System Atlas | KISMİ | Yoğun katmanlarda (servis, işlem, oturum, port) etiketler yalnız seçimde veya zincirde görünür. Sistem sektöründe küçük etiket yakınlıkları kalıyor. |

## Phase 01B.3 — Productivity Experience

| # | Madde | Kapsam | Durum | Not |
|---|---|---|---|---|
| A11Y-08 | Ekran okuyucuyla otomasyon tuvali ve zaman çizelgesi | Automations, Timeline | NOT_RUN | Tuvalin liste görünümü, klavyeyle düğüm taşıma/silme, panelden bağlantı ekleme var; Timeline blokları buton ve `aria-label` taşıyor. NVDA/Narrator ile dinlenmedi. |
| A11Y-09 | Timeline tür ayrımı renk körlüğünde | Timeline | KISMİ | Türler kulvar etiketi + ikon + desen (dolu, tarama, çerçeve, işaret şekli) ile ayrışıyor; renk simülasyonu yapılmadı. |
| PERF-06 | Focus zamanlayıcısının gerçek pencere küçültmede doğruluğu | Focus, Island | KISMİ | Zaman `Date.now()` farkından hesaplanır; gizli sekme `document.hidden` simülasyonu ve saat ilerletme kancasıyla doğrulandı. Gerçek pencere küçültme / uyku-uyanma elle denenmedi. |
| PERF-07 | Otomasyon tuvali büyük akışlarda | Automations | AÇIK RİSK | Şablonlar 4–6 düğüm. Sürüklemede yalnız ilgili düğüm ve kenarlar güncellenir; 100+ düğümde ölçülmedi. |
| PERF-08 | Settings › Performans tercihlerinin gerçek GPU etkisi | System, AI Center 3D | NOT_RUN | Render ölçeği ve gölge açma/kapama uygulanıyor; etkisi yalnız yazılımsal WebGL'de gözlendi. |
| UX-03 | Asistanın kapsamı | Assistant | BİLİNÇLİ SINIR | 10 kural tabanlı niyet; diğerleri “anlaşılmadı” olarak raporlanır. Gerçek dil modeli Phase 09 kararıdır. |
| QA-FLAKY-01 | 01B.1 reduced-motion (OS) kamera odağı kare sayımı | Workspaces 3D | KIRILGAN | Bir koşuda 0 kare (141/142), sonraki koşuda geçti. Test seçimden sonra sabit 150 ms bekliyor; koşul tabanlı beklemeye çevrilmeli. |
| UX-04 | Native tercihler | Settings | BİLİNÇLİ SINIR | Windows başlangıcı, sistem geneli kısayol, Island tam ekran gizleme/monitör seçimi kaydedilir ama uygulanmaz (“gelecek” etiketi). |

## Phase 01C/D — durum güncellemesi (2026-11-30)
Yöntem anahtarı: **GERÇEK** = gerçek donanım/oturum ölçümü · **SİM** = tarayıcı emülasyonu (CDP) · **OTO** = otomatik denetim (ekran okuyucu testi değildir).

| # | Yeni durum | Kanıt / not |
|---|---|---|
| A11Y-01 | **NOT_RUN** | Gerçek NVDA/Narrator dinlemesi yapılmadı (insan kulağı gerekir; Windows ayarı değiştirilmedi). OTO: 14 ekran × 2 tema AX ağacında isimsiz etkileşimli öğe 0, yinelenen id 0 (`tests/a11y.mjs`). Manuel QA listesinde. |
| A11Y-02 | **PASS (SİM)** | CDP `setEmulatedVisionDeficiency`: protanopi, döteranopi, tritanopi, akromatopsi × Storage, Timeline, Automations, AI. Durumlar metin + şekil/desenle ayırt ediliyor. Gerçek renk körü kullanıcı testi yok. |
| A11Y-03 | **FAIL → düzeltildi → PASS (SİM)** | `forced-colors: active` emülasyonunda odak çerçevesi ve seçim görünmüyordu (box-shadow düşüyor). `prod.css` forced-colors bloğu eklendi: odak `CanvasText`, seçim `Highlight`. Gerçek Windows Yüksek Karşıtlık teması: NOT_RUN (sistem ayarı; manuel). |
| A11Y-04 | **DEFERRED** | 2D alternatifler mevcut; sözel deneyim A11Y-01 ile birlikte manuel. |
| A11Y-05 | **PASS (SİM)** | %200 = 960×540 @2: 14 ekranda yatay taşma 0, kırpılmış kontrol 0. Not: Automations 960 px'de tuval ~370 px'e sıkışıyor (kullanılabilir) → dar düzen Phase 02c'ye **DEFERRED**. |
| A11Y-06 | **NOT_RUN** | Ekran okuyucu (A11Y-01 ile). |
| A11Y-07 | **PASS (SİM)** | A11Y-02 ile aynı koşu. |
| A11Y-08 | **NOT_RUN** | Ekran okuyucu; klavye ve liste alternatifleri QA'da PASS. |
| A11Y-09 | **PASS (SİM)** | Timeline türleri 4 CVD simülasyonunda ayırt ediliyor. |
| Kontrast | **FAIL → düzeltildi → PASS (OTO)** | Otomatik tarama: `.au-risk--read` 4,08:1 ve `.se-live` 3,68:1 (özgüllük hatası) düzeltildi. Kalan bulgular kapak görselleri üzerindeki metin (denetleyici görseli göremiyor; görsel olarak doğrulandı). |
| PERF-01 | **PASS (GERÇEK, tarayıcı prototipi)** | RTX 4050 Laptop, ANGLE D3D11. Workspaces etkileşim: kare p50 6,9 ms, p95 ≤ 7,9 ms, 50 ms üstü kare 0. Native ölçüm Phase 02+. |
| PERF-02 | **NOT_RUN** | Headless ölçümde gerçek pencere küçültme yok; `document.hidden` SİM ile render 0. Manuel QA listesinde. |
| PERF-03 | **PASS (GERÇEK)** | Donanım: boşta 6 sn'de 0 render. Ofis: durum animasyonu ≤ 12 fps (6 sn'de 64 kare), duraklatınca 0; renderer CPU %6,6 → %0,3. |
| PERF-04 | **KAPANDI (GERÇEK)** | Ofis 462 çizim çağrısı; etkileşimde p95 7,1–7,4 ms. Instancing gerekmedi. |
| PERF-05 | **KAPANDI (GERÇEK)** | AI Center → Knowledge gerçek GPU'da 19–20 ms (5 koşu); gecikme yazılımsal WebGL'e özgü. |
| PERF-06 | **KISMİ** | Focus çalışırken renderer %5 / GPU %8,5 → halka geçişi kaldırıldı → %0,3 / %0,4 (GERÇEK). Gerçek küçültme/uyku NOT_RUN. |
| PERF-07 | **NOT_RUN** | 100+ düğüm senaryosu yok. |
| PERF-08 | **NOT_RUN** | Düşük kaynak profilinin gerçek GPU etkisi karşılaştırmalı ölçülmedi (yalnız ayarın uygulandığı doğrulandı). |
| PERF-09 (yeni) | **AÇIK RİSK** | System → AI ofis açılışı ~550 ms, en uzun kare donması ~500 ms → `compileAsync` + `checkShaderErrors` kapatma ile ~250–340 ms. Kalan: sahne kurulumu (geometri + birleştirme). Phase 12: parçalı kurulum veya önceden birleştirilmiş geometri. |
| QA-FLAKY-01 | **Düzeltildi** | Sabit 150 ms bekleme → kare sayısı sabitlenene kadar koşul beklemesi. |
