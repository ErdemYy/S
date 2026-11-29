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
