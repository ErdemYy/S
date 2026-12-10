# S Browser — Benchmark Raporu (Phase 24)

Tarih: 2026-12-10. Betik: `node apps/browser/tests/bench-browser.mjs`; ham sonuç `target/bench-browser.json` (Git dışında). Release `SBrowser.exe`, son kod.

## Ortam ve yöntem
- **Makine:** AMD Ryzen 7 7735HS (16 mantıksal çekirdek), 15,2 GB RAM, Windows 11 Home 26300. WebView2 Runtime 158.0.4370.61.
- **Sayfalar:** yalnız yerel test sayfaları (`127.0.0.1`).
  - `static.html`: hafif statik sayfa.
  - `js.html`: 2000 öğe, sürekli `requestAnimationFrame` tuvali, saniyede bir başlık değişimi.
  - Gerçek sitelerle ölçüm yapılmadı; hafif sayfa sonuçları ağır sitelere genellenemez.
- **Ölçü:** bütün süreç ağacı (SBrowser.exe + başlattığı her `msedgewebview2.exe`; diğer tarayıcılarda kendi ağaçları).
  - Birincil: **özel çalışma kümesi (PWS)**.
  - Ek: özel bayt (commit) ve çalışma kümesi (WS; paylaşılan sayfaları birden çok kez sayar).
  - Her değer, 6 s yerleşme süresinden sonra 1 s arayla alınan 3 örneğin ortancasıdır.
  - CPU: ağacın işlemci süresi farkı / gerçek süre; tek çekirdeğin yüzdesi. 5 s, 16. senaryoda 60 s.
- **Tekrar:** her senaryo **bir kez** ölçüldü. Değerler yönlendiricidir; küçük farklar (±10 MB) anlamlı sayılmamalıdır.

## 17 senaryo

| # | Senaryo | PWS MB | Özel bayt MB | WS MB | Süreç | CPU % | Not |
|---|---|---|---|---|---|---|---|
| 1 | Soğuk açılış (yeni profil) | — | — | — | — | — | arayüz hazır: **827 ms** |
| 2 | Ilık açılış | — | — | — | — | — | **597 ms** |
| 3 | Boş yeni sekme | **82,7** | 187,3 | 345,8 | 7 | 0 | SBrowser.exe 2,3 MB |
| 4 | Tek statik sayfa | **102,8** | 216,5 | 411,2 | 8 | 0,2 | ilk gezinme 3445 ms (ilk web işleyicisinin açılışı dahil) |
| 5 | Orta düzey JS sayfası | **120,0** | 236,3 | 444,6 | 8 | 11,4 | gezinme 42 ms; CPU sayfanın kendi animasyonu |
| 6 | 5 sekme (hepsi yüklü) | **197,3** | 363,1 | 674,4 | 12 | 10,3 | |
| 7 | 10 sekme (hepsi yüklü) | **298,6** | 519,5 | 998,9 | 17 | 10,5 | |
| 8 | 10 sekme, arka plandakiler uyutuldu | **265,7** | 485,1 | 982,0 | 17 | 12,1 | 9 istekten 8'i uyudu (`TrySuspend` "best effort") |
| 9 | 10 sekme, 9'u atıldı | **126,5** | 242,3 | 456,1 | 8 | 0,2 | 1 görünüm kaldı |
| 10 | Bölünmüş görünüm (2 canlı bölme) | **135,6** | 258,2 | 506,3 | 9 | 0 | |
| 11 | AI paneli kapalı | 121,0 | 235,1 | 447,2 | 8 | — | Asistan/AI süreci: **0** |
| 12 | AI paneli açık, model çalıştırılmadan | 124,5 | 240,5 | 454,0 | 8 | — | +3,5 MB (yalnız arayüz) |
| 13 | Diğer sekmeleri kapat | 125,2 | 246,2 | 458,8 | 8 | 0 | 1 sekme, 1 görünüm |
| 14 | Kapanış | — | — | — | 0 kaldı | — | tüm ağacın kapanması **8220 ms** (soğuk pencerede 3997 ms); disk 32,5 MB |
| 15 | 30 kez sekme aç/kapa | 124,8 → 126,1 | | | | | Δ **+1,3 MB**; işleyici 18 → 18; görünüm 1 |
| 16 | 60 s boşta, tek statik sayfa | 125,3 | 238,6 | 461,0 | 8 | **1,5** | |
| 17 | Oturum geri yükleme, 10 sekme | **107,9** | 223,8 | 419,4 | 8 | 0 | açılış 593 ms; 10 sekme, **1 görünüm** (tembel) |

## Hedeflerle karşılaştırma (`docs/BROWSER_PERFORMANCE_BUDGET.md` §1)

| Hedef | Ölçülen PWS | Sonuç |
|---|---|---|
| Tarayıcı kapalı: S'ye en az ek yük | S içinde yalnız boşta bekleyen bir boru iş parçacığı (kod incelemesi); tarayıcı süreci yok. S'nin per-process bellek farkı ayrıca **ölçülmedi**. | Süreç: PASS · bellek farkı: NOT_RUN |
| Boş yeni sekme 100–200 MB | 82,7 MB | PASS (alt sınırın altında) |
| Tek hafif site 150–300 MB | 102,8 MB (statik) / 120,0 MB (JS) | PASS |
| 5 hafif sekme 300–600 MB | 197,3 MB | PASS |
| 10 sekme, çoğu uyuyan/atılmış 400–800 MB | 265,7 MB (uyuyan) / 126,5 MB (atılmış) | PASS |
| AI paneli kapalı: AI çalışanı yok | 0 süreç | PASS |

Bulgular:
- **Uyku belleği az düşürür** (10 sekmede −33 MB): `TrySuspend` betikleri ve zamanlayıcıları durdurur. İşlemci kazancı belirgindir, belleği ise yalnız işletim sistemi gerektiğinde geri alır (Microsoft belgesi). **Atma belleği gerçekten bırakır** (298,6 → 126,5 MB). Bu nedenle Maksimum Tasarruf modu atmayı açar; Dengeli mod güvenlik için açmaz.
- **İlk gezinme 3,4 s** sürdü; ölçüm ilk web işleyicisinin ve sekme görünümünün oluşturulmasını da kapsar. Sonraki gezinme 42 ms. Soğuk görünüm oluşturma süresi açık madde BRW-20'dir.
- **Kapanış 4–8 s:** SBrowser.exe pencereyi hemen kapatır, ama WebView2 süreçlerinin hepsinin bitmesi birkaç saniye sürer. Hiçbir süreç kalmadı (QA `lifecycle.processCleanup`). Süre açık madde BRW-20'dir.
- 30 aç/kapa sonrasında +1,3 MB ve işleyici sayısı sabit: kalıcı sızıntı belirtisi yok (tek gözlem).

## Diğer tarayıcılarla karşılaştırma

Koşullar:
- aynı yerel sayfalar, açılışta aynı sayfa listesi, açılıştan sonra aynı bekleme (10 s) ve aynı ölçü;
- her tarayıcı için yeni, geçici profil (`--user-data-dir` = `%TEMP%\s-test-cmp-*`) ve `--no-first-run --no-default-browser-check`;
- uzantı yok, güvenlik bayrağı yok;
- kullanıcının açık Edge oturumuna dokunulmadı; yalnız betiğin başlattığı süreç ağaçları ölçülüp kapatıldı;
- Firefox kurulu değil, indirilmedi.

| Tarayıcı | Sürüm | 1 sekme PWS | 5 sekme PWS | 10 sekme PWS | 10 sekme süreç |
|---|---|---|---|---|---|
| **S Browser** | 0.9.0-beta.4 (WebView2 158.0.4370.61) | **105,4** | **206,0** | **340,6** | 17 |
| Google Chrome | 159.0.8154.58 | 180,0 | 255,5 | 342,8 | 21 |
| Microsoft Edge | 158.0.4370.61 | 210,2 | 309,4 | 419,8 | 27 |
| Brave | 159.1.101.63 | 93,8 | 183,1 | 288,0 | 16 |
| Mozilla Firefox | — | kurulu değil | | | |

Yorum (tek ölçüm, hafif sayfalar):
- 1 ve 5 sekmede S Browser **Chrome ve Edge'den daha az** bellek kullandı.
- 10 sekmede Chrome ile **eşit** (340,6 / 342,8 MB). Edge'den az.
- **Brave üç durumda da S Browser'dan az** kullandı (−12, −23, −53 MB).
- S Browser'ın tabanında Brave'de olmayan ek bir işleyici vardır: kendi arayüzü (sekmeler ve adres çubuğu ayrı bir WebView'da çalışır).
- Chrome ve Edge yeni profille ilk açılışta arka plan işleri yürütür: Chrome'da güncelleyici, Edge'de `identity_helper`. Bu durum farkın bir kısmını açıklayabilir.

**Sonuç:** "S Browser rakiplerinden daha az RAM tüketir" iddiası **desteklenmiyor**. Chrome ve Edge'e göre üstünlük bu koşullarda gözlendi; Brave'e göre gözlenmedi. Karşılaştırma tek tekrarlı ve hafif sayfalarla yapıldığı için genel bir sıralama için **yetersiz (inconclusive)**. Uyuyan/atılmış sekmeyle karşılaştırma yapılmadı; diğer tarayıcıların kendi uyku özellikleri aynı sürede devreye girmez.

## Yapılmayanlar
- GPU açık/kapalı karşılaştırması (BRW-13).
- GPU kullanım ölçümü: güvenilir süreç başına yöntem kullanılmadı.
- Ağır gerçek siteler (BRW-01).
- Tekrarlı istatistik (her senaryo tek ölçüm).
- S'nin tarayıcı geçidi nedeniyle bellek farkı.
