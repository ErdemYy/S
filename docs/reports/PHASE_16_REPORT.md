# Phase 16 — S Voice Intelligence & Natural Language Control — Rapor

- **Durum:** **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-12-07; mevcut kapsamıyla). ADR-0026: **Kabul edildi**. Sürüm: `v0.9.0-beta.4` (kaynak pre-release).
- **Dal:** `feature/phase-16-voice-intelligence` (taban `1220507`, `v0.9.0-beta.3`). Commit, push, etiket ve yeni beta yok.
- **Tarih:** 2026-12-07
- **İlerleme günlüğü:** `docs/reports/PHASE_16_PROGRESS.md` · **Araştırma:** `docs/VOICE_ENGINE_CAPABILITIES.md`

## 1. Phase 15 kapanışı
ACCEPTED/CLOSED. Phase 15 `main`'e alındı (`1220507`), CI ve CodeQL yeşil, `v0.9.0-beta.3` kaynak pre-release. Ayrıntı `PHASE_16_PROGRESS.md`.

## 2. Yapılanlar
- **`crates/s-voice`** (yeni, katman 5; iç S crate bağımlılığı yok):
  - 12 durumlu oturum makinesi (Disabled → … → Completed/Cancelled/Error). Tek oturum; eski oturumun geç gelen sonucu yok sayılır.
  - Ayarlar ve doğrulama; ses varsayılan kapalı.
  - Sabit model kataloğu: sherpa-onnx 2.0.3 çalışma zamanı, Silero VAD, Whisper tiny/base/small/turbo, KWS. Her öğe kaynak, lisans, boyut ve SHA-256/git-blob SHA-1 taşır.
  - Onaylı kurulum: WinHTTP (yalnız HTTPS), CNG hash, `tar.bz2` izinli liste ile açma, geçici klasör → atomik taşıma. Silme iki adımlı.
  - WASAPI yakalama; test modunda sentetik WAV kaynağı. OneCore TTS, Windows'un dil etiketiyle.
  - `s-voice-worker.exe`: yalıtılmış yardımcı. sherpa-onnx C API'yi çalışma anında yalnız S'nin çalışma zamanı klasöründen yükler. Job Object (4 GiB, tek süreç), temiz ortam, JSON satırları. Boşta kapanır. Test modunda `--fixture`.
  - Servis: bas-konuş, sessizlikte bitirme, konuşma yok zaman aşımı, en uzun süre, mikrofon testi, gerçek düzey/dalga formu olayları, cümle cümle TTS (önden sentez), tekrar, sınırlı konuşma kipi, uyandırma sözcüğü ("Hey S"/"Hey Es", küçük arabellek), boşta bellekten çıkarma.
- **Diğer crate'ler:**
  - `s-island`: `ShortcutAction::Voice` (varsayılan boş = kapalı), `ActivityKind::Voice` (onay ve uyarının arkasında sabit).
  - `s-activity`: `IngestKind::VoiceSession` (yalnız süre + sonuç).
- **Kabuk:** 20 `voice_*` komutu (risk etiketi, Rust doğrulaması, çağıran pencere denetimi), 4 olay, audit, Timeline (isteğe bağlı), RegisterHotKey bas-konuş (Basılı tut / Aç-kapa). Island capability'sine yalnız başlat/bitir/iptal/sesi durdur eklendi.
- **UI ve entegrasyonlar:**
  - Asistan: mikrofon düğmesi, durum şeridi, gerçek dalga formu, Esc ile iptal, düzenlenebilir inceleme paneli (Gönder/Vazgeç), onay kartı açıkken "sesle onay yok" notu, sesli yanıt (TTS açıksa), tekrar ve sesi durdur.
  - Island: ses kapsülü (müzik görselleştiricisinden ayrı, gerçek mikrofon düzeyi) ve ses sekmesi (Bitir/İptal/Sesi durdur).
  - Ayarlar › Ses: aç/kapa, mikrofon ve Windows izni, mikrofon testi, bas-konuş kipi, kısayol, dil, inceleme, sınırlar, model yöneticisi (plan → onay → ilerleme → iptal → kaldır), TTS sesleri/hız/ses düzeyi/test, uyandırma sözcüğü, konuşma kipi, Timeline, boşta çıkarma, iş parçacığı, yardımcı süreç bilgisi.
  - Ayarlar › S Island › kısayollar: "Sesle sor (bas-konuş)".
  - S Command: "Sesle sor". Timeline: "Sesli komut (S) · sonuç".
- **Bağımlılıklar:** `tar` 0.4.46 (MIT/Apache-2.0, varsayılan özellikler kapalı), `bzip2` 0.6.1 (MIT/Apache-2.0) → `libbz2-rs-sys` 0.2.7 (saf Rust; lisans `bzip2-1.0.6`, `deny.toml`'a gerekçesiyle eklendi), `filetime` 0.2.30 (MIT/Apache-2.0). Hepsi bakımı süren projeler. Gerekçe: onaylanmış, hash'i doğrulanmış model arşivlerini dış `tar.exe` çağırmadan açmak. sherpa-onnx/onnxruntime derlemeye girmez (ADR-0026 §3).

## 3. Motorlar ve doğruluk durumu
| Parça | Bu makinede | Otomatik testte | Gerçek kullanım |
|---|---|---|---|
| Mikrofon (WASAPI) | 1 cihaz, izin: verildi | Açılmadı (sentetik WAV) | MANUAL (VOI-01) |
| STT (Whisper, sherpa-onnx) | Kurulu değil (izin gerekir) | Fikstür motoru | MANUAL (VOI-02) |
| VAD (Silero) | Kurulu değil | Enerji kapısı (fikstür) | MANUAL (VOI-03) |
| Uyandırma sözcüğü (KWS) | Kurulu değil | Fikstür algılayıcı | UNVERIFIED (VOI-04) |
| TTS (OneCore) | Yalnız tr-TR (Microsoft Tolga) | Gerçek sentez, sessiz oynatma | MANUAL (VOI-07) |

## 4. Testler (son kod üzerinde)
| Kontrol | Sonuç |
|---|---|
| `cargo fmt --all -- --check` | temiz |
| `cargo clippy --workspace --all-targets -- -D warnings` | temiz |
| `cargo test --workspace` | 404 geçti, 0 başarısız, 4 yok sayıldı (Phase 15: 380). `s-voice` 22, `s-desktop` 51 (bağlama üretimi dahil) |
| `pnpm build` (tsc + vite, `pnpm tauri build --no-bundle` içinde) | başarılı |
| `pnpm test:unit` | 45/45 (ses sözlüğü tr/en eşitliği ve UI'nin kullandığı her `voi.*` anahtarı dahil) |
| `node scripts/check-version.mjs` | `0.9.0-beta.3` tutarlı |
| `cargo deny check` | advisories, bans, licenses, sources ok |
| `pnpm audit --prod` | bilinen açık yok |
| `python scripts/third-party-notices.py` | 310 crate, 5 npm paketi |
| **qa-voice** (yeni) | **82/82 PASS** |
| qa-desktop-island | 106/106 PASS |
| qa-timeline-focus | 87/87 PASS |
| qa-assistant | 68/68 PASS |
| qa-native | 108/108 PASS + 3 MANUAL |

**qa-voice kapsamı:** gerçek `S.exe` + gerçek `s-voice-worker.exe` (fikstür kipi), izole `s-test-*` veri klasörü. Gerçek mikrofon açılmaz; ağa çıkılmaz.
- Varsayılanlar ve gizlilik: kapalı; kapalıyken başlatma reddi; yardımcı süreç ve model yok; sesle onay asla.
- 16 negatif girdi: aralıklar, bilinmeyen kimlik, KWS modelinin STT olarak seçilmesi, ducking, eski oturum, sahte jeton, uzun metin, desteklenmeyen dil.
- Kurulum: plan (boyut/lisans/ana makineler), çalışma zamanı olmadan model reddi, tek kullanımlık jeton, **bozuk indirmenin SHA-256 reddi ve diskte iz kalmaması**, audit.
- Bas-konuş → Asistan: dinleme, yardımcı S'nin çocuğu ve fikstür kipinde, meşgulken ikinci başlatma reddi, dalga formu, Island ses yuvası, Island'dan ses durumu okuma, transkript alma ve ayar yazma komutlarının reddi, gerçek düzey olayları (120 olay), transkriptin Asistan'a metin olarak ulaşması, durum sırası `listening → processingSpeech → thinking → completed`, transkriptin bir kez alınması.
- İnceleme: eylem sözcüğü → inceleme; panel, metin ve gerekçe; incelemedeyken gönderim yok; Vazgeç → iptal.
- İptal ve sessizlik: Esc ile iptal; iptal edilen oturumun sonucu düşer; sessizlik → "konuşma algılanmadı"; mikrofon testi yalnız düzey.
- Sesli yanıt: Türkçe ses testi, konuşuyor durumu, durdurma.
- Konuşma kipi: yanıt okunur, ardından 2. tur (`origin: conversation`), tur sınırında biter, iki tur da Asistan'a metin olarak gider.
- Uyandırma sözcüğü: bekleme durumu (küçük arabellek), kendiliğinden başlayan oturum **her zaman incelemeye düşer**, vazgeçince gönderim olmaz, kapatınca dinleyici kapanır.
- Timeline: kapalıyken kayıt yok; açıkken yalnız süre + sonuç (söz yok).
- Kalıcı gizlilik: veritabanında `RIFF`/`WAVE` baytı yok; audit'te transkript sözcüğü yok; S'nin yazdığı ses dosyası yok.
- Boşta: CPU < %1, yardımcı 15 sn boşta kapanır, ses kapatılınca oturum ve yardımcı biter.
- Ayarlar › Ses katalog listesi, temiz çıkış, kullanıcının gerçek S veri klasörü değişmedi.

**Eski paket kapsam matrisi:**
| Paket | Durum | Neden |
|---|---|---|
| qa-desktop-island | Çalıştı | Island `main.ts`, `desktop_cmd`, `s-island` kısayolları ve `ActivityKind` değişti. Beklenti güncellendi: artık 5 kısayol eylemi var; ses kısayolu varsayılan atanmamış (yeni kontrol eklendi, eskisi zayıflatılmadı). |
| qa-timeline-focus | Çalıştı | `s-activity` (`IngestKind::VoiceSession`) ve Timeline etiketi değişti. |
| qa-assistant | Çalıştı | Asistan oluşturucusu (gönderme akışı, onay kartı geri çağrısı) değişti. |
| qa-native | Çalıştı | Ortak IPC kabuğu (komut kaydı, capability'ler, `AppState`) değişti. Phase 15'ten kalan eskimiş şema beklentisi (v10, `orch_*` tabloları yok) v11 ve Phase 02–15 tablolarına güncellendi. Phase 16 şema değiştirmez. |
| qa-orchestration, qa-windows-control, qa-atlas-spatial, qa-automation, qa-knowledge, qa-ai, qa-storage, qa-workspaces, qa-projects, qa-system | Atlandı | Bileşen kodu ve beklentileri değişmedi. |

**Not:** Dört eski paket, son iki küçük `s-voice` değişikliğinden önceki derlemede koştu. Bu değişiklikler: konuşma kipinin 2. turunda `origin = conversation` ve test kipinde fikstür metninin 2. tura da verilmesi. İkisi de yalnız ses oturumu içindedir ve bu paketlerin kapsamına girmez. qa-voice, cargo testleri, fmt ve clippy son kod üzerinde koştu.

## 5. Performans (ölçüldü — fikstür motoruyla)
| Ölçüm | Sonuç |
|---|---|
| Ses kapalı | Yardımcı süreç yok, mikrofon kapalı, model yüklenmez |
| Boşta, ses açık, yardımcı yüklü | S süreç ağacı + yardımcı 174–182 MB özel çalışma kümesi; CPU %0,07–0,19 (16 mantıksal işlemci, 10 sn) |
| Konuşma sonu → Asistan (uçtan uca) | ~2,5 sn (1,4 sn ton + 0,6 sn sessizlik dahil; kalan ~0,5 sn) |
| Boşta çıkarma | Yardımcı ayarlanan sürede (15 sn) kapanır |
| Düzey olayı | Blok başına 24 zarf noktası; yalnız açık mikrofondan; çizim DOM'da, React yeniden çizimi yok |

Gerçek Whisper modeliyle RAM/CPU/gecikme ölçülmedi (VOI-13, MANUAL).

## 6. Güvenlik sınırları
Ayrıntı `SECURITY_MODEL.md` §28 ve `IPC_CONTRACTS.md` §23.
- Mikrofon yalnız açık kullanıcı eylemiyle açılır. Windows izni okunur, atlanmaz. Klavye kancası yok (RegisterHotKey).
- Ham ses yalnız bellektedir. SQLite, log, audit, Timeline ve Graphify'da ses yoktur.
- Sesle onay yoktur. Eylem sözcüğü olan, uyandırma sözcüğüyle başlayan veya "her zaman kontrol et" denmiş transkript gönderilmeden incelenir.
- Ses motoru eylem çalıştırmaz. Transkript Asistan'ın mevcut araç ve onay yolundan geçer.
- Model ve çalışma zamanı izinsiz indirilmez. Sabit katalog kullanılır, hash doğrulanır, iki adımlı akış uygulanır. Ücretli sağlayıcıya otomatik geçiş yoktur.
- Yardımcı süreç Job Object içinde çalışır; DLL yalnız S'nin çalışma zamanı klasöründen yüklenir.
- Türkçe ses yoksa Türkçe yanıt reddedilir. İngilizce ses Türkçe diye kullanılmaz.
- CSP gevşetilmedi. Island'ın ses yetkisi dört komutla sınırlıdır.

## 7. Riskler ve açık maddeler
`QA_OPEN_ITEMS.md` → VOI-01…13. Öne çıkanlar:
- **Gerçek kullanım MANUAL:** gerçek mikrofon, gerçek Whisper/VAD/KWS modelleri (indirme kullanıcı izni ister), gerçek ses çıkışı, gerçek kısayol tuşu.
- **UNVERIFIED:** "Hey S" belirteç dizisi gerçek `tokens.txt` ile denenmedi.
- **Uygulanmadı:** kısmi transkript (Whisper çevrimdışı), ducking, bulut STT/TTS. Home, Otomasyon ve AI Center ses öğeleri eklenmedi; onaylı ekranlar korundu.

**Manuel doğrulama önerisi:** Ayarlar › Ses → Sesli komutlar açık → "sherpa-onnx çalışma zamanı" ve "Whisper base" kurulumu (onay iletişim kutusu boyut, lisans ve kaynağı gösterir) → Asistan'da mikrofon düğmesi ile kısa bir Türkçe soru.

## 8. Ekran görüntüleri (yerel, Git dışı)
`apps/desktop/tests/out/phase16/`:
- `assistant-listening.png`: dinliyor, sentetik ses etiketi, dalga formu.
- `assistant-review.png`: eylem sözcüğü → inceleme paneli.
- `island-voice.png`: Island ses kapsülü.
- `settings-voice.png`: Ayarlar › Ses.

Görüntüler test verisidir (sentetik metin "QA16 …"); kişisel veri içermez.

## 9. Graphify
`graphify update .` çalıştı: yalnız AST, LLM yok, **token maliyeti 0**; 14 088 düğüm, 33 974 kenar.

Mimari belgeler değişti: MODULE_CATALOG, SECURITY_MODEL, IPC_CONTRACTS, ADR-0026. Politikaya göre semantik çıkarım otomatik çalıştırılmadı. Faz kapanışında, kullanıcı onaylarsa tek bir artımlı semantik çalıştırma yapılabilir.

## 10. Git durumu
- Dal `feature/phase-16-voice-intelligence`; kullanıcı kabulünden sonra commit'lendi (bkz. §11).
- Gizlilik taraması (değişen ve yeni dosyalar): mutlak kullanıcı yolu, e-posta, anahtar veya token yok. `tests/out/` Git dışı.
- Commit/push yalnız kullanıcı onayıyla. Phase 17'ye geçilmedi.

## 11. Kapanış (2026-12-07)
- Kullanıcı Phase 16'yı mevcut kapsamıyla kabul etti. VOI-01…13 açık kalır; gerçek mikrofon, Whisper, hoparlör ve "Hey S" **doğrulanmış sayılmaz**.
- **Revizyon listesi** (Phase 20A envanterine, 20C'de işlevsel revizyona): anlık/kısmi transkripsiyon (VOI-05), ducking (VOI-08), bulut STT/TTS sağlayıcıları (VOI-09), Home/Automation/AI Center ses entegrasyonları (VOI-10), Island bastırıldığında mikrofon göstergesi (VOI-12). Phase 20'de kullanıcı bütün ürünü ayrıntılı inceleyecek.
- Kapanış testleri son kod üzerinde (rapordan sonra kaynak kod değişmedi; yalnız belge ve sürüm numarası).
- Graphify: yalnız AST güncellemesi; ücretli semantik güncelleme kullanıcı kararıyla **yapılmadı** (token maliyeti 0).
- Commit'ler: `S: s-voice — …` + bu kapanış commit'i; `main`'e fast-forward, `git push origin main`, etiket `v0.9.0-beta.4` (kaynak pre-release, varlık yok). Push sonrası CI/CodeQL sonucu `PHASE_17_PROGRESS.md` §1'de.

**S — PHASE 16 VOICE INTELLIGENCE ACCEPTED / CLOSED**
