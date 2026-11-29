# S — Risk Kaydı

Olasılık (O) / Etki (E): D=Düşük, O=Orta, Y=Yüksek. Durum: Açık · İzleniyor · Azaltıldı · Kapandı.

| ID | Risk | O | E | Azaltma | Sahip faz | Durum |
|---|---|---|---|---|---|---|
| R-01 | Smart App Control yerel derlenen ikilileri engelliyordu (cargo build script'leri, `os error 4551`) | — | Y | Kullanıcı SAC'ı kapattı (Phase 00A'da salt okunur doğrulandı: `VerifiedAndReputablePolicyState = 0`). S geliştirme süreci ayarı değiştirmedi. Yeni bir geliştirme makinesinde tekrar oluşabilir: ENVIRONMENT §4 | 00 | **Kapandı** (2026-11-29) |
| R-02 | WebView2 bellek tabanı PB-05 (150–200 MB) hedefini zorlar | O | O | Smoke tabanı 75,8 MB özel bellek (PERFORMANCE_BUDGET §6), ürün kabuğu için ~75–125 MB pay kalıyor. Arka planda WebView yok etme; lazy modüller; her fazda ölçüm | 02 | İzleniyor |
| R-03 | CPU sıcaklığı yönetici olmadan okunamıyor (P00-probe: Access denied) | Y (doğrulandı) | D | `Unavailable(REQUIRES_ADMIN)`; NVIDIA GPU sıcaklığı NVML ile; kernel sürücüsü yüklenmez | 03 | Kabul edildi |
| R-04 | AMD GPU ayrıntılı telemetri (ADLX) karmaşık | O | D | PDH GPU Engine evrensel kullanım; AMD sıcaklık kapsam dışı | 03 | Kabul edildi |
| R-05 | Claude/Codex CLI yerel log biçimleri resmi API değil, değişebilir | Y | O | Toleranslı ayrıştırıcı, sürüm tespiti, başarısızlıkta `Unknown`; asla tahmin yok | 07 | Açık |
| R-06 | Abonelik limitleri ve tüketici uygulama kullanımı (ChatGPT, Claude.ai) okunamaz | Y | D | Ürün dürüstçe `UNAVAILABLE` gösterir (P1) | 07 | Kabul edildi |
| R-07 | Global kısayol çakışmaları. Aday `Alt+Space`: Windows sistem menüsü, PowerToys Run, ChatGPT masaüstü (bu makinede çalışıyor), IME, oyunlar | O | O | `RegisterHotKey` sonuç kontrolü, çakışma UI'ı, kullanıcı yeniden ataması, ilk kurulumda gerçek tetiklenme testi (kanca tabanlı çakışmalar `RegisterHotKey` ile görünmez). P00A: `Alt+Space` boş, `Ctrl+Alt+Space` meşgul | 13 | Açık |
| R-08 | Tam ekran algılama yanlış pozitif/negatif | O | D | `SHQueryUserNotificationState` + geometri kontrolü; manuel geçersiz kılma | 13 | Açık |
| R-09 | Pencere geri yükleme: yükseltilmiş süreçler (UIPI), UWP/çoklu süreçli uygulamalar | Y | O | `Unavailable` raporu; en iyi çaba; kullanıcıya hangi pencerelerin taşınamadığını göster | 05 | Açık |
| R-10 | Yanlış temizlik önerisiyle veri kaybı | D | Y | Yeniden üretilebilirlik sınıflandırması, Geri Dönüşüm Kutusu, plan hash, TOCTOU kontrolü, korumalı konumlar | 06 | Açık |
| R-11 | Junction/symlink döngüleri ve kapsam kaçışı | O | Y | Reparse point varsayılan izlenmez; proptest; dosya kimliği kontrolü | 02/06 | Açık |
| R-12 | Prompt injection ile araç kötüye kullanımı | O | Y | Tipli araçlar, onay, güvenilmeyen içerik sonrası ağ araçları kısıtı | 11 | Açık |
| R-13 | Tauri E2E test altyapısı (tauri-driver) Windows'ta kırılgan | O | O | Mock IPC + Playwright ile UI kapsamı; E2E yalnız kritik akışlar | 02 | Açık |
| R-14 | 3D sahnelerin performans/bellek maliyeti | O | O | Lazy, demand frameloop, görünmezken unmount, düşük donanım alternatifi | 12 | Açık |
| R-15 | Kapsam genişliği (13 modül) — teslim süresi uzaması | Y | O | Küçük doğrulanabilir alt fazlar; "Must" önceliği önce; her faz kullanıcı onaylı | Tümü | İzleniyor |
| R-16 | Bağımlılık tedarik zinciri (npm/crates) | O | Y | Kilit dosyaları, `cargo deny`, `pnpm audit`, minimal bağımlılık politikası | 02+ | Açık |
| R-17 | Knowledge indekslemenin disk/CPU yükü | O | O | Kaynak bütçesi, duraklatma, pil/oyun modunda durma, artımlı indeks | 08 | Açık |
| R-18 | Türkçe metin uzunluğu ve büyük/küçük harf hataları (`İ/ı`) | O | D | `tr-TR` locale fonksiyonları, sözde-yerelleştirme testleri | 01/02 | Açık |
| R-19 | Graphify sürüm değişikliklerinde CLI/şema farkları | O | D | Sürüm `docs/ENVIRONMENT.md`'de sabitlenir; güncelleme bilinçli yapılır | Tümü | İzleniyor |
| R-20 | Git kullanıcı kimliği ayarlı değil (commit atılamaz) | Y (doğrulandı) | D | Kullanıcının vereceği ad/e-posta ile **yalnızca bu depo** kapsamında `git config user.name/email` (global ayar değiştirilmez) | 00 | Açık — kullanıcı bilgisi bekleniyor |
| R-21 | Docker Engine çalışmıyorken Docker özellikleri | Y | D | `Unavailable(SERVICE_NOT_RUNNING)`; S Docker'ı kendisi başlatmaz | 03 | Kabul edildi |
| R-22 | UTF-8 BOM'lu JSON/TOML dosyaları (PowerShell 5.1 `Set-Content -Encoding utf8`; dosya yeniden yazılsa bile BOM korunabiliyor) Tauri derlemesini kırıyor (`expected value at line 1 column 1`) | O (gerçekleşti) | D | Phase 00A'da 4 dosyadan BOM kaldırıldı. Phase 02 CI'ına BOM kontrolü eklenecek; CLAUDE.md kuralı | 02 | Azaltıldı |
| R-23 | Makineye özel mutlak yollar (Graphify hook komutları) depoya girer | O | D | Hook'lar gitignore'lu `.claude/settings.local.json` içinde; `graphify claude install` yeniden çalıştırılırsa `settings.json`'a tekrar yazabilir → kontrol edilmeli | 00 | Azaltıldı |

## Teknik belirsizlikler (spike gerektirir)

| ID | Soru | Spike fazı |
|---|---|---|
| U-01 | `tauri-specta` sürümü Tauri 2'nin güncel sürümüyle uyumlu mu ve Channel tiplerini üretiyor mu? | 02 |
| U-02 | Mica/Acrylic pencere efektlerinin performans maliyeti | 02 |
| U-03 | Command palette penceresini ısıtılmış tutmanın bellek maliyeti | 13 (ölçüm 02) |
| U-04 | Treemap/sunburst için kütüphane mi (d3-hierarchy + canvas) özel çizim mi? | 06 |
| U-05 | Yerel embedding modeli (boyut/hız/Türkçe kalitesi) | 08 |
| U-06 | Knowledge grafiği için 2D render (canvas/WebGL) seçimi | 08 |
