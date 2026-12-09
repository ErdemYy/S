# ADR-0034 — Phase 23 S Vision: yakalama, görüntü ve yerel metin tanıma

- **Durum:** Kabul edildi (kullanıcı kararı, teknik kapsam, 2026-12-09; nihai ürün incelemesi bütün genişleme fazlarından sonra)
- **Tarih:** 2026-12-09
- **İlgili:** ADR-0003, ADR-0007, ADR-0023 (Island), ADR-0024 (Windows Control), ADR-0031 (modüller), ADR-0035
- **Belge:** `docs/VISION_ARCHITECTURE.md`, `docs/VISION_PRIVACY_MODEL.md`

## Bağlam
Kullanıcı ekranının bir bölümünü, bir pencereyi veya bir dosyayı inceleyip metnini okumak istiyor. Ekran içeriği en hassas veridir. S, Phase 14'te zaten ekran görüntüsü alıyor. Bu bilgisayarda 1,5–3,5 GB boş bellek var ve NPU yok.

## Karar
1. **Yeni `s-vision` crate'i (katman 4).** Yalnız `s-core` ve `s-security`'e bağlıdır. Görüntü, düzenleme, metin tanıma, dosya çözme, alan seçici, istem ve geçmiş buradadır.
2. **Tek yakalama yolu: `s-control::capture_frame`.** Phase 14'ün GDI kodu; `locate`, `grab` ve `blit` diye bölündü. İkinci bir yakalama sistemi yok. Tek kare alınır; sürekli oturum, video, WGC/DXGI oturumu ve GPU dokusu yok.
3. **Alan seçici S'nin kendi katmanlı penceresidir.** Yalnız açıkken girdi alır; genel kanca yok. Tam ekran uygulama, güvenli masaüstü, odak kaybı ve ekran değişikliği seçiciyi kapatır.
4. **Dosyalar ayrı süreçte çözülür** (`s-vision-decode.exe`, Job Object). `image` crate'i yalnız PNG, JPEG, WebP ve BMP özellikleriyle derlenir.
5. **Yerel metin tanıma: `Windows.Media.Ocr`.** Paketsiz süreçte çalıştığı bu bilgisayarda doğrulandı. Diller gerçek kurulu tanıyıcılardan okunur. Güven değeri uydurulmaz.
6. **Varsayılan kapalı.** Modül anahtarı (`vision`, isteğe bağlı) ve ayrı bir "S Vision açık" ayarı vardır. Açılışta hiçbir kaynak açılmaz.
7. **Island izni iki komutla sınırlı:** `vision_select_region` (görünür seçici) ve `vision_cancel`. Island görüntü, metin, ayar veya onay komutlarına erişemez. `commands.rs` izin testi bu iki satırla güncellendi; tam eşitlik denetimi korunuyor.
8. **Test modu:** gerçek piksel yalnız S'nin `testwin.exe` penceresinden alınır; geri kalan her şey `synthetic: true` desendir. Kullanıcının ekranı test kanıtına girmez.

## Değerlendirilen seçenekler
| Seçenek | Karar | Gerekçe |
|---|---|---|
| Windows.Graphics.Capture | Hayır (şimdilik) | Tek kare için oturum, D3D cihazı ve GPU dokusu gerekir; sarı kenarlık ve izin akışı getirir. Sürekli yakalama hedef dışı |
| DXGI Desktop Duplication | Hayır | Monitör başına sürekli çoğaltma oturumu; tek kare için gereksiz kaynak |
| Windows App SDK TextRecognizer | Hayır | Copilot+ PC ve NPU gerektirir; bu bilgisayarda yok |
| Tesseract | Hayır | Ek ikili dosya ve yaklaşık 30–60 MB dil verisi; Türkçe doğruluğu Windows motorundan iyi değil; kurulum yükü |
| PaddleOCR / ONNX Runtime | Hayır | Yaklaşık 100 MB ve üzeri çalışma zamanı ve model; bellek bütçesine sığmıyor |
| Windows.Media.Ocr | **Evet** | Windows'ta hazır, yeni bağımlılık yok, ağ yok, kutular gerçek |

## Yeni bağımlılıklar
`image` 0.25 (MIT/Apache-2.0, etkin bakım). Yalnız `png`, `jpeg`, `webp` ve `bmp` özellikleri açık. Kilit dosyasına giren yeni paketler: `image-webp`, `zune-core`, `zune-jpeg`, `quick-error` (MIT/Apache-2.0/Zlib). `sha2` zaten ağaçtaydı.

## Sonuçlar
- `Windows.Media.Ocr`, Microsoft'un "paket kimliği gerektirebilir" listesinde. Gelecekte paketsiz süreçte çalışmazsa metin okuma "kullanılamıyor" der (VIS23-05).
- Bu bilgisayarda yalnız Türkçe tanıyıcı kurulu; İngilizce metin Türkçe tanıyıcıyla okunuyor (VIS23-01).
- Pencere karesi, pencerenin ekrandaki görüntüsüdür: üstteki başka bir pencere de kareye girer. Önizleme bu yüzden zorunludur.

## Kaynaklar
- [Windows.Media.Ocr](https://learn.microsoft.com/uwp/api/windows.media.ocr) · [Paketsiz uygulamalarda desteklenen API'ler](https://learn.microsoft.com/windows/apps/desktop/modernize/desktop-to-uwp-supported-api)
- [Windows AI Text Recognition](https://learn.microsoft.com/windows/ai/apis/text-recognition)
- [SetWindowDisplayAffinity](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity) · [Windows.Graphics.Capture interop](https://learn.microsoft.com/windows/win32/api/windows.graphics.capture.interop)
