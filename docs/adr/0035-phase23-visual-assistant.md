# ADR-0035 — Phase 23 S Vision: görüntülü model isteği ve paylaşım onayı

- **Durum:** Kabul edildi (kullanıcı kararı, teknik kapsam, 2026-12-09; nihai ürün incelemesi bütün genişleme fazlarından sonra)
- **Tarih:** 2026-12-09
- **İlgili:** ADR-0005, ADR-0006, ADR-0021 (Asistan dış gönderim onayı), ADR-0025 (AI görevleri), ADR-0034
- **Belge:** `docs/VISION_ARCHITECTURE.md` §8, `docs/VISION_PRIVACY_MODEL.md` §2–3

## Bağlam
Görüntü analizi bir model gerektirir. Dış sağlayıcıya giden ekran görüntüsü geri alınamaz. Model desteği modele göre değişir. Claude Code veya Codex aboneliği API erişimi anlamına gelmez.

## Karar
1. **Yeni Asistan motoru yok.** `s-assistant::visual`, Phase 11 sağlayıcı bağdaştırıcılarını kullanır: Ollama, OpenAI, Anthropic, Gemini, OpenAI uyumlu. Mesaja `ImagePart` eklendi. Görüntü taşıyan istekler 10 MB'lık büyük istek sınırıyla gönderilir.
2. **Görüntü desteği yalnız gerçek bilgiyle:**
   - Ollama `/api/show` `capabilities` alanı,
   - Anthropic model bilgisi `capabilities.image_input`,
   - OpenAI ve Gemini için belgelenmiş liste,
   - bunların dışındaki her şey "bilinmiyor".
   "Bilinmiyor" ve "hayır" durumunda görüntü seçeneği kapalıdır; yalnız metin gönderilebilir.
3. **Plan → onay → tek istek.** `visual_plan` hiçbir şey göndermez, 5 dakikalık tek kullanımlık bir jeton üretir. Jeton sağlayıcı, model, uç nokta, sistem metni, istem ve görüntü SHA-256'sına bağlıdır. Gönderimden önce görüntü yeniden üretilir ve karşılaştırılır. OpenAI uyumlu uç nokta değiştiyse jeton reddedilir.
4. **Araç yok, yeniden deneme yok, yedek sağlayıcı yok.** Model bir araç çağrısı uydurursa çağrı atılır. Hata kullanıcıya gösterilir.
5. **Yerel model de aynı onaydan geçer.** Onay ekranı "bu bilgisayarda çalışacak" der; ücret yoktur.
6. **Ücret dürüstlüğü.** Görüntü token tahmini yalnız yayımlanmış formülü olan sağlayıcılar için verilir (Anthropic 28 px yama, Gemini 768 px karo). S fiyat göstermez; "hesabınızdaki tarife geçerli" der.
7. **Sonuçla yapılabilecekler.** Yanıt şunlara dönüşebilir:
   - Bilgi'de not (onayla),
   - AI Center'da salt okunur görev taslağı (çalıştırma onayları değişmez),
   - geçmiş kaydının projeye bağlanması.
   Görüntüde görünen komut çalıştırılmaz, terminale yazılmaz.
8. **Asistan ve Ses yalnız yol gösterir.** `Intent::Vision` yerel kalır, bağlantı üretir ve yakalama yapmaz. Sesle onay verilemez.
9. **Testte gerçek sağlayıcı yok.** `S_TEST_VISION_PORT` yalnız test modunda ve yalnız 127.0.0.1'e gider. Değişken yoksa test modunda dış istek reddedilir (`errors.vision.testOnly`).

## Değerlendirilen seçenekler
- **Varsayılan yerel multimodal model:** reddedildi. Birkaç GB disk ve RAM gerektirir; bu bilgisayarın bütçesine sığmaz. S model indirmez.
- **Yalnız OCR metnini göndermek:** desteklenir ve görüntüsüz sağlayıcılar için varsayılandır. Ama grafik ve arayüz incelemesi görüntü ister.
- **Asistan sohbetine görüntü eklemek:** reddedildi. Araç çağrıları ve çok turlu bağlam onay bağını zayıflatır. Vision istekleri tek turludur.

## Sonuçlar
- Gerçek sağlayıcılarla görüntü isteği bu fazda denenmedi; yalnız sentetik sunucuyla doğrulandı (VIS23-04).
- Belgelenmiş liste zamanla eskir; yeni bir model "bilinmiyor" görünür. Ollama ve Anthropic için "sor" düğmesi vardır.

## Kaynaklar
- [Ollama: model bilgisi](https://docs.ollama.com/api-reference/show-model-details) · [Ollama: görüntü](https://docs.ollama.com/capabilities/vision)
- [Anthropic: vision](https://platform.claude.com/docs/en/build-with-claude/vision)
- [OpenAI: images and vision](https://developers.openai.com/api/docs/guides/images-vision)
- [Gemini: image understanding](https://aistudio.google.com/docs/image-understanding)
