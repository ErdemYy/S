# S — Phase 02 Teslim Raporu: Native Windows Desktop Application

**Tarih:** 2026-11-30 · **Proje kökü:** `C:\Proje\S`
**Durum:** **ACCEPTED / CLOSED** — kullanıcı onayı 2026-12-01 (Phase 03 talimatı §2). ADR-0012 kabul edildi. Yerel kapanış commit'i kullanıcı tarafından onaylandı; push yok. Manuel maddeler (§17) ve açık QA kayıtları (§14) değişmeden açık kalır; kabul onları PASS yapmaz.
*(Aşağıdaki metin teslim anındaki "READY FOR REVIEW" durumunu belgeler.)*

---

## 1. Önceki fazların kapanışı
| Faz | Durum |
|---|---|
| 00/00A, 01A, 01B.1, 01B.2 | ACCEPTED / CLOSED (önceki commit'ler) |
| 01B.3, 01C/D | **ACCEPTED / CLOSED** (kullanıcı kabulü 2026-11-30; `CLAUDE.md`, iki rapor ve ilerleme dosyalarına işlendi) |

**Git checkpoint:** `61182d3` — "Phase 01B.3 Productivity Experience + Phase 01C/D Design Consolidation — accepted and closed" (68 dosya). Commit öncesi kontroller: gizli bilgi taraması temiz; kişisel mutlak yol yok (tek eşleşme genel `%LOCALAPPDATA%` demo metni); 500 KB üstü dosya yok; ham ekran görüntüleri `.gitignore`'da, kanıtlar seçilmiş küçük webp. İki faz aynı dosyalarda iç içe olduğu için geçmişi yeniden yazmadan **tek** checkpoint olarak kaydedildi. Reset/clean/push/global yapılandırma değişikliği yapılmadı.

Açık QA maddeleri korundu; manuel yapılmamış testler PASS gösterilmedi.

## 2. Üretim uygulaması mimarisi
```
Cargo.toml (workspace)
crates/s-core          SError, ErrorCode, Availability<T>, tercih şeması doğrulaması (I/O yok)
crates/s-persistence   SQLite (rusqlite 0.43 bundled), migration, tipli depolar
apps/desktop/src-tauri IPC kabuğu: commands · lifecycle · geometry · tray · keys · theme · state
apps/desktop/src       üretim frontend'i (terfi ettirilmiş prototip) + platform/ + ipc/bindings.ts
apps/desktop/tests     native QA, performans, görsel regresyon (release S.exe üzerinde)
```
Katman kuralı korunuyor: `s-core` → `s-persistence` → kabuk. Graphify döngü taraması: **0 döngü** (bulunan tek modül döngüsü `s-persistence` içinde `lib ↔ migrations` idi, `error.rs`'e ayrılarak giderildi). Kabuk iş kuralı içermiyor: doğrulama `s-core`'da, depolama `s-persistence`'ta.

Araç zinciri yeniden kurulmadı: Rust 1.100.1, Node 26.13, pnpm 12.23, Tauri 2.13.0 (spike'taki kilitli sürüm), `@tauri-apps/api` 2.13.0, `@tauri-apps/cli` 2.12.6. Paketler yerel pnpm deposundan geldi (indirme yok).

**Yeni bağımlılıklar** (gerekçe · lisans · bakım):
| Bağımlılık | Gerekçe | Lisans | Bakım |
|---|---|---|---|
| `rusqlite` 0.43 (bundled) | ADR-0004 SQLite; sistem DLL'i yok | MIT | aktif |
| `tauri-plugin-single-instance` 2.5.5 | ikinci başlatmada mevcut pencereyi açma (resmi eklenti, frontend izni yok) | MIT/Apache-2.0 | Tauri ekibi |
| `specta` =2.0.0-rc.28, `tauri-specta` =2.0.0-rc.29, `specta-typescript` 0.0.15 | IPC_CONTRACTS: Rust → TS tip üretimi | MIT | aktif; **rc sürümü** (sürümler birlikte sabitlendi) |
| `windows-registry` 0.6 | tepsi ikon rengi için görev çubuğu temasını salt okunur okuma | MIT/Apache-2.0 | Microsoft windows-rs |
| `thiserror` 2 | hata tipleri | MIT/Apache-2.0 | aktif |

## 3. React mi, mevcut TypeScript mi? (ADR-0012, önerildi)
**Karar:** Onaylı prototip `apps/desktop/src`'e **terfi ettirildi**. Ekranlar, CSS, 3D çekirdeği ve saf mantık değişmeden taşındı; üretime özgü katmanlar eklendi. React, ilk canlı veri ekranında (System, Phase 03) **o ekranın** `mount/update/destroy` sözleşmesi içinde devreye girecek.

**Gerekçe:** Phase 02'de canlı veri yok; 14 onaylı ekranı React'te yeniden yazmak kullanıcıya yeni işlev getirmeden 3–5 haftalık iş ve görsel regresyon riski demek. Yalnız Home + Settings'i React'e almak ise kabukta iki UI modelini karıştırır ve ~45 kB gzip ekler. ADR-0001 (React hedefi) geçerliliğini koruyor; uygulanma zamanı netleşti. **Kullanıcı onayı gerekiyor.**

`design/experience/` dokunulmadan referans olarak duruyor (`git diff` boş).

## 4. Native ekranların durumu
14 ekranın tamamı native pencerede açılıyor ve gerçek etkileşimleriyle çalışıyor: Dock (alt/sol, sabitleme, sıralama, ipucu, klavye, aktif gösterge, taşma, reduced motion), Command (Ctrl+K, G-kısayolları), Island prototip kapsülü, Focus, Automation editörü, Timeline, Assistant, Settings, 3D sahneler, tema ve dil.

| Ekran / işlev | Veri | Native'de gerçek olan |
|---|---|---|
| Settings | **Gerçek** | tercihler SQLite'ta; "Pencereyi kapatınca" ayarı; yerel veri tabanı konumu; veri kaynakları tablosu |
| Focus | **Gerçek zamanlayıcı** | süre ve geçmiş yerel veri tabanında (`user` kapsamı) |
| Pencere / tepsi / yaşam döngüsü | **Gerçek** | — |
| Home, Projects, Project Details, Workspaces, System, Storage, AI Center, Knowledge, Atlas, Automations, Timeline, Assistant | **Demo verisi** | her ekranda "Demo verisi" etiketi; eylemler yalnız demo durumunu değiştirir |

Etiketleme: marka satırı "Personal Command Center · Demo verisi" diyor. Native'de doğru olmayan "bu tarayıcıda saklanır / prototip" ifadeleri (11 anahtar) yalnız masaüstü uygulamasında geçersiz kılındı (`addOverrides`). Diğer "Prototip: … başlatılmaz" uyarıları native'de de doğru olduğu için korundu.

## 5. Pencere davranışları
- **Özel başlık çubuğu:** 32 px sürükleme alanı (`data-tauri-drag-region`, çift tıklamayla büyütme Tauri'den) ve sağda Windows 11 geometrisinde (46×32) caption düğmeleri. Düğmeler sistem glif fontunu (Segoe Fluent Icons / MDL2) kullanıyor; Kapat üzerinde `--s-error` var. DOM'da en sonda oldukları için Tab önce içerikten geçiyor. `aria-label`'lar Windows Türkçe adlarıyla eşleşiyor; forced-colors stili var.
- Simge durumuna küçült, Ekranı kapla / Önceki boyut, Kapat, yeniden boyutlandırma ve DPI (Per-Monitor v2, Tauri varsayılanı) var. Minimum boyut 1024×640; Windows'a bildirilen `ptMinTrackSize` 1040×649.
- **Geometri kaydı:** dış konum ve iç boyut (fiziksel px) ile büyütülmüş durum SQLite'ta. Büyütülmüşken normal sınırlar ayrıca tutuluyor.
- **Çoklu monitörde güvenli geri yükleme:** kayıtlı başlık şeridi mevcut bir monitörün çalışma alanında görünmüyorsa pencere varsayılan boyutta ortalanıyor. Bu hem birim testleriyle hem native'de doğrulandı (-9000,-9000 kaydı ile).
- **Snap:** Win+ok tuşları ve kenara sürükleyerek yaslama standart Windows davranışıdır (manuel doğrulanacak). Büyüt düğmesi üzerinde bekleyince açılan **Snap Layouts menüsü özel başlık çubuğunda desteklenmiyor**. Bu bilinen bir sınır; varmış gibi gösterilmedi.

## 6. SQLite şeması ve migration
Konum: `%APPDATA%\app.s.desktop\s.db` (Tauri `app_data_dir`; proje klasörü kullanılmıyor). WAL, `synchronous=NORMAL`, parametreli sorgular. Çağıranın SQL metni gönderebileceği bir API yok.

| Tablo (v1) | İçerik |
|---|---|
| `schema_migrations` | sürüm, zaman, uygulama sürümü |
| `app_meta` | ilk/son açılış, açılış sayısı, uygulama sürümü, bozuk tercih yedeği |
| `preferences` | tek satır, `json_valid` CHECK'li, doğrulanmış tercih belgesi (şema 2 + `prefs.app.closeAction`): dil, tema, hareket, Dock (yer, sıra, sabitler), Island, Focus, klavye, performans, gizlilik |
| `window_state` | ana pencere geometrisi |
| `local_state` | anahtar/değer; `scope` = `user` (Focus çalışması/geçmişi) veya `demo` (otomasyon taslakları, demo proje notları). Kapsamı Rust'taki izin listesi belirliyor |

Gelecek modüller için tablo oluşturulmadı. Migration ileri yönlü ve adım başına tek işlem. Mevcut bir veri tabanı yükseltilmeden önce `VACUUM INTO` ile yedekleniyor. Başarısız adım geri alınıyor; daha yeni bir şema reddediliyor ve dosyaya dokunulmuyor. **Otomatik sıfırlama yok:**
- Okunamayan dosyada uygulama açılıyor, kalıcılık "kullanılamıyor" olarak görünüyor ve dosya bayt bayt aynı kalıyor.
- Kullanılamaz tercih kaydı `app_meta`'ya yedekleniyor.
- Bozuk alanlar tek tek varsayılana dönüyor, geçerli alanlar korunuyor.

Tarayıcı modunda (prototip QA) `localStorage` davranışı aynen sürüyor. Native'de üretim tercihleri `localStorage`'a yazılmıyor (QA: 0 anahtar).

## 7. IPC sözleşmeleri
13 tipli komut (tauri-specta ile `bindings.ts` üretiliyor). Her komutun risk etiketi, Rust'ta girdi doğrulaması ve negatif testi var. Ayrıntı `IPC_CONTRACTS.md` §9.
- RO: `app_get_info`, `app_get_capabilities`, `app_take_pending_route`, `settings_get`, `state_get_all`, `window_get_state`
- LOW: `app_close_main`, `app_quit`, `settings_set`, `settings_reset`, `state_set`, `state_remove`, `state_clear`

Hata zarfı `SError { code, messageKey, details (redakte), retryable }`. Olaylar: `app://close-requested`, `app://quit-requested`, `app://navigate`. Native QA'da reddedilenler: geçersiz belge, 70 KB belge, izin listesi dışı anahtar, gezinme (`../`) içeren anahtar, kontrol karakteri, bilinmeyen enum, eksik argüman, ve ACL dışı `plugin:window|set_size`, `set_always_on_top`, `plugin:webview|create_webview_window`, `plugin:shell|execute`, `plugin:fs|read_file`, bilinmeyen komut.

**Veri sağlayıcıları:** dokuz sağlayıcının modu Rust'tan geliyor (`app_get_capabilities`) ve Settings › Hakkında'da gösteriliyor:
- Preferences = **native** (veri tabanı yoksa *unavailable*)
- System 03 · Project 04 · Workspace 05 · Storage 06 · AI 07 · Knowledge 08 · Automation 09 · Activity 10 = **fixture**

Ekranlar demo veriye yalnız `data/` üzerinden erişiyor (Phase 03'te provider arayüzüne bağlanacak sınır). Uydurma "gerçek" değer yok.

## 8. Güvenlik değerlendirmesi ve native yetkiler
`SECURITY_MODEL.md` §13'te ayrıntılı.
- **Yetki:** `asInvoker`.
- **Capability:** tek pencereli. 13 S komutunun yanı sıra en küçük çekirdek kümesi: olay dinleme/bırakma; pencere için küçült, büyüt aç/kapat, büyütülmüş/küçültülmüş sorgusu, kapat, sürükleme ve başlık ayarlama. **shell / fs / sql / http / opener / process yok.** Bir Rust testi bu yasakları ve her izinli komutun risk etiketi olduğunu denetliyor.
- **CSP:** `default-src 'self'`, script'te inline yok, `object-src`/`frame-src`/`worker-src` `'none'`, `connect-src ipc:`. `style-src 'unsafe-inline'` onaylı ekranlardaki `style="--x"` öznitelikleri için gerekli; bu nedenle Tauri'nin bu yönergeye nonce eklemesi kapatıldı.
- **Uzak içerik yok:** 14 ekranda paket dışı istek 0.
- **Loglar:** yalnız hata türü yazılıyor; yol ve değer yazılmıyor. Kullanıcı yolu `%APPDATA%\…` olarak kısaltılıyor.
- **Gizli bilgi:** yok. Tercih belgesindeki bilinmeyen alanlar (ör. `apiKey`) Rust doğrulamasında atılıyor.
- **Bilinçli istisna:** `window.__sqa` ve `window.__s3d` tanı kancaları prototipten korundu. Yetki taşımıyorlar; Phase 03'te yalnız test derlemesine alınmaları önerilir.
- `s-security` crate'i Phase 02'de kullanıcısı olmadığı için oluşturulmadı.
- Windows güvenlik ayarlarına dokunulmadı.

## 9. Sistem tepsisi ve yaşam döngüsü
- **Tepsi** (Tauri çekirdeği, eklenti yok): resmi `s-tray` işareti; koyu görev çubuğunda beyaz, açıkta siyah. Seçim `SystemUsesLightTheme` salt okunur okunarak yapılıyor ve tema değişiminde yenileniyor. Sol tık S'yi açıyor. Menü: **S'yi aç · Ana pencereyi gizle · Ayarlar · S'den çık**, kayıtlı dilde.
- **Kapat düğmesi:** varsayılan **"Sor"**. Diyalog seçenekleri: *Tepside çalışmaya devam et / S'den çık / Vazgeç*, ayrıca "hatırla" seçeneği. Güvenli varsayılan odak *Vazgeç*. Kullanıcı seçmeden arka planda çalışma yok. Ayar: Settings › Genel › "Pencereyi kapatınca".
- **Tepside:** geometri kaydedilip ana WebView **yok ediliyor**; 6 WebView2 süreci kapanıyor ve yalnız `S.exe` (3,7–4,6 MB) kalıyor. Yeniden açılınca pencere ve geometri yeniden kuruluyor.
- **Tek örnek:** ikinci başlatma ~0,5 sn'de çıkıp mevcut pencereyi açıyor (argümanlar yok sayılıyor).
- **Çıkış:** bekleyen yazımlar boşaltılıyor ve geometri kaydediliyor. Native QA'da 7 süreç → 0.
- Frontend yanıt vermezse ikinci Kapat tıklamasında Rust karar veriyor.
- **Focus:** süre duvar saati zaman damgalarından hesaplanıyor. Ekran geçişi, küçültme ve pencerenin tamamen yok olması (tepside) boyunca doğru kalıyor. Home ve Island aynı oturumu gösteriyor. Tepsideyken WebView olmadığı için blok bitişi pencere yeniden açılınca işleniyor; bildirim Phase 13 Island/Rust zamanlayıcısına kaldı.

## 10. Native test sonuçları (release `S.exe`, gerçek WebView2)
| Paket | Sonuç |
|---|---|
| Rust birim testleri (`cargo test --workspace`) | **34/34** (s-core 9, s-persistence 7, s-desktop 18) |
| Native başlangıç testi (`tests/smoke.mjs`) | **7/7** (son EXE ile) |
| Native işlev QA (`tests/qa-native.mjs`) | **108/108 PASS + 3 MANUAL** |
| Dar düzen (`tests/narrow.mjs`, 1024×640) | taşma 0, kırpılmış kontrol 0 |

qa-native kapsamı:
- 14 ekran; demo etiketi; kırık görsel yok; native başlık
- çevrimdışı (paket dışı istek 0)
- 13 IPC reddi
- caption düğmeleriyle büyütme, geri alma ve küçültme; minimum boyut
- geometri kaydı ve geri yükleme (normal, büyütülmüş, kayıp monitör)
- tercih kalıcılığı: tema, dil, hareket, Dock yeri ve sırası, Island, kapatma davranışı
- bozuk ve eski kayıt; çöp veri tabanı dosyası
- tek örnek
- Focus: küçültmede ve tepside doğruluk
- 3D: küçültülmüşken 0 render, geri dönüşte devam
- kapat diyaloğu (Vazgeç / Tepside / hatırla)
- çıkışta 0 süreç; çıkıştan hemen sonra yeniden açma

**Bu fazda bulunan ve düzeltilen gerçek kusurlar:**
1. Küçültülmüş pencere aynı boyutta geri açılınca 3D yeniden çizilmiyordu: `resized` olayı gelmiyordu. Odak, taşınma ve işaretçi olaylarına ek olarak yalnız küçültülmüşken 2 sn'lik bir kontrol eklendi.
2. Büyütülmüş geri yüklemede normal konum kayboluyordu (gizli pencere büyütülüyordu). Sıra değiştirildi: konumla → göster → büyüt.
3. Workspaces oda görselleri native'de kırıktı: `public/concepts` terfi sırasında dışarıda kalmıştı. Kopyalandı ve QA'ya "kırık görsel yok" kontrolü eklendi.
4. Native'de "bu tarayıcıda saklanır" gibi yanlış ifadeler vardı; masaüstüne özgü metinlerle geçersiz kılındı.
5. Tarayıcıda `favicon.ico` 404 veriyordu; resmi uygulama ikonu bağlandı.

Test aracı düzeltmeleri (ürün kusuru değil): PowerShell çıktısının kod sayfası "·" karakterini bozuyordu (UTF-8'e zorlandı); küçültülmüş pencerede `MainWindowHandle` başka bir pencereyi döndürüyordu (tutamaç önbelleğe alındı).

**Önceki test altyapısı, üretim frontend'inde, tarayıcıda (native test değildir):** 01B.1 **142/142**, 01B.2 **173/173**, 01B.3 **201/201**, senaryolar **41/41**.
- 01B.1 ilk koşuda favicon 404 nedeniyle 141/142 verdi (düzeltildi).
- Bir koşuda zamanlamaya bağlı 141/142 görüldü, tekrarında 142/142 (QA-FLAKY-02, §14).
- Kontroller benzersiz sayıldı; aynı kontrol iki kez sayılmadı.

TypeScript `tsc --noEmit` **PASS**; production `vite build` + `tauri build` **PASS** (son kaynak).

## 11. Görsel regresyon (gerçek native pencere vs onaylı prototip)
Native pencere Win32 ile boyutlandırıldı; istemci alanı **tam olarak** 1280×720, 1920×1080 ve 2560×1440 oldu (2560, 1920 ekranı aşan gerçek bir pencere). Prototip headless Edge'de (donanım GPU) aynı boyutlarda çekildi. Fark: kanal başına 24/255 eşiğiyle piksel oranı (`tests/visual.mjs`, görüntüler `apps/desktop/tests/out/visual/`).

| Ekran | 1280×720 | 1920×1080 | 2560×1440 |
|---|---|---|---|
| Home | 4,1 % | 0,7 % | 0,3 % |
| Projects | 2,5 % | 2,2 % | 1,7 % |
| Workspaces 3D | 5,3 % | 0,2 % | 0,05 % |
| System | 5,3 % | 0,1 % | 0,05 % |
| AI Center 3D | 7,6 % | 6,3 % | 0,05 % |
| Automations | 6,2 % | 4,1 % | 3,0 % |
| Focus | 3,2 % | 0,2 % | 0,06 % |
| Settings | 3,2 % | 1,5 % | 1,2 % |
| Command / Island / Dock sol (1920) | — | 0,8 / 0,5 / 0,5 % | — |

**Farkların gerekçesi** (incelendi, kusur yok):
1. **Native WebView'de dikey kaydırma çubuğu (~15 px):** taşan ekranlarda içerik 15 px kayıyor. Headless prototip çubuğu gizliyor. En büyük farklar (1280'de AI 7,6 %, Automations 6,2 %) bundan geliyor.
2. **Kasıtlı metin ve kabuk değişiklikleri:** "Core Experience / Prototip" → "Personal Command Center / Demo verisi", ayrıca native caption düğmeleri.
3. **Zamana bağlı içerik:** saat, göreli zamanlar.

Font, boşluk ve DPI farkı görülmedi (Inter / Space Grotesk / JetBrains Mono paketli ve aynı). 3D sahneler native'de gerçek GPU ile çiziliyor (2560'ta incelendi).

**Geçersiz örnek:** açık tema karşılaştırmasında native görüntüler 2560'ta, prototip 1920'de çekildi (31,6 %). Bu karşılaştırma **sayılmadı**; açık tema görsel onayı manuel listede.

## 12. Performans (gerçek native ölçüm)
Ortam: release `S.exe` (LTO, strip), WebView2 158, ANGLE D3D11 **RTX 4050**, Ryzen 7 7735HS 16 mantıksal çekirdek, 1920×1080 @100 %.

Yöntem: CPU = süreç ağacı CPU zamanı farkı / süre / çekirdek; RAM = Private Working Set toplamı (S.exe + 6 msedgewebview2); GPU = `GPUPerformanceCounters_GPUEngine` WMI sınıfı (Türkçe Windows'ta sayaç yolu yerelleştirildiği için). Betik: `tests/perf-native.mjs`.

| Ölçüm | Sonuç | Hedef | Durum |
|---|---|---|---|
| Başlangıç → pencere | medyan 402–424 ms | — | — |
| Başlangıç → ilk ekran (5 koşu) | medyan **783–805 ms** (749–1157 aralığı) | ≤ 3 s | **PASS** (OS önbelleği sıcak; yeniden başlatma sonrası soğuk NOT_RUN) |
| Tepsiden pencere | 871–1015 ms (ikinci süreç + tek örnek devri dahil; üst sınır) | ≤ 800 ms | **KISMİ**: tepsi tıklaması yolu ayrıca ölçülmedi |
| Home boşta CPU (120 sn) | **%0,025–0,084** | < %1 | **PASS** (5 dk değil 120 sn) |
| Home boşta RAM (ağaç) | **102,8–103,1 MB** (S.exe 3,9 + WebView2 99) | 150–200 MB | **PASS** |
| Home boşta GPU | %0 | — | — |
| Küçültülmüş (3D + Focus açık, 30 sn) | CPU %0,016–0,041, GPU %0, **0 render** | < %0,5 | **PASS** |
| Tepside (WebView yok, 60 sn) | CPU **%0,000**, RAM **3,7–4,6 MB** | < %0,5 · ≤ 40 MB | **PASS** |
| Focus çalışırken (20 sn) | CPU %0,069 · GPU %0 | — | — |
| Çıkıştan sonra kalan süreç | **0** (7 → 0) | 0 | **PASS** |
| EXE | 8 157 696 bayt (7,78 MiB), kurulum paketi yok | PB-15 ≤ 25 MB | bilgi (paket Phase 14) |

| 3D sahne (gerçek GPU) | Hazır | Etkileşimde FPS | p50 / p95 / p99 ms | >50 ms kare | Döndürürken GPU (ort./maks.) | Boşta 6 sn render | Ağaç RAM |
|---|---|---|---|---|---|---|---|
| Workspaces | 1,31 sn (ilk yükleme, three.js parçası dahil) | 136 | 7,0 / 11,6 / 17,7 | 0 | %13,7 / %22 | **0** | 147 MB |
| System donanım | 0,45–0,53 sn | 138–142 | 6,9 / 7,6–9,4 / 13–15 | 0 | %2 / %6 | **0** | 142–163 MB |
| AI Center ofis | 0,83–1,05 sn | 137–138 | 7,0 / 9,5–11,6 / 17–19 | 0 | %6,3 / %16 | 65 (durum animasyonu açık, ≤ 12 fps, tasarım gereği; duraklatılabilir) | 189–201 MB |

- **Sahne geçişlerinde kaynak temizliği** (6 tur Workspaces → System → AI → Home): JS heap 4,2 → 4,8 MB, DOM düğümü 328 sabit, canvas 0. Sızıntı yok. Ağaç RAM 199 → 257 MB ve sonra düzleşiyor (GPU/sürücü önbelleği). Home'a dönüp boşta kalınca 136 MB.
- **Ölçüm notu (dürüst kayıt):** ikinci ölçüm koşusunda 3D turundan sonra Home boşta CPU %1,43 ve Focus'ta %1,23 görüldü. Aynı adımlar ilk koşuda %0,008 ve %0,069 vermişti. Ayrı tanı koşusunda yeniden üretilemedi (renderer %0,05 → 20 sn sonra %0,01; çalışan animasyon 0). En olası neden, ikinci koşuda heap ölçümü için açılan `HeapProfiler` CDP alanının renderer enstrümantasyonudur. Bu satır bütçe kararında kullanılmadı ve gözlem olarak bırakıldı.
- **Bütçe uygunluğu:** PB-01, PB-03, PB-04, PB-05, PB-06 ve PB-11 PASS. PB-02 KISMİ. Diğerleri NOT_RUN (`PERFORMANCE_BUDGET.md`).
- Görsel kalite düşürülerek optimizasyon yapılmadı.
- **Paket boyutu (gzip):** ana JS 90,5 kB (prototipte 88,6; +1,9 kB native kabuk), ana CSS 17,2 kB, three.js 147,2 kB (tembel).

## 13. Graphify
- **Kurulum:** `graphify 0.9.123` doğrulandı. Bu sürümde `update` için `--no-label` seçeneği yok, kullanılmadı. Komut yardım metnine göre LLM'siz (`update … (no LLM needed)`).
- **Çalıştırılan:** `graphify update .` iki kez, deterministik AST, **LLM çağrısı yok**, **token maliyeti 0**. Sonuç: 2028 düğüm, 5317 kenar, 102 topluluk; `graphify cycles` → **0 döngü**.
- **Kapsam:** `crates/`, `apps/desktop/src`, `apps/desktop/src-tauri/src`. `.graphifyignore` genişletildi: `apps/desktop/tests/out/`, `apps/desktop/dist/`, `*.webp`, `*.bak`. `design/experience/`, raporlar, kanıtlar, `target`, `node_modules`, veri tabanları, ikonlar ve fontlar dışarıda.
- **Semantik çıkarım çalıştırılmadı.** Mimari belgeler değişti (ARCHITECTURE, IPC_CONTRACTS, SECURITY_MODEL, ADR-0012, ADR dizini). Politika gereği tek bir incremental semantik koşu yalnız **kullanıcı onayıyla** yapılır; tahmin ~50–70 bin token (4–5 belge, `GRAPHIFY.md` §4 ölçeği). **Beklemede.**
- Önceki toplam 424.990 token; Phase 02 maliyeti **0**.

## 14. Açık QA maddeleri
Ayrıntı `QA_OPEN_ITEMS.md` › Phase 02.

| Madde | Durum |
|---|---|
| PERF-02 | **PASS (GERÇEK native)** |
| PERF-06 | **PASS (GERÇEK)**; uyku/uyanma NOT_RUN |
| PERF-07, PERF-08 | NOT_RUN |
| PERF-09 | AÇIK RİSK (AI ofis hazır olma 0,83–1,05 sn) |
| A11Y-01, A11Y-06, A11Y-08 | NOT_RUN (ekran okuyucu) |
| A11Y-03 | gerçek Yüksek Karşıtlık NOT_RUN |
| A11Y-05 | DEFERRED (1024'te kullanılabilir, sıkışık) |
| WIN-01 | MANUAL (sürükleme, Snap, kenardan yeniden boyutlandırma) |
| WIN-02 | MANUAL (tepsi tıklamaları, simge rengi) |
| WIN-03 | NOT_RUN (gerçek %125/%150 ölçek, ikinci monitör; Windows ölçeği değiştirilmedi) |
| QA-FLAKY-02 | test kırılganlığı |

## 15. Başlatma ve kapatma
- **EXE:** `C:\Proje\S\target\release\S.exe` (8 157 696 bayt). Başlatmak için çift tıklayın ya da PowerShell'de `& "C:\Proje\S\target\release\S.exe"`. Geliştirme sunucusu gerekmez.
- **Kapatma:** pencerede ✕ → *S'den çık*, ya da tepsi simgesi sağ tık → **S'den çık**. *Tepside çalışmaya devam et* seçilirse S tepside kalır; tepsi simgesine tıklayınca geri açılır.
- **Yeniden derleme:** `cd C:\Proje\S\apps\desktop; $env:CARGO_BUILD_JOBS="6"; pnpm tauri build --no-bundle` (release ~1,5–3,5 dk). Geliştirme: `pnpm app:dev`.
- **Testler:**
  - `cargo test --workspace`
  - `node apps/desktop/tests/smoke.mjs`
  - `node apps/desktop/tests/qa-native.mjs` (S veritabanını yedekleyip geri yükler)
  - `node apps/desktop/tests/perf-native.mjs`
- **Kullanıcı verisi:** `%APPDATA%\app.s.desktop\s.db`, WebView2 profili `%LOCALAPPDATA%\app.s.desktop\EBWebView`.

## 16. Kapsam sapmaları (gerekçeli)
- **React:** Phase 03'e kaldı (ADR-0012, onay bekliyor). Zustand, Tailwind ve Motion eklenmedi.
- **`s-security`, İzin Merkezi, Audit Log, Onboarding** (ROADMAP 02d): Phase 02'de yol, onay jetonu ve riskli işlem olmadığı için ilk kullanıcılarına (Phase 03/04) ertelendi.
- **CI ve Playwright taşıması:** yapılmadı (remote yok; native testler bağımlılıksız CDP betikleri). `tauri-driver` spike'ı yapılmadı.
- **Segmented ve DetailPanel konsolidasyonu, font WOFF2:** yapılmadı (görsel değişiklik riski; Phase 03 ile).

## 17. Kullanıcı manuel test listesi
1. **Görsel onay:** `S.exe`'yi açın; 14 ekranı Dock'tan gezin, iki tema ve iki dilde.
2. **Pencere:** başlıktan sürükleyin; çift tıklayarak büyütün; Win+←/→ ve Win+Z ile Snap'i deneyin; kenardan küçültüp minimumda durduğunu görün; caption düğmelerini kullanın.
3. **Tepsi:** simgenin görev çubuğu temanızla uyumunu kontrol edin (Ayarlar › Kişiselleştirme › Renkler'de kendi isteğinizle). Sol tık açar; sağ menüde Aç / Gizle / Ayarlar / Çık.
4. **Kapatma:** ✕ ile diyaloğu görün. *Tepside…* seçin, Görev Yöneticisi'nde yalnız S.exe kaldığını görün; tepsiden geri açın.
5. **Focus:** bir blok başlatın, pencereyi küçültün veya tepsiye gönderin, birkaç dakika sonra açın ve sürenin doğru olduğunu görün.
6. **Narrator:** Win+Ctrl+Enter ile açın; Home, Automations (Liste), Timeline ve Settings'te Tab ile gezin; caption düğmelerinin adlarını dinleyin.
7. **Yüksek Karşıtlık:** Ayarlar › Erişilebilirlik › Karşıtlık temaları; odak ve seçim çerçeveleri ile caption düğmeleri görünüyor mu?
8. **Ölçek / monitör:** %125/%150 ölçek veya ikinci monitörde açma ve geri yükleme.
9. **Açık tema** görsel karşılaştırması.

## 18. Phase 03 için önerilen kapsam
- System Engine (03a–03f): `sysinfo` ve PDH ile CPU/RAM/disk/ağ, abonelik tabanlı örnekleyici; görünmezken örnekleme 0.
- **System ekranı React'e** (ADR-0012), `SystemDataProvider` native uygulaması ve `Availability` + kaynak gösterimi.
- `s-security`'nin ilk parçası (süreç sonlandırma planı ve onay jetonu, 03d).
- PB-13 ölçümü; `perf-native.mjs` betiğinin CI'a uygun hale getirilmesi.
- Tanı kancalarının (`__sqa`, `__s3d`) yalnız test derlemesine alınması.
- PB-02 iyileştirmesi: tepsiden açılışta WebView ısıtma ile bellek arasındaki ödünleşim ölçülerek karar verilmeli.

## 19. Bellek ve çalışma ortamı
- Başlangıçta 6,0 GB boş (15,2 GB toplam). Release derlemeleri sırasında izleyici < 2 GB uyarısı vermedi; ölçülen en düşük boş bellek 6,6 GB.
- Derlemeler `CARGO_BUILD_JOBS=6` ile ve sırayla yapıldı. Sunucular ve test tarayıcıları her adımdan sonra kapatıldı; arta kalan S, test Edge ya da Vite süreci yok.
- Kullanıcının uygulamalarına ve Windows ayarlarına dokunulmadı.
- Test çıktıları ve geçici DB yedekleri `apps/desktop/tests/out/` altında ve gitignore'da. Yedekler test sonunda geri yüklenip silindi.

## 20. Git durumu
Son commit `61182d3` (Phase 01 kapanışı). Phase 02 değişiklikleri **commit edilmedi**:
- **Yeni:** `Cargo.toml`, `Cargo.lock`, `crates/`, `apps/`, `docs/adr/0012-…`, `PHASE_02_PROGRESS.md`, bu rapor
- **Değişen:** `.gitignore`, `.graphifyignore`, `CLAUDE.md`, `ARCHITECTURE.md`, `IPC_CONTRACTS.md`, `SECURITY_MODEL.md`, `PERFORMANCE_BUDGET.md`, `QA_OPEN_ITEMS.md`, `ROADMAP.md`, ADR dizini

Git dışında: `target/`, `node_modules/`, `dist/`, `apps/desktop/tests/out/`, `permissions/autogenerated/`. Push yok.

---

**S — PHASE 02 READY FOR REVIEW**
