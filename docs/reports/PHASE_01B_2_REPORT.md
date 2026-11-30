# S — Phase 01B.2 Teslim Raporu: Intelligence Experience

**Tarih:** 2026-11-29 / 2026-11-30
**Proje kökü:** `C:\Proje\S`
**Durum:** **ACCEPTED / CLOSED** (2026-11-30). Kullanıcı ekranları elle inceledi ve tasarımı onayladı. Yerel kapanış commit'i kullanıcı onayıyla atıldı; push yok.
**Önizleme:** `http://127.0.0.1:5174/` — Core Experience Studio. Başlatma talimatı: `design/experience/README.md`. Yeni ekranlar: `#/system`, `#/storage`, `#/ai`, `#/knowledge`, `#/atlas`.

---

## 1. Önceki fazın kapanışı ve Git
- **Phase 01B.1:** ACCEPTED / CLOSED. Kullanıcının 9/9 manuel görsel onayı `CLAUDE.md`, `ROADMAP` ve `PHASE_01B_1_REPORT` içine işlendi. `QA_OPEN_ITEMS` içindeki VIS-01 kapatıldı.
- **Ekran görüntüleri:** `design/experience/screenshots/` `.gitignore`'a eklendi; 41 görüntü yerel diskte duruyor, silinmedi. Ekran başına 1–2 temsilî görüntü optimize WebP olarak `docs/reports/evidence/phase-01b-1/` altında tutuluyor: 9 dosya, yaklaşık 300 KB.
- **Güvenlik kontrolü:** staged 109 dosya tarandı. Anahtar, şifre, e-posta, kullanıcı yolu veya 400 KB üstü dosya yok. Tek eşleşmeler `.gitignore` ve `.graphifyignore` içindeki dışlama desenleri.
- **Kapanış commit'i:** `dfa2ffc` — "S: Phase 01B.1 Core Spatial Experience — accepted and closed". Commit kullanıcı onayıyla atıldı. **Push yapılmadı ve remote yok.**
- **Phase 01B.2 değişiklikleri commit edilmedi** (kullanıcı onayı gerekiyor).

## 2. S Island: native ürün kararı
- **ADR-0011:** S Island, ana pencereden bağımsız bir Tauri penceresidir.
  - Frameless, görev çubuğunda görünmez, varsayılan konumu etkin monitörün çalışma alanında üst orta.
  - Always-on-top ayarlanabilir. Durumları idle, compact ve expanded.
  - Tıklama geçirgenliği var. Odak çalmaz; etkinleştirmeden gösterilir.
  - Monitör başına DPI ve konum hatırlama.
  - Tam ekran uygulamada ve oyunda gizlenir; kullanıcı istisna listesi tutar.
  - İsteğe bağlı autostart, yönetici yetkisi gerekmez.
  - Medya bilgisi GSMTC'den gelir; desteklenmeyen durumda Unavailable gösterilir.
  - Boştayken sıfır render ve sıfır yoklama.
  - Riskli eylemler yalnız `plan_*` önizlemesini açar.
- **Windows sınırları açıkça yazıldı:** çentik ve sistem düzeyinde island API'si yok; yükseltilmiş pencerelerin üstüne çıkamaz (UIPI); borderless oyun algılaması sezgiseldir; köşe ve şeffaflık desteği Windows 10 ile 11 arasında farklıdır. macOS davranışının birebir sağlanacağı varsayılmadı.
- **İşlenen belgeler:** `PRODUCT_REQUIREMENTS` (FR-ISL-01…09), `ARCHITECTURE` (pencere tablosu), `ROADMAP` (13c ve spike listesi), `adr/README`, `CLAUDE.md`.
- **Bu fazda native Island geliştirilmedi.** Onaylı prototip değişmedi; yalnız uyarı senaryosu D: sürücüsüne taşındı (§5).

## 3. Ekranlar ve tasarım yaklaşımı
Her ekranın kompozisyonu farklıdır; hiçbiri istatistik kartı ızgarası kullanmaz. Logo A, token'lar, tipografi, Dock, Command, Island, TR/EN ve tema sistemi yeniden kullanıldı. Yeni marka veya tasarım sistemi eklenmedi.

| Ekran | Kompozisyon | Çalışan etkileşimler |
|---|---|---|
| **System — Hardware Laboratory** | Döner stüdyo kaidesi üzerinde örnek bir yapılandırma. Gerçek oranlarda ATX anakart (prosedürel PCB dokusu: yollar, pedler, serigrafi), kule soğutucu (instanced kanatçıklar, bakır ısı boruları), 2 DDR5 modül ve 2 boş yuva, 3 fanlı 2,5 yuva GPU, soğutuculu M.2 SSD, modüler PSU, G/Ç paneli. RGB ve neon yok; tek Signal detayı SSD şeridi. Sağda teknik veri sayfası, solda dikey enstrüman rafı. | Döndürme, zoom, parça seçimi (sahne, etiket veya şerit), seçilen parçaya odaklanma, **parçalara ayırma ve birleştirme** (animasyonlu), etiketleri açma ve kapama, sıfırlama, klavye, 2D alternatif. GPU paneli: kullanım, VRAM, sıcaklık, güç, frekans, etkin uygulamalar. Desteklenmeyen değerler (CPU sıcaklığı, fan, PSU yükü) Unknown veya Unavailable olarak, gerekçesiyle gösterilir. |
| System alt görünümleri | Processes, Services, Network (sinyal yolu), Ports, Docker (kapsayıcı, imaj, birim), WSL | **İşlemler:** arama, sütuna göre sıralama, uygulama ve tür filtresi, uygulamaya göre gruplama, çekirdek kalan satırı, **sonlandırma onayı** (alertdialog, varsayılan odak İptal, Esc ile iptal). Korumalı süreçlerde sonlandırma kapalı. Yalnız demo listesi değişir. Servis ve kapsayıcı eylemleri önizleme olarak çalışır. Derin bağlantılar seçili satırı vurgular. |
| **Storage — File Universe** | Sürücü cihaz çubukları (C:, D:); hiyerarşiden hesaplanan **squarified treemap** (2 seviye) ve **sunburst** (3 halka). Taranmamış sistem alanı taramalı dokuyla dürüstçe gösterilir. | Klasöre yakınlaşma, üst klasöre dönme, breadcrumb, Backspace, kategori, boyut ve arama filtreleri (eşleşmeyenler soluklaşır), çoklu seçim, büyüklüğe göre sıralama. Görünümler: harita, halkalar, klasör ağacı, dosya listesi, proje analizi, 30 günlük geçmiş (hover crosshair ve tablo alternatifi), **güvenli temizlik önizlemesi**. Önizleme; kazanç, dosya listesi, risk, yeniden oluşturulabilirlik, etkiler ve onay içerir. Yalnız demo ağacı değişir; boş alan Home dahil her yerde tutarlı güncellenir. |
| **AI Center — Intelligence Office** | Tek ve tutarlı bir ofis katı: cam bölmeli 8 departman, orta camlı toplantı odası, departman tabelaları, minimal mankenler. Design (tablet, renk örnekleri, geniş ekran), Backend ve Infra (çift ekran, sunucu rafı), QA (cihaz standı) istasyonları ayırt edilebilir. | Genel görünüm, kamera, kat planından departman seçimi ve odaklanma, istasyon seçimi, oturum paneli, araç ve durum filtreleri (eşleşmeyenler hayalet), animasyonu duraklatma, sıfırlama, 2D liste. Alt görünümler: Sessions, Providers (API anahtarı alanı yok, "bağla" kapalı), Prompt Library (arama, kategori, araç, **kopyalama**), Handoff (paket kopyalama), Usage (kota ve abonelik izlenmediği açıkça yazılı). |
| **Knowledge — Knowledge Universe** | Sayfa temasında sakin bir keşif yüzeyi. Deterministik kuvvet yerleşimi. **Tür şekille kodlanır** (proje kare, belge sayfa, not daire, kod elmas, rapor altıgen, kavram halka, kaynak üçgen); ilişki türü çizgi deseniyle. | Pan, zoom, düğüm seçimi; seçili düğümün komşuları ve ilişki etiketleri vurgulanır; her ilişkinin **neden** gösterildiği yazılır. Arama, tür, proje ve ilişki filtreleri, grafik ve liste geçişi, klavye. Öncelik sıralı etiketler çakışmayı önler. Örnek sorgular kural tabanlıdır ve yorumu ekranda yazar. Anlamsal arama veya LLM olmadığı belirtilir. |
| **System Atlas — Digital Ecosystem** | Knowledge'tan farklı bir operasyon haritası; her temada koyu konsol. Merkezde bilgisayar, eşmerkezli katmanlar (çalışma alanları → projeler → çalışma zamanı → AI oturumları → uç noktalar), çalışma alanlarına göre açısal sektörler ve ayrı bir Sistem sektörü. | Varlık seçimi; **bağımlılık zinciri** vurgusu (merkez düğümlerden genişlemeden); ilişki kanıtı (beyan düz, gözlem ince düz, **çıkarım kesikli ve etiketli**); proje ve tür filtresi; aktif ve pasif görünüm; detay paneli; görünüm sıfırlama; klavye; 2D liste. **Bağlamsal geçiş:** kapsayıcı → System › Docker (vurgulu), servis, işlem ve port → System, oturum → AI, proje → Project Details. |

Entegrasyon:
- Dock'a 5 modül eklendi. Kayıtlı Dock'lar için tek seferlik bir geçiş adımı (dockV2) var; mevcut Dock görünümü bozulmadı.
- G kısayolları: `G S`, `G D`, `G A`, `G K`, `G T`.
- S Command'a yeni ekranlar, 8 demo komutu ve doğal dil kuralları eklendi (bilgi arama, işlemler, Docker, AI, Atlas, depolama).
- Home tasarımı değişmedi; yalnız "C: boş" değeri paylaşılan depolama durumundan okunuyor.

## 4. 3D sahnelerin teknik durumu ve kaynak yaşam döngüsü
- **Ortak çalışma zamanı** (`src/three/runtime.ts`): Phase 01B.1'in talep üzerine render yaklaşımı genelleştirildi. Workspaces da artık aynı çalışma zamanını kullanıyor.
  - Gizli sekmede ve ekran dışında render yok.
  - **Aynı anda tek WebGL sahnesi** var; yenisi açılırken eskisi tamamen yok edilir.
  - `destroy()` geometri, malzeme, doku, ortam haritası ve renderer'ı serbest bırakır, ardından `forceContextLoss` çağrılır.
  - Piksel oranı en fazla 1,75.
- **Durum animasyonu** yalnız Working ve Reviewing durumlarında çalışır. **En fazla 12 fps** ile sınırlı; yalnız görünürken, kullanıcı duraklatabilir. Reduced motion'da tamamen kapalı. Sürekli yürüyen NPC yok.
- **Tembel yükleme:** three.js, oda, donanım ve ofis ayrı parçalar halinde, yalnız 3D görünüm açılınca yüklenir. Knowledge ve Atlas SVG kullanır; WebGL yok.
- **Ölçüler (yazılım WebGL, SwiftShader):** 
  - **Donanım:** 161 çizim çağrısı (gölge geçişi dahil), yaklaşık 68,5 bin üçgen, 77 geometri, 5 doku. Boştayken 0 kare.
  - **Ofis:** 472 çizim çağrısı, yaklaşık 100 bin üçgen, 298 geometri, 19 doku. Animasyon SwiftShader'da 4,5 fps ölçüldü; üst sınır 12 fps. Duraklatınca 0 kare.
  - **Workspaces:** 189 çizim çağrısı, yaklaşık 68,8 bin üçgen (Phase 01B.1 ölçüsü).
- **Ofis optimizasyonu** (bu fazda yapıldı): ilk sürüm 877 çizim çağrısı ve 540 bin üçgendi. Şu üç değişiklik uygulandı:
  - istasyon, bölge ve toplantı odasında statik mesh'ler malzemeye göre birleştirildi (`mergeStatic`),
  - klavyeler düz modele çevrildi,
  - yuvarlatılmış kutularda düşük segment kullanıldı.

  Ekran dokuları paylaşılıyor (en fazla 7 canvas; önceden yaklaşık 26 × 1024×640).

## 5. Veri modeli ve tutarlılık
- **Fixture katmanı:** `src/data/world.ts`, tek ve tip güvenli. UI demo veriye yalnız bu modül (ve `projects.ts`) üzerinden erişir; native veri katmanı aynı şekiller arkasına yerleşecek.
- **Availability:** `Av<T>` tipi available, unknown, unavailable ve permission durumlarını taşır. Ekran düzeyinde available, loading, empty, unknown, unavailable ve error durumları her ekranda "Demo durumu" seçicisiyle denenebilir.
- **`consistency()` denetimi** QA'da tarayıcı içinde çalışır ve şunları doğrular:
  - klasör boyutu = alt öğelerin toplamı,
  - kullanılan alan = kapasite − boş alan (312 GB, Home ile aynı),
  - işlem CPU toplamı = %12 (Home ile aynı),
  - işlem belleği ≤ kullanılan RAM (14,1 GB = %44); kalan çekirdek satırı olarak gösterilir,
  - servisler ↔ `projects.ts` (ad, port, durum) ↔ kapsayıcılar,
  - docker-desktop boyutu = imajlar + birimler + derleme önbelleği,
  - S Command temizlik paneli toplamı 21,4 GB,
  - Knowledge ve Atlas'ta kopuk referans yok.
- **Denetimin yakaladığı fixture hatası:** CPU toplamı %12,5 idi; düzeltildi.
- **Çelişki giderildi:** S Island uyarı senaryosu "C: %92 dolu / 38 GB" diyordu, Home ise 312 GB boş gösteriyordu. Uyarı arşiv sürücüsü D:'ye (476 GB'ın 38 GB'ı boş) taşındı.
- **Hiçbir metrik gerçek ölçüm olarak sunulmuyor:** her ekranda "Prototip verisi" rozeti var; donanım "örnek, bu bilgisayar değil"; AI "demo senaryosu".

## 6. Derleme ve test sonuçları
| Kontrol | Sonuç |
|---|---|
| `tsc --noEmit` | PASS |
| `vite build` | PASS. Ana JS 261 kB (gzip 79,9 kB); 01B.1'de 110 kB idi, beş yeni ekran eklendi. three.js ve kit ayrı parça: 584 kB (gzip 147 kB). runtime, hardware, office ve rooms ayrı, tembel parçalar (her biri 3–8 kB gzip). |
| Phase 01B.2 QA (`tests/qa-intel.mjs`) | **173/173 PASS** (Edge 158 headless, SwiftShader). İlk koşularda bulunan 4 hata düzeltildi (§7). 51 ekran görüntüsü üretildi. |
| Phase 01B.1 regresyonu (`tests/qa.mjs`, önceki 142 kontrol) | **142/142 PASS**: Home, Projects, Project Details, Workspaces 3D, Dock, Command, Island, tema, dil ve reduced motion. Ortak çalışma zamanına geçiş regresyon yaratmadı. |
| Kategorik palet (dataviz validator, all-pairs, iki mod) | PASS. Açık modda kontrast uyarısı var; hücre etiketleri ve tablo görünümüyle karşılandı. |

**Yeniden doğrulama (2026-11-30, yeni oturum):** `tsc --noEmit` PASS, `vite build` PASS (aynı parça boyutları). `qa-intel.mjs` ilk koşuda 172/173 verdi: `G K → #/knowledge` kontrolü, yazılımsal WebGL'de ofis sahnesinden çıkış sabit 1600 ms beklemeyi aştığı için başarısız oldu. Navigasyon gecikmeyle gerçekleşiyordu; uygulamada hata yoktu. Test, sabit bekleme yerine 6 sn'ye kadar yoklama yapacak şekilde düzeltildi. Sonuç: **173/173 PASS**, `qa.mjs` **142/142 PASS**.

QA kapsamı:
- veri tutarlılığı ve TR/EN parite,
- 5 ekranın navigasyonu, Dock ve G kısayolları,
- S Command arama ve doğal dil yönlendirmesi,
- System: 3D, parça paneli, Unavailable gösterimi, patlatılmış görünüm, etiketler, gizli belgede durma, 2D, işlem arama, sıralama, gruplama, filtre, sonlandırma dialogu, derin bağlantı,
- Storage: treemap, zoom ve üst klasör, filtre, sunburst, çoklu seçim, temizlik önizlemesi ve tutarlı güncelleme, geçmiş, projeler,
- AI: ofis, fps sınırı, duraklatma, departman ve istasyon paneli, filtre, 2D, prompt arama, kategori ve kopyalama, API anahtarı alanı olmaması,
- Knowledge: 4 örnek sorgu, gerekçeli ilişkiler, etiket çakışmasızlığı, klavye, filtreler, liste,
- Atlas: kesikli çıkarımlar, odaklı zincir, bağlamsal geçiş, pasif filtresi, klavye, liste,
- ekranlar arası tek WebGL sahnesi, Workspaces regresyonu, 2D ekranlarda WebGL olmaması,
- reduced motion,
- 1280, 1920 ve 2560 çözünürlükler ile %125 ve %150 ölçekte taşma ve kırpılma,
- açık/koyu × TR/EN ve çalışma anında dil değişimi.

## 7. Görsel inceleme ve giderilen kusurlar
Gerçek render edilmiş ekran görüntüleri incelendi. Düzeltilenler:

**Storage**
- Taranmamış alan haritanın yarısını düz gri bir blokla kaplıyordu → taramalı doku.
- Hücre etiketleri lekeli haleyle okunuyordu → koyu etiket hapları.
- `preserveAspectRatio="none"` metni geriyordu → orana sabit viewBox.

**System**
- Parça şeridi Dock'un altında kalıyordu → sahne yüksekliği azaltıldı.
- Proje sütunları yanlışlıkla "Ad" olarak etiketlenmişti → "Proje".

**AI Center**
- Ofis katı küçük ve sağa kaymıştı → kamera yeniden çerçevelendi.
- 1280 px'de kontrol ipucu kat planıyla çakışıyordu → dar ekranda gizlendi.

**Knowledge**
- Filtre çipleri seçili halde Signal Orange alıyordu; filtre seçim değildir → nötr vurgu.
- Grafik viewBox oranı yüzünden ortada sıkışıyordu ve arama sonuçları kenarda kalıyordu → geniş viewBox ve sonuçlara merkezleme.

**Atlas**
- Etiketler yaklaşık 8 px'e düşüyordu → büyütüldü.
- Bağımlılık zinciri merkez düğümlerden bütün haritaya yayılıyordu (26 varlık) → zincir odaklandı (6 varlık).
- Yoğun katman etiketleri çakışıyordu → isteğe bağlı gösterim.

**Çalışma zamanı ve test aracı**
- Hızlı gezinmede View Transition promise'leri yakalanmadan reddediliyordu (AbortError) → hepsi yakalanıyor.
- Ekran görüntüsü betiğinde Git Bash MSYS yol dönüşümü rotaları bozuyordu → `MSYS_NO_PATHCONV`.
- QA seçicilerindeki ters eğik çizgi kaçışı düzeltildi.

## 8. Gerçek ölçümler ve simülasyonlar
| Konu | Durum |
|---|---|
| Kare sayısı, boşta 0 kare, fps sınırı, çizim çağrısı ve üçgen | **Ölçüldü**, ama yalnız **yazılım WebGL** (SwiftShader) ile. Kare süresi ve GPU yükü gerçek donanımı temsil etmez. |
| Gerçek GPU kare süresi, GPU belleği, güç | **NOT_RUN** (PERF-01, PERF-03) |
| Sekmenin arka plana alınması | **Simüle edildi** (`document.hidden` geçersiz kılındı). Gerçek pencere küçültmesi NOT_RUN (PERF-02). |
| %125 ve %150 Windows ölçeği | Tarayıcı **DPR emülasyonu**. Gerçek Windows ölçek ayarı değiştirilmedi; gerçek ölçek testi sayılmaz. |
| Bütün sistem, donanım, dosya, AI verisi | Demo fixture. Hiçbir gerçek tarama, silme, sonlandırma, Docker veya WSL değişikliği, AI hesabı ya da API anahtarı yok. |

## 9. Graphify
`design/experience/` dışlama kuralı korundu. Graphify **hiç çalıştırılmadı**. Mimari belgelere yalnız S Island kararı eklendi; semantik çıkarım ve güncelleme yapılmadı. **Token maliyeti: 0.**

## 10. Açık riskler ve QA maddeleri
`docs/QA_OPEN_ITEMS.md`:
- **A11Y-01…07:** ekran okuyucu, renk körlüğü simülasyonu, Forced Colors, %200 yakınlaştırma.
- **PERF-01…04:** gerçek GPU ölçümleri, gerçek arka plana alma, ofis çizim çağrısı riski.
- **UX-01:** native pano izni (Phase 02+).
- **UX-02:** Atlas sistem sektöründe kalan küçük etiket yakınlıkları.

Ayrıca:
- Ofis sahnesi gerçek GPU'da bütçeyi aşarsa istasyonlar instancing ile birleştirilecek.
- Knowledge yerleşimi 45 düğüm için tasarlandı. Gerçek veride binlerce düğüm olursa kümeleme ve aşamalı yükleme gerekir (Phase 08).
- Atlas'taki "çıkarım" ilişkileri gerçek üründe doğrulama mekanizması gerektirir (Phase 12).

## 11. Değişen ve eklenen dosyalar (Phase 01B.2, commit edilmedi)
- **Yeni (`design/experience`):**
  - `src/data/world.ts`, `src/data/storageState.ts`
  - `src/three/runtime.ts`, `src/three/hardware.ts`, `src/three/office.ts`
  - `src/screens/system.ts`, `storage.ts`, `ai.ts`, `knowledge.ts`, `atlas.ts`
  - `src/components/intel.ts`, `src/components/panzoom.ts`
  - `src/core/i18n-intel.ts`, `src/styles/intel.css`
  - `tests/qa-intel.mjs`, `tests/shots.mjs` (`tests/evidence.mjs` 01B.1'den, değişmedi)
- **Değişen (`design/experience`):** `src/three/devScene.ts` (ortak çalışma zamanı sarmalayıcısı), `src/three/kit.ts` (`texKey`, `KIT.seg`, `mergeStatic`), `main.ts`, `router.ts`, `store.ts`, `i18n.ts`, `motion.ts`, `command.ts`, `ui.ts` (atlas ve copy ikonları), `home.ts` (boş alan kaynağı), `README.md`.
- **Belgeler:** `docs/adr/0011-s-island-native-window.md`, `PRODUCT_REQUIREMENTS.md`, `ARCHITECTURE.md`, `ROADMAP.md`, `adr/README.md`, `CLAUDE.md`, `QA_OPEN_ITEMS.md`, `PHASE_01B_2_PROGRESS.md`, bu rapor.
- **Kanıt:** `docs/reports/evidence/phase-01b-2/`.
- **Yeni bağımlılık yok.** `BufferGeometryUtils`, `three` paketinin kendi örnek modülüdür.

## 12. Kullanıcı manuel QA listesi
1. **System › Donanım:** sahneyi döndür ve yakınlaştır. "Parçalara ayır" ile "Birleştir"i dene. GPU'yu seç ve paneli oku. Etiketleri kapat. 2D listeye geç.
2. **System › İşlemler:** "msedge" ara, Bellek'e göre sırala, gruplamayı aç, bir işlemi sonlandır. Dialogda Esc ile iptal et, sonra onayla.
3. **Storage › Harita:** Proje klasörüne gir, üst klasöre dön, "Yeniden oluşturulabilir" filtresini uygula. Halkalar görünümüne geç.
4. **Storage › Temizlik:** önizlemeyi aç, riskleri ve etkileri oku, onayla. Home'daki "C: boş" değerinin arttığını kontrol et.
5. **AI Center › Ofis:** Test ve QA departmanını seç, ardından istasyon 1'i (Claude, çalışıyor). Araç filtresini Codex yap. Animasyonu duraklat. 2D listeye geç.
6. **AI Center › Prompt kütüphanesi:** "test" ara, bir prompt'u kopyala ve yapıştırarak doğrula.
7. **Knowledge:** dört örnek sorguyu dene. "Kapsayıcılar" kavramını seçip ilişki gerekçelerini oku. Liste görünümüne geç.
8. **Atlas:** agnobet-postgres'i seç, zinciri ve kanıt türlerini incele. "System › Docker" ile geçişi dene. Pasifleri gizle.
9. **Genel:** açık/koyu tema ve TR/EN geçişlerini, Dock'taki yeni 5 modülü, `Ctrl K` ile "AFET360 raporlarını göster" doğal dil komutunu ve görsel kalitenin "dashboard" hissi vermediğini değerlendir.

---

**S — PHASE 01B.2 READY FOR REVIEW**
