# S — Phase 01B.1 Teslim Raporu: Core Spatial Experience

**Tarih:** 2026-11-29
**Proje kökü:** `C:\Proje\S`
**Durum:** **ACCEPTED / CLOSED** (2026-11-29). Kullanıcı dokuz manuel görsel QA maddesinin tamamını onayladı (9/9). Kapanış commit'i kullanıcı onayıyla atıldı; push yapılmadı. Temsilî kanıt görselleri: `docs/reports/evidence/phase-01b-1/` (optimize WebP). Ham ekran görüntüleri (`design/experience/screenshots/`) yerelde duruyor ve Git dışında tutuluyor.

**Önizleme:** `http://127.0.0.1:5174/` (yalnız bu bilgisayardan erişilir; başlatma: `design/experience/README.md`)

---

## 1. Kapsam ve teslimler
| Teslim | Yol | Durum |
|---|---|---|
| Logo A final varlıkları ve ICO setleri | `design/brand/final/` | Tamamlandı (oturum 1). Değişiklik yapılmadığı için logo testleri yeniden çalıştırılmadı. |
| Core Experience Studio (etkileşimli prototip) | `design/experience/` | Tamamlandı |
| Home: 5 durum (Nötr, Geliştirme, Oyun geliştirme, Ders, Odak) | `src/screens/home.ts` | Tamamlandı |
| Projects galerisi ve listesi, Project Details (5 sekme) | `src/screens/projects.ts`, `project.ts` | Tamamlandı |
| Workspaces ekranı: etkileşimli Development 3D sahnesi ve 5 konsept oda | `src/screens/workspaces.ts`, `src/three/*` | Tamamlandı |
| S Dock, S Command, S Island | `src/components/*` | Tamamlandı |
| Konsept oda görselleri | `public/concepts/*.webp` (6 adet, toplam yaklaşık 390 KB) | `tests/render-concepts.mjs` ile üretildi |
| QA betiği ve ekran görüntüleri | `tests/qa.mjs`, `design/experience/screenshots/` | Çalıştırıldı (§5) |
| Açık QA maddeleri | `docs/QA_OPEN_ITEMS.md` | Kaydedildi |
| Başlatma talimatları | `design/experience/README.md` | Yazıldı |

Prototipte gösterilen bütün değerler **prototip verisidir** ve ekranda "Prototip verisi" rozetiyle işaretlenir. Prototip gerçek klasör, sistem veya hesap okumaz. Hiçbir uygulamayı başlatmaz, dosya taşımaz veya silmez. Riskli eylemler (önbellek temizleme) yalnızca önizleme ve onay adımını gösterir. Erişilemeyen sistem değerleri, örneğin sıcaklık, 0 yerine "erişilemez" olarak gösterilir (ADR-0007 ruhu).

## 2. Tasarım kararları
- **Ekranların ayrı karakterleri:**
  - **Home:** saat ve bağlam odaklı, editoryal ve sakin bir alan. Beş durumda düzen ve atmosfer değişir; Odak durumunda Dock gizlenir.
  - **Projects:** afiş ve kapak dili kullanan, sinema kütüphanesi hissi veren bir galeri.
  - **Workspaces:** mekânsal bir oda seçici. Sahne ana öğedir ve iki temada da koyu bir "fotoğraf stüdyosu" olarak gösterilir. Bu, token'ların kapsamlı `data-theme="dark"` desteğiyle yapılır.
- **3D sanat yönetimi:** tek bir minyatür kit kullanılır: yuvarlatılmış geometri, PBR malzemeler, ortam haritası, yumuşak gölgeler. Palet siyah, titanyum ve nötr tonlardan oluşur. Signal Orange yalnızca seçim halkasında, Esc tuşunda, kasa LED'inde ve bir kitap sırtında görünür.
  - Odalar, kaide üzerinde duran dioramalar olarak sunulur. Altta temas gölgesi, yan duvarda pencere vardır.
  - Altı odanın hepsi aynı ışık düzenini ve aynı çerçeveleme kuralını kullanır. Bu, görsel tutarlılığı sağlar.
- **Konsept odalar:** her birinin kendi öyküsü var.
  - Game Development: L masa, kavisli monitör, düğüm editörü.
  - Study: kitaplık duvarı ve okuma köşesi.
  - Creative: açık meşe masa, renk örnekleri, galeri duvarı.
  - Gaming: kısık ışık ve tek bir Signal şeridi.
  - Personal: koltuk, plak dolabı.
- **Yapılan görsel iterasyonlar:** her biri render alınarak doğrulandı.
  1. İlk render çok karanlık ve dar çerçeveliydi.
  2. Kaide kenarında eş düzlemli bir yüzey z-fighting ve gölge lekesi yaratıyordu; kaldırıldı.
  3. Oda mobilyaya göre fazla büyüktü; küçültüldü.
  4. Lamba kolu kopuktu; eklemler arasına çubuk yerleştirilerek birleştirildi.
  5. Rim ışığı duvarı maviye boyuyordu; nötr renge çekildi.
  6. Bitki koni kümesi gibi görünüyordu; ince yapraklara çevrildi.
  7. Pencere düz gri bir pano gibi görünüyordu; alacakaranlık gradyanı verildi.

## 3. Performans ve kaynak kullanımı
- **Tembel yükleme:**
  - three.js yalnızca Development odası açıldığında ayrı bir parça olarak yüklenir.
  - `vite build` sonucu: ana JS **110 kB (gzip 34,7 kB)**, CSS **gzip 10,8 kB**, three ve oda parçası **581 kB (gzip 147 kB)**.
- **Yalnızca gerektiğinde render:** kare yalnızca girdi, sönümleme, kamera geçişi, yeniden boyutlandırma veya durum değişiminde çizilir. Boşta döngü yoktur. Test sırasında boşta 3 saniyede 0 kare ölçüldü.
- **Duraklama:** sekme gizliyken (`visibilitychange`) ve tuval ekran dışındayken render yapılmaz. Ekran dışı durumu hem IntersectionObserver hem de kare içinde eşzamanlı sınır kontrolüyle saptanır. Ekrandan çıkıldığında sahne tamamen silinir (renderer, geometri, doku, malzeme). 2D görünüme geçilince WebGL bağlamı serbest bırakılır.
- **Sahne ölçüleri:** 189 çizim çağrısı, yaklaşık 68,8 bin üçgen. Gölge haritası 2048 px (yalnızca anahtar ışık). Piksel oranı en fazla 1,75.
- **Kare süresi ölçülmedi.** QA yazılım WebGL (SwiftShader) ile çalıştı. Bu nedenle `PERFORMANCE_BUDGET` açısından **PASS denmiyor** (PERF-01, NOT_RUN).

## 4. Erişilebilirlik ve etkileşim
- **Klavye:**
  - Atlama bağlantısı ilk Tab duraklarından biridir.
  - Dock tek bir sekme durağıdır (roving tabindex); `Alt` + ok ile yeniden sıralanır, `Shift F10` menü açar.
  - `Ctrl K` S Command'ı açar. İçinde ok tuşları gezer, `Tab` doğal dil moduna geçer, `Esc` kapatıp odağı geri verir.
  - `G H / G P / G W` ekranlar arasında geçiş yapar.
  - S Island `Enter` ile açılır, `Esc` ile kapanır.
  - 3D tuvalde ok tuşları döndürür, `+` / `−` yakınlaştırır, `0` sıfırlar, `Enter` odaklanır.
- **3D'ye alternatifler:** nesne listesi (her nesne düğme olarak), 2D liste görünümü ve WebGL yoksa otomatik 2D'ye geçiş.
- **Reduced motion:** işletim sistemi ayarı da S ayarı da `--s-motion-scale = 0` yapar. Kamera geçişleri ve sönümleme kapanır; kamera yeni konuma atlar.

## 5. Test sonuçları (`node design/experience/tests/qa.mjs`)
Ortam: Microsoft Edge 158 (headless), SwiftShader WebGL. Sonuç: **142/142 PASS.** Ayrıntı: `screenshots/qa-results.json`. 41 ekran görüntüsü üretildi.

| Grup | Kapsam | Sonuç |
|---|---|---|
| Düzen matrisi | 1280×720, 1920×1080, 2560×1440, %125 (1536×864 @1,25), %150 (1280×720 @1,5) × 5 ekran. Kontroller: yatay taşma, ana öğelerin görünür alanda kalması, Dock ile Island'ın çakışmaması, konsol hatası ve başarısız istek | PASS |
| Tema × dil | Koyu/açık × TR/EN × 4 ekran: öznitelikler, çalışma anında eksik i18n anahtarı, konsol hataları; TR/EN anahtar eşitliği; yeniden yüklemeden TR→EN ve koyu→açık geçiş | PASS |
| Home | 5 durum; Odak durumunda Dock'un gizlenmesi; Nötr durumda 6 oda görselinin yüklenmesi | PASS |
| Klavye | Atlama bağlantısı, Command (arama ve doğal dil), Esc, G P, Dock roving, Island aç/kapa, Projects araması | PASS |
| 3D | Render, boşta 0 kare, nesne seçimi, ekran değiştirme, odak geçişi ve sonrasında durma, ok tuşlarıyla döndürme, lamba, ekran dışında durma, gizli belgede durma ve geri dönme, 2D alternatif, ekrandan çıkınca sahnenin silinmesi | PASS (gizli belge simülasyonu için §7) |
| Reduced motion | İşletim sistemi medya sorgusu ve S ayarı: motion scale 0, kameranın en fazla 2 karede atlaması, Home'da sonsuz animasyon olmaması | PASS |

**QA'nın yakaladığı ve düzeltilen hatalar:**
1. Stage öğesinin `data-mode` özniteliği, 3D/2D düğme seçicisiyle çakışıyordu. Sonuç olarak sahnedeki bütün tıklamalar yutuluyordu. Öznitelik `data-view` olarak değiştirildi.
2. Doğal dil modunda tek harfli "S" proje adı, içinde "s" geçen her cümleyle eşleşiyordu. Eşleme tam kelimeye çevrildi.
3. İlk yüklemede `<main>` odak alıyor ve atlama bağlantısı atlanıyordu. Odak artık yalnızca uygulama içi gezinmede taşınıyor.
4. IntersectionObserver, rAF'ten sonra bildirim yaptığı için ekran dışındayken 1 kare kaçıyordu. Kare içine eşzamanlı sınır kontrolü eklendi.
5. Test aracında yalnızca hash değişen gezinmelerde `load` olayı tetiklenmediği için betik takılıyordu. Her gezinmeye benzersiz bir sorgu parametresi eklendi.
6. Windows'ta dosya geçici olarak kilitlendiğinde ekran görüntüsü yazımı başarısız oluyordu. Yazmaya yeniden deneme eklendi.

**Ekran görüntüleriyle yapılan görsel QA ve düzeltmeler:**
- Oda bağlantılarının altı çiziliydi; kaldırıldı.
- "Bu alan açılınca" bölümünün düzen CSS'i eksikti; eklendi. Geçersiz bir `repeat(auto-fit)` ve `auto` karışımı flex düzeniyle değiştirildi.
- İngilizce "Workspaces" başlığı sahneye taşıyordu; başlık boyutu sınırlandı.
- Açık temada Project Details kapağı üstündeki marka satırı görünmüyordu; marka satırı koyu tema kapsamına alındı.
- Açık temada sahne başlığı ve denetçi metni siyah kalıyordu, çünkü `color` hesaplanmış değer olarak miras alınıyordu. Stage öğesinde `color` yeniden bağlandı.
- 1280 px genişlikte kontrol ipucu başlığın ve denetçinin üstüne biniyordu; ipucu üst köşeye taşındı.

## 6. Graphify
- `.graphifyignore` dosyasına `design/experience/` eklendi (inceleme aracı, ürün mimarisi değil).
- Graphify **hiç çalıştırılmadı**: ne semantik çıkarım ne `update`. **Token maliyeti: 0.**

## 7. Dürüst durum: yapılmayanlar ve sınırlar
| Madde | Durum |
|---|---|
| Ekran okuyucu (NVDA, Narrator) | NOT_RUN (A11Y-01) |
| Renk körlüğü simülasyonu | NOT_RUN (A11Y-02) |
| Forced Colors / Yüksek Karşıtlık, %200 yakınlaştırma | NOT_RUN (A11Y-03, A11Y-05) |
| Gerçek GPU'da kare süresi ve bellek | NOT_RUN (PERF-01) |
| Gerçek arka plana alma | Simüle edildi: `document.hidden` geçersiz kılındı ve `visibilitychange` olayı tetiklendi. Gerçek pencere küçültmesiyle doğrulanmadı (PERF-02). |
| %125 ve %150 ölçek | Tarayıcı DPR emülasyonuyla test edildi. Gerçek Windows ölçek ayarı değiştirilmedi. |
| Konsept odalar | Statik görseldir; etkileşimli değildir. Arayüzde bu açıkça belirtiliyor. |
| Ekranın altındaki içerik | 1280×720 ve 1920×1080'de, kaydırma yapılmadan önce yüzen Dock alt satırın üstünde duruyor. İçerik kaydırılabilir ve `main` öğesinin altında boşluk var. |

## 8. Değişen ve eklenen dosyalar (commit yok)
- **Yeni:**
  - `design/experience/**`. Hariç olanlar: `node_modules/` ve `dist/` (gitignore'da).
  - `docs/QA_OPEN_ITEMS.md`, `docs/reports/PHASE_01B_1_REPORT.md`.
- **Değişen:**
  - `.graphifyignore`.
  - `design/studio/tests/cdp.mjs`: isteğe bağlı `gpu: "swiftshader"` seçeneği eklendi. Varsayılan davranış değişmedi; Phase 01A QA'sı etkilenmez.
- **Oturum 1'den kalan değişiklikler:** `CLAUDE.md`, `docs/BRAND_IDENTITY.md`, `docs/ROADMAP.md`, `docs/reports/PHASE_01A_REPORT.md`, `design/brand/final/**` ve üreteçler.
- **Karar gerekiyor:** `design/experience/screenshots/` yaklaşık 25 MB tutuyor. Commit'e seçilmiş bir alt küme mi girsin, yoksa klasör gitignore'a mı eklensin? Phase 01A'da 3,8 MB ekran görüntüsü depoya girmişti.
- **Yeni bağımlılık eklenmedi.** three 0.187, vite 8.4 ve typescript 6.0 oturum 1'de sabitlendi. Lisanslar: three MIT, vite MIT, typescript Apache-2.0.

---

**S — PHASE 01B.1 READY FOR REVIEW**
