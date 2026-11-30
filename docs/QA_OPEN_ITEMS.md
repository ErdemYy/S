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
