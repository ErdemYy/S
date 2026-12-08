# ADR-0026 — Phase 16 S Voice Intelligence (`s-voice`)

- **Durum:** **Kabul edildi** (kullanıcı onayı, 2026-12-07; Phase 16 mevcut kapsamıyla kabul edildi). Aşağıdaki "Uygulama notları" kararlardan ayrılan noktalar için bağlayıcıdır.
- **Tarih:** 2026-12-06
- **İlgili:** ADR-0005 (gizli bilgiler), ADR-0007 (uydurma veri yok), ADR-0021 (Assistant onay kartları), ADR-0023 (Island, mikrofon yok kuralı), ADR-0017 (yardımcı süreç kalıbı), ADR-0018 (yalıtılmış ayrıştırıcı)
- **Araştırma:** `docs/VOICE_ENGINE_CAPABILITIES.md`

## Bağlam
Kullanıcı S'yi sesle kullanmak istiyor: Push-to-Talk, TR/EN konuşma tanıma, sesli yanıt, isteğe bağlı "Hey S". Kısıtlar:
- mikrofon kullanıcı açıkça başlatmadan açılmaz;
- ham ses hiçbir kalıcı yere (SQLite, log, audit, Graphify, crash raporu) yazılmaz;
- model izinsiz indirilmez, S.exe'ye gömülmez;
- sesle gelen "evet/tamam" yüksek riskli onay sayılmaz; wake word kimlik doğrulama değildir;
- ücretli sağlayıcıya otomatik geçiş yoktur;
- ikinci bir araç kaydı veya konuşma motoru yoktur.

Bu makinede Windows'un yerel konuşma tanıyıcısı kurulu değildir; WinRT serbest dikte bulut servisine gider. Tek yerel TR TTS sesi Microsoft Tolga'dır.

## Karar
1. **Yeni crate `s-voice` (katman 5)** — saf durum makinesi, ayarlar, model kataloğu, oturum kuralları; Windows bağımlı kısımlar (WASAPI yakalama, OneCore TTS) `cfg(windows)` modüllerinde. Bağımlılıklar: *(uygulamada iç S crate bağımlılığı yoktur; kalıcılık/audit/Timeline kabuğun `Host` trait'iyle — bkz. Uygulama notları).* Assistant'a bağımlı değildir: transkript kabukta mevcut Assistant oturumuna **metin olarak** verilir.
2. **Motorlar (en küçük kombinasyon):**
   - Mikrofon: Core Audio WASAPI paylaşımlı yakalama (mevcut `windows` crate). Loopback görselleştiricisinden ayrı.
   - STT + VAD + wake word: **sherpa-onnx** (Apache-2.0) ile Whisper çok dilli int8 ONNX + Silero VAD + açık sözlüklü KWS. Ağır çıkarım ayrı yardımcı süreçte (`s-voice-worker.exe`): boşta kalınca süreç biter, model RAM'i geri verilir; iş parçacığı sınırlı.
   - TTS: Windows OneCore `SpeechSynthesizer` (indirme yok). Sesler gerçek dil etiketiyle listelenir.
   - Bulut STT/TTS: isteğe bağlı, Phase 11 Credential Manager altyapısı; ses gönderimi ve metin gönderimi ayrı izinler; maliyet ve veri akışı gösterilir. **Bu fazda uygulanmadı (VOI-09).**
3. **Ses motoru çalışma zamanı derlemeye girmez.** `sherpa-onnx-sys` crate'i derleme sırasında hazır arşivi hash doğrulaması olmadan indirir; Windows statik derlemesi `/MT` CRT ister. Bu nedenle crate kullanılmaz. Sherpa-onnx'in paylaşımlı Windows derlemesi (`v2.0.3`, `win-x64-shared-MD-Release-no-tts-lib`, SHA-256 GitHub sürüm meta verisinden), modellerle aynı onaylı indirme akışıyla `data_dir/voice/runtime/` altına kurulur. Yardımcı süreç DLL'i çalışma anında yükler (`LoadLibraryExW`, yalnız bu klasör). C API yapıları sabit sürümün resmî Rust bağlamalarından alınır (Apache-2.0, atıfla). CI ve normal derleme ağ erişimi gerektirmez.
4. **Model yönetimi:** katalog sabit (kaynak URL, lisans, boyut, SHA-256). İndirme yalnız kullanıcının ayrı onayıyla (plan → onay → yürütme), doğrulanmamış dosya kullanılmaz, silme iki adımlı. Model yoksa STT `Unavailable`; uygulamanın geri kalanı etkilenmez.
5. **Durum makinesi:** Disabled, Ready, WaitingForWakeWord, Listening, ProcessingSpeech, TranscriptReview, Thinking, AwaitingApproval, Speaking, Completed, Cancelled, Error. Aynı anda tek mikrofon oturumu. Her oturumun kimliği vardır; iptal edilen oturumun geç gelen transkripti yok sayılır.
6. **Güvenlik:** Voice Engine Windows/Git/dosya/AI CLI eylemi çalıştırmaz; yalnız Assistant'ın mevcut yetenek ve onay yolları. Düşük güvenli transkript önce düzeltme önizlemesi gösterir. Yüksek riskli onay sesle verilemez (ekrandaki kart gerekir). Benzer adlar (proje/uygulama) belirsizse sorulur.
7. **Gizlilik:** varsayılan kapalı — sürekli dinleme, wake word, ham ses saklama, ses geçmişi, dış ses gönderimi, telemetri, arka plan transkripsiyonu. Ses yalnız bellekte, oturum bitince sıfırlanır. Transkript Assistant konuşma gizlilik ayarına uyar. Çıkışta, izin geri alınınca ve cihaz değişince temizlik.
8. **Kısayol:** Phase 13 global kısayol altyapısı (RegisterHotKey); klavye kancası/keylogging yok; çakışma raporlanır; AltGr kombinasyonları önerilmez.
9. **Göstergeler:** mikrofon açıkken her zaman görünür gösterge (Island; Island bastırılmışsa ana pencere/tepsi). Gerçek dalga formu yalnız gerçek mikrofon verisinden; dekoratif animasyon ayrıdır; reduced motion. *(Island bastırıldığında ana pencere/tepsi göstergesi kısmi — VOI-12.)*

## Sonuçlar
- Otomatik QA gerçek ortam sesini kaydetmez: sentetik PCM (dosyadan/üretilmiş) test modunda sanal giriş olarak verilir. Gerçek mikrofon, gerçek model doğruluğu ve TR wake word MANUAL.
- Derlemede sherpa-onnx/onnxruntime yok; çalışma zamanı kullanıcı onayıyla indirilir. Arşiv açmak için `tar` + `bzip2` (saf Rust arka uç) gerekebilir — gerekçe ve lisans rapora yazılır.
- Model kaynakları değişmez URL'lerle sabitlenir: Whisper için Hugging Face yansısının commit kimliği + dosya başına LFS SHA-256; Silero VAD ve KWS için resmî digest / `checksum.txt`.
- ~~Partial transkript TR'de yaklaşık; UI "taslak" etiketi gösterir.~~ Uygulamada kısmi transkript yoktur (Whisper çevrimdışı; VOI-05).

## Uygulama notları (2026-12-07)
Uygulamanın kararlardan ayrıldığı noktalar:
- **Bağımlılıklar:** `s-voice` hiçbir iç S crate'ine bağımlı değildir. Kalıcılık (ayarlar `app_meta` içinde `voice.settings`), audit, Timeline ve tam ekran bilgisi kabuğun `Host` trait'i üzerinden gelir. Böylece motor ile kabuk arasında döngü oluşmaz. Dış bağımlılıklar: `tar` 0.4 (varsayılan özellikler kapalı) ve `bzip2` 0.6. `bzip2`, saf Rust `libbz2-rs-sys` arka ucunu kullanır (lisans `bzip2-1.0.6`, `deny.toml`'a gerekçesiyle eklendi). İkisi de yalnız onaylanmış ve hash'i doğrulanmış arşivleri açmak için kullanılır.
- **İndirme:** WinHTTP yalnız HTTPS'le çalışır; HTTPS'ten HTTP'ye yönlendirme reddedilir. Hash CNG ile hesaplanır: SHA-256, Hugging Face LFS dışı dosyalarda git blob SHA-1. Test modunda indirme `voice-fetch.bin` dosyasından okunur, ağa çıkılmaz.
- **Kısmi transkript yok:** Whisper çevrimdışı tanıyıcıdır. UI yalnız gerçek düzeyi/dalga formunu ve son transkripti gösterir (VOI-05).
- **Bulut STT/TTS ve ducking uygulanmadı** (VOI-08, VOI-09). Ducking ayarı `true` kaydedilemez.
- **Kısayol:** `ShortcutAction::Voice`, Phase 13 kısayol kümesine eklendi. Varsayılan boştur, yani kapalı. Basılı tut kipinde yalnız kayıtlı tuşun durumu, yalnız dinlerken sorgulanır.
- **Island:** `ActivityKind::Voice` onay ve uyarının hemen arkasında sabittir; sıralanamaz. Island'ın ses yetkisi yalnız başlat/bitir/iptal/sesi durdur komutlarıdır.

## Kabul notu (2026-12-07)
Kullanıcı Phase 16'yı mevcut kapsamıyla kabul etti. Gerçek mikrofon, gerçek Whisper/VAD/KWS modelleri, hoparlör çıkışı ve "Hey S" algılaması **doğrulanmadı**; VOI-01…13 açık kalır. Revizyon listesine alınanlar (Phase 20A/20C'de değerlendirilir): anlık (kısmi) transkripsiyon (VOI-05), ducking (VOI-08), bulut ses sağlayıcıları (VOI-09), Home/Automation/AI Center ses entegrasyonları (VOI-10), tam ekranda mikrofon göstergesi (VOI-12).

## Phase 20A ekleri (2026-12-08, öneri)
- **Geçici metin (VOI-05):** Whisper, konuşma sürerken biriken ses üzerinde aralıklı olarak yeniden çalışır. Yalnız ekranda gösterilir; Asistan'a son metin gider.
- **Ducking (VOI-08):** Windows'un kendi iletişim kısması kullanılır. S hiçbir uygulamanın ses düzeyini değiştirmez.
- **Dış konuşma tanıma (VOI-09):** OpenAI `POST /v1/audio/transcriptions`, model `gpt-transcribe`.
  - Varsayılan kapalıdır. Yalnız `voice_plan_cloud` → onay penceresi → `voice_execute_cloud` ile açılır; ayar kaydı açamaz.
  - Anahtar, Asistan'ın Credential Manager kaydıdır. Adres sabittir, özel uç nokta kullanılmaz.
  - Her cümle için tek istek gönderilir. Yeniden deneme ve sessizce başka motora geçme yoktur.
  - Uyandırma sözcüğüyle başlayan oturum, mikrofon testi ve sessizlik hiçbir zaman gönderilmez.
  - Gerçek ücretli istek yapılmadı; doğrulama sentetik yerel sunucuyladır. Dış seslendirme (TTS) eklenmedi.
