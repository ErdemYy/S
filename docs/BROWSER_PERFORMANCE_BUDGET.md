# S Browser — Performans Bütçesi (Phase 24, ADR-0036)

Düşük RAM tüketimi kullanıcının açık önceliğidir. Bu belge hedefleri ve mekanizmaları tanımlar. Ölçüm sonuçları `docs/reports/BROWSER_BENCHMARK_REPORT.md` içindedir. **Ölçülmeyen hedef PASS sayılmaz.**

## 1. Hedefler (başlangıç mühendislik hedefleri)

| Senaryo | Hedef (süreç ağacı, özel çalışma kümesi) |
|---|---|
| Tarayıcı kapalı — S üzerindeki ek yük | Süreç yok. S içinde yalnız boşta bekleyen bir boru iş parçacığı; zamanlayıcı ve yoklama yok. |
| Boş yeni sekme sayfası | 100–200 MB |
| Tek hafif site | 150–300 MB |
| 5 hafif sekme | 300–600 MB |
| 10 sekme, çoğu uyuyan veya atılmış | 400–800 MB |
| AI paneli kapalı | Ek model veya AI çalışanı yok |

Ölçüm kuralları:
- **Bütün süreç ağacı** ölçülür: SBrowser.exe ve onun başlattığı bütün `msedgewebview2.exe` süreçleri (tarayıcı, GPU, yardımcılar, işleyiciler).
- Birincil ölçü **özel çalışma kümesidir** (Private Working Set, `WorkingSetPrivate`). Özel bayt (commit, `PrivatePageCount`) ve çalışma kümesi (`WorkingSetSize`, paylaşılan sayfaları da sayar) ayrı sütunlarda raporlanır.
- Aynı süreç ağacındaki paylaşılan sayfalar çalışma kümesinde birden çok kez sayılabilir. Özel çalışma kümesinde bu sorun yoktur.
- Hafif yerel test sayfalarıyla ağır gerçek siteler karıştırılmaz. Bu fazdaki ölçümler yalnız yerel test sayfalarıyladır.

## 2. Mekanizmalar

| Mekanizma | Uygulama | Gerçek mi? |
|---|---|---|
| Tembel sekme oluşturma | Görünüm ilk gösterimde oluşur | Evet (`session.lazy`: geri yüklenen 5+ sekmede 1 görünüm) |
| Tembel oturum geri yükleme | Yalnız etkin sekme yüklenir | Evet |
| Arka plan askıya alma | Gizli görünümde `TrySuspend`; "uyuyor" ancak `IsSuspended` doğrulanınca | Evet (motor API'si) |
| Bellek hedefi düşük | Korumalı arka plan sekmesinde `MemoryUsageTargetLevel = LOW` | Evet (motor API'si) |
| Kontrollü atma | Denetleyici kapatılır; açılınca sayfa yeniden yüklenir | Evet; varsayılan **kapalı** (yalnız Maksimum Tasarruf modunda açık) |
| Görünmezken çizim yok | Gizli denetleyici `IsVisible = false`; arayüz katmanı açıkken web görünümleri gizlenir | Evet |
| Görev yöneticisi yoklaması | Yalnız görev yöneticisi sayfası açıkken saniyede bir `GetProcessExtendedInfos` | Evet |
| AI paneli | Panel açılana kadar Asistan veya Vision çağrılmaz; tarayıcıda model yok | Evet |
| Önbellek sınırı | Motorun disk önbelleği motor tarafından yönetilir; S Browser ayrı sınır koymaz | Motorun davranışı (BRW-10) |

Kullanılmayanlar: güvenli olmayan Chromium bayrakları; sandbox, site yalıtımı veya süreç güvenliğini kapatmak; donanım hızlandırmayı varsayılan olarak kapatmak. GPU açık ve kapalı durumlarının etkisi ölçülmedi; bu yüzden ayar varsayılan olarak açık kalır ve "yeniden başlatınca geçerli" diye açıklanır.

## 3. Memory Saver modları

| Mod | Uyku | Uyku süresi | Atma | Atma süresi | En çok canlı sekme | Arka plan |
|---|---|---|---|---|---|---|
| Dengeli (varsayılan) | Açık | 15 dk | Kapalı | — | Sınırsız | Azaltılmış |
| Maksimum Tasarruf | Açık | 5 dk | Açık | 30 dk | 6 | Azaltılmış |
| Performans | Açık | 60 dk | Kapalı | — | Sınırsız | Normal |
| Özel | Kullanıcı | 1–720 dk | Kullanıcı | Kullanıcı | Kullanıcı | Kullanıcı |

Koruma kuralları (`memory::protection`) şunlardır:
- görünür sekme,
- ekran, kamera veya mikrofon yakalama,
- ses (ayara bağlı),
- devam eden indirme (ayara bağlı),
- kullanıcının "uyanık tut" işareti,
- "asla uyutma" site listesi,
- DevTools açık sekme,
- web olmayan iç sayfa.

Elle uyutma, medya, indirme ve site korumasını kullanıcının seçimiyle aşar. Görünürlük ve yakalama korumasını hiçbir zaman aşmaz. Doldurulmuş form veya kaydedilmemiş web uygulaması durumu güvenilir biçimde algılanamaz. Bu yüzden otomatik atma varsayılan olarak kapalıdır ve arayüz "açınca sayfa yeniden yüklenir" der.

## 4. Standart benchmark
Betik: `node apps/browser/tests/bench-browser.mjs` (17 senaryo + karşılaştırma). Senaryolar:
1. soğuk açılış
2. ılık açılış
3. boş yeni sekme
4. statik sayfa
5. orta düzey JavaScript sayfası
6. 5 sekme
7. 10 sekme
8. 10 sekme, 9'u uyuyan
9. 10 sekme, 9'u atılmış
10. bölünmüş görünüm
11. AI paneli kapalı
12. AI paneli açık, model çalıştırılmadan
13. diğer sekmeleri kapatma
14. kapanış ve kaynak bırakma
15. 30 kez sekme aç/kapa
16. 60 saniyelik uzun boşta kalma
17. oturum geri yükleme

Karşılaştırma aynı test sayfalarıyla, aynı bekleme süresiyle, kurulu Chromium tabanlı tarayıcıların geçici profilleriyle yapılır. Kullanıcının açık tarayıcısına dokunulmaz; kurulu olmayan tarayıcı indirilmez.

## 5. Bilinen sınırlar
- Motor tabanı: WebView2 bir tarayıcı süreci, GPU süreci ve en az bir ağ/yardımcı süreci başlatır. Boş sayfa bile bu tabanı taşır.
- Bir işleyici birden çok sekmeye hizmet edebilir. Görev yöneticisi bu durumda tüketimi sekmelere bölüştürmez; "paylaşılan" gösterir.
- Sistem geneli CPU ölçümü kararsızdır. Yalnız SBrowser ağacının süreç başına CPU süresi farkı kullanılır.
