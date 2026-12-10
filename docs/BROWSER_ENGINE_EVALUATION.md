# S Browser — Motor Değerlendirmesi (Phase 24, ADR-0036)

Tarih: 2026-12-09. Bu belge kodlamadan önce yazıldı; ölçüm satırları prototip çalıştıktan sonra dolduruldu. Ölçülmeyen hiçbir değer yazılmadı.

## 1. Bu bilgisayarda bulunan
| Bileşen | Sürüm / durum | Kaynak |
|---|---|---|
| Microsoft Edge WebView2 Runtime (Evergreen) | 158.0.4370.61 | `HKLM\…\EdgeUpdate\Clients\{F3017226-…}\pv` |
| Rust bağlaması `webview2-com` / `webview2-com-sys` | 0.39.1 (MIT), WebView2 SDK 1.0.36xx arayüzleri | Cargo.lock (Tauri/wry zaten çekiyor) |
| Google Chrome | 158.0.8127.108 | dosya sürümü |
| Microsoft Edge | 158.0.4370.61 (kullanıcı oturumu açık; dokunulmadı) | dosya sürümü |
| Firefox | Kurulu değil | — |
| CEF SDK | Kurulu değil | — |
| Bellek | 15,2 GB, değerlendirme anında ~2,5 GB boş | CIM |

## 2. Okunan resmi belgeler (2026-12-09)
- WebView2 `ICoreWebView2_3` (TrySuspend/Resume, sanal ana makine eşleme)
- WebView2 `ICoreWebView2_19` (MemoryUsageTargetLevel)
- WebView2 çoklu profil desteği
- WebView2 süreç modeli
- WebView2 dağıtım (Evergreen / Fixed Version)
- WebView2 performans rehberi
- WebView2 `ICoreWebView2DownloadOperation` (Pause/Resume/CanResume)
- `tauri-apps/cef-rs` README

Erişilemeyenler: CEF Bitbucket wiki'si (404), CEF yapı dizini (yalnız JavaScript ile çiziliyor), WebView2 tarayıcı uzantısı nasıl-yapılır sayfası (404). Bu üç kaynaktan gelmesi gereken bilgi aşağıda **doğrulanamadı** diye işaretlidir.

## 3. Resmi belgelerden doğrulanan WebView2 davranışı
| Konu | Belgedeki kural | S Browser'daki karşılığı |
|---|---|---|
| Askıya alma | `TrySuspend` yalnız `IsVisible = false` iken çalışır; zamanlayıcıları ve animasyonları durdurur, işlemci kullanımını en aza indirir, işletim sisteminin belleği yeniden kullanmasına izin verir; "best effort"tır, başarısız olabilir | "Uyuyor" durumu yalnız `TrySuspend` başarıyla dönünce ve `IsSuspended` doğrulanınca gösterilir |
| Bellek hedefi | `MemoryUsageTargetLevel = LOW` betikleri durdurmaz, belleğin bir kısmını diske atabilir; **TrySuspend ile karıştırılması önerilmez** (TrySuspend zaten LOW yapar) | Yalnız uyutulamayan korumalı arka plan sekmelerinde (medya, indirme) LOW; uyuyan sekmede ayrıca ayarlanmaz |
| Profil | Tek kullanıcı veri klasörü altında her profilin kendi klasörü (çerez, tercih, önbellek); `ProfileName` + `IsInPrivateModeEnabled` denetleyici seçenekleriyle | Profil = WebView2 profili; gizli pencere = InPrivate profil |
| Süreç modeli | Bir tarayıcı süreci, bir veya daha çok işleyici, GPU ve yardımcı süreçler; aynı ortam aynı süreç grubunu paylaşır; işleyici bir WebView'a bağlı değildir | Görev yöneticisi işleyiciyi sekmelere bölüştürmez: "paylaşılan" gösterir |
| Ortam | Tüm denetimler için tek `CoreWebView2Environment` önerilir | Pencere başına tek ortam |
| Evergreen | Çalışma zamanı kendiliğinden güncellenir; sürekli açık uygulama yeniden başlatılana dek eski sürümü kullanır (güvenlik etkisi var); `NewBrowserVersionAvailable` olayı | Yeni sürüm olayında "yeniden başlatın" uyarısı |
| Fixed Version | Paket 250 MB'ı aşar; güvenlik güncellemesi uygulama geliştiricisinin sorumluluğudur | Seçilmedi |
| İndirme | `Pause` → INTERRUPTED/USER_PAUSED; `Resume` yalnız `CanResume` doğruysa | Duraklat/sürdür yalnız motor izin verirse |

## 4. Alternatifler
| Ölçüt | WebView2 Evergreen | CEF (cef-rs) | Chromium çatallaması |
|---|---|---|---|
| Windows uyumluluğu | Windows 11'de işletim sistemiyle gelir; bu bilgisayarda 158 kurulu | Kendi Chromium ikilileri | Kendi ikilileri |
| Güvenlik güncellemesi | Microsoft, Edge ile aynı kanaldan; uygulama yeniden başlatılınca yeni sürüm | Uygulama yeni CEF ile yeniden derlenip dağıtılmalı (mimariden çıkarım; CEF belgesi okunamadı) | Tümüyle bizim sorumluluğumuz; tek kişilik ekip için sürdürülemez |
| Sandbox ve site yalıtımı | Chromium'unki, Microsoft yapılandırmasıyla | Chromium'unki; yapılandırma bizde | Bizde |
| Süreç modeli | Paylaşılan tarayıcı süreci + işleyiciler + GPU + yardımcı | Benzer, bizim paketimizde | Benzer |
| Çoklu profil, InPrivate | Yerleşik API | Yerleşik (RequestContext) | Var |
| Uzantılar | `AddBrowserExtension` API'si var; Chrome Web Store uyumu ve API kapsamı **doğrulanamadı** (belge 404) | Sınırlı; doğrulanamadı | Tam, ama bakım yükü çok büyük |
| İndirme, izin, DevTools, Find, ses, askıya alma | Yerleşik API'ler (bağlamalarda mevcut) | İstemci işleyicileriyle | Tam |
| Dağıtım boyutu | 0 MB ek çalışma zamanı (Evergreen); SBrowser.exe yalnız kabuk | libcef + kaynaklar; **boyut doğrulanamadı** (yapı dizini okunamadı); yüzlerce MB mertebesinde olduğu yaygın bilgi, burada ölçülmedi | Çok büyük |
| Lisans | Çalışma zamanı Microsoft lisansı; bağlama MIT | CEF BSD olarak bilinir, **bu oturumda belgeden doğrulanamadı**; cef-rs Apache-2.0/MIT (GitHub) | BSD + çok sayıda üçüncü taraf |
| Rust entegrasyonu | `webview2-com` 0.39.1, zaten ağaçta, Tauri ile aynı sürüm | `cef-rs`: GitHub'da sürüm yayını görünmüyor; derlemede CEF ikililerini indiriyor | Yok |
| Mevcut S mimarisiyle uyum | S zaten WebView2 kullanıyor; aynı test sürücüsü (CDP yalnız test) | Yeni yığın | Yeni yığın |

## 5. Prototip ve ölçüm
- **WebView2:** küçük bir prototip yerine doğrudan SBrowser kabuğu yazıldı ve ölçüldü (bkz. `docs/reports/BROWSER_BENCHMARK_REPORT.md`). Ayrı bir "merhaba dünya" prototipi değerli bir ek bilgi vermeyecekti: kabuk zaten tembel sekme oluşturur, yani boş başlangıç sayfası prototiple aynı süreç kümesidir.
- **CEF: ölçülmedi.** Karşılaştırma için CEF SDK'sının (ikililer + kaynaklar) indirilmesi, ayrı bir derleme hattı ve ikinci bir tarayıcı kabuğu gerekirdi. Değerlendirme anında boş bellek ~2,5 GB idi. Kararı değiştirecek bir ölçüm de beklenmiyor: CEF'in temel süreç kümesi (tarayıcı, GPU, ağ hizmeti, işleyici) WebView2 ile aynı Chromium modelidir, buna karşılık güvenlik güncellemesi ve dağıtım yükü S'ye geçer. Bu bir **ölçüm değil, mimari gerekçedir**; açık madde BRW-02 olarak tutulur.

## 6. Karar
**WebView2 Evergreen Runtime, `webview2-com` üzerinden doğrudan Win32 barındırma.** Tauri/wry kullanılmaz: wry yalnız tek sayfalı uygulama görünümü sunar; sekme başına denetleyici, profil, InPrivate, TrySuspend, indirme, izin ve süreç bilgisi için ham `ICoreWebView2*` arayüzleri gerekir.

Gerekçe:
1. Güvenlik güncellemesi Microsoft'un Evergreen kanalından gelir; S eski bir Chromium taşımaz.
2. Ek dağıtım boyutu yok; boş başlangıç sayfası hiç web içeriği süreci açmadan gösterilebilir.
3. Gereken bütün tarayıcı API'leri resmî ve bağlamalarda mevcut.
4. Sandbox, site yalıtımı ve sertifika doğrulaması kapatılmaz; ek Chromium bayrağı yok.

Bilinen sınırlar: Chrome Web Store uyumu yok (uzantılar bu fazda kapalı, BRW-05); Widevine/DRM varsayılmaz (BRW-08); WebView2 Runtime kaldırılırsa SBrowser açılmaz ve bunu söyler; profil silme `ICoreWebView2Profile8::Delete` ile yapılır.
