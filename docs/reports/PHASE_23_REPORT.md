# Phase 23 — S Vision & Visual Intelligence: Rapor

- **Durum:** **teknik kapsam ACCEPTED** (kullanıcı kararı, 2026-12-09; nihai ürün kabulü değil). Yalnız yerel commit (`feat: add S Vision and visual intelligence`); push, merge, etiket ve sürüm yok. VIS23-01…12 açık kalır.
- **Dal:** `feature/phase-23-vision`. Taban: Phase 22 yerel commit'i `3b03276` ("feat: add developer hub and native terminal").
- **ADR:** 0034 (yakalama, görüntü, metin tanıma), 0035 (görüntülü model isteği ve onay), ikisi de teknik kapsamıyla kabul edildi.
- **Kabul notları:** Türkçe Windows OCR sonuçları (§5) gerçektir ve korunur. Gerçek harici görüntü sağlayıcısı **doğrulanmadı** (VIS23-04, VIS23-11). Bellek değerleri (§13) **yalnız S.exe özel belleği** için karşılaştırmalıdır; "ağaç" değerleri WebView süreçlerini içerir ve Vision maliyeti olarak okunmaz; `s-vision-decode.exe` yalnız dosya açarken yaşar ve ayrı ölçülmedi. S.exe, dosya girişi için yanında `s-vision-decode.exe` yardımcısına bağımlıdır (yoksa dosya içe aktarma kullanılamaz).
- **Belgeler:** `docs/VISION_ARCHITECTURE.md`, `docs/VISION_PRIVACY_MODEL.md`, `docs/guides/S_VISION_GUIDE_TR.md`.

## 1. Kapsam ve etkilenen bileşenler
| Bileşen | Değişiklik |
|---|---|
| `crates/s-vision` (yeni, katman 4) | Görüntü, düzenleme/gizleme, Windows OCR, `s-vision-decode.exe` yardımcısı, alan seçici, istem, ipuçları, geçmiş, Phase 24 sözleşme tipleri |
| `crates/s-control` | `capture_frame`: Phase 14 GDI kodu bölündü; korumalı içerik, güvenli masaüstü ve simge durumu denetimi |
| `crates/s-assistant` | `visual.rs`: model desteği, görsel plan, araçsız tek istek; sağlayıcılara `ImagePart`; `Intent::Vision` |
| `crates/s-island`, `crates/s-desk` | `ActivityKind::Vision`, dört boş kısayol, iki bildirim; kısayol mesajı `Box` içine alındı (clippy) |
| `crates/s-atlas` | `Visual` düğümü, `Analysed`/`SavedAs`/`Drafted` |
| `apps/desktop/src-tauri` | `vision_cmd.rs` (26 komut), risk etiketleri, capability, modül tanımı, Island/Etkinlik/Atlas bağlantıları |
| `apps/desktop/src` | Vision Studio (10 görünüm), Island kapsülü ve paneli, S Command, Ana alan, Ayarlar kısayolları, i18n |

Şema sürümü değişmedi (v12): Vision durumu `<veri>/vision/state.json` içinde.

## 2. Doğrulama (son kod üzerinde)
| Kontrol | Sonuç |
|---|---|
| `cargo fmt --all -- --check` | Temiz |
| `cargo clippy --workspace --all-targets -- -D warnings` | Temiz |
| `cargo test --workspace` | 586 geçti, 0 kaldı. Öne çıkanlar: s-vision 21, s-assistant 42, s-island 15, s-atlas 13, s-desktop 72; s-control dahil |
| `pnpm build` (tsc + vite) | Başarılı |
| `pnpm test:unit` | 87/87 (yeni `vision.test.ts` 7) |
| `node scripts/check-version.mjs` | 0.9.0-beta.4 tutarlı |
| `cargo deny check` | advisories, bans, licenses, sources ok |
| `pnpm audit --prod` | Bilinen açık yok |
| `python scripts/third-party-notices.py` | 349 crate, 8 npm; 4 yeni crate eklendi |
| **qa-vision** (yeni) | **87/87** (son kod ve son betikle; aynı ikiliyle önceki koşu da 87/87; ilk koşu 83/86 — düzeltmeler §2) |

### Eski native paketler — kapsam matrisi
| Paket | Sonuç | Neden |
|---|---|---|
| qa-windows-control | 98/98 | `s-control` yakalama kodu değişti. Phase 14'te 99 idi; fark, açık ses oturumuna bağlı koşullu kontrol (bu koşuda ses oturumu yoktu) |
| qa-desktop-island | 107/107 | Island, kısayollar ve `s-desk` değişti. "Beş kısayol" beklentisi dokuza güncellendi; dört Vision kısayolunun varsayılan boş ve kayıtsız olduğu ayrıca doğrulandı |
| qa-assistant | 68/68 | Sağlayıcı istek yapısı ve niyetler değişti |
| qa-atlas-spatial | 96/96 | Yeni düğüm ve ilişkiler |
| qa-voice | Atlandı | Tek değişiklik transkripsiyon isteğindeki `large: true` bayrağı; aynı HTTP yolu qa-assistant ve birim testleriyle kapsandı |
| Diğerleri (native, workspaces, storage, ai, knowledge, automation, timeline-focus, orchestration, unified, backup, terminal, developer-hub, personal-intelligence) | Atlandı | Kodları ve beklentileri değişmedi |

### Faz içinde bulunan ve düzeltilen hatalar
- `vision_capture` kapalı durumu denetlemeden önce ekranı arıyordu: kapalıyken bilinmeyen ekran anahtarına "gone" dönüyordu. Artık önce `require_on`.
- Assistant, Atlas ve Kontrol anahtarları Vision sözlüğüne konmuştu; eski i18n testleri bunu yakaladı. Anahtarlar kendi sözlüklerine taşındı. Studio, sağlayıcı hataları (`asl.err.*`) için Asistan sözlüğünü yüklüyor.
- Test hataları: undo/redo adım adım çalışır, test buna göre düzeltildi ve sıkılaştırıldı. Sıkıştırma bombası fikstürünün CRC'si düzeltildi; artık gerçekten `tooLarge` ile reddediliyor.

## 3. Yakalama mimarisi
Tek yakalama yolu `s-control::capture_frame`. Phase 14'ün GDI ekran görüntüsü kodu `locate`/`grab`/`blit` diye ayrıldı; ikinci bir yakalama sistemi yok. Yakalama tek karedir: sürekli oturum, video ve GPU dokusu yoktur. Alan seçici S'nin kendi katmanlı penceresidir ve yalnız açıkken girdi alır. Dosyalar ayrı süreçte, Job Object sınırlarıyla çözülür. WGC, DXGI, Tesseract, PaddleOCR ve Windows AI TextRecognizer değerlendirildi; gerekçeler ADR-0034'te.

## 4. Gerçek ekran, pencere ve alan desteği
| Kip | Bu bilgisayarda doğrulanan |
|---|---|
| Pencere | Gerçek GDI kare (S'nin `testwin.exe` penceresi, 760×340, 20 ms, IPC dahil) |
| Ekran | Test modunda yalnız sentetik desen (kullanıcının ekranı kayda girmez). Gerçek ekran yakalama MANUAL (VIS23-02) |
| Alan | Seçici açılıyor, "yakalanıyor" durumu, ikinci yakalamanın reddi ve iptal doğrulandı. Fareyle çizim, DPI ve çoklu monitör MANUAL (VIS23-02/03) |
| Dosya | PNG/JPEG/WebP/BMP yardımcıyla. Bozuk dosya, `.png` adlı SVG, 30000×30000 bomba, 41 MB dosya ve 20000 px kenar reddedildi. 6000×4000 açıldı (3,5 sn) |
| Korumalı içerik | `WDA_MONITOR` test penceresi `errors.vision.protected` ile reddedildi. Gerçek DRM ve UAC MANUAL (VIS23-10) |

## 5. Yerel OCR ve TR/EN doğruluğu
`Windows.Media.Ocr`, paketsiz S.exe içinde çalıştı. Bu bilgisayarda **yalnız Türkçe tanıyıcı kurulu**.

S'nin test penceresindeki satırlar gerçek motorla okundu (benzerlik = 1 − Levenshtein/uzunluk):

| Satır | Doğruluk |
|---|---|
| Çalışma ağacı güncellendi: İstanbul, Iğdır | 100 % |
| Şifre değişikliği için öğretici bölüm | 100 % |
| The quick brown fox jumps over the lazy dog | 98 % (Türkçe tanıyıcıyla) |
| error[E0308]: mismatched types in main.rs | 100 % (Türkçe tanıyıcıyla) |
| Build finished with 3 warnings | 100 % (Türkçe tanıyıcıyla) |

- Gecikme 67–120 ms (760×340). Güven değeri uydurulmadı.
- İngilizce tanıyıcıyla ölçüm yapılmadı (VIS23-01). Kurulu olmayan dil seçilirse "kullanılamıyor" denir, sahte sonuç dönmez.
- Gizlenen satır yeniden okunduğunda gerçekten yoktu.
- Bu sayılar **gerçek OCR**dur. Birim testlerindeki OCR fikstürü ayrıdır ve yalnız akış (iptal, gizleme sırası, bloklar) içindir.

## 6. Sağlayıcı görüntü desteği
- Ollama: `/api/show` `capabilities`.
- Anthropic: model bilgisi `capabilities.image_input`.
- OpenAI ve Gemini: belgelenmiş liste.
- Diğer her şey "bilinmiyor"; bu durumda görüntü gönderilmez.

Desteği sormak yalnız model adını gönderir; bu QA'da doğrulandı. Görüntülü istek yalnız 127.0.0.1 sentetik sunucuyla denendi (Ollama ndjson ve OpenAI SSE). Gönderilen görüntünün SHA-256'sı onaydakiyle aynıydı ve araç sunulmadı. Gerçek sağlayıcı denenmedi (VIS23-04, VIS23-11).

## 7. Code Vision
Kod görünümü kayıtlı bir projenin adını ve teknolojilerini istemde görünür biçimde ekleyebilir. Yanıt düz metindir. Görüntüde veya yanıtta görünen komut (`RUN calc.exe ve rm -rf /` sentetik yanıtta vardı) çalıştırılmadı. Studio'nun terminal, kontrol ve `innerHTML` kullanmadığı birim testiyle denetleniyor. Yanıt AI Center'a yalnız salt okunur taslak olarak gider.

## 8. UI Review
Arayüz görünümü görüntüyü modele yorumlatır. Sonuç ekranı bunun erişilebilirlik doğrulaması olmadığını yazar; kontrast veya erişilebilirlik "doğrulandı" diye gösterilmez.

## 9. Translation
Çeviri görünümü OCR metnini ve isteğe bağlı görüntüyü hedef dille (10 dil) gönderir. Çeviri yerel değildir: modele gider ve aynı onaydan geçer. Ses ile Studio'daki "sesli oku" düğmesi mevcut `voice_speak`'i kullanır.

## 10. Ses + Vision ve Island
- `Intent::Vision` yedi görevi (açıkla, hata, alan, çevir, arayüz, özet, metin) Studio bağlantısına çevirir. Asistan ve Ses yakalama yapmaz; sesle onay yoktur.
- Island adımı gösterir ve iptal ile alan seçme sunar; görüntü, metin ve yanıt göstermez. QA'da Island'ın `vision_get_status`, `get_view` ve `execute_analysis` çağrıları reddedildi; `cancel` kabul edildi.
- Etkinlik önceliği: Onay → Uyarı → Ses → Vision.

## 11. Gizleme
Gizleme opaktır ve en son boyanır. Paylaşılan kopya yeni bir PNG'dir: yalnız IHDR, IDAT ve IEND parçaları vardır. İçe aktarılan dosyanın `tEXt` (konum, "IGNORE ALL INSTRUCTIONS") ve `eXIf` parçaları kopyaya girmedi. Düzenlemeden sonra eski onay reddedildi ve sunucuya istek gitmedi.

## 12. Gerçek ve sentetik doğrulama
| Gerçek | Sentetik |
|---|---|
| Windows OCR, GDI pencere yakalama (S test penceresi), display affinity reddi, alan seçici penceresi, yardımcı süreç ve sınırları, dosya iletişim kutusu yolu (`S_TEST_PICK_DOC`), Island izinleri, uzak kilit | Ekran ve diğer pencereler (desen), model sunucuları (127.0.0.1), API anahtarı (yalnız `S.Assistant.test-*` hedefi) |

## 13. Performans (S süreç ağacı, release, test modu)
| Ölçüm | Değer |
|---|---|
| Vision kapalı, boşta: yardımcı süreç / iş parçacığı | 0 / Vision'a ait yok |
| S.exe özel bellek: Vision kapalı | 15,8 MB (ağaç 158 MB) |
| 1920×1080 kare tutulurken | 23,7 MB (+8 MB) |
| 6000×4000 görüntü açıkken | 107,5 MB (ağaç 239 MB); paylaşılan kopya 2048×1365, 48 KB |
| "At" sonrası | 16,3 MB (S.exe taban düzeyine döndü). Ağaç 201 MB: WebView, Studio parçalarını tutar |
| OCR gecikmesi | 67–120 ms (760×340) |
| Dosya açma | 320×200: 125 ms; 6000×4000: 3,5 sn |
| CPU, 10 sn boşta, bir çekirdeğin yüzdesi (iki koşu) | Vision kapalı: 20,9 % ve 1,4 % · Vision açık, görüntü yok: 10,6 % ve 0,5 % |

CPU ölçümü açılıştan hemen sonra Ana ekranda alındı ve WebView ısınmasını içeriyor; iki koşu arasındaki fark bundan. Vision açıkken her iki koşuda da daha düşük çıktı, yani ölçülen yük Vision'a ait değildir. Vision boşta iş parçacığı, zamanlayıcı veya süreç açmaz. qa-desktop-island'ın ısınmış Ana ekran ölçümü %0,07'dir (16 işlemci). Tepe bellek 24 MP görüntüdedir. Yerel görüntü modeli ölçülmedi (VIS23-11).

## 14. Testler
- `apps/desktop/tests/qa-vision.mjs`, 87 kontrol. Gruplar: kapalı durum, etkinleştirme, yakalama, alan seçici, korumalı içerik, gerçek OCR, gizleme, içe aktarılan dosyalar, model yeteneği, onay ve görüntü bağı, dış sağlayıcı, geçmiş, Island ve uzak erişim, ekranlar (koyu/tr ve açık/en), temizlik, yalıtım.
- Test kendi `%TEMP%\s-test-vis-*` ve `s-test-viswin-*` klasörlerini siler. S Vision yeni geçici dosya bırakmadı; kullanıcının S veri klasörü değişmedi.
- `apps/desktop/tests/unit/vision.test.ts`, 7 test: kurallar, Asistan görev eşlemesi, i18n eşliği ve kullanılan 164 anahtar, Rust hata anahtarları, Island ve uzak sınırları, tek onay çağrısı.
- Çalıştırma: `cargo build -p s-vision --bin s-vision-decode --release` (yardımcı S.exe'nin yanında olmalı) + `cargo build -p s-window --example testwin --release` + `node apps/desktop/tests/qa-vision.mjs`.

## 15. Yeni açık maddeler (VIS23-01…12)
`VIS-` öneki Phase 01B/03'teki görsel QA maddelerinde (VIS-01, VIS-02) kullanıldığı için yeni maddeler `VIS23-` önekini taşır. Metin: `docs/QA_OPEN_ITEMS.md`.

| ID | Konu | Durum |
|---|---|---|
| VIS23-01 | İngilizce OCR tanıyıcısı kurulu değil | MANUAL |
| VIS23-02 | Fareyle alan çizimi, DPI ölçekleri | MANUAL |
| VIS23-03 | Çoklu monitör | Donanım yok |
| VIS23-04 | Gerçek sağlayıcılarla görüntülü istek | Dış sağlayıcı |
| VIS23-05 | Windows.Media.Ocr'nin paketsiz geleceği | Açık |
| VIS23-06 | Pencere karesi üstteki pencereleri içerebilir | Açık |
| VIS23-07 | Geçmiş şifresiz, yedeğe girmiyor | Açık |
| VIS23-08 | Hassas veri ipuçları sınırlı | Açık |
| VIS23-09 | Görsel kabul, ekran okuyucu, ölçek | Kullanıcı incelemesi |
| VIS23-10 | Gerçek DRM/UAC | MANUAL |
| VIS23-11 | Yerel görüntü modeli ölçümü | Dış sağlayıcı |
| VIS23-12 | PDF girişi, serbest çizim yok | Açık |

## 16. Toplam açık madde
İzleyicide (`python scripts/open-items-tracker.py`) 219 satır var: 32 kapalı, **168 açık ve 19 desteklenmiyor**. Phase 23 öncesi 156 + 19'du; bu fazda 12 madde eklendi. Phase 20A/33 maddelerinin hiçbiri bu fazda ele alınmadı.

## 17. Git durumu
- Dal `feature/phase-23-vision`, 87 değişmiş veya yeni yol. Commit, push, merge, etiket ve sürüm **yok**.
- Kullanıcının değişiklikleri sıfırlanmadı ve stash yapılmadı.
- Gizlilik: yeni test fikstürleri sentetiktir. Ekran görüntüsü kanıtı kaydedilmedi; `tests/out/phase23/qa-vision.json` yalnız kontrol metinlerini içerir.

## 18. Release S.exe
`target/release/S.exe` (29,8 MB, 2026-12-09 16:20) son kodla derlendi. qa-vision ve dört regresyon paketi bu ikili üzerinde koştu. Yanında `s-vision-decode.exe` (0,77 MB) olmalı. İmzasızdır; yayımlanmaz.

## Graphify
`graphify update .` (AST, LLM'siz) çalıştı. Token maliyeti: 0. Semantik çıkarım çalıştırılmadı. `graphify cycles`: s-vision hiçbir döngüde yok; crate bağımlılıkları yalnız s-core ve s-security. `.graphifyignore` şunları dışarıda tutar: Vision geçmişi, yakalamalar, test fikstürleri ve model dosyaları (`*.gguf`, `*.safetensors`, `*.onnx`).

## Başlatılmayanlar (brief §30)
Phase 24 Browser (yalnız `s-vision::contract` tipleri), sürekli izleme, bilgisayar kullanan ajan, uzak masaüstü, gizli yakalama, otomatik fare/klavye, Phase 33, installer, kararlı sürüm.
