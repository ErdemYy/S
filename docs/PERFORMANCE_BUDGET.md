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

Ek olarak "düşük seviye profil" (ör. 4 çekirdek, 8 GB, yalnız iGPU) için hedefler Phase 14'te sanal/fiziksel bir cihazda doğrulanacaktır.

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
| PB-13 | Metrik akışı yükü (System ekranı, 1 sn örnekleme) | S süreç ağacı CPU < %2 | PDH | NOT_RUN |
| PB-14 | Disk tarama (SSD, 1M dosya) | UI donmaz; iptal ≤ 500 ms içinde etkili | Entegrasyon testi | NOT_RUN |
| PB-15 | Kurulum boyutu | ≤ 25 MB (3D varlıklar hariç) | Paket boyutu | NOT_RUN |
| PB-16 | Veritabanı büyümesi (30 gün metrik geçmişi) | ≤ 50 MB | Dosya boyutu | NOT_RUN |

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
