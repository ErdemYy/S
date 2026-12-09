# S Vision — Mimari (Phase 23)

İlgili: ADR-0034 (yakalama, görüntü ve metin tanıma), ADR-0035 (görüntülü model isteği ve onay) · Gizlilik: `docs/VISION_PRIVACY_MODEL.md` · Kılavuz: `docs/guides/S_VISION_GUIDE_TR.md`

## 1. Amaç ve sınır
S Vision, kullanıcının seçtiği tek bir görüntüyü (alan, ekran, pencere veya dosya) bellekte tutar, düzenler, metnini bu bilgisayarda okur ve isterse onaylanmış tek bir istekle bir modele sorar.

S Vision şunları yapmaz:
- sürekli ekran izleme,
- video,
- uzaktan görüntü alma,
- fare veya klavye denetimi,
- otomatik dış gönderim.

Ayrı bir Asistan motoru yoktur: model isteği Phase 11 sağlayıcı bağdaştırıcılarından geçer.

## 2. Bileşenler ve katmanlar
| Bileşen | Katman | Görev |
|---|---|---|
| `crates/s-vision` | 4 | Görüntü (`img`), düzenleme ve gizleme, yerel metin tanıma (`ocr`, `win/ocr`), dosya çözme yardımcısı (`helper`, `decode`, `bin/s-vision-decode`), alan seçici (`region`, `win/overlay`), istem kurucu (`prompt`), hassas veri ipuçları (`hints`), geçmiş (`history`), Phase 24 sözleşmeleri (`contract`) |
| `crates/s-control` | 5 | Tek kare yakalama (`capture_frame`): Phase 14'ün ekran görüntüsü kodu; ikinci bir yakalama sistemi yok |
| `crates/s-assistant::visual` | 4 | Modelin görüntü desteği, tek kullanımlık plan, onaylı tek istek |
| `crates/s-island` | 3 | `ActivityKind::Vision`, dört boş kısayol, `VisionDone` / `VisionFailed` bildirimleri |
| `crates/s-atlas` | 4 | `Visual` düğümü; `Analysed`, `SavedAs`, `Drafted` ilişkileri (yalnız saklanan kayıtlardan) |
| `apps/desktop/src-tauri/src/vision_cmd.rs` | kabuk | 26 IPC komutu, pencere denetimi, Island durumu, Etkinlik Merkezi satırları |
| `apps/desktop/src/screens/vision/*` | ön yüz | Vision Studio (10 görünüm), gecikmeli yüklenir |

`s-vision` yalnız `s-core` ve `s-security`'e bağlıdır. `s-control` ve `s-assistant` ile kabukta birleşir, döngü yoktur.

## 3. Akış
```
kaynak seç ──► tek kare / dosya ──► bellekteki görüntü (rev 0)
                                        │ düzenle (kırp, gizle, çiz) → rev artar
                                        ├─► metni oku (Windows OCR, bu bilgisayar)
                                        └─► plan: istem + tam görüntü + alıcı ─► kullanıcı onayı ─► tek istek ─► yanıt (düz metin)
```
- **Tek çalışma yuvası.** Yakalama, metin tanıma, onay bekleme ve analizden biri sürerken ikincisi `errors.vision.busy` ile reddedilir.
- **Revizyon.** Her düzenleme `rev` değerini artırır. Eski revizyonla gelen düzenleme veya istek `errors.vision.stale` ile reddedilir.

## 4. Yakalama
| Kip | Uygulama | Not |
|---|---|---|
| Ekran | `FrameTarget::Display` → GDI kopyası (tek kare) | Ayarda açıksa S penceresi bu sırada küçülür ve geri gelir |
| Pencere | `FrameTarget::Window` → pencerenin ekrandaki dikdörtgeni | Simge durumundaki pencere reddedilir. Display affinity varsa kare korumalı sayılır veya reddedilir |
| Alan | `s-vision::region::select` (kendi katmanlı penceresi) → `FrameTarget::Region` | Esc, sağ tık, odak kaybı, ekran değişikliği ve 60 sn iptal eder. Klavye: ok tuşları, Boşluk, Enter |
| Dosya | Windows dosya iletişim kutusu → `s-vision-decode.exe` | Ön yüz dosya yolu veremez |

- Güvenli masaüstü açıkken (`OpenInputDesktop` "Default" değilse) yakalama yapılmaz.
- Tam ekran bir uygulama öndeyken alan seçici açılmaz.
- Test modunda gerçek piksel yalnız `testwin.exe` penceresinden (veya tamamı onun kapladığı alandan) alınır. Diğer her şey `synthetic: true` işaretli bir desendir.
- WGC ve DXGI çoğaltma değerlendirildi, kullanılmadı (ADR-0034): tek kare için GDI yeterli, sürekli oturum ve GPU dokusu gerektirmez.

## 5. Görüntü, düzenleme ve paylaşılan kopya
- Taban görüntü RGBA olarak bellektedir: en uzun kenar 16 384, en çok 40 MP.
- Düzenlemeler bir listedir, en çok 200 düzenleme (`MAX_EDITS`). Çizim nesneleri: `Box`, `Highlight`, `Arrow`, `Text`. Gizlilik nesnesi: `Redact`. Kırpma: `Crop` (son kırpma geçerlidir).
- `render` sırası: kırpma → çizimler → gizlemeler. Gizleme her zaman en son ve opak boyanır, çizim onu örtemez.
- Paylaşılan kopya her seferinde yeniden üretilir: en uzun kenar ≤ 2048, boyut ≤ 4 MB, PNG (sığmazsa JPEG). Bu kopya meta veri taşımaz. SHA-256 değeri onaya bağlanır.
- Özgün dosyaya hiçbir zaman yazılmaz. "Farklı kaydet" yalnız Windows kayıt iletişim kutusuyla, kullanıcının seçtiği yere yazar.

## 6. Dosya içe aktarma
- `s-vision-decode.exe` ayrı süreçtir. Job Object ile 640 MB bellek sınırı, tek süreç ve 20 sn süre sınırı vardır. Girdi stdin'den, çıktı RGBA olarak stdout'tan geçer.
- Sınırlar:
  - Girdi: 40 MB.
  - Kenar: 16 384 px.
  - Toplam piksel: 40 MP.
  - Çözme ayırması: 256 MB.
- Biçim içerikten anlaşılır (PNG, JPEG, WebP, BMP). SVG/HTML hiçbir zaman çözülmez.
- Meta veri ve görüntüdeki talimatlar komut olarak yorumlanmaz.
- Yardımcı yoksa dosya açma düğmesi devre dışıdır: `errors.vision.noHelper`.

## 7. Yerel metin tanıma
- Motor: `Windows.Media.Ocr` (WinRT). İlk kullanımda bir kez `CoIncrementMTAUsage` çağrılır: etkinleştirme fabrikası önbelleğe alındığı için apartman süreç boyunca açık kalmalıdır.
- Diller gerçek kurulu tanıyıcılardan okunur. Kurulu olmayan dil reddedilir (`errors.vision.ocrLang`).
- Satır ve sözcük kutuları gerçektir. Bloklar okuma sırasına göre `layout()` ile kurulur. Motor güven değeri vermez, bu yüzden alan da yoktur.
- Büyük kenar `MaxImageDimension` (bu bilgisayarda 10 000) ile sınırlanır. Küçük metin için görüntü iki kat büyütülür.
- İptal edilebilir. Gizlenen bölgeler tanımadan önce boyanır; okunan metin gizli bölgeyi içermez.

## 8. Görüntülü model isteği (özet; ayrıntı ADR-0035)
- Modelin görüntü desteği üç kaynaktan gelir:
  - sağlayıcının bildirdiği (Ollama `/api/show` `capabilities`, Anthropic model bilgisi),
  - belgelenmiş liste (OpenAI, Gemini),
  - bilinmiyor.
- "Bilinmiyor" ve "hayır" durumlarında görüntü gönderilmez.
- `visual_plan`, 5 dakikalık tek kullanımlık bir jeton üretir. Jeton sağlayıcı, model, uç nokta, sistem metni, istem ve görüntü SHA-256'sına bağlıdır.
- `vision_execute_analysis` görüntüyü yeniden üretir. SHA-256 farklıysa istek reddedilir.
- Araç sunulmaz, yeniden deneme ve başka sağlayıcıya geçiş yoktur.
- Yanıt düz metindir; içindeki komut çalıştırılmaz.

## 9. Entegrasyonlar
| Yer | Ne |
|---|---|
| Asistan | `Intent::Vision{task}` yalnız bağlantı üretir (`#/vision/capture/<task>`). Asistan ekran yakalamaz, görüntü göndermez. Yanıt yerel kalır |
| Ses | Aynı Asistan yolu. Sesle onay verilemez. Yanıt mevcut TTS ile okunabilir (`voice_speak`) |
| Island | Adım adı, iptal, "alan seç", Studio'yu açma. Görüntü, metin ve yanıt gösterilmez. Etkinlik önceliği: Onay → Uyarı → Ses → Vision → kullanıcı sırası |
| Kısayollar | `visionRegion`, `visionOpen`, `visionText`, `visionAsk`. Hepsi varsayılan olarak boştur ve yalnız görünür bir adım başlatır |
| Bilgi | Yanıt, onayla not olur. Görüntü kaydedilmez |
| AI Center | Yanıt, salt okunur görev taslağı olur. Çalıştırma onayları değişmez |
| Projeler | Kod analizine kayıtlı projenin adı ve teknolojileri eklenebilir (istemde görünür). Geçmiş kaydı projeye bağlanabilir |
| Atlas | Yalnız saklanan geçmiş kayıtlarından: Proje → Görsel analiz, Görsel analiz → Not, Görsel analiz → AI görevi |
| Etkinlik Merkezi | Tür, zaman ve nerede çalıştığı. Metin ve görüntü yok. Yalnız bellekte, son 20 olay |
| Geliştirici Merkezi | Araçlar görünümünden Kod görünümüne bağlantı |
| Uzak erişim | Yok. `remote_gw` Vision'a hiçbir yol açmaz; kilit korunur |

## 10. Kaynak yaşam döngüsü
- Açılışta yalnız `vision/state.json` okunur: tanıyıcı, yardımcı, iş parçacığı, yakalama oturumu veya GPU dokusu açılmaz.
- Studio'dan çıkıldıktan 5 dakika sonra görüntü bırakılır (`release_if_away`).
- Şu durumlarda görüntü bırakılır ve çalışan adım iptal edilir:
  - "Görüntüyü at",
  - modülün kapatılması,
  - S'den çıkış.
- Dosya çözme yardımcısı her dosya için açılır ve sonra kapanır.

## 11. Phase 24 sözleşmesi (yalnız tipler)
`s-vision::contract`: tarayıcı içeriği S'ye yalnız sınırlı bir görüntü teklifi (`PageImageOffer`) olarak gelebilir. Kaynağı "güvenilmez web" olarak işaretlenir ve aynı onay yolundan geçer. Web içeriğinin S'nin native yeteneklerine erişimi yoktur. Bu fazda tarayıcı motoru, kabuk, tarayıcı otomasyonu veya tarama yoktur.
