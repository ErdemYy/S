# Voice Engine — Yetenek ve Seçim Araştırması (Phase 16A)

- **Tarih:** 2026-12-06 · **Kapsam:** Phase 16 (ADR-0026)
- **Yöntem:** resmî belgeler ve proje sayfaları (aşağıdaki kaynaklar) ile bu makinenin **salt okunur** envanteri (kayıt defteri ses/tanıyıcı listesi, CPU/GPU adı). Mikrofon açılmadı, ses kaydedilmedi, model indirilmedi, ücretli API çağrılmadı.
- **Gösterim:** **R** resmî belgede · **Y** bu makinede doğrulandı · **M** gerçek mikrofon/model ile manuel doğrulama bekliyor · **D** desteklenmiyor / belgelenmemiş · **?** belirsiz (kaynaklar çelişkili veya eksik).

## 0. Bu makine (salt okunur envanter)
| Öğe | Değer |
|---|---|
| CPU / GPU | AMD Ryzen 7 7735HS (8 çekirdek / 16 iş parçacığı) · Radeon iGPU · NVIDIA RTX 4050 Laptop **Y** |
| Kurulu OneCore TTS sesleri | yalnız **Microsoft Tolga – Turkish (Turkey)** **Y** (İngilizce OneCore sesi kurulu değil) |
| Kurulu OneCore konuşma tanıyıcıları | **yok** (`Speech_OneCore\Recognizers\Tokens` boş) **Y** |
| Derleme araçları | VS 2022 Build Tools var; bağımsız `cmake` PATH'te yok **Y** |

Bu, "Windows yerleşik STT her makinede vardır" varsayımının **yanlış** olduğunu gösterir. S, tanıyıcı yoksa bunu `Unavailable` olarak gösterir, uydurma sonuç üretmez.

## 1. STT (konuşmadan metne)

| Aday | TR | EN | Çevrimdışı | Model boyutu | CPU / GPU | RAM (yaklaşık) | Akış (partial) | Windows | İzin | Lisans (kod / ağırlık) | Kurulum | Not |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| **Windows.Media.SpeechRecognition (WinRT)** | Dikte/serbest metin **uzak servis** (R); yerel yalnız liste/SRGS dilbilgisi ve dil paketi kuruluysa | aynı | Serbest dikte **hayır** (R) | Dil paketi | CPU | düşük | Evet (`HypothesisGenerated`) | Win10/11 | Mikrofon + "Çevrimiçi konuşma tanıma" gizlilik ayarı | Sistem | Dil paketi | Bu makinede tanıyıcı yok **Y**; serbest dikte buluta gider → varsayılan **değil** |
| **Windows Speech Recognition (SAPI, klasik)** | ? | Evet | Evet | Sistem | CPU | düşük | Evet | Win11'de **kullanımdan kaldırıldı**, Voice Access ile değiştirildi (R) | Mikrofon | Sistem | — | Geleceği yok → **reddedildi** |
| **Voice Access** | Türkçe listede yok (R, eksik liste) | Evet | Evet | — | — | — | — | Win11 22H2+ | — | Sistem | — | Uygulamalara API sunmaz → **kapsam dışı** |
| **OpenAI Whisper (model)** | Evet, çok dilli | Evet | Evet | tiny 75 MB · base 142 MB · small 466 MB · medium 1,5 GB · large-v3-turbo 1,6 GB (q5_0 ≈ 547–574 MB) (R) | CPU; GPU isteğe bağlı | ~modelin 1,2–2 katı | **Doğal akış yok**; VAD segmentleri / kayan pencere ile yaklaşık partial | Evet | Mikrofon | MIT / MIT (R) | Model indir | TR WER: large-v3-turbo için yayımlanmış kıyaslar %12–19 aralığında (yazarların kendi ölçümü, R?) — **S'de ölçülecek (M)** |
| **whisper.cpp** | Whisper'ın | ← | Evet | ggml dosyaları | CPU (AVX2), CUDA/Vulkan isteğe bağlı | ← | Yaklaşık | Evet | ← | MIT | C++ derleme (cmake) gerekli | Tek görev için iyi, ancak VAD/KWS/TTS için ayrı motor ister |
| **sherpa-onnx** (k2-fsa) | Whisper ONNX modelleri ile (R) | Whisper + akışlı Zipformer (yalnız EN/ZH vb.) | Evet | Whisper int8 ONNX: tiny ≈ 100 MB … turbo ≈ 1 GB (R) | CPU (onnxruntime); GPU isteğe bağlı | ← | EN için gerçek akış; TR için yaklaşık | Win x64/arm64 hazır derleme (R) | Mikrofon | **Apache-2.0** (R) · ağırlıklar modele göre (Whisper MIT, Silero VAD MIT) | Resmî Rust crate `sherpa-onnx` (C API sarmalayıcı, statik bağlama, R) | **Aynı kütüphanede STT + Silero VAD + anahtar kelime tespiti** |
| **Vosk** | Küçük TR modeli (R?) | Evet | Evet | 40–50 MB | CPU | düşük | Evet | Evet | Mikrofon | Apache-2.0 | Kolay | TR doğruluğu Whisper'ın belirgin altında (R?) → yedek aday |
| **OpenAI / Azure bulut STT** | Evet | Evet | **Hayır** | — | — | — | Azure: evet | — | Ses dışarı gider | Ticari, ücretli | API anahtarı | Yalnız isteğe bağlı, ayrı izin, otomatik geçiş **yok** |

**Seçim:** **sherpa-onnx + Whisper çok dilli model** (varsayılan öneri: `small` dengeli; `base` hızlı; `turbo` doğru ama ağır). Gerekçe: tek yerel çalışma zamanı STT + VAD + KWS'yi kapsar (birden fazla ağır motor yok), Apache-2.0, Windows hazır derlemesi, resmî Rust sarmalayıcısı. TR'de gerçek akış yok → partial transkript **yalnız** VAD segmenti bittikçe veya ölçülen gecikme izin verirse kayan pencere ile gösterilir; bu UI'da "taslak" olarak işaretlenir.

## 2. TTS (metinden konuşmaya)

| Aday | TR | EN | Çevrimdışı | Boyut | Akış | Lisans | Not |
|---|---|---|---|---|---|---|---|
| **Windows OneCore (WinRT `SpeechSynthesizer`)** | **Microsoft Tolga** (erkek; tek TR ses, R + **Y**) | Dil paketiyle (bu makinede yok **Y**) | Evet | 0 (sistem) | Cümle bazında S akıtır | Sistem | **Varsayılan.** İndirme yok. Ses listesi dil etiketiyle gösterilir; İngilizce ses Türkçe gibi sunulmaz |
| Anlatıcı Doğal Sesleri | Dil listesine bağlı | Evet | Evet (indirilir) | ~100 MB+ | — | Sistem | Uygulamalara açık API olarak belgelenmemiş (?) → kapsam dışı |
| **Piper** (sherpa-onnx ile çalışabilir) | `tr_TR-dfki` (veri **CC BY-NC-SA 4.0**, ticari değil, R), `tr_TR-fahrettin` (veri lisansı doğrulanamadı, ?) | Çok sayıda | Evet | 20–60 MB | Evet | Kod MIT; ses veri lisansı sese göre | Lisans belirsizliği nedeniyle **Phase 16'da yok**; ileride yalnız lisansı doğrulanmış sesler |
| Azure / OpenAI bulut TTS | Evet | Evet | Hayır | — | Evet | Ücretli | İsteğe bağlı; maliyet gösterilir; ses klonlama **yok** |

## 3. Wake word ("Hey S" / "Hey Es")

| Aday | Özel kelime | TR telaffuz | Boyut | Lisans | Durum |
|---|---|---|---|---|---|
| **sherpa-onnx açık sözlüklü KWS** | Evet, yeniden eğitim yok (anahtar kelime dosyası + eşik/güçlendirme, R) | Hazır KWS modelleri İngilizce/Çince; "Hey S" ≈ İngilizce "hey ess" olarak yazılabilir — TR aksanı **M** | ~3–20 MB | Apache-2.0 | **Seçildi (deneysel)**: aynı çalışma zamanı, küçük model, büyük STT modeli kullanılmaz |
| openWakeWord | Eğitimle | Eğitim verisine bağlı | ~1–5 MB | Kod Apache-2.0; **hazır modeller CC BY-NC-SA 4.0** (R) | Eğitim hattı ve lisans yükü → reddedildi |
| Picovoice Porcupine | Konsolda eğitim | **Türkçe desteklenmiyor** (R); ücretsiz katman sonlandı raporu (?) | küçük | Ticari, AccessKey | Reddedildi |
| Büyük STT ile sürekli tanıma | — | — | yüzlerce MB | — | **Yasak** (gizlilik + CPU) |

Wake word **varsayılan kapalıdır**, bir kimlik doğrulama yöntemi değildir, yalnız küçük halka tampon kullanır; kapatılınca mikrofon akışı tamamen bırakılır. Doğruluğu ölçülemezse özellik "deneysel" kalır; Push-to-Talk her zaman çalışır.

## 4. VAD ve ses girişi
- **Silero VAD** (MIT, ~2 MB, sherpa-onnx içinde, R): konuşma sonu, sessizlikte kapanma, maksimum süre.
- **Mikrofon:** Windows Core Audio (WASAPI paylaşımlı yakalama, `IMMDeviceEnumerator`, cihaz değişikliği bildirimleri). Mevcut `windows` crate'i yeterli; yeni ses kütüphanesi gerekmez. Müzik görselleştiricisinin **loopback** yakalamasından tamamen ayrıdır.
- **İzin:** Windows "Mikrofon erişimi → masaüstü uygulamaları" kapalıysa yakalama `E_ACCESSDENIED` döner → S `PermissionRequired` gösterir ve Ayarlar bağlantısı verir; izni atlamaz.

## 5. Seçilen en küçük kombinasyon
| Görev | Motor | İndirme | Varsayılan |
|---|---|---|---|
| Mikrofon | WASAPI (mevcut `windows` crate) | yok | kapalı |
| VAD | Silero VAD (sherpa-onnx) | ~2 MB, kullanıcı onayıyla | — |
| STT | Whisper çok dilli (sherpa-onnx, int8 ONNX) | 100 MB–1 GB, kullanıcı onayıyla, SHA-256 doğrulamalı | model yok → STT `Unavailable`, uygulamanın geri kalanı çalışır |
| TTS | Windows OneCore | yok | kapalı (sesli yanıt isteğe bağlı) |
| Wake word | sherpa-onnx KWS | ~3–20 MB, onayla | kapalı, deneysel |
| Bulut | OpenAI/Azure (Phase 11 kimlik altyapısı) | — | kapalı; ayrı ses izni; otomatik geçiş yok |

**Yerleştirme:** ağır çıkarım ana süreçte değil, ayrı bir yardımcıda (`s-voice-worker.exe`, Phase 08 `s-knowledge-parse` kalıbı): çökme/bellek S'yi etkilemez, boşta kaldığında süreç tamamen sonlanır (model RAM'i geri verilir), iş parçacığı sayısı sınırlanır. Ağırlıklar S.exe'ye gömülmez; `data_dir/voice/models/` altında tutulur.

**Tedarik zinciri:** sherpa-onnx crate'i derleme sırasında hazır kütüphane arşivi indirebilir. S bunu kabul etmez: arşiv sürümü sabitlenir, SHA-256 doğrulanır ve `SHERPA_ONNX_LIB_DIR` ile verilir; `cargo deny` + lisans bildirimi güncellenir.

## 6. Riskler / açık
- TR Whisper doğruluğu ve gecikmesi bu makinede **ölçülmedi** (M). CPU'da `small` için gerçek zamanlı oranın < 1 olması beklenir ama ölçülmeden PASS denmez.
- KWS'nin Türkçe "Hey S" telaffuzunda yanlış pozitif/negatif oranı **M**.
- Tolga dışında TR ses yok; İngilizce yanıt için İngilizce ses paketi kurulu değilse EN TTS `Unavailable`.
- Akış partial'ları TR için yaklaşık; UI "taslak" etiketi gösterir.

## Kaynaklar
- Microsoft: [SpeechRecognizer.SupportedTopicLanguages](https://learn.microsoft.com/en-us/uwp/api/windows.media.speechrecognition.speechrecognizer.supportedtopiclanguages), [Konuşma tanıyıcı dilini belirtme](https://learn.microsoft.com/en-us/windows/apps/design/input/specify-the-speech-recognizer-language), [Anlatıcı sesleri (Ek A)](https://support.microsoft.com/en-us/Accessibility/windows/narrator/appendix-a-supported-languages-and-voices), [Voice Access güncellemeleri](https://support.microsoft.com/en-US/accessibility/windows/voice-access/history-of-voice-access-updates), WSR kaldırma: [Windows Central](https://www.windowscentral.com/software-apps/windows-11/microsoft-moves-on-from-speech-recognition-on-windows-11)
- Whisper / whisper.cpp: [ggml modelleri](https://huggingface.co/ggerganov/whisper.cpp), [modeller README](https://raw.github.com/ggerganov/whisper.cpp/master/models/README.md), TR ince ayar kıyasları: [selimc/whisper-large-v3-turbo-turkish](https://huggingface.co/selimc/whisper-large-v3-turbo-turkish), [ysdede/whisper-khanacademy-large-v3-turbo-tr](https://huggingface.co/ysdede/whisper-khanacademy-large-v3-turbo-tr)
- sherpa-onnx: [depo](https://github.com/k2-fsa/sherpa-onnx), [C API](https://k2-fsa.github.io/sherpa/onnx/c-api/html/c-api_8h.html), [KWS](https://k2-fsa.github.io/sherpa/onnx/kws/index.html), [Rust crate](https://docs.rs/sherpa-onnx), lisans: [ecosyste.ms](https://awesome.ecosyste.ms/projects/github.com%2Fk2-fsa%2Fsherpa-onnx)
- Piper TR: [piper-voices tr_TR](https://huggingface.co/rhasspy/piper-voices/tree/v1.0.0/tr/tr_TR), [dfki MODEL_CARD](https://huggingface.co/rhasspy/piper-voices/blob/6fb8245d6d27fef8988272e0c8e9f5018da1bbbf/tr/tr_TR/dfki/medium/MODEL_CARD)
- Wake word: [openWakeWord modelleri](https://huggingface.co/davidscripka/openwakeword), [Porcupine](https://github.com/Picovoice/porcupine), [Picovoice ücretsiz katman raporu](https://community.home-assistant.io/t/fyi-picovoice-confirmed-free-tier-accesskeys-will-stop-working-after-june-30-2026/1012744)
