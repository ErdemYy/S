# S — Performans Bütçesi

> Bu belgedeki değerler **başlangıç mühendislik hedefleridir**. Hiçbiri ölçülmeden PASS sayılmaz. Gerçek ölçümler sonucunda revize edilirse gerekçe bu belgeye ve ilgili faz raporuna yazılır.

## 1. Referans donanım

Phase 00'da tespit edilen geliştirme makinesi (ölçüm referansı):

| Bileşen | Değer |
|---|---|
| CPU | AMD Ryzen 7 7735HS (8C/16T) |
| RAM | 15,2 GB görünür |
| GPU | AMD Radeon (iGPU) + NVIDIA GeForce RTX 4050 Laptop |
| OS | Windows 11 Home Single Language, build 26300, x64 |
| Güç | Bataryalı dizüstü (pil modu senaryoları test edilmeli) |
| WebView2 | 158.0.4370.45 |

Ek olarak "düşük seviye profil" (ör. 4 çekirdek, 8 GB, yalnız iGPU) için hedefler Phase 20'de (eski Phase 14; ROADMAP revizyonu 2026-12-05) sanal/fiziksel bir cihazda doğrulanacaktır.

## 2. Bütçe tablosu

| ID | Metrik | Hedef | Ölçüm yöntemi | Durum |
|---|---|---|---|---|
| PB-01 | Soğuk başlangıç (çift tıklama → ilk anlamlı içerik) | ≤ 3 s | ETW/`Measure-Command` + uygulama içi `performance.mark` | **PASS (sıcak önbellek)** — 783–805 ms medyan (§7); yeniden başlatma sonrası gerçek soğuk NOT_RUN |
| PB-02 | Sıcak başlangıç (tepsiden ana pencere) | ≤ 800 ms | Uygulama içi zamanlayıcı | **KISMİ** — 871–1015 ms, ikinci süreç başlatma yolu (üst sınır); tepsi tıklaması yolu ölçülmedi |
| PB-03 | Boşta CPU (ana pencere açık, etkileşim yok, 5 dk ort.) | < %1 (tüm süreç ağacı) | PDH `\Process(*)\% Processor Time`, S + WebView2 alt süreçleri | **PASS** — %0,025–0,084 (120 sn; 5 dk değil) |
| PB-04 | Arka plan CPU (tepside, 10 dk ort.) | < %0,5 | Aynı | **PASS** — tepside %0,000 (60 sn), küçültülmüş %0,016–0,041 (30 sn) |
| PB-05 | Ana pencere boşta RAM (Private Working Set, süreç ağacı toplamı) | 150–200 MB veya altı | PDH / `Get-Process` ağaç toplamı | **PASS** — Home 102,8–103,1 MB; 3D sahneler sonrası 136–187 MB |
| PB-06 | Arka plan RAM (WebView yok edilmiş) | ≤ 40 MB (hedef), mümkün olan en düşük | Aynı | **PASS** — 3,7–4,6 MB (yalnız S.exe) |
| PB-07 | S Command açılış gecikmesi (kısayol → odaklanmış giriş) | ≤ 100 ms (ısıtılmış), ≤ 400 ms (soğuk) | Uygulama içi | NOT_RUN |
| PB-08 | Arayüz etkileşim yanıtı (input → paint) | ≤ 50 ms p95 | Chrome DevTools / Performance API | NOT_RUN |
| PB-09 | Ekran geçişi | ≤ 150 ms; animasyon 60 FPS | DevTools | NOT_RUN |
| PB-10 | Uzun liste (10.000 süreç/dosya satırı) kaydırma | 60 FPS | Sanallaştırma + DevTools | NOT_RUN |
| PB-11 | 3D sahne (uygun donanım) | 60 FPS; görünmezken 0 frame | R3F `useFrame` sayaç, GPU sayaçları | **PASS (RTX 4050)** — 136–144 FPS, p95 7,6–11,6 ms; küçültülmüş/tepside 0 render |
| PB-12 | IPC gidiş-dönüş (küçük yük) | ≤ 2 ms p95 | Benchmark komutu | NOT_RUN |
| PB-13 | Metrik akışı yükü (System ekranı, 1 sn örnekleme) | S süreç ağacı CPU < %2 | PDH | **PASS (GERÇEK)** — System Donanım (3D + 1 sn) %0,204; İşlemler %0,242; Ağ %0,095 (60 sn, §8) |
| PB-14 | Disk tarama (SSD, 1M dosya) | UI donmaz; iptal ≤ 500 ms içinde etkili | Entegrasyon testi | NOT_RUN |
| PB-15 | Kurulum boyutu | ≤ 25 MB (3D varlıklar hariç) | Paket boyutu | NOT_RUN |
| PB-16 | Veritabanı büyümesi (30 gün metrik geçmişi) | ≤ 50 MB | Dosya boyutu | **PASS (hesap + ölçüm)** — 5 dk kovalar; 30 gün üst sınırı ≈ 4,4 MB (8 seri); 5 dk'da +4 KB (§8) |

## 3. Bilinen gerçekçilik notları

- **WebView2 tabanı**: Boş bir WebView2 penceresi tek başına (browser + renderer + GPU + utility süreçleri) tipik olarak ~80–150 MB özel bellek kullanır. PB-05 bu nedenle **risklidir**. Phase 00A'da boş Tauri smoke penceresinde ölçülen taban, toplam ~76 MB özel bellektir; 7 sürecin ~72 MB'ı WebView2'ye aittir (§6). Ürün kabuğu bunun üzerine eklenecektir. PB-06'nın tek yolu arka planda WebView'i tamamen yok etmektir.
- **Ölçüm tanımı**: RAM, "Private Working Set" toplamı olarak S.exe + `msedgewebview2.exe` alt süreç ağacı üzerinden ölçülür; Görev Yöneticisi'nin tek süreç değeri kullanılmaz.
- **Debug vs release**: Bütçeler yalnızca `release` derlemesinde ölçülür.

## 4. Tasarım kuralları (bütçeyi korumak için)

1. Ağır modüller (Three.js/R3F, React Flow, PDF çıkarma, grafik kütüphaneleri) **route bazlı lazy** yüklenir.
2. Görünmeyen pencere/sekme: animasyon döngüleri ve 3D render durur (`document.visibilityState`, Tauri pencere olayları).
3. Metrik örnekleme abonelik tabanlıdır (bkz. ARCHITECTURE §6).
4. Uzun işler iş kuyruğunda, iptal edilebilir, I/O önceliği düşük (`THREAD_MODE_BACKGROUND_BEGIN`) çalışır.
5. Büyük listeler sanallaştırılır; IPC yanıtları sayfalanır.
6. Pil modunda ve oyun/tam ekranda arka plan yükü azaltılır.
7. Her faz raporu, o fazın eklediği yükü ölçer (bundle boyutu farkı, boşta CPU/RAM).

## 5. Performans regresyon kapısı (Phase 02+)

- CI: frontend bundle boyutu bütçesi (ana chunk ≤ 250 KB gzip, Phase 02'de kalibre edilecek).
- Yerel betik `scripts/measure.ps1` (Phase 02): release derlemesini başlatır, 5 dk boşta CPU/RAM ölçer, JSON rapor üretir.

## 6. Phase 00A smoke taban ölçümü (ürün performansı DEĞİLDİR)

Ölçülen: `spikes/tauri-smoke` release derlemesi (boş pencere + 2 IPC komutu, eklenti yok). Bu değerler yalnızca **Tauri + WebView2 tabanını** gösterir; S'nin ürün kabuğu (React, tasarım sistemi, engine'ler) bunun üzerine eklenecektir. PB satırlarının durumu bu nedenle değişmez (NOT_RUN).

| Ölçüm | Değer | Yöntem |
|---|---|---|
| Süreç başlatma → pencere tutamacı (`MainWindowHandle`) | 231 ms (ilk), 29–30 ms (sonraki) | `Start-Process` + 10 ms yoklama |
| Süreç başlatma → IPC tamam (pozitif + negatif ping + rapor) | 651 ms (ilk), 401–403 ms (sonraki) | Frontend `smoke_report` dosyası oluşana kadar |
| IPC gidiş-dönüş (2 çağrı, frontend içinden) | 13–19 ms toplam | `performance.now()` |
| Boşta CPU (10 sn oturma + 60 sn pencere) | %0,026 makine (16 mantıksal çekirdek) · %0,42 tek çekirdek | `TotalProcessorTime` farkı, süreç ağacı toplamı |
| Boşta RAM — Private Working Set, süreç ağacı (7 süreç) | **75,8 MB** (tauri-smoke 3,5 MB + 6× msedgewebview2 72,3 MB) | `Win32_PerfFormattedData_PerfProc_Process.WorkingSetPrivate` |
| Boşta RAM — Working Set (paylaşılan sayfalar dahil, çift sayım içerir) | 351,5 MB | Aynı; yalnızca bilgi amaçlı |
| Kapatma sonrası kalan süreç | 0 (3/3 çalıştırma, WM_CLOSE → çıkış kodu 0) | Ağaç PID'lerinin 3 sn sonra kontrolü |
| Release ikili boyutu | 4,22 MB | Dosya boyutu |

Sınırlamalar: "İlk" çalıştırma derlemeden hemen sonradır, yeniden başlatma sonrası gerçek soğuk başlangıç değildir (OS dosya önbelleği sıcak olabilir). Tek ölçüm turudur; istatistiksel güven aralığı yoktur. Ölçüm betiği Phase 02'de `scripts/measure.ps1` olarak depoya alınacaktır.

## 7. Phase 02 native ölçümü (2026-11-30, ürün kabuğu)

Release `S.exe` (LTO, strip, 7,78 MiB), WebView2 158.0.4370.45, ANGLE D3D11 RTX 4050, 16 mantıksal çekirdek, 1920×1080 @100 %. Betik `apps/desktop/tests/perf-native.mjs`; tam veriler raporda (`PHASE_02_REPORT.md` §11). CPU = süreç ağacı CPU zamanı farkı / duvar süresi / çekirdek sayısı; RAM = Private Working Set toplamı; GPU = `Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine` (sayaç yolu Türkçe Windows'ta yerelleştirildiği için WMI sınıfı). Sınırlar: tek makine, kısa pencereler (PB-03 için 5 dk yerine 120 sn), kullanıcı oturumu açık (arka planda başka uygulamalar olabilir), gerçek soğuk başlangıç (yeniden başlatma sonrası) ölçülmedi.

## 8. Phase 03 native ölçümü (2026-12-01, System Engine)
Ortam: release `S.exe` (9 271 296 bayt), WebView2, RTX 4050 + Radeon iGPU, Ryzen 7 7735HS (16 mantıksal), Windows 26H2. Betik: `apps/desktop/tests/perf-system.mjs` (kullanıcı DB'si yedeklenip geri yüklenir). CPU = süreç ağacı CPU zamanı farkı / süre / 16; bellek: özel çalışma kümesi (pWS), çalışma kümesi (WS) ve commit ayrı.

| Senaryo | Süre | Ağaç CPU | S.exe CPU | Ağaç pWS | S.exe pWS / WS / commit | WebView2 (6 süreç) pWS / commit |
|---|---|---|---|---|---|---|
| Home, canlı satır (3 sn) | 120 sn | **%0,082** | %0,010 | **113,7 MB** | 12,1 / 37,3 / 14,7 MB | 101,6 / 220,9 MB |
| System Donanım (3D boşta + 1 sn) | 60 sn | **%0,204** | %0,075 | 159,0 MB | 25,0 / 52,4 / 27,4 MB | 134,0 / 360,4 MB |
| İşlemler (2 sn liste) | 60 sn | %0,242 | %0,035 | 156,4 MB | 25,1 / 52,6 / 28,2 MB | 131,3 / 283,2 MB |
| Ağ | 60 sn | %0,095 | %0,034 | 130,7 MB | 12,0 / 40,3 / 28,3 MB | 118,6 / 296,5 MB |
| UI abonesi yok, geçmiş tabanı 5 sn | 60 sn | %0,035 | %0,006 | 134,8 MB | 11,1 / 39,4 / 27,4 MB | — |
| Geçmiş + uyarılar kapalı | 60 sn | %0,011 | %0,006 | 135,4 MB | — | — |
| Telemetri kapalı, Home | 60 sn | %0,234* | %0,018 | 138,4 MB | — | — |
| Küçültülmüş (System üzerinde) | 30 sn | %0,082 | %0,019 | 181,8 MB | — | — |
| Home uzun koşu | 300 sn | **%0,096** | %0,018 | 169,1 MB | commit farkı −0,1 MB | DB +4 120 bayt (17 satır) |
| Tepside (WebView yok, arka plan ölçümü kapalı) | 60 sn | **%0,000** | %0,000 | 23,1 MB | 23,1 / 52,0 / 26,2 MB | 0 süreç |

\* Telemetri kapalıyken S.exe %0,018; ağaçtaki %0,23, WebView2'nin önceki ekran geçişinden kalan işidir (ölçüm penceresi geçişten 3 sn sonra başladı).

- **Gizli 3D:** System Donanım boşta 60 sn'de **0 kare** (canlı etiket/veri sayfası güncellemesi render tetiklemez); küçültülmüşken 0 kare.
- **Montaj döngüsü:** 10 × (Donanım → İşlemler → Projeler): JS heap 10,6 → 9,5 MB, DOM 472 → 472, canvas 0 → 0, S.exe tanıtıcı 447 → 446, iş parçacığı 27 → 27, kalan abonelik 0.
- **Sıcak açılış:** pencere ~400 ms (Phase 02 ile aynı); ilk ekran medyan **845 ms** (6 koşu, 820–1286; Phase 02: 783–805). Fark ~+40–60 ms (ana JS 90,5 → 106,4 kB gzip: canlı i18n + telemetri katmanı). Gerçek soğuk başlangıç NOT_RUN.
- **Tepsi RAM yorumu:** Phase 02'deki 3,7–4,6 MB değeri yalnız çalışma kümesiydi. Phase 03'te S.exe tepside **commit 26,2 MB** (gerçek özel bellek); sampler iş parçacıkları ve önceki oturumdan kalan collector'lar (60 sn sonra serbest) içinde. PB-06 hedefi (≤ 40 MB) commit ile de karşılanıyor.
- **Collector maliyeti (tek tur):** CPU 0,5–2,7 ms, bellek 0,2–0,5 ms, GPU 1–8 ms (motor örneği sayısına bağlı), disk 0,2 ms, ağ 1,3–2,5 ms, süreç listesi 8–12 ms, portlar 1,4 ms, servisler 9–17 ms, Docker 210–290 ms (yavaş iş parçacığı), WSL 77 ms.
- **Gözlem:** bir ölçüm anında örnekleyici durumu `minimized` raporladı; ayrı tanı koşusunda yeniden üretilemedi (pencere ölçüm sırasında masaüstünde etkileşime girmiş olabilir). Geri yüklemede 1 sn örnekleme native QA'da doğrulandı.

## 9. Global performans mimarisi (Phase 21+; bütün modüller için bağlayıcı)
1. **Kullanılmayan modül çalışmaz.** Açılışta iş parçacığı, süreç, WebView, model veya zamanlayıcı başlatılmaz; ilk kullanımda başlatılır.
2. **Tembel yükleme.** Her ekran kendi parçasıdır; ana pakete yalnız gezinme metni girer.
3. **Olayla güncelleme.** Yoklama yerine motor olayı. Zorunlu zamanlama mevcut Automation koordinatörünü kullanır.
4. **Sınırlı bellek.** Her önbelleğin, kuyruğun ve listenin sabit üst sınırı vardır. Büyük veri akışla işlenir.
5. **Görünmezken çizim yok.** Gizli, küçültülmüş veya örtülü yüzey kare üretmez.
6. **Kaynak bırakma.** Ekran kapanınca dinleyici, zamanlayıcı ve WebGL bağlamı; modül boşta kalınca yardımcı süreç ve model bırakılır.
7. **Bağımsız yaşam döngüsü.** Bir modülün hatası veya kapanması diğerini durdurmaz (`EXTENSION_FOUNDATION.md`).
8. **Bildirilen bütçe.** Her modül bellek ve süreç bütçesini manifestinde yazar; faz raporu ölçülen değeri yanına koyar.
9. **Az bağımlılık.** Yeni paket gerekçe, lisans ve boyut notu ister.

Bilinen eski istisna: ses servisi açılıştan itibaren 100 ms'lik bir denetim iş parçacığı tutar (Phase 16). Phase 21'de değiştirilmedi; BKP-08 olarak izlenir.

### Performans backlog'u (Phase 33 ve 36'da ele alınır)
| Konu | Ölçüm (Phase 22, tek koşu) | Bilinmeyen |
|---|---|---|
| Geliştirici Merkezi'nden çıkınca WebView2 belleği geri verilmiyor | S ağacı 141 MB (Home) → 213 MB; çıkıştan sonra 15 sn içinde 213 MB kaldı | Bellek baskısı altında veya daha uzun sürede geri verilip verilmediği |
| Boşta CPU koşudan koşuya değişiyor | Bir çekirdeğin %0,4–4'ü; iki eski koşuda açılıştan hemen sonra %10–12 | Kaynağı ayrıştırılmadı (WebView2, ses denetim iş parçacığı BKP-08, sistem yükü) |
| Büyük gerçek depo ve gerçek Docker | Ölçülmedi | DEV-02 |
