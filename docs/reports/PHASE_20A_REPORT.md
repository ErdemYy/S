# Phase 20A — Comprehensive Completion & Real Environment QA — Rapor

**Durum: PARTIAL — kullanıcı kararıyla durduruldu (2026-12-08).** Faz tamamlanmadı ve kabul edilmedi. Yeni geliştirme fazına geçilecek; aşağıdaki açık işler sonra ele alınacak. Commit, push, etiket ve release yapılmadı.

## 1. Sayılar
| | Adet |
|---|---|
| Başlangıçta açık | 167 |
| Çalışırken bulunan yeni hata | 19 |
| Düzeltildi ve doğrulandı | 32 (14 eski madde + 18 yeni hata) |
| Gerekçesiyle desteklenmiyor | 19 |
| **Açık kalan** | **135** |

| Grup | Adet |
|---|---|
| A. Kod yazıldı, son derlemede native koşu bekliyor | 27 |
| B. Performans ve bellek | 15 |
| C. Phase 17 uzaktan erişim | 5 |
| D. Bu bilgisayarda yapılabilecek gerçek ortam kontrolleri | 28 |
| E. Görsel ve erişilebilirlik | 20 |
| F. Ses: senin konuşman veya dinlemen gerekir | 8 |
| G. Senin onayın, kararın veya görsel kabulün gerekir | 20 |
| H. Eksik donanım, yazılım veya dış koşul | 12 |

## 2. Yeni faza geçmeden bilinmesi gerekenler
0. **Güncelleme (2026-12-08):** 1. maddedeki kilit Phase 21 başında geri getirildi; normal çalıştırmada uzaktan erişim hiçbir yoldan açılamaz. Phase 17–20A yerel bir **checkpoint commit** olarak kaydedildi; bu bir kabul veya faz kapanışı değildir.
1. **Uzaktan erişim kilidi kaldırıldı.** qa-remote 125/125 sonucu kilit kaldırılmadan önceki sürümde alındı ve sonra kod değişti (REM-09). Erişim varsayılan kapalıdır; REM-07…09 bitene kadar açılmamalıdır. Phase 17 kapanmadı.
2. **Grup A'daki 27 madde ürün kodunda ama son derlemede native QA'dan geçmedi.** Güvenlik ve izin yollarına dokunanlar öncelikli: SEC-03, SEC-05, SEC-06, VOI-09, WC-12.
3. **Bellek ölçülmedi.** 150–200 MB boşta bütçesi için güncel sonuç yok (UNI-09).
4. **Phase 17–20A'nın tamamı commit edilmemiş tek çalışma ağacında.** Yeni faz aynı dosyaların üzerine yazılırsa ayırmak zorlaşır. Phase 19 da hâlâ kabul bekliyor.

## 3. Tamamlanan işler
- **Uzaktan erişim:** `qa-remote.mjs` yazıldı; bulunan 14 hata düzeltildi (20A-01…14). Ayrıntı: `PHASE_17_REPORT.md`.
- **Ses:** konuşurken geçici metin, kopmada süren indirme, Windows'un ses kısması, isteğe bağlı OpenAI ile tanıma (varsayılan kapalı, ayrı onaylı), son tanımada tüm kaydın kullanılması.
- **Asistan:** belirsiz soruya kısa yanıt, GPU bilgisi, onaylı otomasyon taslağı, sözcükle söylenen yüzde ("yüzde otuz beş").
- **Windows ve diğer:** klasik Bluetooth bağlantı durumu, ağ tetikleyicileri, tam ekranda mikrofon göstergesi, hafızada "hepsini içeren" arama, GPU Atlas bağlantısı.
- **Ekran gezisinde bulunup düzeltilen:** küçük pencerede Dock altında kalan Asistan girişi, üst üste binen 3B etiketler, Docker boş durumu, artık doğru olmayan faz/demo metinleri, yüksek karşıtlıkta görünmeyen depolama çubuğu. Bu düzeltmeler gerçek uygulamada yeniden denenmedi.
- **Rehberler:** `docs/guides/VOICE_SETUP_TR.md`, `docs/guides/AI_TASKS_TR.md`.

## 4. Doğrulama
| Kontrol | Sonuç | Hangi kod |
|---|---|---|
| TypeScript, ön yüz birim testleri | temiz, 64/64 | son kod |
| s-assistant testleri; s-assistant ve s-voice clippy | 35/35, temiz | son kod |
| s-voice testleri | geçti | son ses kodu |
| s-desktop testleri | 59 geçti | son ön yüz ve Asistan düzeltmelerinden önce |
| qa-walkthrough | 10/11; tek bulgu Windows'un Türkçe adlarıydı, kural düzeltildi | 09:53 derlemesi |
| qa-voice-real, Whisper base / small | 13/13 · 11/11 | eski kopya · 09:53 S.exe + yeni ses yardımcısı |
| qa-voice | 82/82 | 2026-12-07 23:43 derlemesi |
| qa-remote | 125/125 | 2026-12-07, kilit kaldırılmadan önce |
| `cargo test --workspace`, workspace clippy, cargo deny, pnpm audit, CodeQL | **NOT_RUN** | son kod |
| Diğer native paketler (qa-native, -assistant, -unified, -windows-control …) | **NOT_RUN** | Phase 20A kodu |
| Performans ölçümleri | **NOT_RUN** | — |

**Gerçek konuşma tanıma (gerçek model, Windows'un Türkçe sesi; mikrofon değil):**

| | Whisper base | Whisper small |
|---|---|---|
| Kısa komutlarda yanlış sözcük | 12/17 | 4/17 |
| 27,6 sn metinde yanlış sözcük | 5/55 | 1/55 |
| Kısa komutta tanıma süresi | 204–342 ms | 820–1187 ms |
| 27,6 sn metinde tanıma süresi | — | 17,2 sn |
| Model yükleme | 1367 ms | 2276 ms |
| Yardımcı süreç belleği (private working set) | 318,7 MB | 721,5 MB |

İki ölçüm aynı ses yardımcısıyla yapılmadı; farkın bir kısmı son tanımanın tüm kaydı kullanmasından gelebilir. Rehber small modeli öneriyor. "Hey S" sentetik Türkçe sesle 0/4 algılandı; bas-konuş kullanılmalı. İngilizce cümleler ve insan sesi denenmedi.

## 5. Açık işler
Tam kayıt: `docs/reviews/COMPREHENSIVE_OPEN_ITEMS_TRACKER.md`. Durum kaynağı: `docs/reviews/open-items.tsv`.

### A. Kod yazıldı, son derlemede native koşu bekliyor (27)
İlk iş bu olmalı: kod ürünün içinde ama gerçek uygulamada doğrulanmadı.

| Madde | Konu | Durum | Gerekenler |
|---|---|---|---|
| SEC-03 | `unsafe` blokların tam denetimi | IN PROGRESS | unsafe blok denetimi ve düzeltmeler · cargo test, clippy |
| SEC-05 | `freezePrototype` | IN PROGRESS | freezePrototype denemesi · three.js uyumluluğu, native QA |
| SEC-06 | `window.__sqa` / `__s3d` tanı kancaları üretimde | IN PROGRESS | Tanı kancalarını test moduna al · Birim + native QA |
| AS-07 | Storage / Automation / Timeline ekranlarından doğrudan "Asistana sor" | IN PROGRESS | Eksik "Asistana sor" girişleri · Birim + native |
| AS-08 | GPU / VRAM bilgisi (Ollama donanım notu) | IN PROGRESS | s-system GPU verisi bağlanabilir · Birim · Gerçek GPU (mevcut) |
| WC-07 | Bluetooth aygıtlarının bağlantı durumu ve pil seviyesi | IN PROGRESS | Bağlantı durumu için resmî API · Birim + gerçek okuma · Bluetooth aygıtı |
| WC-09 | Ağ değişikliği otomasyon tetikleyicisi | IN PROGRESS | Ağ değişikliği olay kaynağı ve tetikleyici · Birim + qa-automation · Ağ kesilmez |
| WC-12 | Asistan uygulama/pencere ad eşleştirmesi | IN PROGRESS | Birden çok eşleşmede soru · qa-assistant |
| VOI-06 | Belirsiz proje/uygulama adlarının sorulması | IN PROGRESS | Belirsizlikte soru · qa-assistant |
| VOI-09 | Bulut STT/TTS (Phase 11 Credential Manager, ayrı ses gönderim izni) | IN PROGRESS | Resmî API uyarlayıcısı · Sentetik sunucu · Ücretli hesap, onay gerekir |
| VOI-12 | Island bastırıldığında (tam ekran) mikrofon göstergesi | IN PROGRESS | Tam ekranda gösterge · qa-desktop-island · Tam ekran test penceresi |
| PI-06 | Arama sözcüklerden herhangi biriyle eşleşir (sıralı); "tüm sözcükler" kipi yok | IN PROGRESS | "Tüm sözcükler" kipi · Birim + qa-personal-intelligence |
| UNI-03 | "Performans › Azaltılmış" ayarı native'de gerçek arka uca bağlı değil | IN PROGRESS | Azaltılmış kipin bağlanması · Birim + native |
| ATL-06 | Hardware Lab GPU parçasından Atlas'a doğrudan bağlantı | IN PROGRESS | GPU düğüm bağlantısı · qa-atlas-spatial |
| UX-02 | Atlas yoğun sektör etiketleri | IN PROGRESS | Etiket çakışma kontrolü · Atlas etiket örtüşmesi |
| UX-03 | Asistanın kapsamı | IN PROGRESS | Phase 11 ile aşılmış olabilir, kod denetimi · qa-assistant |
| UX-04 | Native tercihler | IN PROGRESS | Phase 13 ile aşılmış olabilir, kod denetimi · qa-desktop-island |
| PRJ-07 | Storage ve AI Center proje adaptörü | IN PROGRESS | Phase 06/07/12 ile aşılmış olabilir, kod denetimi |
| STO-07 | `app_get_capabilities` sağlayıcı modları | IN PROGRESS | Gerçek sağlayıcı kipleri · Birim + qa-native |
| AI-09 | S Island | IN PROGRESS | Phase 13 ile aşılmış olabilir, kod denetimi · qa-desktop-island |
| KN-12 | `app_get_capabilities` bilgi sağlayıcısı hâlâ "fixture" | IN PROGRESS | Gerçek sağlayıcı kipleri · Birim + qa-native |
| KN-13 | Asistan (Phase 11) geri getirme kullanımı | IN PROGRESS | Phase 11 ile aşılmış olabilir, kod denetimi · qa-assistant |
| AU-06 | Assistant uyarlayıcısı | IN PROGRESS | Phase 11 ile aşılmış olabilir, kod denetimi · qa-assistant |
| AU-07 | Timeline kalıcı geçmişi | IN PROGRESS | Phase 10 ile aşılmış olabilir, kod denetimi · qa-timeline-focus |
| TF-07 | Island / Home / Command'ın native Focus ile birlikte davranışı | IN PROGRESS | Phase 13 ile aşılmış olabilir, kod denetimi · qa-desktop-island |
| ORC-05 | Claude `--permission-prompts none` / `--restricted` davranışı gerçek CLI sürümünde | IN PROGRESS | CLI sürüm ve seçenek denetimi · Gerçek CLI, görev için onay |
| 20A-16 | Ses: 30 saniyeden uzun konuşmanın sonu Whisper tarafından sessizce kesilirdi | IN PROGRESS | Ses: 30 saniyeden uzun konuşmanın sonu Whisper tarafından sessizce kesilirdi · qa-voice-real · İzole fikstür |

### B. Performans ve bellek (15)
Ölçüm betiği `perf-tree.mjs` hazır, hiç koşulmadı.

| Madde | Konu | Durum | Gerekenler |
|---|---|---|---|
| UNI-09 | Bellek: PB-05 (boşta RAM 150–200 MB) resmî yöntemle (taze başlatma, 5 dk) yeniden ölçülmedi | OPEN | Bellek optimizasyonu · PB-05 resmî yöntemi · Gerçek S.exe |
| AI-11 | AI Center bellek kullanımı | OPEN | Bellek optimizasyonu · Standart ölçüm · Gerçek GPU (mevcut) |
| ATL-07 | 12 oda geçişinden sonra özel bellek 170 → ~300 MB, sonra ~200 MB'a iniyor | OPEN | Sahne geçişi bellek düzeltmesi · Standart ölçüm · Gerçek GPU (mevcut) |
| ISL-10 | Tepsideyken Island açıksa WebView2 tarayıcısı yaşar (≈ 147 MB, 7 süreç) | OPEN | Tepside WebView maliyeti · Standart ölçüm |
| PERF-01 | Gerçek GPU'da kare süresi ve bellek ölçümü | OPEN | Gerçek GPU kare süresi · Gerçek GPU (mevcut) |
| PERF-02 | Gerçek sekme arka plana alındığında render'ın durması | OPEN | Gerçek pencere küçültme · Gerçek pencere |
| PERF-03 | Gerçek GPU: donanım ve ofis sahneleri | OPEN | Gerçek GPU ölçümü · Gerçek GPU (mevcut) |
| PERF-04 | Ofis çizim çağrısı sayısı | OPEN | Gerekirse instancing · Gerçek GPU ölçümü · Gerçek GPU (mevcut) |
| PERF-05 | 3D ekrandan çıkış gecikmesi | OPEN | Gerçek GPU'da çıkış gecikmesi · Gerçek GPU (mevcut) |
| PERF-06 | Focus zamanlayıcısının gerçek pencere küçültmede doğruluğu | OPEN | Gerçek küçültme · Gerçek pencere, uyku ayrı onay |
| PERF-07 | Otomasyon tuvali büyük akışlarda | OPEN | Gerekirse optimizasyon · 100+ düğüm ölçümü |
| PERF-08 | Settings › Performans tercihlerinin gerçek GPU etkisi | OPEN | Gerçek GPU etkisi · Gerçek GPU (mevcut) |
| STO-08 | Tarama sırasında tepe RAM | OPEN | Tarama tepe RAM · Gerçek disk |
| KN-04 | Büyük gerçek kökler (≥ 20 000 belge, çok sayıda PDF/Office) | OPEN | 20 000 belge ölçümü · Sentetik |
| KN-10 | İndeksleme verimi | OPEN | G/Ç profili · İndeksleme ölçümü |

### C. Phase 17 uzaktan erişim (5)
Kapanmadan telefon erişimi gerçek cihazda kullanılmamalı.

| Madde | Konu | Durum | Gerekenler |
|---|---|---|---|
| REM-06 | Gerçek iPhone ve Android | BLOCKED BY HARDWARE | Fiziksel telefon · iPhone/Android + tailnet |
| REM-07 | Assistant, Island ve native regresyonları (Phase 17 değişiklikleri) | OPEN | Assistant, Island, native · İzole DB |
| REM-08 | Son fmt/clippy/test (Phase 17 kapanışı için) | OPEN | fmt, clippy, test |
| REM-09 | Güncel release derlemesi ile Remote doğrulaması | OPEN | Son release üzerinde qa-remote · İzole DB |
| REM-12 | Phase 17 GitHub kapanışı (commit, CI, etiket) | BLOCKED BY PERMISSION | CI · Commit/push için ayrı onay gerekir |

### D. Bu bilgisayarda yapılabilecek gerçek ortam kontrolleri (28)
Ek onay gerekmez; ses, parlaklık ve pano eski durumuna döndürülür.

| Madde | Konu | Durum | Gerekenler |
|---|---|---|---|
| WC-01 | Gerçek parlaklık değişikliği (dahili WMI / harici DDC/CI) | OPEN | Gerçek parlaklık ve geri yükleme · Dahili panel (mevcut) |
| WC-05 | Gerçek ana ses / uygulama sesi değişikliği | OPEN | Gerçek ses ve geri yükleme · Ses cihazı (mevcut) |
| WC-06 | Gerçek ekran görüntüsü (ekran / pencere) panoya ve dosyaya; kaydetme iletişim kutusu | OPEN | Gerçek yakalama, pano ve dosya · Test penceresi, pano korunur |
| UX-01 | Pano erişimi | OPEN | Native pano yolu denetimi · Pano korunur |
| ISL-02 | Tam ekran bastırması — genel davranış (borderless/exclusive oyunlar, video oynatıcılar, sunum) | OPEN | Borderless tam ekran test penceresi · Exclusive oyun gerekir |
| ISL-09 | Asistandan gerçek uygulama başlatma, medya ve ses değişikliği | OPEN | Asistandan gerçek eylem · Gerçek uygulama, ses geri yüklenir |
| ISL-13 | Çalışan bir otomasyon akışıyla Island Automation durumu (native uçtan uca) | OPEN | Çalışan akışla native test · İzole DB |
| PRJ-01 | Gerçek araç başlatma (Explorer, terminal, VS Code, Visual Studio, Unity, JetBrains, Claude/Codex CLI) | OPEN | Güvenli araç başlatma · Gerçek uygulama başlatma |
| PRJ-02 | Native klasör seçici | OPEN | Native seçici · Gerçek iletişim kutusu |
| PRJ-03 | Büyük gerçek kök performansı | OPEN | Büyük kök ölçümü · Gerçek kök, salt okunur |
| WS-02 | Gerçek uygulamaların başlatılıp yerleştirilmesi (VS Code, Chrome/Edge, Unity Hub, Discord, Steam…) | OPEN | Gerçek uygulama yerleşimi · Gerçek uygulama başlatma |
| WS-03 | Native .exe seçici | OPEN | Native seçici · Gerçek iletişim kutusu |
| WS-05 | Büyütülmüş düzen kaydı geri yükleme odak davranışı | OPEN | Etkinleştirmeyen büyütme değerlendirmesi · testwin |
| STO-02 | Tam sürücü taraması (C:, yüz binlerce klasör) | OPEN | Tam sürücü taraması · Gerçek disk, salt okunur |
| STO-04 | Explorer'da göster | OPEN | Explorer açma · Gerçek Explorer |
| STO-06 | Çok büyük klasörlerde düğüm sınırı (`collapsed`) | OPEN | 300 bin klasör sınırı · Sentetik veya gerçek disk |
| KN-01 | Gerçek Word/PowerPoint/Excel ve çeşitli PDF üreticileriyle oluşturulmuş belgeler | OPEN | Gerçek Office/PDF üreticisi çıktısı · Kurulu Office varsa geçici belge |
| KN-03 | `.doc/.xls/.ppt` (eski ikili Office), RTF, ODT, HTML, EPUB | OPEN | RTF/HTML/ODT değerlendirme · Birim + qa-knowledge |
| AU-02 | Gerçek başlatma (Explorer, IDE, kayıtlı uygulama, belge, çalışma alanı uygulama) | OPEN | Gerçek başlatma · Gerçek uygulama başlatma |
| AU-04 | Sistem eşiği tetikleyicileri (CPU/bellek/disk/uyarı) gerçek yükle | OPEN | Gerçek ölçüm eşiği · Mevcut yük ile düşük eşik |
| TF-03 | İsteğe bağlı uygulama gözlemi gerçek masaüstünde (`Desktop` kaynağı) | OPEN | Gerçek masaüstü kaynağı · İzole DB, kullanıcı etkinliği saklanmaz |
| TF-04 | Çok günlük / aylarca gerçek kullanım (budama, 20k satır sınırları) | OPEN | Çok günlük sentetik veri · Aylarca gerçek kullanım |
| AS-04 | Gerçek TLS uç noktası (sertifika doğrulama, HTTP/1.1 üzerinden SSE) | OPEN | Gerçek TLS reddi ve el sıkışma · Anahtarsız istek dahil dış bağlantı |
| ATL-02 | Fare ile sürükleme, döndürme, yakınlaştırma (harita ve 3D odalar) | OPEN | CDP gerçek fare olayları |
| ATL-08 | Gerçek kullanıcı verisiyle (çok proje, çok belge) Atlas | OPEN | Büyük sentetik grafik · Gerçek kullanıcı verisi |
| PI-01 | Gerçek kullanıcı verisiyle öneri eşikleri ve devam planı kalitesi (uzun dönem) | OPEN | Çok günlük sentetik veri · Uzun dönem gerçek kullanım |
| UNI-05 | Etkinlik Merkezi uzun dönem gerçek veriyle (tekilleştirme, okunmadı sayacı) | OPEN | Çok günlük sentetik akış · Uzun dönem gerçek kullanım |
| VOI-10 | Home ses durumu, Automation ve AI Center ses tetikleyicileri | OPEN | Phase 19 girişleri mevcut, kalanlar · qa-unified |

### E. Görsel ve erişilebilirlik (20)
Ekran gezisi (80 görünüm × 5 yapılandırma) bir kez koştu; düzeltmeler yeni derlemede yeniden koşulmadı. Narrator dinlemesi insan ister.

| Madde | Konu | Durum | Gerekenler |
|---|---|---|---|
| A11Y-01 | Ekran okuyucu testi (NVDA ve Windows Narrator) | OPEN | Bulgu çıkarsa ARIA düzeltmesi · UIA ağacı denetimi + Narrator · Narrator dinleme (insan) |
| A11Y-02 | Renk körlüğü simülasyonu (protanopi, döteranopi, tritanopi, akromatopsi) | OPEN | Gerekirse desen/etiket · CDP renk körlüğü emülasyonu |
| A11Y-03 | Windows Yüksek Karşıtlık / Forced Colors | OPEN | forced-colors stilleri · CDP forced-colors emülasyonu |
| A11Y-04 | 3D sahnenin sözel alternatifi | OPEN | Erişilebilirlik ağacı · Narrator (insan) |
| A11Y-05 | %200 tarayıcı yakınlaştırması ve 1100 px altı genişlik | OPEN | Taşan düzenlerin düzeltilmesi · %200 ve dar genişlik taşma taraması |
| A11Y-06 | Ekran okuyucuyla grafik ve 3D alternatifleri | OPEN | Erişilebilirlik ağacı · Narrator (insan) |
| A11Y-07 | Renk körlüğü: depolama kategorileri ve AI görev durumları | OPEN | Renk körlüğü emülasyonu |
| A11Y-08 | Ekran okuyucuyla otomasyon tuvali ve zaman çizelgesi | OPEN | Erişilebilirlik ağacı · Narrator (insan) |
| A11Y-09 | Timeline tür ayrımı renk körlüğünde | OPEN | Renk körlüğü emülasyonu |
| UNI-08 | Ekran okuyucuyla Merkez ve Island Kişisel sekmesi | OPEN | Erişilebilirlik ağacı · Narrator (insan) |
| STO-05 | Açık tema + EN dil görsel kontrolü | OPEN | Açık tema + EN ekran görüntüsü |
| AI-08 | Açık tema + EN dil görsel kontrolü | OPEN | Açık tema + EN ekran görüntüsü |
| KN-08 | Açık tema + EN dil görsel kontrolü; dar pencere | OPEN | Açık tema + EN + dar ekran |
| AU-08 | Görsel QA (iki tema × iki dil, dar pencere) | OPEN | Açık tema + EN + dar ekran |
| TF-06 | Live Timeline görsel QA (iki tema × iki dil) | OPEN | Açık tema + EN ekran görüntüsü |
| AS-05 | Asistan ekranı görsel QA (iki tema × iki dil, sağlayıcı paneli, onay kartı, onay diyaloğu) | OPEN | Açık tema + EN ekran görüntüsü |
| ATL-01 | Atlas, Görev Atlası ve odaların açık tema + EN dil + dar pencere görsel denetimi | OPEN | Açık tema + EN + dar ekran |
| WC-13 | Kontrol Merkezi görsel denetimi (açık tema, EN, dar pencere) | OPEN | Açık tema + EN + dar ekran |
| ORC-08 | Task Studio görsel denetimi (açık tema, EN, dar pencere) | OPEN | Açık tema + EN + dar ekran |
| PI-07 | Görsel QA: TR/EN × açık/koyu × dar ekran tam matrisi | OPEN | Tema × dil × genişlik |

### F. Ses: senin konuşman veya dinlemen gerekir (8)
Mikrofon aşaması kararınla atlandı.

| Madde | Konu | Durum | Gerekenler |
|---|---|---|---|
| VOI-01 | Gerçek mikrofonla bas-konuş (WASAPI yakalama, cihaz değişimi, izin geri alma) | IMPLEMENTED / MANUAL REQUIRED | Bulgu çıkarsa düzeltme · Gerçek WASAPI yakalama · Mikrofon + kullanıcı konuşması |
| VOI-02 | Gerçek Whisper (TR/EN) doğruluğu, gecikme ve RAM; sherpa-onnx çalışma zamanının gerçek yüklenmesi | IMPLEMENTED / MANUAL REQUIRED | Bulgu çıkarsa düzeltme · Gerçek Whisper TR/EN · Model ve runtime indirme |
| VOI-04 | "Hey S" / "Hey Es" anahtar sözcük belirteçleri (açgözlü BPE) gerçek `tokens.txt` ile | IMPLEMENTED / MANUAL REQUIRED | Belirteç doğrulama · Gerçek KWS, pozitif ve negatif sesler · Model + kullanıcı sesi |
| VOI-07 | Gerçek ses çıkışı (yanıtın hoparlörden okunması, cümle akışı, tekrar) | IMPLEMENTED / MANUAL REQUIRED | Gerçek TTS çıkışı · Hoparlör + insan değerlendirmesi |
| VOI-08 | Ducking (diğer uygulamaların sesini kısma) | IMPLEMENTED / MANUAL REQUIRED | Ducking ve geri yükleme · Birim + gerçek ses oturumu · Ses cihazı (mevcut) |
| VOI-11 | Genel bas-konuş kısayolu gerçek tuşla (basılı tut / aç-kapa, AltGr) | IMPLEMENTED / MANUAL REQUIRED | Gerçek kısayol · Klavye girdisi |
| UNI-02 | Home / AI Center / Otomasyon "Sesle sor" gerçek mikrofonla | OPEN | Ses girişleri · Mikrofon + kullanıcı konuşması |
| PI-08 | Ses (Voice) ile kişisel komutlar | OPEN | Sesle kişisel komut · Sentetik ses + gerçek mikrofon |

### G. Senin onayın, kararın veya görsel kabulün gerekir (20)
Kota harcayan görev, güç/ağ/başlangıç ayarı, şifreleme, imzalama, kalıcı silme.

| Madde | Konu | Durum | Gerekenler |
|---|---|---|---|
| ORC-01 | Gerçek Claude Code headless görevi (salt okunur + worktree yazma) | OPEN | Gerçek Claude görevi · Kota tüketir, onay gerekir |
| AI-01 | Gerçek Claude Code oturumunda hook'lar | OPEN | Gerçek Claude oturumu · Kota tüketir, onay gerekir |
| AI-04 | Aynı anda birden çok gerçek oturum ve departman yerleşimi | OPEN | Eşzamanlı gerçek oturum · Kota tüketir, onay gerekir |
| AU-01 | Gerçek Claude Code/Codex hook olayıyla AI tetikleyicisi | OPEN | Gerçek hook olayı · Kota tüketir, onay gerekir |
| ISL-12 | Gerçek AI oturumu (Claude/Codex) sırasında Island AI durumu | OPEN | Gerçek AI oturumu · Kota tüketir, onay gerekir |
| AS-01 | Gerçek OpenAI / Anthropic / Gemini hesabıyla sohbet, akış, araç çağrısı, kullanım | OPEN | Gerçek sağlayıcı · Ücretli hesap, onay gerekir |
| WC-02 | Gerçek çözünürlük / yön / çoklu ekran değişikliği ve 15 sn geri alma | OPEN | Çözünürlük ve geri alma · Görüntü kaybı riski, onay akışı |
| WC-03 | Gerçek Wi-Fi / Bluetooth radyosu aç-kapat, bilinen ağa bağlanma, bağlantı kesme | BLOCKED BY PERMISSION | Radyo ve bağlantı kesme · Aktif ağ kesilir, ayrı onay gerekir |
| WC-04 | Gerçek kilitleme, uyku, hazırda bekletme, zamanlanmış kapatma / yeniden başlatma ve iptal | BLOCKED BY PERMISSION | Kilit, uyku, kapatma · Ayrı onay gerekir |
| ISL-08 | Windows ile başlatma — gerçek HKCU Run anahtarı ve yeniden başlatma | OPEN | Gerçek Run anahtarı · Başlangıç ayarı, ayrı onay gerekir |
| STO-01 | Gerçek Geri Dönüşüm Kutusu'na taşıma | USER REVIEW REQUIRED | Ayrı ADR ve kullanıcı kararı · Kalıcı silme izni yok |
| KN-07 | İmzasız derlemede yardımcının aynı kullanıcı tarafından değiştirilmesi | USER REVIEW REQUIRED | İmzalama kararı · Kod imzası yok |
| AI-12 | Kanal kimliği: aynı kullanıcı kötü amaçlı kodu | USER REVIEW REQUIRED | İmzalama kararı · Kod imzası yok |
| KN-11 | İndeks dosyası şifrelenmez | USER REVIEW REQUIRED | Şifreleme ADR değerlendirmesi |
| PI-03 | Hafıza tabloları şifresiz SQLite'ta; silme fiziksel silmeyi garanti etmez | USER REVIEW REQUIRED | Şifreleme ADR değerlendirmesi |
| KN-02 | Taranmış (görüntü) PDF | USER REVIEW REQUIRED | Windows OCR değerlendirme |
| UNI-01 | Yeni/değişen ekranların görsel kabulü (Merkez ×4, Home şeridi, Devam kartı, Island Kişisel sekmesi, Atlas kişisel katmanı) | USER REVIEW REQUIRED | Tema × dil × genişlik · Kullanıcı görsel kabulü |
| UNI-04 | Native Dock'ta yeni 5 modülün (Kontrol, Kişisel Zekâ, Knowledge, Atlas, Merkez) ikon/görsel kontrolü | USER REVIEW REQUIRED | Dock ekran görüntüsü · Kullanıcı görsel kabulü |
| TF-05 | Focus ekranı tasarım değişiklikleri (90/15, Tamamla, +dk, Focus Studio bölümü, proje/çalışma alanı seçimi) | OPEN | Kullanıcı görsel kabulü |
| AS-06 | Uygulama içi Island onay rozeti, Projects ve Knowledge "Asistana sor" bağlantıları | OPEN | Bağlantı işlevleri · Kullanıcı görsel kabulü |

### H. Eksik donanım, yazılım veya dış koşul (12)

| Madde | Konu | Durum | Gerekenler |
|---|---|---|---|
| WS-01 | Gerçek çok monitör / karışık DPI / monitör çıkarma-takma | BLOCKED BY HARDWARE | Çoklu monitör · İkinci monitör yok |
| ISL-05 | Çoklu monitör: çıkarma/takma (hot-plug), farklı DPI'lar, negatif koordinatlar | BLOCKED BY HARDWARE | Çoklu monitör · İkinci monitör yok |
| WS-06 | Yükseltilmiş (yönetici) pencereler | OPEN | Yönetici penceresi · Yükseltilmiş pencere gerekir |
| STO-03 | OneDrive/bulut yer tutucuları, sıkıştırılmış/seyrek dosyalar | OPEN | Gerçek yer tutucu · OneDrive yer tutucusu |
| KN-05 | Gerçek OneDrive "Files On-Demand" yer tutucuları | OPEN | Gerçek yer tutucu · OneDrive yer tutucusu |
| AI-02 | Codex hook'ları (Store uygulaması, `/hooks` güveni) | OPEN | Codex hook · Codex CLI durumu |
| AI-03 | Antigravity süreç tespiti | OPEN | Süreç tespiti · Antigravity kurulu olmalı |
| AI-05 | Ollama gerçek sunucu | OPEN | Ollama sunucusu · Ollama kurulu değil |
| AI-06 | Gemini CLI | BLOCKED BY EXTERNAL PROVIDER | Resmî destek yeniden değerlendirme · Gemini CLI kurulu değil |
| AS-02 | Gerçek Ollama modeliyle uçtan uca (araç çağrısını destekleyen bir modelle) | OPEN | Gerçek Ollama · Ollama kurulu değil |
| AS-03 | OpenAI uyumlu uç noktalarda araç çağrısı ve kullanım bilgisi | OPEN | OpenAI uyumlu uç nokta · Uç nokta yok |
| ORC-04 | Codex `-c mcp_servers={}` ile MCP sunucularının kapanması | OPEN | ORC-03 ile geçersiz · Codex kapalı |

## 6. Düzeltme fazı için önerilen sıra
1. `cargo test --workspace`, clippy, cargo deny, pnpm audit.
2. qa-walkthrough, ardından Grup A'yı kapsayan native paketler.
3. Son sürümde qa-remote (Grup C).
4. `perf-tree.mjs` ile ölçüm, sonra bellek iyileştirmesi (Grup B).
5. Grup D ve E.
6. Seninle birlikte: Grup F ve G.

## 7. Teslim
- Uygulama: `target/release/S.exe` — 2026-12-08 10:19, son kodu içerir; bu derleme açılıp denenmedi (native QA NOT_RUN). Yardımcı programlar aynı klasörde.
- Dal `feature/phase-17-remote-command-center`, HEAD `a5b2a00`. Graphify: yalnız ücretsiz AST güncellemesi, 0 token.
