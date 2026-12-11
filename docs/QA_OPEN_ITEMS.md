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

## Phase 02 — Native Windows Desktop (2026-11-30)

Yöntem: release `S.exe` (gerçek WebView2 158.0.4370.45, RTX 4050), `apps/desktop/tests/qa-native.mjs` (108 otomatik kontrol + 3 MANUAL), `perf-native.mjs`, `visual.mjs`, `narrow.mjs`. Tarayıcı testleri native test sayılmadı.

| No | Durum | Not |
|---|---|---|
| A11Y-01 | **NOT_RUN** | Ekran okuyucu insan gerektirir. Native başlık çubuğu düğmeleri `aria-label` taşıyor (OTO). Manuel listede. |
| A11Y-03 | **NOT_RUN (gerçek tema)** | Caption düğmeleri için `forced-colors` stili eklendi; gerçek Windows Yüksek Karşıtlık teması elle denenmedi. |
| A11Y-05 | **DEFERRED** | Native minimum istemci 1024×640: Automations düzenleyicisinde yatay taşma 0, kırpılmış kontrol 0, tuval 415 px (kullanılabilir, sıkışık). Dar düzen önerisi açık. |
| A11Y-06 / A11Y-08 | **NOT_RUN** | Ekran okuyucu (A11Y-01 ile). |
| PERF-02 | **PASS (GERÇEK, native)** | Uygulamanın kendi küçültme düğmesiyle gerçek pencere küçültme: Workspaces 3D'de 3D animasyon istense bile 0 render (`paused: hidden`); WebView2 `document.hidden` küçültmede **false** kalıyor, bu yüzden `core/visibility.ts` native durumu ekliyor. Geri dönünce render sürüyor (kusur bulundu ve düzeltildi: aynı boyutta geri dönüşte `resized` gelmiyordu). Tepside WebView süreçleri tamamen kapanıyor. |
| PERF-06 | **PASS (GERÇEK, native)** / uyku NOT_RUN | 6 sn küçültme: geçen 9,0 sn / duvar saati 9,0 sn. Tepside pencere yokken (WebView yok edilmiş) 19 sn / 19,4 sn. Home ile aynı oturum. Uyku/uyanma denenmedi. |
| PERF-07 | **NOT_RUN** | 100+ düğüm senaryosu yok (değişmedi). |
| PERF-08 | **NOT_RUN** | Değişmedi. |
| PERF-09 | **AÇIK RİSK** | Native'de AI Center 3D hazır olma 828–1051 ms (Workspaces 1,3 sn ilk yükleme, System 0,45–0,53 sn). Kalan sahne kurulumu Phase 12. |
| WIN-01 (yeni) | **MANUAL** | Başlık çubuğundan fareyle sürükleme, çift tıklamayla büyütme, Snap (Win+←/→, Win+Z), kenardan yeniden boyutlandırmanın minimumda durması. Otomatik: `ptMinTrackSize` 1040×649 (1024×640 + çerçeve), caption düğmeleri, SetWindowPos ile taşıma/boyut. Snap Layouts açılır menüsü (büyüt düğmesi üzerinde bekleyince) özel başlık çubuğunda **desteklenmiyor** (bilinen sınır). |
| WIN-02 (yeni) | **MANUAL** | Tepsi simgesi: sol tık açar; menü Aç / Gizle / Ayarlar / Çık; koyu görev çubuğunda beyaz, açıkta siyah resmi simge. Otomatik: tepsiye gizleme, tepside yeniden açma (show_main), tek örnek, Çık. |
| WIN-03 (yeni) | **NOT_RUN** | Gerçek Windows ölçeği %125/%150 ve ikinci monitör (makinede tek monitör, ölçek değiştirilmedi). Çoklu monitör güvenli geri yükleme kayıtlı geometriyle otomatik test edildi (birim + native). |
| PERF-10 (yeni, faz kapanışında açıldı) | **AÇIK** | Tepsiden pencereye dönüş 871–1015 ms (ikinci süreç + tek örnek devri dahil üst sınır) > hedef 800 ms (PB-02 KISMİ). Doğrudan tepsi tıklaması yolu ayrıca ölçülmedi. |
| PERF-11 (yeni, faz kapanışında açıldı) | **NOT_RUN** | Gerçek soğuk başlangıç (yeniden başlatma sonrası, OS önbelleği soğuk) ölçülmedi; 0,8 sn sıcak açılıştır. |
| VIS-02 (yeni, faz kapanışında açıldı) | **AÇIK** | Açık tema native↔prototip görsel karşılaştırması geçersizdi (2560 vs 1920, %31,6); doğru pencere boyutunda yeniden yapılmalı. |
| QA-FLAKY-02 (yeni) | **KIRILGAN (test)** | 01B.1 `qa.mjs` üretim frontend'inde bir koşuda `theme/lang … projects` 141/142, tekrarında 142/142. Neden: üretim girişi `boot.ts` ana modülü dinamik yükler (native'de ayarlar önce Rust'tan okunur); dinamik import `load` olayını beklemez, test ise `load` + 500 ms bekler. Ürün kusuru değil; Playwright'a taşınırken koşul beklemesine çevrilmeli. |

## Phase 03 — Native System Engine (2026-12-01)

Yöntem: release `S.exe`, `tests/qa-system.mjs` (gerçek donanım, Windows araçlarıyla karşılaştırma), `tests/perf-system.mjs`, `cargo test --workspace`, `node --test tests/unit/`. Tarayıcı paketleri native test sayılmadı.

| No | Durum | Not |
|---|---|---|
| PERF-07, PERF-08, PERF-09 | **değişmedi** | Bu fazda etkilenmedi (Automations, Settings › Performans, AI ofis). Yeniden test edilmedi. |
| PERF-10 (tepsiden açılma) | **AÇIK** | Bu fazda yeniden ölçülmedi; tepside örnekleyici varsayılan olarak boşta (0 aralık) olduğundan etkilenmesi beklenmez. |
| PERF-11 (soğuk başlangıç) | **NOT_RUN** | Yeniden başlatma yapılmadı; ölçülen değerler sıcak başlangıçtır. |
| VIS-02 (açık tema karşılaştırması) | **AÇIK** | Canlı System ekranı açık temada doğru pencere boyutunda çekildi (`tests/out/phase03/`), fakat prototiple piksel karşılaştırması anlamlı değil (veriler gerçek). Kullanıcı görsel onayı manuel listede. |
| QA-FLAKY-02 | **KIRILGAN (test)** | Değişmedi. |
| QA-FLAKY-03 (yeni) | **KIRILGAN (test, tarihe bağlı)** | 01B.3 `qa-prod.mjs` "month calendar marks empty and missing-data days" ayın 1. günü başarısız: takvimde yalnız bugün (verili) var, boş/eksik gün hücresi yok. Timeline koduna dokunulmadı; test sabit bir tarihe/aya bağlanmalı. 2026-12-01 koşusu 200/201. |
| BUG-P03-1 (yeni, düzeltildi) | **KAPANDI** | Projeler ve Proje Ayrıntıları ekranları `#view` üzerindeki dinleyicilerini kaldırmıyordu (prototipten gelen sızıntı). Projeler ziyaret edildikten sonra System › İşlemler aramasına (`id="pq"`) yazmak Projeler ekranını yeniden çiziyordu; Proje Ayrıntıları'nın sızan `data-go` işleyicisi Atlas bağlantılarını `#/projects/…`'e yönlendirebiliyordu. `AbortController` ile düzeltildi; qa-system ile doğrulandı. |
| BUG-P03-2 (yeni, düzeltildi) | **KAPANDI** | Telemetri kapatılıp açıldığında ön yüzdeki "kapalı" bayrağı abonelik olmadığından hiç temizlenmiyordu. Bayrak artık tercihten de türetiliyor; qa-system ile doğrulandı. |
| HW-01 (yeni) | **BİLİNÇLİ SINIR** | CPU sıcaklığı, fan hızı, PSU yükü: güvenli kaynak yok → UNSUPPORTED (yönetici yetkisi / çekirdek sürücüsü istenmez). |
| HW-02 (yeni) | **BİLGİ** | NVIDIA ayrıntıları (sıcaklık/güç/saat) yalnız System › Donanım açıkken okunur; hibrit dizüstülerde ayrık GPU'yu uyandırabilir. Kapatılabilir (Ayarlar › Sistem). Güç etkisi ölçülmedi (NOT_RUN). |
| DOCKER-01 (yeni) | **BİLİNÇLİ SINIR** | Kapsayıcı kaynak kullanımı ve birim boyutları okunmuyor (kapsayıcı başına yavaş istek). |
| A11Y-10 (yeni) | **NOT_RUN** | Canlı System ekranı ekran okuyucuyla dinlenmedi (A11Y-01 ile birlikte manuel). Değerler `aria-live` ile anons edilmez (saniyelik gürültü önlenir); durumlar metin + ikon ile verilir. |

## Phase 03S — Security Hardening & CodeQL Triage

| # | Madde | Kapsam | Durum | Not |
|---|---|---|---|---|
| SEC-01 | CodeQL yeniden analizi | 55 (+2 yeni) uyarı | **KAPANDI** | `a427621`: 44 fixed, 13 dismissed (gerekçeli), 0 açık. |
| SEC-02 | Yanlış pozitiflerin GitHub'da kapatılması | 13 uyarı (FP; #52, #53 kodla kapandı) | **KAPANDI** | Kullanıcı izniyle tek tek, gerekçeli dismiss (`PHASE_03S_REPORT.md` §16.3). |
| SEC-03 | `unsafe` blokların tam denetimi | `crates/s-system/src/win/*` (≈ 100 blok) | AÇIK | 03S'de yalnız CodeQL'in işaret ettiği `net.rs` ve benzer desenli `ports.rs` incelendi/sertleştirildi. |
| SEC-04 | Gitleaks / kural tabanlı sır taraması | Tüm geçmiş | BLOCKED | Önceki oturumda ikili indirme engellendi; aşılmaya çalışılmadı. GitHub secret scanning 0 uyarı — bu, sır olmadığının kanıtı değildir. |
| SEC-05 | `freezePrototype` | Tauri yapılandırması | AÇIK (öneri) | Prototip kirlenmesine karşı ek katman; three.js uyumluluğu ölçülmeden açılmadı. |
| SEC-06 | `window.__sqa` / `__s3d` tanı kancaları üretimde | Ön yüz | AÇIK (önceki istisna) | Yetki taşımıyorlar; test derlemesine taşınması ertelendi. |
| QA-VIS-03 (yeni) | `visual.mjs` açık tema örneği yanlış boyutta | Home/Settings light | KIRILGAN (test) | Açık tema native örneği son döngü boyutunda (2560×1440) çekiliyor, prototip 1920×1080 → `home-light` %32,6 fark ölçüm hatasıdır; görsel inceleme aynı düzeni gösterdi. Düzeltilmedi (bu fazın kapsamı dışında, harness değişikliği). |
| A11Y-11 (yeni, önceden var) | Açık tema metin kontrastı (otomatik tarama) | Home, Projects, Project Details (açık tema) | AÇIK | `a11y.mjs`: açık temada sırasıyla 4/38, 9/93, 1/57 kontrast uyarısı; koyu tema 0. 03S değişiklikleri geri alınarak ölçüldüğünde **aynı** sonuç → bu fazdan kaynaklanmıyor. Onaylı tasarım (01B.1) kapsamında; ayrı inceleme gerekir. |

## Phase 04 — Projects Engine

| # | Madde | Kapsam | Durum | Not |
|---|---|---|---|---|
| PRJ-01 | Gerçek araç başlatma (Explorer, terminal, VS Code, Visual Studio, Unity, JetBrains, Claude/Codex CLI) | Project Details araç satırı, S Command | MANUAL | Otomatik testler araç açmaz (yalnız ret yolları + argüman/plan birim testleri). Konsol araçlarının GUI süreçten `CREATE_NEW_CONSOLE` ile açılan pencerede etkileşimli çalıştığı elle doğrulanmalı. |
| PRJ-02 | Native klasör seçici | Projeler › Proje/Klasör ekle | MANUAL | QA test modunda seçici yanıtı ortam değişkeniyle verilir; gerçek diyalog elle denenmeli (iptal, sürücü kökü reddi, ağ yolu reddi). |
| PRJ-03 | Büyük gerçek kök performansı | Keşif | KISMİ | Sentetik 150 proje / 600 gürültü klasörü: tümü bir kez, 818 klasör, ~107 ms (debug). Yüzlerce projelik **gerçek** kök ölçülmedi. |
| PRJ-04 | Depo yapılandırmasıyla kod yürütme | Git | **KAPANDI** | ADR-0014 rev. 2: izin listesi kapısı + sertleştirme; kontrol/S karşılaştırmalı testler. |
| PRJ-05 | Galeri ve Home Git göstergesi | Galeri, Home | **KAPANDI** | Temiz / N değişiklik / bilinmiyor / kullanılamıyor; tarama ve ayrıntı okumasından önbellek (kart başına sorgu yok); galeri Git filtresi. |
| PRJ-06 | Süreç çalışma klasörü | Çalışma korelasyonu | BİLİNÇLİ SINIR | Güvenli okunamadığı için kullanılmaz; yalnız exe yolu / Compose etiketi. |
| PRJ-07 | Storage ve AI Center proje adaptörü | Storage, AI Center | SINIR HAZIR | `projects/adapters.ts`: ortak `ProjectRef` (S proje id), `storageProjectFolders`, `aiProjectRefs`. Tarama/oturum eşleme yok (Phase 06/07). |
| PRJ-08 | Island proje bağlamı | Island prototipi | **KAPANDI (prototip)** | Native modda "workspace" kapsülü S'de açılan son projeyi gösterir ve açar; native Island Phase 13. |

## Phase 05 — Workspaces Engine

| # | Madde | Kapsam | Durum | Not |
|---|---|---|---|---|
| WS-01 | Gerçek çok monitör / karışık DPI / monitör çıkarma-takma | Yerleştirme, düzen kaydı, yedek monitör | MANUAL | Geliştirme makinesi tek monitörlü. Negatif koordinat, DPI dönüşümü, yedek monitör ve topoloji imzası yalnız sentetik birim testleriyle doğrulandı — gerçek donanım doğrulaması değildir. |
| WS-02 | Gerçek uygulamaların başlatılıp yerleştirilmesi (VS Code, Chrome/Edge, Unity Hub, Discord, Steam…) | Etkinleştirme | MANUAL | Otomatik QA yalnız zararsız test penceresi kopyalarını başlatır. Electron/Squirrel ve tek örnekli uygulamaların pencere eşlemesi elle denenmeli. |
| WS-03 | Native .exe seçici | Düzenleyici › Program seç | MANUAL | QA'da seçici yanıtı test anahtarıyla verilir. |
| WS-04 | Konsol araçları (Terminal, Claude/Codex CLI) düzeni | Etkinleştirme | BİLİNÇLİ SINIR | Başlatılır, yerleştirilmez (pencere terminal ana sürecine ait). AI CLI her seferinde ayrı onay. |
| WS-05 | Büyütülmüş düzen kaydı geri yükleme odak davranışı | Düzen kaydı | BİLİNEN SINIR | `ShowWindow(SW_MAXIMIZE)` pencereyi etkinleştirebilir; yalnız kayıtta büyütülmüş pencerelerde kullanılır. |
| WS-06 | Yükseltilmiş (yönetici) pencereler | Yerleştirme | BİLİNÇLİ SINIR | "İzin yok" olarak raporlanır; S yönetici yetkisi istemez. Elle doğrulama: yönetici olarak açılmış bir uygulama. |

## Phase 06 — Storage Intelligence

| # | Madde | Kapsam | Durum | Not |
|---|---|---|---|---|
| STO-01 | Gerçek Geri Dönüşüm Kutusu'na taşıma | Temizlik yürütme | BİLİNÇLİ SINIR | Phase 06 yürütmesi dry-run (ADR-0016 §9). Gerçek taşıma ayrı ADR ve garanti kanıtı gerektirir. |
| STO-02 | Tam sürücü taraması (C:, yüz binlerce klasör) | Tarama süresi, bellek sınırı, "taranmamış alan" | MANUAL | Otomatik QA yalnız sentetik ağaçlar (≤ 24 000 dosya) kullanır; kullanıcı diski taranmaz. |
| STO-03 | OneDrive/bulut yer tutucuları, sıkıştırılmış/seyrek dosyalar | Bulut sayımı, diskte boyut | MANUAL | Yer tutucu öznitelikleri birim testte değil; gerçek OneDrive klasöründe elle doğrulanmalı (indirme tetiklenmemeli). |
| STO-04 | Explorer'da göster | Gezgin açılır, dosya seçili | MANUAL | QA test modunda yalnız doğrulama yapar, Explorer açmaz. |
| STO-05 | Açık tema + EN dil görsel kontrolü | Depolama ekranı | MANUAL | Otomatik ekran görüntüleri koyu tema / TR. |
| STO-06 | Çok büyük klasörlerde düğüm sınırı (`collapsed`) | Ağaç derinliği | KISMİ | Birim testte küçük sınırla doğrulandı; gerçek 300k klasör sınırı ölçülmedi. |
| STO-07 | `app_get_capabilities` sağlayıcı modları | project/workspace/storage hâlâ "fixture" | BİLİNEN | Phase 04/05'ten süren tutarsızlık; ayrı düzeltme önerilir. |
| STO-08 | Tarama sırasında tepe RAM | Büyük kök | NOT_MEASURED | Sentetik taramalar örnekleme aralığından kısa; gerçek büyük kökte ölçülmeli. |
| STO-09 | Graphify `fsx.rs → fsx.rs` döngü kaydı | Graphify | BİLİNEN (yanlış pozitif) | Aynı dosyadaki `mod win { use super::*; }`; gerçek modül döngüsü değil. Kayıt gerekçesiyle korunur. |

## Phase 07 — AI Center & Intelligence Office

| # | Madde | Kapsam | Durum | Not |
|---|---|---|---|---|
| AI-01 | Gerçek Claude Code oturumunda hook'lar | Kurulum → gerçek olaylar → ofis durumu | MANUAL | QA gerçek yardımcı + gerçek köprü + sentetik stdin kullanır; kullanım limiti tüketmemek için gerçek Claude çalıştırılmadı. |
| AI-02 | Codex hook'ları (Store uygulaması, `/hooks` güveni) | Codex | MANUAL / DOĞRULANMADI | Bu makinede yalnız Codex masaüstü (Store) uygulaması var, CLI yok. Uygulamanın `~/.codex/hooks.json` dosyasını çalıştırıp çalıştırmadığı doğrulanmadı. |
| AI-03 | Antigravity süreç tespiti | Süreç atfı | MANUAL | Yalnız çalışırken görünür; olay entegrasyonu yok. |
| AI-04 | Aynı anda birden çok gerçek oturum ve departman yerleşimi | Ofis | MANUAL | QA sentetik çoklu oturum kullanır. |
| AI-05 | Ollama gerçek sunucu | Loopback okuma | NOT_RUN | Bu makinede kurulu değil; birim testleri sentetik dinleyici kullanır. |
| AI-06 | Gemini CLI | Entegrasyon | BİLİNÇLİ SINIR | Kurulu değil, doğrulanamadı; sonraki faz. |
| AI-07 | Kullanım/kota verisi | Sağlayıcılar | BİLİNÇLİ SINIR | Resmî yerel veri yok; tahmin gösterilmez. |
| AI-08 | Açık tema + EN dil görsel kontrolü | AI Center | MANUAL | Otomatik ekran görüntüleri koyu tema, TR. |
| AI-09 | S Island | Gerçek ada | BİLİNÇLİ SINIR | Uygulama içi prototip kapsülü gerçek oturum durumu okur; native ada Phase 13. |
| AI-10 | Graphify `s-ai` `engine.rs ↔ lib.rs` döngü kayıtları (7) | Graphify | BİLİNEN (yanlış pozitif) | `crate::…` yolları `lib.rs` üzerinden çözülüyor (`mod` + `pub use`); crate içi modül referansı, gerçek bağımlılık döngüsü değil. STO-09 ile aynı tür. Ön yüzdeki `AiCenter ↔ Views` döngüsü gerçekti ve `shared.tsx` ile kaldırıldı. |
| AI-11 | AI Center bellek kullanımı | Performans | OPTİMİZASYON ADAYI | Ofis boşta özel çalışma kümesi 234 MB (süreç ağacı, WebView2 dahil). Bütçe aşımı olarak değil, aday olarak kayıtlı; ana katkı WebView2 + three.js sahnesi. Phase 08'de büyük kapsam ayrılmadı. |
| AI-12 | Kanal kimliği: aynı kullanıcı kötü amaçlı kodu | Köprü | BİLİNÇLİ SINIR | PID yeniden kullanımı kapatıldı (oluşturma zamanı + canlılık, tek tutamaç). Aynı kullanıcıda çalışan kod yardımcıyı sahte stdin ile çalıştırarak sahte durum olayı üretebilir; eylem başlatamaz. İmzalı installer + yönetici korumalı klasör gelene dek açık (SECURITY_MODEL §19). |

## Phase 08 — Knowledge Engine & Local Knowledge Graph

| # | Madde | Kapsam | Durum | Not |
|---|---|---|---|---|
| KN-01 | Gerçek Word/PowerPoint/Excel ve çeşitli PDF üreticileriyle oluşturulmuş belgeler | Ayrıştırıcı | MANUAL | Otomatik testler yalnız sentetik OOXML/PDF kullanır (kullanıcının belgeleri okunmaz). Gerçek dosyalarla metin kalitesi elle kontrol edilmeli. |
| KN-02 | Taranmış (görüntü) PDF | OCR | BİLİNÇLİ SINIR | OCR kapsam dışı; durum `noText` olarak dürüstçe gösterilir. |
| KN-03 | `.doc/.xls/.ppt` (eski ikili Office), RTF, ODT, HTML, EPUB | Biçimler | BİLİNÇLİ SINIR | Desteklenmiyor; eski ikili Office `unsupported`. Diğerleri keşifte belge sayılmaz. |
| KN-04 | Büyük gerçek kökler (≥ 20 000 belge, çok sayıda PDF/Office) | Performans | NOT_MEASURED | Ölçüm sentetik 2000 Markdown + 14 karışık dosya ile yapıldı. Yardımcı süreç tepe belleği ayrıca ölçülmedi (Job Object sınırı 512 MB). |
| KN-05 | Gerçek OneDrive "Files On-Demand" yer tutucuları | Bulut | MANUAL | Öznitelik kontrolü (`RECALL_ON_*`, `OFFLINE`) kodda var; test ortamında gerçek yer tutucu oluşturulamadı. Junction/symlink testleri gerçek. |
| KN-06 | Fiziksel güvenli silme | Silme | BİLİNÇLİ SINIR | `secure_delete` + checkpoint; qa-knowledge kaldırılan metnin DB/WAL'de kalmadığını doğruladı. SSD, dosya sistemi kopyaları ve `s.vN.bak` yedekleri için garanti yok (SECURITY_MODEL §20). |
| KN-07 | İmzasız derlemede yardımcının aynı kullanıcı tarafından değiştirilmesi | Ayrıştırıcı | BİLİNÇLİ SINIR | AI-12 ile aynı sınır. Yardımcı yalnız metin döndürebilir, eylem başlatamaz; Job Object sınırları geçerli. İmzalı installer + korumalı klasörle kapanır. |
| KN-08 | Açık tema + EN dil görsel kontrolü; dar pencere | Knowledge ekranı | MANUAL | Otomatik ekran görüntüleri koyu tema, TR, 1440×900. |
| KN-09 | Graphify `s-knowledge` `engine.rs ↔ lib.rs` döngü kayıtları (7) | Graphify | BİLİNEN (yanlış pozitif) | `crate::…` yolları `lib.rs` üzerinden çözülüyor; AI-10/STO-09 ile aynı tür. Crate veya ön yüz döngüsü yok. |
| KN-10 | İndeksleme verimi | Performans | OPTİMİZASYON ADAYI | 2000 küçük Markdown: 3,7–7,4 sn (272–535 belge/sn, 4 koşu); süreç ağacı CPU'su yalnız %2 civarı (16 mantıksal işlemci), yani işlemci değil G/Ç/bekleme sınırlı. Olası nedenler: belge başına işlem (transaction), doğrulanmış açma çağrıları, virüs tarayıcısı. Bütçe aşımı değil. |
| KN-11 | İndeks dosyası şifrelenmez | Depolama | BİLİNÇLİ SINIR | `knowledge-index.db` kullanıcı hesabıyla korunan veri klasöründe; belge metni içerir. Notlar ana DB'de. |
| KN-12 | `app_get_capabilities` bilgi sağlayıcısı hâlâ "fixture" | Yetenekler | BİLİNEN | STO-07 ile aynı tutarsızlık (project/workspace/storage/ai da öyle); ayrı düzeltme önerilir. |
| KN-13 | Asistan (Phase 11) geri getirme kullanımı | Gizlilik | GELECEK | Bu fazda pasajlar yalnız yerelde gösterilir. Bir LLM'e gönderilecekse Phase 11 ayrıca açık onay istemelidir. |
| KN-14 | Sürücü kökü (`C:\`) seçimi | İzin | DOĞRULANDI (birim) | Yasak kök; birim testi var. Native test seçici yalnız `%TEMP%\s-test-*` kabul ettiği için uçtan uca denenemez. |

## Phase 09 — Automation Engine & Visual Workflow Studio

| # | Madde | Kapsam | Durum | Not |
|---|---|---|---|---|
| AU-01 | Gerçek Claude Code/Codex hook olayıyla AI tetikleyicisi | Tetikleyici | MANUAL | Test modunda tüm AI olayları sentetiktir; motor birim testi sentetik olayların tetiklemediğini doğrular. Gerçek oturumla uçtan uca deneme kullanıcıda. |
| AU-02 | Gerçek başlatma (Explorer, IDE, kayıtlı uygulama, belge, çalışma alanı uygulama) | Eylem | MANUAL | qa-automation test modunda süreç başlatmaz (kanıt `test`); onay akışı uçtan uca doğrulanır, gerçek başlatma Phase 04/05/08 başlatıcılarına dayanır. |
| AU-03 | Zaman tetikleyicisi gerçek saatle (yaz saati geçişi, uyku/uyanma, kaçırılan saat) | Zamanlayıcı | DOĞRULANDI (birim) / MANUAL | Sivil tarih matematiği ve gecikme algılaması birim testli; gerçek uyku/uyanma döngüsü elle denenmeli. |
| AU-04 | Sistem eşiği tetikleyicileri (CPU/bellek/disk/uyarı) gerçek yükle | Tetikleyici | MANUAL | Yalnız önbellek okunur; yapay yük üretmek test kuralı dışı. Birim testleri sahte sondajla. |
| AU-05 | Proje açıldı / çalışma alanı etkinleşti tetikleyicileri uçtan uca | Tetikleyici | DOĞRULANDI (birim) / MANUAL | Kabuk olayları kodda bağlı; native QA proje açma (Explorer/IDE) başlatmadığı için tetiklemez. |
| AU-06 | Assistant uyarlayıcısı | Entegrasyon | AÇIK | Assistant hâlâ prototip; otomasyon listesi/çalıştırma uyarlayıcısı Phase 10+. |
| AU-07 | Timeline kalıcı geçmişi | Entegrasyon | KISMİ | Aktivite etkileri oturum olay yoluna düşer; kalıcı çalıştırma geçmişi Automations › Çalıştırmalar'da. Timeline'ın gerçek veriye geçişi ayrı fazda. |
| AU-08 | Görsel QA (iki tema × iki dil, dar pencere) | Ön yüz | MANUAL | Studio onaylı düzeni ve CSS'i yeniden kullanır; yeni öğeler: onay kartı, kenar dal etiketi, duraklatma anahtarı. |


## Phase 10 — Timeline & Focus Intelligence

| # | Madde | Kapsam | Durum | Not |
|---|---|---|---|---|
| TF-01 | Gerçek uyku/uyanma ve kapak kapatma ile Focus | Focus motoru | DOĞRULANDI (birim, `TestClock`) / MANUAL | 30 sn'den büyük boşluk `gap` olarak yazılır, çalışma `suspend` nedeniyle duraklar. Gerçek askıya alma döngüsü elle denenmedi. |
| TF-02 | Gerçek DST geçiş günü (23/25 saat) ve gerçek saat değişikliği | Takvim / süre | DOĞRULANDI (birim) / MANUAL | Kovalar yerel takvimden gelir, süreler monoton saatten ölçülür. Gerçek geçiş günü elle görülmedi. |
| TF-03 | İsteğe bağlı uygulama gözlemi gerçek masaüstünde (`Desktop` kaynağı) | Gizlilik | MANUAL | QA test modunda sentetik kaynak kullanır. Onay ve geri alma uçtan uca doğrulandı; geri almadan sonra satır yazılmadığı ölçüldü. Kaydedicinin geçiş/boşta/kilit mantığı birim testli. Pozitif kayıt doğrulandı (Phase 10 kapanışı): açıkken gerçek gözlemci iş parçacığı sentetik kaynakla aralık yazar ve özet uygulama süresine yansır (`app_observer_records_when_enabled_and_stops_on_revoke` + qa-timeline-focus); geri alma, iş parçacığı son aralığı kapatana kadar bekler. Gerçek ön plan örneklemesi (`Desktop`) kullanıcının bilgisayarında elle denenmeli. |
| TF-04 | Çok günlük / aylarca gerçek kullanım (budama, 20k satır sınırları) | Saklama | NOT_RUN | Budama ve sınırlar birim testli; uzun süreli gerçek veri yok. |
| TF-05 | Focus ekranı tasarım değişiklikleri (90/15, Tamamla, +dk, Focus Studio bölümü, proje/çalışma alanı seçimi) | Görsel QA | MANUAL | Onaylı Focus ekranına eklemeler yapıldı; kullanıcı görsel onayı bekleniyor. |
| TF-06 | Live Timeline görsel QA (iki tema × iki dil) | Görsel QA | MANUAL | Yalnız koyu tema + Türkçe ekran görüntüsü alındı (`tests/out/phase10`). |
| TF-07 | Island / Home / Command'ın native Focus ile birlikte davranışı | Entegrasyon | KISMİ | Aynı `core/focus.ts` API'si kullanılıyor; qa-native tepsi/yeniden açma senaryosu geçti. Island, Phase 13'e kadar prototip pencere içinde. |
| TF-08 | Asistan adaptörü | Entegrasyon | KAPANDI (Phase 11) | Native Asistan Focus durumunu ve özetlerini `get_focus_state` / `get_activity_summary` ile okur. Focus başlatma, duraklatma, devam ve bitirme yalnız onay kartıyla yapılır (qa-assistant). |

## Phase 11 — S Assistant & Personal Intelligence (2026-12-04)
| No | Konu | Alan | Durum | Not |
|---|---|---|---|---|
| AS-01 | Gerçek OpenAI / Anthropic / Gemini hesabıyla sohbet, akış, araç çağrısı, kullanım | Sağlayıcı | MANUAL | Otomatik testlerde gerçek veya ücretli hesap kullanılmadı. Tel biçimleri sentetik akışlarla, WinHTTP yolu yerel HTTP sunucusuyla doğrulandı. Kullanıcı kendi anahtarıyla bir kez denemeli. |
| AS-02 | Gerçek Ollama modeliyle uçtan uca (araç çağrısını destekleyen bir modelle) | Sağlayıcı | MANUAL | QA, gerçek TCP üzerinden sentetik Ollama sunucusu kullandı. Gerçek model davranışı (araç seçimi kalitesi, hız) doğrulanmadı. |
| AS-03 | OpenAI uyumlu uç noktalarda araç çağrısı ve kullanım bilgisi | Sağlayıcı | UNVERIFIED | Yetenek matrisinde `unverified` olarak gösterilir. |
| AS-04 | Gerçek TLS uç noktası (sertifika doğrulama, HTTP/1.1 üzerinden SSE) | Ağ | MANUAL | Test anahtarı yalnız 127.0.0.1'e düz HTTP açar; üretim taşıyıcısı TLS dışını reddeder (birim testi). Gerçek TLS el sıkışması AS-01 ile birlikte doğrulanır. |
| AS-05 | Asistan ekranı görsel QA (iki tema × iki dil, sağlayıcı paneli, onay kartı, onay diyaloğu) | Görsel QA | MANUAL | Yalnız koyu tema + Türkçe ekran görüntüsü alındı (`tests/out/phase11`). Onaylı `.as` düzenine eklemeler yapıldı: sohbet listesi, sağlayıcı ve gizlilik panelleri. |
| AS-06 | Uygulama içi Island onay rozeti, Projects ve Knowledge "Asistana sor" bağlantıları | Görsel QA / Entegrasyon | MANUAL | Kod ve tip kontrolü yapıldı; görsel onay bekleniyor. Home onaylı ekran olduğu için yeniden tasarlanmadı; erişim Dock, S Command ve Island rozetiyle sağlanıyor. |
| AS-07 | Storage / Automation / Timeline ekranlarından doğrudan "Asistana sor" | Entegrasyon | KISMİ | Bu ekranlara buton eklenmedi. Asistan bu verileri tipli araçlarla okur. Otomasyon taslağı oluşturma (görsel akış taslağı) yapılmadı. |
| AS-08 | GPU / VRAM bilgisi (Ollama donanım notu) | Bilgi | UNSUPPORTED | Yalnız toplam RAM okunur; GPU belleği "bilinmiyor" olarak kalır. |
| AS-09 | Fiziksel güvenli silme | Gizlilik | UNSUPPORTED | SQLite satır silme; dosya düzeyinde üzerine yazma garantisi yok (KN-06 ile aynı). Dış sağlayıcıya gönderilen içerik S'den silinemez. |
| AS-10 | Yapılandırılmış çıktı (JSON schema yanıt biçimi) | Sağlayıcı | NOT_USED | Araç çağrısı yeterli olduğu için kullanılmıyor; matriste `notUsed`. |

## Phase 12 — Unified System Atlas & Spatial Experiences (2026-12-05)
| No | Konu | Alan | Durum | Not |
|---|---|---|---|---|
| ATL-01 | Atlas, Görev Atlası ve odaların açık tema + EN dil + dar pencere görsel denetimi | Görsel | MANUAL | Ekran görüntüleri yalnız koyu tema / TR / 1440×900. Diğer birleşimler kullanıcı görsel QA'sında. |
| ATL-02 | Fare ile sürükleme, döndürme, yakınlaştırma (harita ve 3D odalar) | Etkileşim | MANUAL | Klavye, düğmeler ve programatik tıklama test edildi; gerçek fare hareketi kullanıcıda. |
| ATL-03 | Uygulama → süreç ilişkisi yalnız S'nin doğruladığı açık pencerelerden | Kapsam | LIMITATION | Yeni collector yazılmadı (spec §3). Pencere doğrulaması olmayan uygulama süreçleri Atlas'ta uygulamaya bağlanmaz. |
| ATL-04 | Docker kaynak tüketimi | Kapsam | UNSUPPORTED | DOCKER-01 ile aynı; Atlas yalnız yayınlanan portları ve kapsayıcı adlarını gösterir. |
| ATL-05 | Knowledge grafiğinin 600 düğüm sınırı Atlas'a yansır | Kapsam | LIMITATION | Daha büyük dizinlerde belgeler sayılı grup düğümüne katlanır; sessiz kayıp yok. |
| ATL-06 | Hardware Lab GPU parçasından Atlas'a doğrudan bağlantı | UI | LIMITATION | GPU düğüm kimliği adaptör kimliği gerektirir; CPU, bellek, disk ve genel bakış bağlantılı. |
| ATL-07 | 12 oda geçişinden sonra özel bellek 170 → ~300 MB, sonra ~200 MB'a iniyor | Performans | MEASURED | WebGL bağlamları ve GC gecikmesi. Sahneler yok edildiğinde renderer kalmıyor (`__s3d` yok); büyüme eşiğin (150 MB) altında. Uzun süreli kullanım kullanıcıda. **Phase 20 optimizasyon adayı** (geçici artış; engelleyici değil). |
| ATL-08 | Gerçek kullanıcı verisiyle (çok proje, çok belge) Atlas | Veri | MANUAL | Otomatik testler yalnız sentetik `s-test-*` fikstürleri ve bu makinenin gerçek sistem grafiğiyle (salt okunur) çalıştı. |


## Phase 13 — Native S Island & Desktop Integration (2026-12-05)
| No | Konu | Alan | Durum | Not |
|---|---|---|---|---|
| ISL-01 | Island görsel tasarım ve animasyonlar | Görsel | **KAPANDI (kullanıcı manuel QA)** | Kullanıcı 2026-12-05 görsel tasarım ve animasyonları ACCEPTED etti. Açık tema / EN birleşimleri kullanıcı kullanımında. |
| ISL-02 | Tam ekran bastırması — genel davranış (borderless/exclusive oyunlar, video oynatıcılar, sunum) | Masaüstü | KISMİ / MANUAL | QA sırasında gerçek bir borderless tam ekran oyun Island'ı birincil monitörde bastırdı (yalnız ön plan dikdörtgeni okundu). Exclusive tam ekran kipleri Windows bildirmezse algılanamayabilir (belgelenmiş sınır). |
| ISL-03 | Gerçek medya uygulamasında bilgi, albüm kapağı, durdurma, sonraki şarkı, ses kontrolü | Medya | **KAPANDI (kullanıcı manuel QA)** | Kullanıcı 2026-12-05 gerçek medya bilgileri, albüm kapağı, durdurma, sonraki şarkı ve ses kontrolünü PASS olarak doğruladı. Otomatik QA kullanıcının çalmasına dokunmaz. |
| ISL-04 | Varsayılan kısayollar AltGr karakterleriyle çakışıyordu (Türkçe-Q: Ctrl+Alt+A/I/S) | Kısayol | **KAPANDI** | Varsayılanlar Ctrl+Alt+Space / Ctrl+Alt+Shift+A / I / S (Shift içeren birleşim AltGr değildir). Değiştirilmemiş eski varsayılanlar `shortcuts.rev` ile bir kez taşınır; kullanıcının kendi seçimi korunur (birim testi). Çakışma denetimi yerinde kalır. |
| ISL-05 | Çoklu monitör: çıkarma/takma (hot-plug), farklı DPI'lar, negatif koordinatlar | Masaüstü | KISMİ / MANUAL | Yerleşim ve geri dönüş kuralları birim testli (`s-island::place`); bu makinede tek monitör var. |
| ISL-06 | Görselleştirici gerçek müzikle | Ses | **KAPANDI (kullanıcı manuel QA)** | Kullanıcı müziğe tepki veren görselleştiriciyi PASS olarak doğruladı. Uzun süreli CPU ölçümü Phase 20 genel performans kapsamında. Mikrofon kullanılmaz. |
| ISL-07 | Windows bildirim merkezi (toast) | Bildirim | DESTEKLENMİYOR | İmzasız/paketlenmemiş uygulamada güvenilir değil; bildirimler yalnız Island'da (`nativeToasts: false`). Phase 20 kod imzalama kararıyla yeniden değerlendirilir. |
| ISL-08 | Windows ile başlatma — gerçek HKCU Run anahtarı ve yeniden başlatma | Başlangıç | MANUAL | QA yalnız izole `HKCU\Software\S-test-*\Run` anahtarına yazdı; gerçek Run anahtarı parmak iziyle değişmedi. |
| ISL-09 | Asistandan gerçek uygulama başlatma, medya ve ses değişikliği | Asistan | KISMİ | Kullanıcı Claude başlatma onay kartını PASS olarak doğruladı; onay sonrası gerçek başlatma sonucu MANUAL olarak açık. |
| ISL-10 | Tepsideyken Island açıksa WebView2 tarayıcısı yaşar (≈ 147 MB, 7 süreç) | Performans | MEASURED | Island kapalıyken Phase 02 garantisi aynen geçerli (tepside WebView yok, qa-native). Phase 20 optimizasyon adayı (engelleyici değil). |
| ISL-11 | Antigravity bilinen uygulama değil | Asistan | BİLİNÇLİ SINIR | Yalnız kullanıcının Workspaces'te kaydettiği özel uygulama olarak başlatılabilir. |
| ISL-12 | Gerçek AI oturumu (Claude/Codex) sırasında Island AI durumu | AI | MANUAL | Island AI durumu Phase 07 hook köprüsünden gelir; gerçek Claude/Codex otomatik testlerde çalıştırılmadı. AI durumu ekran görüntüsü alınmadı. |
| ISL-13 | Çalışan bir otomasyon akışıyla Island Automation durumu (native uçtan uca) | Otomasyon | NOT_RUN | Island otomasyon motoru olaylarına bağlı; öncelik kuralları birim testli; native QA yalnız sahte çalıştırma kimliğiyle iptalin reddini doğruladı. |

## Phase 14 — Windows Control Engine (2026-12-06)
| No | Konu | Alan | Durum | Not |
|---|---|---|---|---|
| WC-01 | Gerçek parlaklık değişikliği (dahili WMI / harici DDC/CI) | Ekran | MANUAL | QA'da okuma gerçek (dahili panel WMI ile okunuyor), değişiklik benzetildi. Harici monitör bu makinede yok. |
| WC-02 | Gerçek çözünürlük / yön / çoklu ekran değişikliği ve 15 sn geri alma | Ekran | MANUAL | Benzetildi; geri alma mantığı birim + QA ile doğrulandı. Tek monitör: topoloji `unsupported`. |
| WC-03 | Gerçek Wi-Fi / Bluetooth radyosu aç-kapat, bilinen ağa bağlanma, bağlantı kesme | Ağ | MANUAL | Windows bu makinede radyo erişimine izin veriyor (`controllable=true`); değişiklikler benzetildi. Konum izni olmayan sistemde `permissionRequired` gerçek davranışı MANUAL. |
| WC-04 | Gerçek kilitleme, uyku, hazırda bekletme, zamanlanmış kapatma / yeniden başlatma ve iptal | Güç | MANUAL | Otomatik testte bilgisayara uygulanmadı; jeton, geri sayım, Windows zamanlayıcısı ve iptal yolları benzetildi. |
| WC-05 | Gerçek ana ses / uygulama sesi değişikliği | Ses | MANUAL | Test modunda kabuk tarafı da benzetiliyor (kullanıcının sesi değişmedi). Phase 13 ses kontrolü kullanıcı tarafından PASS. |
| WC-06 | Gerçek ekran görüntüsü (ekran / pencere) panoya ve dosyaya; kaydetme iletişim kutusu | Yakalama | KISMİ | Test penceresinde PrintWindow + PNG yolu kodlandı; kullanıcının ekranı yerine fikstür kullanıldı. Gerçek pano/dosya çıktısı MANUAL. |
| WC-07 | Bluetooth aygıtlarının bağlantı durumu ve pil seviyesi | Aygıt | BİLİNÇLİ SINIR | PnP düğümlerinden listelenir (AEP sorgusu 30 sn radyo taraması yapıyordu); bağlantı "bilinmiyor", pil hiç tahmin edilmez. Aygıt türü yalnız Windows'un gösterdiği addaki açık sözcüklerden. |
| WC-08 | Varsayılan ses aygıtını değiştirme, gece ışığı, HDR, Bluetooth eşleştirme/bağlantı kesme, bölge yakalama | Çeşitli | DESTEKLENMİYOR (yönlendirme) | Belgelenmiş API yok → yalnız Windows Ayarları / Ekran Alıntısı Aracı açılır (`redirectOnly`). |
| WC-09 | Ağ değişikliği otomasyon tetikleyicisi | Otomasyon | NOT_RUN / kapsam dışı | Bu fazda güvenilir bir olay kaynağı bağlanmadı; tetikleyici sunulmuyor (uydurulmadı). |
| WC-10 | Knowledge kaynaklarının dosya işlemleri kökü olması | Dosya | KISMİ | İzinli kökler şimdilik kayıtlı proje klasörleri; Knowledge kaynak yolu bu fazda dışa açılmadı. |
| WC-11 | Island paketi kontrol sözlüğü verisini içeriyor | Performans | MEASURED | Birkaç on KB metin verisi; ana paket yüklenmiyor (birim testi). |
| WC-12 | Asistan uygulama/pencere ad eşleştirmesi | Asistan | BİLİNÇLİ SINIR | Ad yalnız açık ses oturumları / pencerelerin exe adına göre eşlenir (sık adlar için küçük takma ad tablosu); birden fazla pencerede ilki seçilir ve kartta "1 / N" gösterilir. |
| WC-13 | Kontrol Merkezi görsel denetimi (açık tema, EN, dar pencere) | Görsel | MANUAL | Ekran görüntüleri koyu tema / TR. |

## Phase 15 — AI Task Orchestration (2026-12-06)
| No | Konu | Alan | Durum | Not |
|---|---|---|---|---|
| ORC-01 | Gerçek Claude Code headless görevi (salt okunur + worktree yazma) | Sağlayıcı | MANUAL | Otomatik testte yalnız sentetik fikstür kullanıldı. Kullanıcının hesabı ve kotası harcanmadı. |
| ORC-02 | Gerçek Codex `exec` görevi | Sağlayıcı | KAPALI (fail-closed) | ORC-03 gereği Codex otomatik görevi kapatıldı. Adaptör kodu duruyor; yeniden açmak için gerçek bir sandbox doğrulaması gerekir. |
| ORC-03 | Sağlayıcının gerçek erişim sınırının doğrulanması | Güvenlik | ÇÖZÜLDÜ (fail-closed); gerçek CLI MANUAL | Claude: her görevde `init` raporu (araçlar, izin kipi, cwd, MCP) birebir doğrulanır. Uyuşmazlık ya da izin dışı bir araç çağrısı görevi `PolicyViolation` ile anında durdurur; fikstürle 5 senaryo doğrulandı. Codex: doğrulanamadığı için otomatik görev kapalı. Gerçek Claude'un `init` alanları MANUAL (ORC-01/05). |
| ORC-04 | Codex `-c mcp_servers={}` ile MCP sunucularının kapanması | Güvenlik | GEÇERSİZ | Codex otomatik görevi kapalı (ORC-03). |
| ORC-05 | Claude `--permission-prompts none` / `--restricted` davranışı gerçek CLI sürümünde | Güvenlik | MANUAL | Asgari sürüm denetimi var; gerçek davranış MANUAL. |
| ORC-06 | Antigravity / Gemini görev gönderimi | Sağlayıcı | DESTEKLENMİYOR | Resmî headless görev arayüzü yok veya yazma kapsamı zorlanamıyor. Yalnız başlatma/kopyalama sunulur. |
| ORC-07 | Abonelik kotası / kalan limit | Kullanım | BİLİNÇLİ SINIR | Resmî arayüz yok. Yalnız sağlayıcının bildirdiği token sayıları gösterilir. |
| ORC-08 | Task Studio görsel denetimi (açık tema, EN, dar pencere) | Görsel | MANUAL | Ekran görüntüsü alınmadı. Render ve boşta CPU QA'da ölçüldü. |
| ORC-09 | Worktree'nin kullanıcı tarafından entegrasyonu (merge/cherry-pick) | Git | BİLİNÇLİ SINIR | S hiçbir zaman merge veya push yapmaz; yalnız kopyalanabilir talimat verir. |
| ORC-10 | Çıkışta / iptalde alt sürecin geç kapanması | Kararlılık | ÇÖZÜLDÜ | **Kök neden:** S, gönderdiği Ctrl+C'den etkilenmemek için "Ctrl+C'yi yok say" özniteliğini (`SetConsoleCtrlHandler(NULL, TRUE)`) ilk iptalde kendine ayarlıyordu. Windows'ta bu öznitelik alt süreçlere miras geçer; bu yüzden sonraki her görev kendi Ctrl+C'sini yok sayıyordu. Sonuç: iptal Durdur'a kalıyor, çıkış 3 sn'lik zaman aşımını bekliyordu (Job kapanışıyla 9–11 sn görüldü). İzlemeli yapıyla doğrulandı: Ctrl+C iletiliyordu (`delivered=true`) ama süreç çıkmıyordu. **Düzeltme:** öznitelik yalnız görev başlatılırken, konsol kilidi altında kısa süreliğine kapatılır; böylece görev normal Ctrl+C işlemesiyle başlar, S ise yok saymaya devam eder. Eşzamansız gelen bir olayın S'yi bulmaması için son gönderimden sonra 500 ms beklenir. Ayrıca çıkışta görev izleyicisi UI'ye olay iletmez. Ölçüm: çalışan görevle çıkış 3,4 sn → yaklaşık 0,5 sn. qa-orchestration, ardışık iptalleri ve kapanış süresini ölçer. |
| ORC-11 | qa-ai'deki eski UI seçicileri | QA bakımı | ÇÖZÜLDÜ | Beklentiler güncel ekranlara taşındı: Timeline'da AI şeridi (`.tl-lane--ai`), Atlas'ta AI oturumu → proje `worksOn` ilişkisi (yalnız hook kanıtı, `observed`). qa-ai 77/77. |

## Phase 16 — S Voice Intelligence (2026-12-07)
| No | Konu | Alan | Durum | Not |
|---|---|---|---|---|
| VOI-01 | Gerçek mikrofonla bas-konuş (WASAPI yakalama, cihaz değişimi, izin geri alma) | Ses girişi | MANUAL | Kullanıcı kararıyla atlandı (2026-12-08). |
| VOI-02 | Gerçek Whisper (TR/EN) doğruluğu, gecikme ve RAM; sherpa-onnx çalışma zamanının gerçek yüklenmesi | STT | KISMİ — MANUAL | Gerçek model, Windows Türkçe sesi (2026-12-08); ayrıntı PHASE_20A_REPORT §4. İngilizce ve insan sesi NOT_RUN. |
| VOI-03 | Silero VAD ile konuşma sonu tespiti (gerçek model) | VAD | KAPANDI (Phase 20A) | Gerçek model, Windows Türkçe sesi (2026-12-08); ayrıntı PHASE_20A_REPORT §4. |
| VOI-04 | "Hey S" / "Hey Es" anahtar sözcük belirteçleri (açgözlü BPE) gerçek `tokens.txt` ile | Wake word | KISMİ — MANUAL | Türkçe sentetik sesle 0/4; bas-konuş önerilir. İnsan sesi NOT_RUN. |
| VOI-05 | Kısmi (partial) transkript | STT | KAPANDI (Phase 20A) | Gerçek model, Windows Türkçe sesi (2026-12-08); ayrıntı PHASE_20A_REPORT §4. |
| VOI-06 | Belirsiz proje/uygulama adlarının sorulması | Güvenlik | KISMEN | Ses motoru adları çevirmez; transkript Assistant'a metin olarak gider ve Assistant'ın mevcut eşleştirme/onay kuralları uygulanır. Eylem sözcüğü olan transkript her zaman incelemeye düşer. Sese özgü "hangisini demek istedin" diyaloğu yok. |
| VOI-07 | Gerçek ses çıkışı (yanıtın hoparlörden okunması, cümle akışı, tekrar) | TTS | MANUAL | Test modunda oynatma sessizdir (ses süresi kadar beklenir). Windows sesleri ve dil etiketleri gerçek; bu makinede yalnız tr-TR (Microsoft Tolga) kurulu. |
| VOI-08 | Ducking (diğer uygulamaların sesini kısma) | Ses | KOD HAZIR — MANUAL | Windows iletişim kısması; etkisi gerçek mikrofon oturumunda görülür. |
| VOI-09 | Bulut STT/TTS (Phase 11 Credential Manager, ayrı ses gönderim izni) | Sağlayıcı | KOD HAZIR | OpenAI ile tanıma, varsayılan kapalı, ayrı onaylı. Native koşu ve gerçek istek NOT_RUN; bulut TTS yok. |
| VOI-10 | Home ses durumu, Automation ve AI Center ses tetikleyicileri | Entegrasyon | AÇIK | S Command "Sesle sor", Assistant, Island, Settings, Timeline (isteğe bağlı) ve masaüstü kısayolu bağlandı. Onaylı Home/Automation/AI Center ekranlarına ses öğesi eklenmedi. |
| VOI-11 | Genel bas-konuş kısayolu gerçek tuşla (basılı tut / aç-kapa, AltGr) | Kısayol | MANUAL | Kısayol varsayılan atanmamış; kayıt durumu qa-desktop-island'da doğrulandı. Gerçek tuş basımı kullanıcı klavyesi gerektirir. |
| VOI-12 | Island bastırıldığında (tam ekran) mikrofon göstergesi | Gizlilik | KISMEN | Uyandırma sözcüğü tam ekranda dinlemez. Bas-konuş oturumunda Island mevcut bastırma kuralına uyar; Assistant ekranındaki durum şeridi ve Windows'un kendi mikrofon göstergesi kalır. |
| VOI-13 | Gerçek model ile bellek/CPU bütçesi (Whisper base/small/turbo, 2+ iş parçacığı) | Performans | KAPANDI (Phase 20A) | Gerçek model, Windows Türkçe sesi (2026-12-08); ayrıntı PHASE_20A_REPORT §4. Turbo model ölçülmedi. |

**Phase 16 kapanışı (2026-12-07):** faz mevcut kapsamıyla kabul edildi; VOI-01…13 açık kalır. Revizyon listesi (Phase 20A/20C): VOI-05 kısmi transkript, VOI-08 ducking, VOI-09 bulut STT/TTS, VOI-10 Home/Automation/AI Center ses entegrasyonları, VOI-12 tam ekranda mikrofon göstergesi.

## Phase 17 — Remote Command Center (IMPLEMENTED — VERIFICATION DEFERRED / NOT CLOSED, 2026-12-07)
Kullanıcı kararı: Phase 17 kodu korunur, doğrulama Phase 20'ye ertelendi. Faz ACCEPTED/CLOSED **değildir**; `v0.9.0-beta.5` yayınlanmadı. Uzak dinleyici varsayılan kapalı, dış erişim fail-closed. Mevcut PASS'ler: `s-remote` birim testleri (`cargo test --workspace` içinde). Aşağıdakilerin hiçbiri PASS sayılmaz.

| ID | Konu | Alan | Durum | Not |
|---|---|---|---|---|
| REM-01 | `qa-remote.mjs` paketinin tamamlanması | QA | NOT_RUN | Dosya var, bitirilmedi/çalıştırılmadı. |
| REM-02 | Remote native QA (gerçek S.exe, izole DB) | QA | NOT_RUN | |
| REM-03 | Kimlik doğrulama / yetki, Host/Origin/CSRF denetimleri | Güvenlik | NOT_RUN | Birim testleri dışında uçtan uca doğrulanmadı. |
| REM-04 | Oturum ve cihaz iptali | Güvenlik | NOT_RUN | |
| REM-05 | İdempotency ve yeniden oynatma (replay) koruması | Güvenlik | NOT_RUN | |
| REM-06 | Gerçek iPhone ve Android | Cihaz | MANUAL | |
| REM-07 | Assistant, Island ve native regresyonları (Phase 17 değişiklikleri) | QA | NOT_RUN | |
| REM-08 | Son fmt/clippy/test (Phase 17 kapanışı için) | QA | KISMEN | Phase 18 sırasında workspace genelinde geçti; Phase 17 kapanışı için yeniden alınmalı. Clippy için `s-remote`'a üç yalnız-lint `allow` eklendi (davranış değişmedi). |
| REM-09 | Güncel release derlemesi ile Remote doğrulaması | QA | NOT_RUN | |
| REM-10 | iPhone kurulum rehberi | Belge | NOT_RUN | |
| REM-11 | `PHASE_17_REPORT.md` | Belge | NOT_RUN | |
| REM-12 | Phase 17 GitHub kapanışı (commit, CI, etiket) | Süreç | NOT_RUN | Kullanıcı onayı olmadan yapılmaz. |

## Phase 18 — Personal Intelligence Pro (2026-12-07)
| ID | Konu | Alan | Durum | Not |
|---|---|---|---|---|
| PI-01 | Gerçek kullanıcı verisiyle öneri eşikleri ve devam planı kalitesi (uzun dönem) | Doğruluk | MANUAL | QA yalnız sentetik veriyle. |
| PI-02 | Island kişisel katmanı | Kapsam | KAPANDI (Phase 19) | Island "Kişisel" sekmesi, yalnız sayılar (`unified_island_personal`). Kanıt: qa-unified (son release), rs `personal_layer_is_gated_counts_only_and_hides_sensitive_records`, unit/unified. Görsel kabul kullanıcıda. |
| PI-03 | Hafıza tabloları şifresiz SQLite'ta; silme fiziksel silmeyi garanti etmez | Gizlilik | AÇIK (bilinçli) | Gizlilik görünümünde yazılı; KN-06/KN-11 ile birlikte Phase 20. |
| PI-04 | Atlas kişisel katmanı | Kapsam | KAPANDI (Phase 19) | `Layer::Personal`. Kanıt: rs `personal_layer_is_separate_hideable_and_keeps_no_dangling_evidence`, qa-unified (ayar kapatılınca anında düşer), qa-atlas-spatial 96/96. |
| PI-05 | `MemoryPatch` ile kaydın projesi kaldırılamaz (null = değişiklik yok) | API | KAPANDI (Phase 19) | `null` = temizle, alan yok = değişmez. Kanıt: rs `memory_patch_null_project_clears_it_absent_keeps_it`. |
| PI-06 | Arama sözcüklerden herhangi biriyle eşleşir (sıralı); "tüm sözcükler" kipi yok | Arama | AÇIK | Assistant "unut" yalnız tüm sözcükler eşleşen kayıtları önerir. |
| PI-07 | Görsel QA: TR/EN × açık/koyu × dar ekran tam matrisi | Görsel | KISMEN | QA ekran görüntüleri: genel bakış, hafıza, gizlilik, Home kartları, ikinci tema. |
| PI-08 | Ses (Voice) ile kişisel komutlar | Entegrasyon | KISMEN | Transkript Assistant'a metin olarak gider; ayrı doğrulama yapılmadı. |
| PI-09 | Projects ekranında devam kartı, komut paleti girişleri, G-kısayolu | Entegrasyon | KAPANDI (Phase 19) | Project Details › Overview "Devam et" kartı; S Command kişisel girişleri; `G M`. Kanıt: qa-unified "screens", unit/unified. |

## Phase 19 — Unified Experience & Cross-module Integration (READY FOR REVIEW, 2026-12-07)
Kapanan: PI-02, PI-04, PI-05, PI-09 (yukarıda, kanıtla). Phase 17 maddeleri (REM-01…12) değişmedi.

| ID | Konu | Alan | Durum | Not |
|---|---|---|---|---|
| UNI-01 | Yeni/değişen ekranların görsel kabulü (Merkez ×4, Home şeridi, Devam kartı, Island Kişisel sekmesi, Atlas kişisel katmanı) | Görsel | MANUAL | QA ekran görüntüleri `apps/desktop/tests/out/phase19/`; TR/EN × tema × dar ekran tam matrisi yok. |
| UNI-02 | Home / AI Center / Otomasyon "Sesle sor" gerçek mikrofonla | Ses | MANUAL | Mevcut `voice_start("button")` yolu; QA'da mikrofon açılmaz (VOI-01 ile birlikte). |
| UNI-03 | "Performans › Azaltılmış" ayarı native'de gerçek arka uca bağlı değil | Ayarlar | DESTEKLENMİYOR (gerekçeli) | Ayarlar'da "desteklenmiyor + neden" gösterilir; Phase 20D. |
| UNI-04 | Native Dock'ta yeni 5 modülün (Kontrol, Kişisel Zekâ, Knowledge, Atlas, Merkez) ikon/görsel kontrolü | Görsel | MANUAL | Rust kuralları ve QA geçti; sprite görünümü göz kontrolü ister. |
| UNI-05 | Etkinlik Merkezi uzun dönem gerçek veriyle (tekilleştirme, okunmadı sayacı) | Doğruluk | MANUAL | QA yalnız izole DB + sentetik kayıtlar. |
| UNI-06 | Onay Merkezi'nde çalışma alanı ve model indirme onayları sırada değil (satır içi) | Kapsam | BİLİNÇLİ | Bu onaylar başlatıldıkları ekranda verilir; dizin "satır içi" kipini gösterir. |
| UNI-07 | Çalışma planları yalnız taslak (adımlar bağlantı) | Kapsam | BİLİNÇLİ | Otonom iş akışı motoru yok; Phase 20 kararı. |
| UNI-08 | Ekran okuyucuyla Merkez ve Island Kişisel sekmesi | Erişilebilirlik | NOT_RUN | A11Y-01 ile birlikte. |
| UNI-09 | Bellek: PB-05 (boşta RAM 150–200 MB) resmî yöntemle (taze başlatma, 5 dk) yeniden ölçülmedi | Performans | NOT_MEASURED | Göstergeler: taze başlatma + Island görünür 161 MB (qa-desktop-island); QA iş yükünden sonra Home boşta 204–213 MB (qa-unified, Phase 18 aynı yöntem ≈ 195 MB); Home ↔ Merkez 12 ek geçişte +3…18 MB. Bütçe aşımı olabilir → Phase 20D. |

## Phase 20A — çalışma sırasında bulunanlar (2026-12-07)
| ID | Konu | Alan | Durum | Not |
|---|---|---|---|---|
| 20A-01 | Telefon için erişimi kaldırma, izin değiştirme, yeniden adlandırma ve oturum kapatma masaüstünden hep reddediliyordu (kimlik biçimi uyuşmazlığı) | Güvenlik (yüksek) | KAPANDI (Phase 20A) | `valid_device_id`; qa-remote 125/125 (2026-12-07) |
| 20A-02 | Kimlik döndürülürken aynı anda giden istekler veya kaybolan yanıt telefonu yanlışlıkla iptal ediyordu | Güvenilirlik | KAPANDI (Phase 20A) | 10 sn tolerans, 409 `sessionRefresh`; s-remote testleri, qa-remote 125/125 (2026-12-07) |
| 20A-03 | Canlı akış, oturum süresi veya çıkıştan sonra açık kalabiliyordu | Güvenlik | KAPANDI (Phase 20A) | `session_alive`; s-remote testleri |
| 20A-04 | Düşen uzak onaylar motorun kendi jetonunu geri vermiyordu | Güvenlik | KAPANDI (Phase 20A) | `discard_all`; s-remote testleri |
| 20A-05 | Oturum yenilenince yeniden okunan onay eski oturuma bağlı kalıyordu | Onay | KAPANDI (Phase 20A) | `add_approval`; s-remote testleri |
| 20A-06 | Idempotency anahtarı isteğin içeriğine bağlı değildi | Güvenlik | KAPANDI (Phase 20A) | 422 `idempotencyMismatch`; s-remote testleri, qa-remote 125/125 (2026-12-07) |
| 20A-07 | Telefondan bilinen uygulamaları başlatma hep 404 dönüyordu | İşlev | KAPANDI (Phase 20A) | `k:` kimlikleri; qa-remote 125/125 (2026-12-07) |
| 20A-08 | Bilinmeyen `/assets/*` dosyaları masaüstü sayfasını döndürüyordu | Sunucu | KAPANDI (Phase 20A) | İçerik denetimi; qa-remote 125/125 (2026-12-07) |
| 20A-09 | Telefon, gerçek ses düzeyi yerine sabit %50 gösteriyordu | Uydurma veri | KAPANDI (Phase 20A) | Gerçek `volume`/`muted`, bilinmiyorsa boş; qa-remote 125/125 (2026-12-07) |
| 20A-10 | Motorun ret nedeni telefonda hep genel hata olarak görünüyordu | Arayüz | KAPANDI (Phase 20A) | `data.key`; unit/remote |
| 20A-11 | Bilgisayara ulaşılamayınca telefon eşleştirme ekranını gösteriyordu | Arayüz | KAPANDI (Phase 20A) | Çevrimdışı ekranı + Yeniden dene; qa-remote 125/125 (2026-12-07) |
| 20A-12 | Telefonda çevrilmemiş anahtarlar ve görev türleri görünüyordu | Metin | KAPANDI (Phase 20A) | unit/remote, qa-remote 125/125 (2026-12-07) |
| 20A-13 | `manifest.webmanifest` 404 dönüyordu; çevrimdışı bileşen kurulamıyordu | PWA | KAPANDI (Phase 20A) | İçerikle tanıma; qa-remote 125/125 (2026-12-07) |
| 20A-14 | Test yardımcısı, yeniden kullanılan süreç numarası yüzünden kullanıcının uygulamasını S'nin alt süreci sayabiliyordu | QA | KAPANDI (Phase 20A) | `tree()` oluşturulma zamanını denetler; qa-remote 125/125 (2026-12-07) |
| 20A-15 | Ses: mikrofon kendiliğinden kapanınca (cihaz çıkarılması) servis kendi iş parçacığını bekleyip kilitlenebiliyordu | Ses | KAPANDI (Phase 20A) | rs `a_capture_released_from_its_own_thread_does_not_wait_for_itself` |
| 20A-16 | Ses: 30 saniyeden uzun konuşmanın sonu Whisper tarafından sessizce kesilirdi | Ses | AÇIK (kod hazır) | Birim testi var; gerçek modelle en uzun kayıt 27,6 sn, 30 sn üstü NOT_RUN. |
| 20A-17 | Ses: model yüklenirken söylenenler kaybolabilir, yükleme süresi sessizlik sayılırdı | Ses | KAPANDI (Phase 20A) | Gerçek model, Windows Türkçe sesi (2026-12-08); ayrıntı PHASE_20A_REPORT §4. |
| 20A-18 | Model indirmesi bağlantı kopunca baştan başlıyordu | Ses | KAPANDI (Phase 20A) | Range ile devam, bütün dosyanın özeti denetlenir; rs `resume_tests` |
| 20A-19 | Çok hızlı yerel yanıtta Asistan "çalışıyor"da, ses oturumu "düşünüyor"da, Island hızlı sorusu "meşgul"de takılabiliyordu (olay, gönderme çağrısından önce geliyordu) | Asistan / Ses / Island | KAPANDI (Phase 20A) | Asistan ve ses: qa-voice önce 77/82 (sohbet modu takıldı), düzeltmeden sonra 82/82. Island tarafı kodda düzeltildi; native koşusu 20A.9'da |

**Phase 20A durdu (2026-12-08, kullanıcı kararı): PARTIAL.** 135 madde açık; gruplu liste `docs/reports/PHASE_20A_REPORT.md` §5, güncel durum kaynağı `docs/reviews/open-items.tsv`.

## Phase 21 — S Backup & Extension Foundation (2026-12-08)
| ID | Konu | Alan | Durum | Not |
|---|---|---|---|---|
| BKP-01 | Gerçek kullanıcı verisiyle yedek alma ve geri yükleme denenmedi | Backup | MANUAL | Bilinçli: testler yalnız sentetik veriyle yapıldı. İlk gerçek geri yüklemeyi kullanıcı başlatmalı. |
| BKP-02 | Parolalı yedeğin başka bir bilgisayarda açılması denenmedi | Backup | BLOCKED (donanım) | Aynı bilgisayarda boş bir S veritabanına geri yükleme testi var. |
| BKP-03 | Windows hesabına bağlı yedeğin başka bir gerçek Windows hesabında reddedildiği denenmedi | Backup | MANUAL | Anahtarı açılamayan yedek birim testiyle reddediliyor. |
| BKP-04 | USB bellek ve ikinci disk: çıkarma, dolma ve Geri Dönüşüm Kutusu olmayan sürücü denenmedi | Backup | MANUAL | Yetersiz alan ve eksik dosya benzetimle test edildi. |
| BKP-05 | Zamanlama: gerçek uyku, uyanma ve yaz saati geçişi denenmedi | Backup | MANUAL | S kapalıyken kaçırılan zaman ve vaktinde çalışma test edildi. |
| BKP-06 | Geri yükleme hazırlanırken yedeğin içeriği S'nin klasöründe geçici olarak şifresiz durur; silme fiziksel silme değildir | Güvenlik | AÇIK | İşlem bitince ve her açılışta temizlenir. Canlı veritabanı da şifresizdir (KN-11 ile aynı sınır). |
| BKP-07 | S Backup ve Modüller ekranlarının görsel kabulü, ekran okuyucu ve %125–200 ölçek denetimi yapılmadı | Arayüz | KULLANICI İNCELEMESİ | TR/EN, açık/koyu, ad ve taşma denetimi otomatik geçti. |
| BKP-08 | Ses servisi, ses kapalıyken de 100 ms'lik denetim iş parçacığı tutuyor | Performans | AÇIK | Phase 16'dan kalma; Phase 21'de değiştirilmedi (PERFORMANCE_BUDGET §9). |
| BKP-09 | Modül sisteminde üçüncü taraf eklenti, paket kurma ve izin isteme ekranı yok | Modüller | AÇIK | Faz sınırı gereği. 19 yerleşik modül kayıtlı; dördü kapatılabilir. |

## Phase 22 — S Developer Hub & Terminal (2026-12-08)
| ID | Konu | Alan | Durum | Not |
|---|---|---|---|---|
| TRM-01 | PowerShell 7 ve WSL terminali gerçek kabukla denenmedi | Terminal | MANUAL | Bu bilgisayarda PowerShell 7 yok; WSL'de yalnız docker-desktop var. İkisi de "kullanılamıyor" nedeniyle gösteriliyor. |
| TRM-02 | Claude Code ve Codex S Terminal içinde gerçek hesapla açılmadı | Terminal | MANUAL | Bilinçli: AI kotası kullanılmadı. |
| TRM-03 | S çökerse, terminalde konsoldan ayrılarak başlatılmış penceresiz programlar açık kalabilir | Terminal | AÇIK | Normal kapatma ve S'den çıkışta sonlandırılır. Otomatik öldürme, terminalden açılan editörleri de kapatırdı. |
| TRM-04 | Terminal çıktısını dosyaya kaydetme ve farenin sağ tuşuyla yapıştırma yok | Terminal | AÇIK | Kopyala ve Ctrl+V çalışır. |
| TRM-05 | Terminal penceresinin görsel kabulü, ekran okuyucu, IME ve %125–200 ölçek denetimi yapılmadı | Arayüz | KULLANICI İNCELEMESİ |  |
| DEV-01 | Çalıştırma profili yalnız 13 bilinen araçla kurulabiliyor; kullanıcının kendi programı seçilemiyor | Geliştirici Merkezi | AÇIK | Güvenlik için ilk kapsam dışında (ADR-0033). |
| DEV-02 | Gerçek GitHub hesabı, gerçek Docker container'ı ve gerçek projelerde derleme/test denenmedi | Geliştirici Merkezi | MANUAL | Bilinçli: testler sentetik depo ve sentetik Docker Engine ile yapıldı. |
| DEV-03 | Çalıştırma profilleri S Backup'a girmiyor | Geliştirici Merkezi | AÇIK | Geri yüklenen profil onaysız gelmelidir. |
| DEV-04 | S ile yapılan commit'te kancalar çalışmaz ve imza atılmaz | Git Merkezi | AÇIK | Plan ekranı uyarır. Kanca, depodan gelen programdır. |
| DEV-05 | Bağımlılıklar için çevrimiçi güvenlik uyarısı denetimi yok | Bağımlılıklar | AÇIK | Ekran eski sürümü "güvensiz" diye göstermez. |
| DEV-06 | Geliştirici Merkezi'nin görsel kabulü ve ekran okuyucu denetimi yapılmadı | Arayüz | KULLANICI İNCELEMESİ |  |
| DEV-07 | Eski testler geçici klasörde s-test-* artığı bırakıyor | Test altyapısı | AÇIK | İnceleme: PHASE_22_REPORT §Geçici klasörler. Hiçbiri silinmedi. |

## Phase 23 — S Vision & Visual Intelligence (2026-12-09)
| ID | Konu | Alan | Durum | Not |
|---|---|---|---|---|
| VIS23-01 | İngilizce Windows metin tanıyıcısı bu bilgisayarda kurulu değil; İngilizce satırlar Türkçe tanıyıcıyla okundu | Metin tanıma | MANUAL | İngilizce dil paketi kurulu bir bilgisayarda TR/EN doğruluğu ayrı ölçülmeli. |
| VIS23-02 | Alan seçicide fareyle çizim, %125–200 ölçek ve DPI koordinat dönüşümü gerçek kullanıcıyla denenmedi | Yakalama | MANUAL | Açılma, iptal ve meşgul durumu native QA'da doğrulandı; koordinat hesabı birim testinde. |
| VIS23-03 | Çoklu monitör ve karışık DPI denenmedi | Yakalama | MANUAL | Bu bilgisayarda tek 1920×1080 ekran var. |
| VIS23-04 | Gerçek sağlayıcılarla görüntülü istek (Ollama görüntü modeli, OpenAI, Anthropic, Gemini) denenmedi | Görsel Asistan | MANUAL | Bilinçli: AI kotası kullanılmadı; yalnız 127.0.0.1 sentetik sunucu. |
| VIS23-05 | Windows.Media.Ocr paketsiz süreçte çalışıyor, ancak Microsoft bunu paket kimliği gerektirebilecek API'ler arasında sayıyor | Metin tanıma | AÇIK | Çalışmazsa "kullanılamıyor" gösterilir (ADR-0034). |
| VIS23-06 | Pencere yakalama pencerenin ekrandaki görüntüsünü alır; üstteki başka pencere de kareye girer | Yakalama | AÇIK | Önizleme zorunlu; WGC ile pencere içeriği yakalama sonraki adaydır. |
| VIS23-07 | Vision geçmişi şifresiz, S Backup'a girmiyor, silme fiziksel güvenli silme değil | Gizlilik | AÇIK | Geçmiş varsayılan kapalı; arayüz şifresiz olduğunu yazar (KN-11, KN-06 ile aynı sınıf). |
| VIS23-08 | Hassas veri ipuçları basit kalıplara dayanır; yüz, imza, belge görüntüsü gibi görsel içerik algılanmaz | Gizlilik | AÇIK | Arayüz yanılabileceğini her seferinde söyler; otomatik gizleme yok. |
| VIS23-09 | Vision Studio ve Island Vision durumlarının görsel kabulü, ekran okuyucu ve %125–200 ölçek denetimi yapılmadı | Arayüz | KULLANICI İNCELEMESİ | TR/EN, açık/koyu ve ham anahtar denetimi otomatik geçti. |
| VIS23-10 | Gerçek korumalı içerik (DRM'li video, UAC güvenli masaüstü) denenmedi | Yakalama | MANUAL | Display affinity S'nin test penceresiyle denendi. |
| VIS23-11 | Yerel görüntü modelinin bellek ve gecikmesi ölçülmedi | Performans | MANUAL | Ollama bu bilgisayarda kurulu değil; S model indirmez. |
| VIS23-12 | PDF ve çok sayfalı belge görüntü olarak açılamıyor; serbest çizim aracı yok | Vision Studio | AÇIK | Faz kapsamı: PNG/JPEG/WebP/BMP; kutu, vurgu, ok, yazı. |

## Phase 24 — S Browser (2026-12-10)
| ID | Konu | Alan | Durum | Not |
|---|---|---|---|---|
| BRW-01 | Gerçek sitelerde uyumluluk, ses/video, tam ekran ve oturum açma gerektiren siteler denenmedi | Uyumluluk | MANUAL | Bilinçli: QA yalnız 127.0.0.1 test sayfalarıyla; hesapla giriş ve form gönderimi yapılmadı. |
| BRW-02 | CEF ile ölçümlü karşılaştırma yapılmadı | Motor | AÇIK | Gerekçe BROWSER_ENGINE_EVALUATION §5: SDK indirme + ikinci yığın orantısız; mimari gerekçe, ölçüm değil. |
| BRW-03 | Klavye kısayolları ve fare geri/ileri tuşları gerçek klavye ve fareyle denenmedi | Etkileşim | MANUAL | Sentetik CDP tuşları WebView2 hızlandırıcı yoluna ulaşmıyor; eşleme `keys` birim testinde (AltGr dahil). |
| BRW-04 | S Browser arayüzünün görsel kabulü, ekran okuyucu ve %125–200 ölçek denetimi yapılmadı | Arayüz | KULLANICI İNCELEMESİ | TR/EN, açık/koyu ve azaltılmış hareket otomatik doğrulandı. |
| BRW-05 | Tarayıcı uzantıları desteklenmiyor | Uzantılar | DESTEKLENMİYOR | `AreBrowserExtensionsEnabled=false`. WebView2 uzantı API kapsamı ve Chrome Web Store uyumu resmî belgeden doğrulanamadı (sayfa 404). |
| BRW-06 | Web sayfalarında `window.chrome.webview` nesnesi tanımlı (işlevsiz) | Güvenlik | AÇIK | Motor davranışı: mesajlaşma kapalı, işleyici yok, ana makine nesnesi yok; QA etkisizliği doğrular. Nesnenin varlığı parmak izi olarak kullanılabilir. |
| BRW-07 | Varsayılan tarayıcı olarak kayıt (Windows uygulama kaydı) yapılmadı | Sistem | AÇIK | Kullanıcının varsayılan tarayıcısı değiştirilmez; resmî kayıt + Windows kullanıcı seçimi ileride, installer ile. |
| BRW-08 | DRM/Widevine, resim içinde resim ve yayın servisleri doğrulanmadı | Medya | MANUAL | Varsayılmıyor; DRM atlatılmaz. |
| BRW-09 | Parola yöneticisi ve otomatik doldurma kapalı | Kimlik bilgileri | DESTEKLENMİYOR | Fazın zorunlu kapsamı değil; motorun parola kaydı ve genel otomatik doldurması kapatıldı. |
| BRW-10 | Disk önbelleği için S Browser'a özgü sınır yok | Performans | AÇIK | Motor yönetir; benchmark disk boyutunu raporlar. |
| BRW-11 | Sesli tarayıcı komutları S Voice niyet sınıflandırıcısına bağlanmadı | Ses | AÇIK | Tipli `BrowserAction` kayıt defteri ve `browser_launch` hazır; Voice niyeti eklenmedi. |
| BRW-12 | S Backup için tarayıcı ayarları ve seçilmiş yer imleri sözleşmesi yok | Yedek | AÇIK | Bilinçli: çerez, parola, jeton ve geçmiş hiçbir zaman yedeğe girmez. |
| BRW-13 | Donanım hızlandırma açık/kapalı etkisi ölçülmedi | Performans | AÇIK | Varsayılan açık kalır; ayar yeniden başlatınca geçerli. |
| BRW-14 | AI panelinin başarılı yanıt yolu (sentetik sağlayıcıyla) uçtan uca denenmedi | Asistan | AÇIK | Onay sınırı doğrulandı: sağlayıcı yokken yanıt yok, sahte jeton/özet reddedildi. Plan → onay → yanıt akışı sentetik 127.0.0.1 sağlayıcıyla eklenmeli. |
| BRW-15 | Vision açıkken sayfa görüntüsünün Vision Studio'ya aktarımı ve Island indirme bildirimi uçtan uca denenmedi | Entegrasyon | AÇIK | Kapalı Vision yolu doğrulandı (görüntü alınmıyor). |
| BRW-16 | Farklı kaydet, indirme duraklat/sürdür, yer imi HTML içe/dışa aktarma, klasör seçme iletişimleri otomatik denenmedi | İndirmeler | MANUAL | Windows dosya iletişimleri; ayrıştırıcı birim testinde. |
| BRW-17 | Kamera, mikrofon ve ekran paylaşımı izin istemleri gerçek aygıtla denenmedi | İzinler | MANUAL | Konum izniyle köken/profil ayrımı doğrulandı. |
| BRW-18 | QA'da görülen arayüz "yeniden yüklenmesi" | Kararlılık | KAPANDI | Test yarışı: DevTools hedefi pencerenin ilk yüklemesinden önce görünüyordu. QA artık ilk yüklemeyi ayırır; hazır olduktan sonra yeniden yükleme yok (`ui.noInterfaceReload`, 2026-12-10). |
| BRW-19 | S'de S Browser için ayar ekranı yok (yalnız modül anahtarı ve S Command girdileri) | Entegrasyon | AÇIK | Tarayıcının kendi ayarları SBrowser içinde. |
| BRW-20 | Soğuk sekme görünümünün ilk gezinmesi 3,4 s; tarayıcı kapanışında WebView2 ağacının bitmesi 4–8 s | Performans | AÇIK | Benchmark tek ölçüm; süreç kalmıyor. Görünüm ön ısıtması (bellek maliyetli) veya kapanış sırası incelenmeli. |

## Phase 25 — S Web Intelligence (2026-12-10)
| ID | Konu | Alan | Durum | Not |
|---|---|---|---|---|
| WI-01 | Gerçek arama sağlayıcıları (Brave, Tavily) ve gerçek sitelerde uçtan uca araştırma denenmedi | Sağlayıcılar | MANUAL | Anahtar gerektiren sağlayıcılar yalnız belgelenen yanıt biçimiyle fikstürde doğrulandı. Anahtarsız OpenAlex, Crossref, arXiv ve GitHub için gerçek ağ duman testi 2026-12-10'da elle bir kez çalıştı (ayrı raporlandı). |
| WI-02 | PubMed ve Semantic Scholar uygulanmadı | Sağlayıcılar | AÇIK | Resmî belge sayfaları okunamadı (reCAPTCHA / JS); uydurmamak için eklenmedi. |
| WI-03 | Araştırma sonucunu sesli okuma (TTS) ve 'bu makaleyi çevir' araştırma komutu yok | Ses | AÇIK | Sesli komutlar Assistant niyetleri üzerinden Studio'yu açar; okuma ve çeviri bağlanmadı. Gerçek mikrofon VOI maddelerinde. |
| WI-04 | Research Studio görsel kabulü, ekran okuyucu ve %125–200 ölçek denetimi yapılmadı | Arayüz | KULLANICI İNCELEMESİ | TR/EN, açık/koyu, 12 görünümde ham anahtar yokluğu otomatik doğrulandı. |
| WI-05 | Proxy arkasındaki ağlarda araştırma çalışmaz | Ağ | AÇIK | Fetcher bilinçli olarak doğrudan bağlanır (DNS denetimi + sabit IP); proxy, çözümlemeyi dışarı taşıyıp SSRF denetimini atlatırdı. |
| WI-06 | JavaScript ile oluşan sayfaların metni statik olarak alınamıyor | Çıkarım | AÇIK | Sayfa 'Dynamic' işaretlenir; metin S Browser'dan gönderilebilir. Görünmez WebView bilinçli olarak yok. |
| WI-07 | TLS'te post-kuantum hibrit anahtar değişimi yok (ring sağlayıcısı) | Güvenlik | AÇIK | X25519/P-256, TLS 1.2/1.3; aws-lc-rs C++/CMake araç zinciri gerektirir. |
| WI-08 | Araştırma kayıtları ve saklanan sayfa metinleri şifresiz | Gizlilik | AÇIK | Arayüzde ve rehberde açıkça yazar; metin saklama kapatılabilir/silinebilir. KN-11 ile aynı karar alanı. |
| WI-09 | Araştırma sonuçlarının Personal Intelligence hafızasına onaylı aktarımı yok | Entegrasyon | AÇIK | Bilinçli: otomatik aktarım yok; onaylı akış ileride Personal Intelligence öneri yoluyla eklenebilir. |
| WI-10 | DOI'nin Crossref üzerinden canlı doğrulaması akışa bağlı değil | Akademik | AÇIK | `providers::crossref_doi` hazır; DOI biçim denetimi ve sağlayıcı metaverisi kullanılıyor. |
| WI-11 | Koleksiyon silme ekranı yalnız 'araştırmaları koru' seçeneğini sunuyor | Arayüz | AÇIK | Motor ve IPC 'araştırmalarla birlikte sil' seçeneğini destekliyor; araştırmalar listeden silinebilir. |
| WI-12 | Gerçek internet ölçeğinde (ağır sayfalar, yavaş siteler) bellek/süre ölçülmedi | Performans | AÇIK | Sentetik fikstürde ölçüldü; ağır gerçek sayfalar ölçülmedi. |
| WI-13 | Note Studio, Proactive ve Plugin Studio sözleşmeleri yalnız tip | Gelecek | AÇIK | Phase 27/29/30 kapsamı. |
| WI-14 | Sağlayıcı kota/bakiye bilgisi gösterilmez | Maliyet | DESTEKLENMİYOR | Sağlayıcılar bakiye API'si sunmuyor veya ayrı yetki istiyor; S yalnız kendi gönderdiği istek sayısını gösterir. |
| WI-15 | S.exe boyutu 29,9 MB → 33,3 MB | Dağıtım | AÇIK | rustls + ring + html5ever çalışma zamanına girdi; Phase 36 boyut incelemesi. |
| WI-16 | Studio açıldıktan sonra WebView2 belleği Home'a dönünce geri verilmiyor (son ölçüm 147 → 202 MB, S ağacı) | Performans | AÇIK | Araştırmanın kendisi +1,6 MB; artış WebView2 render belleği. Phase 22 performans backlog'undaki genel madde ile aynı davranış. |
| WI-17 | S Browser panelinden 'başka kaynakla karşılaştır', 'koleksiyona kaydet' ve 'raporu aç'; Assistant'ta 'bu iki kaynağı karşılaştır' komutu yok | Entegrasyon | AÇIK | Bu işler Research Studio'da yapılır; tarayıcı yalnız taslak gönderir, Assistant yalnız Studio bağlantısı açar. |
| WI-18 | Araştırma AI sentezi gerçek bir modelle hiç denenmedi; kalitesi bilinmiyor | Sentez | MANUAL | Yalnız sentetik 127.0.0.1 modelleriyle doğrulandı. |
| WI-19 | Phase 25 S Browser benchmark'ı tek koşu; çok sekmeli senaryolar %2–7 yüksek, nedeni ayırt edilemiyor | Performans | AÇIK | Tekrarlı ölçüm Phase 33/36. |
| WI-20 | Phase 25 son kodunda tam Rust koşusu eksikti | Test | KAPANDI | `cargo test --workspace -j 1` tek koşu 2026-12-11: 647 geçti, 0 başarısız, 5 ignored. |

## Phase 26 — S Session Studio (2026-12-11)
| ID | Konu | Alan | Durum | Not |
|---|---|---|---|---|
| SES-01 | Gerçek uygulamalar, ikinci monitör, farklı DPI ve çözünürlükle hazırlama denenmedi | Pencere düzeni | MANUAL | Yalnız zararsız test penceresiyle tek monitörde doğrulandı. Monitör yedeği Phase 05 birim testlerinde. |
| SES-02 | Session Studio görsel kabulü, Narrator ve %125–200 ölçek denetimi yapılmadı | Arayüz | KULLANICI İNCELEMESİ | TR/EN, açık/koyu, 16 rota ve etiket denetimi otomatik geçti. |
| SES-03 | Claude / Codex oturum devamı gerçek hesapla denenmedi | AI | MANUAL | Oturum yalnız görev bağlantısı verir; resmî devam Phase 15 akışında. Codex otomatik görevi kapalı (ORC-03). |
| SES-04 | Windows sanal masaüstleri | Pencere düzeni | DESTEKLENMİYOR | Resmî `IVirtualDesktopManager` yalnız sorgulama ve taşıma sunar; listeleme/oluşturma yok. |
| SES-05 | Uygulama içi durum (açık dosya, imleç, kaydedilmemiş iş) geri gelmez | Süreklilik | DESTEKLENMİYOR | Genel bir Windows arayüzü yok; süreç belleği kopyası bilinçli olarak yapılmaz. |
| SES-06 | Oturum kayıtları (adresler, notlar) şifresiz | Gizlilik | AÇIK | Arayüzde ve kılavuzda yazılı. KN-11 ve WI-08 ile aynı karar. |
| SES-07 | Aynı uygulamanın birden çok penceresi tek kayıt | Pencere düzeni | AÇIK | Uygulama başına bir pencere kaydedilir; birden çok açıksa kullanıcı seçer. |
| SES-08 | S Browser ve S Terminal pencereleri düzene dahil değil; düzen bunlardan önce uygulanır | Pencere düzeni | AÇIK | Uygulama + düzen Workspaces'in tek onaylı planıdır. |
| SES-09 | S Browser: yalnız varsayılan profil; Space ve bölünmüş görünüm geri yüklemesi native sınanmadı | Tarayıcı | AÇIK | Sekme, sabitleme, grup, etkin sekme ve tembel yükleme doğrulandı. |
| SES-10 | WSL terminali, sanal ortam (venv) ve terminal bölünmüş düzeni yakalanmıyor | Terminal | AÇIK | WSL dağıtımı oturum kaydında yok; S Terminal'de bölünmüş düzen yok. |
| SES-11 | Personal Intelligence oturum bilgisini kullanmıyor | Entegrasyon | AÇIK | Bilinçli: izinsiz aktarım yok; izinli okuma tasarlanmadı. |
| SES-12 | Ses: Asistan niyetleri birim testli; gerçek mikrofonla denenmedi | Ses | MANUAL | Komutlar yalnız ekran açar. |
| SES-13 | Kapanışta güncelleme, kaydetme hatırlatması, bellek sınırı, Island ve Timeline kaydı native sınanmadı | Test | AÇIK | İlk üçü birim testli; hepsi varsayılan kapalı veya koşullu. |
| SES-14 | Studio gezildikten sonra WebView2 belleği geri verilmiyor | Performans | AÇIK | Yalın ölçüm 136 → 153 MB (Research kontrolü 137 → 157). Uzun QA sonunda 245 MB. |
| SES-15 | Note Studio, Proactive ve 3D World sözleşmeleri yalnız tip | Gelecek | AÇIK | Phase 27/29/32 kapsamı. |
| SES-16 | Web Intelligence uygulama içi Dock'ta ve `G R` kısayolunda yoktu (Phase 25 eksiği) | Arayüz | KAPANDI | qa-session 90/90 (2026-12-11): Dock'ta simgeyle listelenir, G R ve G J açar. |
| SES-17 | qa-vision ve qa-web-intelligence'ın TR/EN + açık/koyu döngüsü dili ve temayı gerçekte değiştirmiyordu | Test | KAPANDI | düzeltilen qa-vision 87/87 ve qa-web-intelligence 87/87 (2026-12-11); dil ve tema sayfada denetlenir. |
| SES-18 | 'Kalanı önizle', ilk seferde kullanıcının çıkardığı adımı yeniden seçiyordu | Kurtarma | KAPANDI | qa-session 90/90 + s-session birim testi (2026-12-11). |
| SES-19 | Phase 26 son doğrulaması tamamlanmadı: clippy, tam Rust testi, son S.exe, etkilenen native paketler | Test | KAPANDI | 2026-12-11: clippy PASS, cargo test --workspace 663/0, release S.exe, etkilenen 10 native paket geçti. |
