# S — Brand Review Studio

Phase 01A marka ve tasarım temelini gerçek tarayıcıda incelemek için hazırlanmış **izole bir laboratuvar**. Final S uygulaması değildir; sistem verisi okumaz, ağa çıkmaz. İçindeki örnek içerikler "örnek / tasarım önizlemesi" olarak işaretlidir.

## Başlatma

Gereksinim: Python 3 (yalnızca statik dosya sunucusu için). Ek paket kurulmaz.

```powershell
# depo kökünden; yalnızca bu bilgisayardan erişilir (127.0.0.1)
python -m http.server 5173 --bind 127.0.0.1 --directory design
```

Tarayıcıda açın: **http://127.0.0.1:5173/studio/**

URL parametreleri (isteğe bağlı): `?theme=light` · `?theme=dark` · `?motion=reduced`.
Durdurmak için terminalde `Ctrl+C`.

> Neden sunucu? Stüdyo `tokens.json`, SVG'ler ve fontları `fetch` ile okur. `file://` üzerinden açıldığında tarayıcılar bunu engeller.

## İçerik
Kapak · 01 Logo konseptleri (varyantlar, boyut merdiveni 16–256 px, 16 px piksel önizleme) · 02 Windows görev çubuğu ve tepsi · 03 Renk (primitifler, iki temada semantik roller, Signal kuralları, canlı kontrast) · 04 Tipografi · 05 İkonografi · 06 Yüzeyler/derinlik ve AvailabilityValue · 07 S Dock · 08 Command Palette (`Ctrl+K`) · 09 S Island · 10 Hareket · 11 Karar bekleyenler.

Üst çubuk: Tema (Sistem/Koyu/Açık) · Hareket (Sistem/Tam/Azaltılmış) · Yoğunluk (Sıkı/Rahat/Geniş). Tercihler ve logo notunuz yalnızca bu tarayıcının `localStorage` alanında saklanır.

## Kaynaklar
| Yol | Ne |
|---|---|
| `design/tokens/tokens.json` | Token kaynağı → `node design/tokens/build.mjs` |
| `design/brand/build-logos.mjs` | Logo geometrisi → `design/brand/logos/*.svg` |
| `design/brand/build-icons.mjs` | İkon geometrisi → `design/brand/icons/` |
| `design/brand/contact-sheet.html` | Hızlı logo boyut tablosu (`?only=a,b`) |
| `design/fonts/` | Inter, Space Grotesk, JetBrains Mono + OFL lisansları |

## Testler ve ekran görüntüleri
Sunucu çalışırken:

```powershell
node design/studio/tests/qa.mjs
```

Headless Microsoft Edge'i Chrome DevTools Protocol ile sürer; ek bağımlılık gerektirmez (Node ≥ 22). Şunları yapar:
- 1280×720, 1920×1080, 2560×1440, 1920×1080 @%150 ve açık tema yapılandırmalarında stüdyoyu açar.
- Her yapılandırmada konsol/ağ hatası, kırık görsel, font yüklemesi, Türkçe glif ve büyük harf dönüşümü, yatay taşma ve kontrast kontrollerini çalıştırır.
- Klavye, Dock, Palette, Island, L3 diyaloğu, logo varyantları, hareket demoları ve azaltılmış hareket testlerini yapar.
- Görüntüleri `design/studio/screenshots/` klasörüne, sonuçları `tests/qa-results.json` dosyasına yazar.

`S_EDGE_PATH` ortam değişkeni Edge yolunu değiştirir.
