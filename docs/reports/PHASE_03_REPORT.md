# S — Phase 03 Teslim Raporu: Native System Engine & Live Hardware Intelligence

**Tarih:** 2026-12-01 · **Proje kökü:** `C:\Proje\S`
**Durum:** **ACCEPTED / CLOSED** — kullanıcı onayı 2026-12-01 (Phase 03R talimatı §1). ADR-0013 kabul edildi. Manuel maddeler (§22) ve açık QA kayıtları açık kalır; kabul onları PASS yapmaz.
*(Aşağıdaki metin teslim anındaki "READY FOR REVIEW" durumunu belgeler.)*

---

## 1. Phase 02 kapanışı
- Phase 02 **ACCEPTED / CLOSED** olarak işlendi: `CLAUDE.md`, `PHASE_02_REPORT.md`, `PHASE_02_PROGRESS.md`, `ROADMAP.md`. Kullanıcı onayı (2026-12-01) kaydedildi.
- **ADR-0012 kabul edildi** (ADR dosyası + dizin).
- Açık maddeler korundu ve yenileri açıldı: **PERF-10** (tepsiden açılma 871–1015 ms > 800 ms), **PERF-11** (gerçek soğuk başlangıç NOT_RUN), **VIS-02** (açık tema karşılaştırması geçersizdi), **QA-FLAKY-02** değişmedi. Manuel testler PASS yapılmadı.
- **Commit:** `a5633c7` — "S: Phase 02 Native Windows Desktop Application — accepted and closed" (64 dosya). Öncesinde: gizli bilgi taraması temiz; kişisel mutlak yol 0; > 300 KB dosya 0; build çıktısı / veri tabanı / ekran görüntüsü yok (yalnız 6 ürün görseli + ikonlar, toplam 462 KB). Push, remote, reset, clean yapılmadı.

## 2. ADR-0012 uygulama sonucu
React **yalnız System ekranında** devrede: kök, ekranın `mount(view, route) → { update, destroy }` sözleşmesi içinde (`screens/system/index.tsx`). Router, Dock, Command ve diğer 13 ekran çerçevesiz TypeScript olarak kaldı. React 19.3.1 + react-dom (MIT) yalnız tembel System parçasında (80,5 kB gzip); ana paket React içermez. `destroy()` kökü kaldırır; aboneliklerin, zamanlayıcıların, dinleyicilerin ve WebGL'in serbest bırakıldığı native QA ve ölçümle doğrulandı (§12, §14). Tarayıcı prototip modunda System, etiketli demo ekranı (`screens/systemDemo.ts`) olarak kalır — canlı ve demo hiçbir yerde karışmaz.

## 3. Native sistem motoru mimarisi (ADR-0013, önerildi)
```
s-core        Metric { value, unit, at, source, status, intervalMs, quality, reason } · 7 durum · prefs.system
s-persistence v2: metric_history (5 dk kovalar), audit_log (≤ 500)
s-security    SafeCommand · veri kaynağı politikası · audit · redaksiyon          (katman 2)
s-system      sampler · history · health · calc · model · docker · win/* (13)   (katman 3)
src-tauri     system_cmd.rs (10 komut) · yaşam döngüsü → görünürlük
frontend      system/telemetry (paylaşılan durum) · screens/system (React) · glance · atlasLive
```
- **Tek örnekleyici:** her metrik ailesi için tek collector; talep = abonelerin en kısa aralığı + geçmiş tabanı (5 sn). Abone ve taban yoksa iş parçacığı uyur; boşta collector'lar (PDH sorguları, NVML) 60 sn sonra bırakılır.
- **İki iş parçacığı:** hızlı (PDH, NtQuery, IP Helper, IOCTL) ve yavaş (SCM, Docker borusu, SafeCommand). IPC işleyicileri yalnız önbellek okur; tek OS sorgulu komut `spawn_blocking`.
- **Akış:** `Channel<Frame>`; her çerçeve yalnız istenen ve değişen konuları taşır; gönderim hatası aboneliği kaldırır; tepsiye inince tüm UI abonelikleri düşer; ≤ 16 abonelik.
- **Görünürlük:** küçültülmüş → UI örneklemesi ve gönderim durur (yalnız 5 sn geçmiş tabanı); tepside → yalnız kullanıcı "arka planda ölç" derse 10 sn; varsayılan kapalı.
- **İptal / zaman aşımı / hata:** kapatmada iş parçacıkları ≤ 1,5 sn'de durur ve açık geçmiş kovaları yazılır; Docker isteği 4 sn (`CancelIoEx`), SafeCommand 6 sn (süreç öldürülür); hata veren kaynak bir sonraki aralıkta yeniden denenir; ilk hata audit'e yazılır.
- Graphify döngü taraması: **0 döngü** (§17).

## 4. Kullanılan Windows veri kaynakları
Ayrıntılı araştırma (izin, doğruluk, maliyet, uyumluluk, hata davranışı, lisans; seçilmeyen yöntemler ve nedenleri): **`docs/SYSTEM_DATA_SOURCES.md`**. Özet: PDH (İngilizce sayaç yolları → Türkçe Windows'ta çalışır), `GlobalMemoryStatusEx`/`GetPerformanceInfo`, SMBIOS, DXGI, NVML (yalnız System32), storage IOCTL (0 erişim hakkı), IP Helper, `NtQuerySystemInformation`, SCM (ENUMERATE), `GetExtended{Tcp,Udp}Table`, Docker Engine API (yerel boru, 4 sabit GET), WSL kaydı + SafeCommand. **WMI, PowerShell, ETW, çekirdek sürücüsü, yönetici yetkisi kullanılmadı.** Yeni üçüncü taraf Rust kodu yok (`windows` 0.62.2 zaten Tauri bağımlılığıydı; `windows-registry` mevcut).

## 5. Gerçek donanım envanteri (geliştirme makinesi, genelleştirilmiş)
S'nin bu bilgisayarda okuduğu envanter doğrulandı; public yayın için cihaza özgü ayrıntılar (model/BIOS sürümü, parça numaraları, bağdaştırıcı modelleri, kurulu yazılımlar) bilinçli olarak çıkarıldı (Phase 03R).

| Bileşen | Okunan (özet) | Kaynak |
|---|---|---|
| Bilgisayar | üretici, model, anakart, BIOS sürümü, Windows sürümü | SMBIOS, kayıt |
| CPU | AMD Ryzen 7 7735HS · 8 çekirdek / 16 iş parçacığı · 1 paket · temel frekans | kayıt, GetLogicalProcessorInformationEx |
| RAM | 16 GB · 2 × DDR5 SODIMM modül (kapasite, hız, üretici, parça no.) · yuva sayısı | SMBIOS tip 16/17 |
| GPU | NVIDIA GeForce RTX 4050 Laptop GPU (NVML eşleşti) + AMD tümleşik GPU | DXGI, NVML |
| Disk | 1 × NVMe SSD · model, boyut, birim, sıcaklık, NVMe kullanılan ömür ve yedek alan | IOCTL |
| Ağ | Wi-Fi (bağlı), Ethernet (bağlı değil) ve sanal bağdaştırıcılar | GetIfTable2 |
| Docker | Docker Engine çalışıyor · kapsayıcılar, imajlar, birimler listelendi | Docker API |
| WSL | 1 dağıtım (WSL 2, varsayılan) | kayıt + SafeCommand |

## 6. Desteklenen ve desteklenmeyen metrikler
| Desteklenen (AVAILABLE) | Desteklenmeyen / sınırlı (gösterim) |
|---|---|
| CPU toplam (utility) ve zaman tabanlı, 16 mantıksal işlemci, anlık frekans, çalışma süresi, işlem/iş parçacığı/tanıtıcı sayısı | **CPU sıcaklığı → UNSUPPORTED** (güvenli kaynak yok; asla 0 °C) |
| RAM kullanılan/kullanılabilir/commit/önbellek (bekleme+değiştirilmiş)/boş/çekirdek havuzları, modüller | — |
| GPU (her üretici): en yoğun motor kullanımı, motor türleri, ayrılmış/paylaşılan bellek kullanımı ve kapasitesi | AMD iGPU sıcaklık/güç/saat → UNSUPPORTED (üretici kaynağı yok) |
| NVIDIA: sıcaklık, sürücü yavaşlama eşiği, güç (W), çekirdek/bellek saati | NVIDIA kaynağı kullanıcı tarafından kapatılırsa → UNAVAILABLE (disabledByUser) |
| Disk: okuma/yazma B/s, etkin süre, ortalama gecikme, kapasite/boş/doluluk, NVMe sıcaklık/aşınma/yedek | SATA sağlığı → UNSUPPORTED; ağ sürücüleri sorgulanmaz → UNAVAILABLE |
| Ağ: bağdaştırıcı türü, bağlantı, bağlantı hızı, ↓/↑ hız, toplam bayt | Bağlı olmayan bağdaştırıcı hızı → UNAVAILABLE |
| Süreç: ad, PID, üst PID, başlangıç, CPU, özel WS, WS, commit, iş parçacığı, tanıtıcı, oturum, askıda; istek üzerine yol (redakte), yayıncı, sürüm, hesap | Korumalı süreçlerde ayrıntı → "sınırlı"; proje ilişkisi → **UNKNOWN** (Phase 04) |
| Servis: ad, görünen ad, durum, başlangıç türü, PID, tür, kategori | — |
| Port: TCP dinleyici / UDP uç nokta, adres, bağlanma sınıfı, sahibi PID + ad, bağlantı sayısı | Uzak adresler toplanmaz (bilinçli) |
| Docker: durum, sürüm, kapsayıcılar, port eşlemeleri, imajlar (boyut), birimler | Kapsayıcı kaynak kullanımı ve birim boyutu okunmuyor (DOCKER-01) |
| WSL: kullanılabilirlik, dağıtımlar, sürüm, varsayılan, çalışma durumu | Çalışma durumu yalnız görünüm açıkken; zaman aşımında "Bilinmiyor" |
| — | **Fan hızı, PSU yükü → UNSUPPORTED** (sürücü/yetki gerekir) |

Durum makinesi: ilk oran örneği **WARMING_UP**; 3 aralık + 2 sn yeni veri yoksa ön yüz **STALE** gösterir (son değer + işaret); telemetri kapalıyken tüm değerler silinir ("kapalı" durumu). Gerçek 0 ile veri yokluğu ayrı (birim testleriyle doğrulandı).

## 7. Ölçüm doğruluğu karşılaştırmaları (gerçek, son koşu)
Aynı tanım ve aynı zaman penceresi esas alındı; tolerans gerekçeleri `qa-system.mjs` içinde.

| Metrik | S | Referans | Tolerans | Sonuç |
|---|---|---|---|---|
| CPU zaman tabanlı (5 sn ort.) | %16,0 | OS tick sayaçları (`os.cpus()`, aynı pencere) %17,2 | ±7 puan | PASS |
| CPU "utility" (Görev Yöneticisi sayacı) | %19,4 | — (aynı pencerede zaman tabanlı %16,0) | bilgi | turbo frekansta beklenen fark |
| Kullanılabilir RAM | 3,9 GB | `Win32_OperatingSystem.FreePhysicalMemory` 3,95 GB | ±0,4 GB | PASS |
| Bellek modülü sayısı | 2 | `Win32_PhysicalMemory` 2 | eşit | PASS |
| GPU sıcaklığı | 54 °C | `nvidia-smi` 55 °C | ±3 °C | PASS |
| C: boş alan | 219 GB | `Get-PSDrive` 219,1 GB | ±1 GB | PASS |
| İşlem sayısı | 327 | `Get-Process` 329 | ±15 | PASS |
| Servis sayısı | 298 | `Get-Service` (sürücü hariç) 298 | ±%10 | PASS (birebir) |
| TCP dinleyici | 43 | `Get-NetTCPConnection -State Listen` 40 | ±5 | PASS |
| Logical işlemci | 16 çubuk | `NumberOfLogicalProcessors` 16 | eşit | PASS |
| WSL dağıtımları | docker-desktop | kayıt | eşit | PASS |
| Docker durumu | çalışıyor | `\\.\pipe\docker_engine` mevcut | eşdeğer | PASS |

Not: ilk denemede WMI'nın biçimlendirilmiş CPU sayacıyla yapılan karşılaştırma güvenilir çıkmadı (ilk sorgu bayat, PowerShell başlangıç yükü yalnız S'nin penceresine giriyor); yöntem "aynı tanım, aynı pencere" ile değiştirildi — bu bir test yöntemi düzeltmesidir, S'nin değerleri değiştirilmedi.

## 8. React entegrasyon kapsamı
System ekranının 7 görünümü React'te: Donanım (onaylı 3D sahne zorunlu adaptörle — geometri değişmedi; şematik etiket), İşlemler (sanallaştırılmış tablo, arama, uygulama filtresi, Tümü/Kullanıcı/Sistem, gruplama, CPU/bellek/… sıralama, ayrıntı paneli), Servisler, Ağ, Portlar, Docker, WSL. Ortak bileşenler: `<Val>` (durum dürüstlüğü), teknik ayrıntı tablosu (kaynak/durum/ölçüm/aralık/kalite), geçmiş grafiği (tek seri, metin mürekkebi, min–max bandı, eksik veride kırılan çizgi, üzerine gelince değer). Onaylı CSS sınıfları ve token'lar korundu; yeni stiller yalnız token'larla (`styles/system-live.css`). Signal Orange yalnız "canlı" noktası.

## 9. System ve Home canlı veri durumu
- **System:** canlı, "Canlı · bu bilgisayar" çipi; üst marka satırındaki genel "Demo verisi" çipi yalnız bu rotada gizlenir.
- **Home:** sistem satırı canlı (CPU, RAM, GPU, C: boş, sıcaklık dürüst, etkin uyarı sayısı, "Canlı" çipi); yalnız satırın kendi HTML'i güncellenir (3 sn). Projeler, görevler ve oda içerikleri "Demo verisi" olarak kaldı.
- **S Command:** CPU kullanımını göster (canlı değer alt başlıkta), RAM durumu, açık portlar, WSL, servisler, ağ; yalnız salt okunur gezinme.
- **System Atlas:** native'de üçüncü mod "Canlı": bilgisayar → donanım/ağ, servis → süreç, süreç → port, kapsayıcı → yayınlanan port, uygulama → süreçler; hepsi "gözlemlendi" kanıtlı. Demo haritası ayrı; proje ilişkileri **UNKNOWN (Phase 04)**.
- **S Island (prototip kapsül):** "Sistem uyarısı" senaryosu native'de paylaşılan telemetri durumundaki gerçek ilk etkin uyarıyı okur (yoksa "Etkin uyarı yok"). Ayrı always-on-top pencere oluşturulmadı.

## 10. Processes, Services ve Ports
Hepsi **READ_ONLY**. Sonlandırma/askıya alma/öncelik, servis başlat/durdur, port bağlantısı arayüzde ve IPC'de yok (QA, buton metinlerini ve ACL'yi denetliyor). Süreç kimliği PID + oluşturma zamanı: yanlış zamanla ayrıntı isteği **NOT_FOUND**. Komut satırı, ortam değişkenleri, süreç belleği toplanmaz. Port numarasından uygulama tahmini yapılmaz; LISTENING "internete açık" diye yorumlanmaz.

## 11. Docker ve WSL durumları
- Docker: notInstalled / notRunning / running / permissionDenied / disabled / error ayrı gösterilir. Bu makinede **running**. Kapalı/kurulu değil senaryoları kod yolunda ve birim testinde; makinede Docker durdurulmadı (yıkıcı test yapılmadı) → canlı kapalı-durum testi **NOT_RUN (bilinçli)**.
- WSL: available / notInstalled / disabled / error. Bu makinede available; "kurulu değil" yolu NOT_RUN (makinede WSL var).

## 12. History saklama politikası
| Katman | Çözünürlük | Süre | Yer |
|---|---|---|---|
| Ham örnekler | aboneliğe göre (1–5 sn) | 15 dk (≤ 900 örnek/seri) | yalnız bellek |
| Dakika kovaları | 1 dk | 24 sa | yalnız bellek |
| Kalıcı kovalar | 5 dk (avg/min/max/n) | 1 / **7** / 30 gün (ayar) | SQLite `metric_history` |

Seriler: cpu, mem, disk.read/write, net.rx/tx, gpu0–3 (+sıcaklık); en fazla 16. Yazım: en çok 5 dk'da bir küçük tek işlem; kapanışta açık kovalar birleştirilerek yazılır. Budama: saatlik, süre + satır üst sınırı (gün × 288 × 16). **Tahmini disk maliyeti:** 8 seri × 288/gün × 64 B ≈ 147 KB/gün → 7 gün ≈ 1 MB, 30 gün ≈ 4,4 MB (PB-16 ≤ 50 MB). Ölçülen: 5 dk'lık koşuda DB +4 120 bayt. Geçmiş kapatılabilir (yazım hemen durur), Ayarlar'dan silinebilir (audit'e yazılır). Kişisel içerik yazılmaz.

## 13. Uyarı kuralları (deterministik, LLM yok)
| Kural | Tetik | Temizlenme (histerezis) | Not |
|---|---|---|---|
| CPU yüksek | ≥ eşik (%90, ayarlanabilir 80/90/95) 60 sn | < eşik − 15, 30 sn | — |
| Bellek yüksek | ≥ eşik 30 sn | < eşik − 5, 30 sn | — |
| Disk dolu (her sabit birim) | ≥ eşik 10 sn | < eşik − 2, 60 sn | — |
| GPU sıcaklığı | ≥ sürücünün **yavaşlama eşiği − 5** 30 sn | < eşik − 10, 60 sn | yalnız sürücü eşik bildiriyorsa; uydurma sınır yok |
| Kaynak okunamıyor | CPU/RAM/ağ hata veya 3 aralık veri yok, 30 sn | 10 sn düzgün | bilgi |

Ortak: tek anlık değer uyarı üretmez; eksik veri ne tetikler ne temizler; temizlenen uyarı 10 dk içinde tekrar etmez. **İçgörüler** (kaynak analizi): en çok özel bellek kullanan 3 uygulama, 60 sn boyunca ≥ bir mantıksal işlemcinin %80'i kadar CPU kullanan süreçler, %85+ dolu birimler, çalışan kapsayıcı sayısı, kullanıcı oturumundaki yerel dinleyen portlar. Metin: "Yüksek kaynak kullanımı bir uygulamanın gereksiz olduğu anlamına gelmez; S hiçbir şeyi kapatmaz."

## 14. Güvenlik ve izin modeli
Ayrıntı `SECURITY_MODEL.md` §14. Özet: `asInvoker`; UAC yok; WMI/PowerShell/sürücü yok; SafeCommand tek varyant (System32'den sabit `wsl.exe` argümanları, zaman aşımı); 8 veri kaynağının hepsi READ_ONLY ve kapatılabilir; kapalı kaynağa hiç dokunulmaz (QA: talep 0); audit yalnız güvenlikle ilgili olaylar (≤ 500, ölçümler değil); yollar `%USERPROFILE%` ile redakte; NVML yalnız System32; diskler 0 erişim hakkıyla; Docker yalnız 4 sabit GET; dışarıya veri gönderimi yok. İzin Merkezi: Ayarlar › Sistem (kaynak, neden, mekanizma, erişim düzeyi, anahtar) + güvenlik günlüğü.

## 15. IPC komut envanteri
23 komut (13 Phase 02 + 10 Phase 03), tam tablo `IPC_CONTRACTS.md` §10. Yeni: `system_subscribe`, `system_unsubscribe`, `system_refresh`, `system_get_process`, `system_get_history`, `system_get_history_stats`, `system_get_status`, `security_list_sources`, `security_list_audit` (READ_ONLY) ve `system_clear_history` (LOW_RISK, yalnız S'nin verisi, onaylı). Her birinin risk etiketi, Rust doğrulaması ve negatif testi var; capability ↔ risk etiketi eşleşmesini bir Rust testi denetliyor.

## 16. Test sonuçları
| Paket | Tür | Sonuç |
|---|---|---|
| `cargo test --workspace` | Rust birim + **gerçek donanım** (süreç listesi, servisler, gerçek port dinleyicisi, örnekleyici akışı, kapanış) | **78/78** (s-core 13, s-persistence 10, s-security 5, s-system 29, s-desktop 21) + 1 `--ignored` prob |
| `node --test tests/unit/` | Ön yüz birim (format, durumlar, gerçek sıfır, eski veri, süreç filtre/sıralama/grup, PID kimliği, çerçeve birleştirme, kapalı telemetri) | **9/9** |
| `tests/qa-system.mjs` | **Native**, release S.exe, gerçek donanım + Windows karşılaştırmaları, IPC negatif, React yaşam döngüsü, ayarlar, küçültme, geçmiş, dil | **79/79** (+1 bilgi) |
| `tests/qa-native.mjs` | Native Phase 02 regresyonu (3 beklenti Phase 03'e güncellendi: şema v2, system native, yeni tablolar) | **108/108** + 3 MANUAL |
| Tarayıcı regresyonu (üretim ön yüzü, headless Edge — native değil) | 01B.1 / 01B.2 / 01B.3 / senaryolar | **142/142**, **173/173**, **200/201**, **41/41** |
| Gerçek donanım probu | `cargo test -p s-system probe -- --ignored --nocapture` | 12 konunun hepsi gerçek veri |

- 01B.3'teki 1 hata **QA-FLAKY-03**: "ay takvimi boş/eksik gün" kontrolü ayın 1. gününde başarısız (takvimde yalnız bugün var). Timeline koduna dokunulmadı; test tarihe bağlı.
- Mock / fixture / gerçek ayrımı: Rust sağlık/geçmiş/Docker ayrıştırma testleri sentetik veri; collector testleri ve native QA gerçek makine; tarayıcı paketleri prototip demo verisi.
- **Bu fazda bulunan ve düzeltilen gerçek kusurlar:**
  1. **(önceden var olan)** Projeler ve Proje Ayrıntıları `#view` dinleyicilerini kaldırmıyordu → Projeler'den sonra System aramasına yazmak Projeler'i yeniden çiziyordu; sızan `data-go` işleyicisi Atlas bağlantılarını yanlış yönlendirebiliyordu. `AbortController` ile düzeltildi.
  2. Telemetri kapatılıp açılınca ön yüzün "kapalı" durumu hiç temizlenmiyordu (abone yokken çerçeve gelmez) → tercihten türetildi.
  3. Örnekleyici yeni planlanan zamanı bekleme süresine katmıyordu (5 sn uyku) → birim testi yakaladı, düzeltildi.
  4. Atlas `#/atlas/live` ilk montajda rotayı okumuyordu.
  5. Canlı değerli 3D etiketleri genişleyip çakışıyordu → değer ikinci satıra alındı.
  6. Home satırında "C: boş C:" tekrarı.
  7. Graphify'ın raporladığı 8 modül döngüsü (`pub use` + `crate::` grafik artefaktı) → yeniden dışa aktarımlar kaldırıldı, 0 döngü.

## 17. Gerçek performans ölçümleri
Tam tablo `PERFORMANCE_BUDGET.md` §8. Özet (release, gerçek WebView2, RTX 4050):

| Senaryo | Ağaç CPU | Ağaç özel bellek | Hedef | Durum |
|---|---|---|---|---|
| Home, canlı telemetri (120 sn) | **%0,082** | **113,7 MB** (S.exe 12,1 + WebView2 101,6) | < %1 · 150–200 MB | PASS |
| System Donanım, 3D + 1 sn (60 sn) | %0,204 | 159 MB | PB-13 < %2 | PASS |
| İşlemler (60 sn) | %0,242 | 156 MB | < %2 | PASS |
| Abone yok + geçmiş tabanı | %0,035 | 135 MB | < %0,5 | PASS |
| Geçmiş/uyarı kapalı | %0,011 | 135 MB | — | — |
| Küçültülmüş | %0,082, **0 kare** | 182 MB | < %0,5, 0 render | PASS |
| Tepside (WebView yok) | **%0,000** | S.exe pWS 23,1 · **commit 26,2 MB** | < %0,5 · ≤ 40 MB | PASS |
| Home 5 dk uzun koşu | %0,096 | 169 MB; commit −0,1 MB; DB +4 KB | büyüme yok | PASS |
| 10 montaj döngüsü | — | heap 10,6→9,5 MB, DOM 472→472, canvas 0, tanıtıcı 447→446 | sızıntı yok | PASS |
| Sıcak açılış (ilk ekran, 6 koşu) | — | medyan **845 ms** (Phase 02: 783–805) | anlamlı regresyon yok | ~+40–60 ms, önceki 749–1157 aralığında |
| 3D boşta 60 sn | **0 kare** | — | gizli/boşta 0 render | PASS |

- **Tepsi RAM yorumu:** Phase 02'deki 3,7–4,6 MB yalnız çalışma kümesiydi (Windows'un kırptığı). Gerçek özel bellek (commit) Phase 03'te 26,2 MB; hedef yine karşılanıyor.
- Bellek değerleri pencere geçişlerine bağlı dalgalanıyor (WebView2 önbellekleri); 3D sonrası 160–180 MB aralığı Phase 02'deki 142–163 MB ile benzer.
- **Telemetri doğruluğu performans için düşürülmedi.** NVML yalnız GPU ayrıntısı açıkken (hibrit dizüstüde ayrık GPU'yu uyandırabilir; güç etkisi NOT_RUN).
- EXE: **9 271 296 bayt (8,84 MiB)**, Phase 02'den +1,06 MiB (s-system/s-security + windows özellikleri). Ana JS 90,5 → 106,4 kB gzip; System parçası 80,5 kB gzip (React dahil, tembel).

## 18. Graphify analizi ve maliyeti
- `graphify update .` (deterministik AST, **LLM yok**) dört kez; son grafik **3109 düğüm / 7617 kenar**; `graphify cycles` → **0 döngü** (8 artefakt döngü giderildi, §16). Yeni crate'ler, React System modülü ve IPC sınırı grafiğe girdi.
- `.graphifyignore` değişmedi (design/experience, raporlar, `tests/out`, ekran görüntüleri, DB'ler, build çıktıları dışarıda).
- **Semantik belge çıkarımı çalıştırılmadı** (Phase 02'den bekleyen ~50–70 bin token + Phase 03 mimari belgeleri: ARCHITECTURE, SECURITY_MODEL, IPC_CONTRACTS, MODULE_CATALOG, ADR-0013, SYSTEM_DATA_SOURCES). Kullanıcı izniyle tek incremental koşu önerilir.
- **Phase 03 token maliyeti: 0.**

## 19. Açık QA maddeleri
`QA_OPEN_ITEMS.md` › Phase 03. Değişmeyen/korunan: A11Y-01/03/05/06/08, PERF-07/08/09, PERF-10 (tepsiden açılma), PERF-11 (soğuk başlangıç), VIS-02 (açık tema manuel onay), WIN-01/02/03, QA-FLAKY-02. Yeni: QA-FLAKY-03, HW-01 (CPU sıcaklığı/fan/PSU yok — bilinçli), HW-02 (NVML güç etkisi NOT_RUN), DOCKER-01, A11Y-10 (canlı ekran ekran okuyucu NOT_RUN). Kapandı: BUG-P03-1, BUG-P03-2.

## 20. Görsel regresyon
- Native ekran görüntüleri **1920×1080 pencerede** (WebView istemcisi 1904×1071, dikey kaydırma çubuğu nedeniyle) iki temada ve iki dilde: `apps/desktop/tests/out/phase03/` (git dışında) — `sys-hw-{dark-tr,light-tr,dark-en}`, `sys-hw-gpu`, `sys-proc-{dark,light}`, `sys-docker`, `sys-ports`, `home`, `settings-system`, `atlas-live`.
- İncelendi: başlık tipografisi, ray, 3D stüdyo sahnesi (iki temada koyu), cam araç çubuğu, veri sayfası, parça şeridi, Dock entegrasyonu onaylı System ekranıyla aynı düzende. Kamera, parçalara ayırma, etiketler, 2D liste ve klavye kontrolleri korunuyor (aynı runtime).
- **Prototiple piksel farkı ölçülmedi:** canlı veri, metin uzunlukları ve durumlar bilinçli olarak farklı; karşılaştırma görsel inceleme ile yapıldı. Bilinen: bazı 3D etiket çapaları bu kamera açısında yakın (Ekran kartı / Ağ bağdaştırıcıları, İşlemci / Anakart) — sahne geometrisinden; 2D liste ve parça şeridi alternatifleri var.
- Büyük görsel değişiklik yapılmadı; kullanıcı onayı gerektiren yeni tasarım yok.

## 21. EXE konumu ve boyutu
`C:\Proje\S\target\release\S.exe` — 9 271 296 bayt. İlk açılışta mevcut v1 veri tabanı `s.v1.bak` olarak yedeklenip v2'ye yükseltilir (veri kaybı yok; birim testi).

## 22. Kullanıcı manuel QA listesi
1. S'yi açın → **System**: değerlerin canlı aktığını, "Canlı · bu bilgisayar" çipini, CPU sıcaklığının "Desteklenmiyor" yazdığını görün. **Görev Yöneticisi** ile CPU, bellek, GPU ve disk değerlerini yan yana karşılaştırın.
2. Parçaları seçin (3D ve 2D liste); Parçalara ayır, Etiketler, yakınlaştırma, klavye.
3. İşlemler: arama, sıralama, gruplama, bir sürecin ayrıntısı; sonlandırma düğmesi olmadığını doğrulayın.
4. Servisler, Ağ, Portlar, Docker (Docker Desktop'ı kendiniz kapatıp "çalışmıyor" durumunu görün — S başlatmaz), WSL.
5. Ayarlar › Sistem: bir kaynağı kapatın → ilgili görünümde "kapalı" durumu; İzin Merkezi ve güvenlik günlüğü; geçmişi temizle (onay).
6. Pencereyi küçültüp geri açın; tepsiye gönderip Görev Yöneticisi'nde S.exe'nin boşta olduğunu görün.
7. Home sistem satırı, S Command'da "cpu", Atlas › Canlı.
8. **Açık tema** ve İngilizce görsel kontrol (VIS-02).
9. Ekran okuyucu (A11Y-01/A11Y-10) — isteğe bağlı.

## 23. Git durumu
Son commit `a5633c7` (Phase 02 kapanışı). **Phase 03 değişiklikleri commit edilmedi** (onay gerekiyor):
- Yeni: `crates/s-security/`, `crates/s-system/`, `crates/s-core/src/metric.rs`, `apps/desktop/src-tauri/src/system_cmd.rs`, `apps/desktop/src/system/`, `apps/desktop/src/screens/system/`, `apps/desktop/src/core/i18n-sys.ts`, `apps/desktop/src/styles/system-live.css`, `apps/desktop/tests/{qa-system,perf-system,shots-system}.mjs`, `apps/desktop/tests/unit/`, `docs/adr/0013-…`, `docs/SYSTEM_DATA_SOURCES.md`, `docs/reports/PHASE_03_{PROGRESS,REPORT}.md`
- Taşınan: `screens/system.ts` → `screens/systemDemo.ts` (tarayıcı prototipi)
- Değişen: workspace `Cargo.toml`/`Cargo.lock`, s-core prefs, s-persistence (v2), Tauri kabuğu (lib, state, lifecycle, commands, build.rs, capability), ön yüz (main, home, command, island, atlas, settings, store, projects, project, i18n-native), `package.json`/`pnpm-lock.yaml` (React), `tsconfig.json`, `bindings.ts` (üretildi), qa-native beklentileri, belgeler (CLAUDE.md, ARCHITECTURE, MODULE_CATALOG, SECURITY_MODEL, IPC_CONTRACTS, PERFORMANCE_BUDGET, QA_OPEN_ITEMS, ROADMAP, ADR dizini)
- Git dışında: `target/`, `node_modules/`, `dist/`, `apps/desktop/tests/out/` (ekran görüntüleri, JSON sonuçlar, DB yedekleri). Push yok.

## 24. Kapsam sapmaları (gerekçeli)
- **ROADMAP 03d süreç sonlandırma ve batarya/güç modu yapılmadı** — talimat bu fazı salt okunur tanımladı.
- **`s-process` crate'i oluşturulmadı** — salt okunur okuyucular `s-system`'de (ADR-0013, önerildi).
- **Docker kapsayıcı istatistikleri ve birim boyutları** okunmuyor (kapsayıcı başına yavaş istek).
- **Tanı kancaları** (`__sqa`, `__s3d`) hâlâ üretim derlemesinde.
- **Vitest/Playwright** eklenmedi: ön yüz birim testleri Node yerleşik koşucusuyla (bağımlılıksız), React yaşam döngüsü gerçek uygulamada native QA ile.

## 25. Bellek ve çalışma ortamı
Başlangıçta 6,3 GB boş (15,6 GB). Derlemeler `CARGO_BUILD_JOBS=4`, sırayla; en düşük gözlenen boş bellek 3,4 GB. Testler sırayla; her test kendi S/WebView2/Vite süreçlerini kapattı (kalan süreç yok). Kullanıcı uygulamalarına ve Windows ayarlarına dokunulmadı. Not: iki tanı betiği (yedeksiz) kullanıcının gerçek DB'siyle açıldı; bu, gerçek uygulamanın da yapacağı v1 → v2 yükseltmesini ve `s.v1.bak` yedeğini oluşturmuş olabilir (veri korunur).

## 26. Phase 04 için önerilen kapsam (Projects Engine)
- Proje keşfi (izinli kökler, kullanıcı tetiklemeli tarama, `ScopedPath`), teknoloji tespiti, git okuma.
- **Süreç → proje** ve **port → proje** ilişkileri (Phase 03'ün UNKNOWN alanları): çalışma dizini/yol eşlemesi yalnız doğrulanabildiğinde.
- `s-process` ayrımı + onaylı süreç sonlandırma (ADR-0006: plan → onay jetonu → execute, korumalı liste) — kullanıcı isterse.
- Graphify semantik belge koşusu (onayla), QA-FLAKY-02/03 test düzeltmeleri, tanı kancalarını test derlemesine alma, PERF-10/11 ölçümleri.

---

**S — PHASE 03 READY FOR REVIEW**
