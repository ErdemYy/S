# S — Native Handoff (Phase 01C/D → Phase 02)

**Durum:** Taslak, Phase 01C/D teslimatı (2026-11-30). Bağlayıcı kararlar ADR'lerdedir; bu belge onları değiştirmez, prototipten native ürüne geçişin **nasıl** yapılacağını planlar. Değişiklik önerileri "ADR önerisi" olarak işaretlidir ve kullanıcı onayı gerektirir.

---

## 1. Başlangıç noktası (kanıt)
Prototip `design/experience/`: Vite 8 + TypeScript 6 (strict), framework yok. ~10,5 bin satır TS + ~2 bin satır CSS. 14 ekran, 3 kabuk bileşeni (Dock, Command, Island), tek bağımlılık `three@0.187`.

| Katman | Prototipte | Native'e taşınabilirlik |
|---|---|---|
| Tasarım token'ları | `design/tokens/tokens.json` → `tokens.css` (build betiği, kontrast denetimi) | **Olduğu gibi.** React'te de aynı CSS değişkenleri. |
| Ekran CSS'i | `styles/app.css`, `intel.css`, `prod.css` + 5 tembel ekran CSS'i, BEM benzeri sınıflar, yalnız token | **Olduğu gibi** (CSS dosyaları bileşenlere taşınır; CSS-in-JS gerekmez). |
| Saf mantık modülleri | `core/focus.ts` (zaman damgası), `core/store.ts` (şema 2 doğrulama), `data/automations.ts` (doğrulama, döngü, sıralama), `data/activity.ts` (aralık birleşimi), `data/assistant.ts` (niyet kuralları), `components/panzoom.ts` | **Doğrudan yeniden kullanılır** (DOM'a bağımlı değil; birim testlenebilir). |
| 3D | `three/runtime.ts` (talep üzerine render, tek sahne, dispose + context loss), `kit.ts`, `rooms.ts`, `hardware.ts`, `office.ts` | **Imperatif çekirdek olarak korunur**, React'te `useEffect` ile bağlanır (bkz. §3). |
| Ekranlar | String şablon + olay delegasyonu (`mountX(view, route) → { update, destroy }`) | **Yeniden yazılır** (React bileşenleri); görsel ve etkileşim sözleşmesi prototiptir. |
| Router | Hash router (`#/<ekran>/<görünüm>/<seçim>`) | Rota şeması korunur; React Router veya TanStack Router (hash veya memory). |
| Demo veri | `data/world.ts`, `projects.ts`, `activity.ts`… (fixture) | **Adapter'ın `Fixture*Provider` uygulaması** olarak kalır (Storybook / E2E / demo modu). |
| i18n | Düz sözlükler (TR+EN), tembel kayıt (`addDict`) | Anahtarlar korunur; ICU gerekmez. |

## 2. Frontend kararı: React gerekli mi?
**Öneri: ADR-0001 (React 19 + TS) korunur, ama taşıma "yeniden tasarım" değil "yeniden barındırma" olarak yapılır.**

Gerekçe:
- Prototipin string-şablon + tam yeniden render modeli 14 ekranda çalıştı, fakat native üründe canlı veri akışı (Phase 03: saniyelik metrikler, olay akışları) **kısmi güncelleme** gerektirir. Prototipte bu her ekranda elle yazıldı (ör. Focus `tick()`, Automations sürüklemede yalnız düğüm + kenar). React bu sorumluluğu tek modele indirger; bakım riski azalır.
- Ekosistem kararları (React Flow Phase 09, Vitest/Playwright, tauri-specta TS bağları) React'i varsayıyor.
- Maliyet: 14 ekran + 3 kabuk bileşeni. Saf mantık, CSS ve 3D çekirdeği taşındığı için iş büyük ölçüde **şablon → JSX** ve **olay delegasyonu → bileşen olayları**dır. Tahmini 3–5 iş haftası, ancak tek seferde değil, her ekran kendi native motoru geldiğinde (Phase 03–12) taşınır.

Alternatif (reddedilmesi önerilen): prototipi framework'süz üretime almak. Daha hızlı başlar, ama canlı veri, form durumu ve erişilebilir bileşen tutarlılığı her ekranda elle çözülmeye devam eder.

**ADR önerisi (ADR-0008 değişikliği):** 3D için React Three Fiber yerine mevcut imperatif `runtime.ts` + ince React sarmalayıcısı. Ölçülmüş talep-üzerine-render, dispose ve tek-sahne davranışı R3F'ye taşınırken yeniden doğrulanmak zorunda kalmaz. R3F, ancak yeni 3D sahne yazımı gerektiğinde değerlendirilir.

**ADR önerisi (Phase 09):** React Flow kararı açık bırakılır. Prototip editörü (~550 satır, doğrulama modeli ayrı) React'e taşınabilir. React Flow yalnız kullanıcı onaylı ek gereksinimlerde (gruplama, otomatik yerleşim) seçilir.

## 3. Geçiş yaklaşımı (düşük risk)
1. **02a:** pnpm workspace içinde `apps/desktop` (Tauri) + `packages/ui` (React primitifleri) + `packages/core` (prototipten taşınan saf modüller: focus, prefs doğrulama, automation modeli, activity matematiği, panzoom) + `packages/three` (runtime + kit, değişmeden).
2. **02c:** `packages/ui` primitifleri prototipteki sınıf adları ve CSS ile birebir: Button, IconButton, Field/Search, Select, Switch, Checkbox, Segmented (radiogroup), Tabs (link), Tooltip, Menu, Dialog (alertdialog, odak tuzağı, odak geri yükleme), Popover, Toast, Status/Availability (`av()`), Progress, DataTable, DetailPanel, LoadState (`stateView`). Kaynak: `docs/DESIGN_SYSTEM.md` §Bileşen envanteri (Phase 01C/D).
3. **02c:** Kabuk: Dock (taşma menüsü dahil), Command (arama + yerel kural NL), boş odalar ("henüz yok" durumları). Island ana pencere içindeki prototip kapsülü olarak değil, Phase 13'te ayrı pencere olarak gelir.
4. Her motor fazında (03…12) ilgili ekran: fixture adapter ile React'e taşınır → görsel regresyon prototip ekran görüntüsüne karşı → native adapter bağlanır.
5. Prototip **referans uygulama** olarak kalır (silinmez); `qa*.mjs` betikleri Playwright'a taşınır.

## 4. Veri adapter sözleşmeleri
Ortak kurallar: her değer `Availability<T>` (ADR-0007: `Available | Unknown{why} | Unavailable{why} | PermissionRequired{scope}`); hata modeli IPC zarfı (`IPC_CONTRACTS.md` §3: `{ ok: false, error: { code, message, retryable } }`); her provider bir **Fixture** ve bir **Native** uygulamaya sahiptir. Seçim, yapılandırma ile yapılır; ekran hangisinin kullanıldığını bilmez. Demo modu ekranda "Prototip verisi" rozetini zorunlu tutar.

| Provider | Sorumluluk | Ana tipler (prototipteki adlar) | İzin | Güncelleme | IPC sınırı (öneri, `<modül>_<eylem>`) |
|---|---|---|---|---|---|
| `SystemDataProvider` | CPU/RAM/GPU/disk/ağ metrikleri, süreçler, servisler, portlar, Docker, WSL | `Part`, `Metric`, `Proc`, `Service`, `Port`, `Container`, `Distro` | Yok (okuma); sonlandırma = plan/onay | Abonelik: görünürken 1–2 sn, görünmezken durur | `system_snapshot`, `system_subscribe`, `process_plan_kill` → `process_execute_kill` |
| `ProjectDataProvider` | Projeler, Git durumu, proje servisleri | `Project`, `git`, `services` | İzinli kökler | Olay (dosya izleyici) + elle yenileme | `project_list`, `project_git_status` |
| `WorkspaceProvider` | Çalışma alanları, etkinleştirme | `HomeState`, oda tanımları | Uygulama başlatma = düşük risk | Olay | `workspace_list`, `workspace_plan_activate` → `…_execute_…` |
| `StorageProvider` | Kullanıcı tetiklemeli tarama, ağaç, temizlik | `FNode`, `CleanCat` | İzinli kökler (ScopedPath) | Taramalı, iptal edilebilir, ilerleme olayı | `storage_scan_start/cancel`, `storage_plan_clean` → `storage_execute_clean` (Geri Dönüşüm Kutusu) |
| `AIProvider` | AI araç oturumları, sağlayıcı durumları, devir | `Session`, `Tool`, `Handoff`, `Prompt` | Sağlayıcı başına açık bağlantı; anahtar Credential Manager | Olay / yoklama yok | `ai_sessions`, `ai_provider_status` |
| `KnowledgeProvider` | Dizin, arama, ilişkiler | `KNode`, `KEdge` | İzinli kökler | Artımlı dizin | `knowledge_search`, `knowledge_graph` |
| `AutomationProvider` | Akış saklama, doğrulama, plan/çalıştırma | `AutomationDefinition/Node/Connection/Run` | Düğüm risk sınıfına göre | Çalıştırma olayları | `automation_save`, `automation_validate`, `automation_plan_run` → `automation_execute_run`, `automation_stop` |
| `ActivityProvider` | Etkinlik olayları (isteğe bağlı, varsayılan kapalı) | `ActivityEvent` | Gizlilik › Etkinlik izleme | Olay; özetler Rust'ta birleşimle | `activity_range`, `activity_summary` |
| `PreferencesProvider` | Sürümlü tercihler (SQLite) | `Prefs` (şema 2) | Yok | Yazma anında | `prefs_get`, `prefs_set` (Rust'ta aynı alan doğrulaması) |

Focus oturumu (`FocusSession`) `ActivityProvider`'a yazılır; zamanlayıcı mantığı frontend'de kalabilir (zaman damgası), ama Island ve ana pencere arasında Rust olayıyla senkronlanır (§5).

## 5. S Island — Phase 13 teknik taslağı (ADR-0011'in uygulanması)
Onaylı Island tasarımı değişmez. Bu bölüm pencereyi tanımlar.

| Konu | Yaklaşım | Windows sınırı / risk |
|---|---|---|
| Pencere | Ayrı Tauri `WebviewWindow` (`label: "island"`): `decorations: false`, `transparent: true`, `skipTaskbar: true`, `resizable: false`, `shadow: false`; ayrı küçük HTML girişi (Island bileşeni + token CSS) | Her WebView2 penceresi kendi renderer sürecini paylaşır; boşta bellek ölçülmeli (hedef: tek başına ≤ 40 MB ek, spike) |
| Always-on-top | Tercihe bağlı `setAlwaysOnTop` | Yükseltilmiş (admin) pencerelerin üstüne çıkamaz (UIPI); S `asInvoker` kalır |
| Konum | Etkin/birincil/imleç monitörünün **çalışma alanı** üst ortası (`GetMonitorInfo.rcWork`); `WM_DPICHANGED` ve `WM_DISPLAYCHANGE` ile yeniden konum | Çentik yok; görev çubuğu üstteyse çalışma alanı aşağı kayar |
| DPI | Per-Monitor v2 (Tauri varsayılanı); geometri mantıksal pikselde | Monitörler arası sürüklemede ölçek sıçraması |
| Geometri | Idle 220×44, compact ≤ 460×44, expanded 420×(içerik) (prototip CSS ile aynı); boyut animasyonu WebView içinde, pencere hedef boyuta bir kez ayarlanır | Pencere boyutunu kare kare değiştirmek titrer; geniş tuval + tıklama geçirgenliği tercih edilir |
| Hover / click | Tercih: tıklama veya üzerine gelme. Üzerine gelme için Rust tarafında imleç izleme yerine WebView `pointerenter`; geçirgen alanda `WM_NCHITTEST`/`set_ignore_cursor_events` | Geçirgen pencerede hover olayı gelmez → kapsül alanı geçirgen değil, çevresi geçirgen |
| Odak çalmama | `focus: false`, gösterirken `ShowWindow(SW_SHOWNOACTIVATE)`, `WS_EX_NOACTIVATE`; klavye yalnız kullanıcı tıklayınca | Tauri API'si yetmezse `windows` crate ile ek stil (Rust, PRIVILEGED değil) |
| Tam ekran | `SHQueryUserNotificationState` (QUNS_BUSY / RUNNING_D3D_FULL_SCREEN / PRESENTATION_MODE) + ön plan penceresi monitörü kaplıyor mu (`GetWindowRect` vs `rcMonitor`); kullanıcı istisna listesi | Kenarlıksız pencereli oyunlar sezgiseldir; yanlış pozitif/negatif olur → manuel QA |
| Çoklu monitör | Tercih: birincil / etkin pencere / imleç | "Etkin pencere" için `GetForegroundWindow` → `MonitorFromWindow` |
| Yaşam döngüsü | Ana pencere kapatılınca tepsiye iner; Island süreç içinde yaşar. Ana WebView yok edilebilir (bellek), Island WebView kalır | Tek süreç: Island çökerse ana uygulama da etkilenir → panik yakalama + pencere yeniden yaratma |
| Sistem tepsisi | Tepsi menüsü: S'yi aç, Island'ı gizle/göster, Focus başlat/duraklat, çıkış | — |
| Kaynak | Boştayken sıfır render, sıfır yoklama; güncellemeler yalnız olayla (Focus her saniye yalnız çalışırken) | Ölçüm: PB-07 |
| Şeffaflık | WebView2 arka planı şeffaf + CSS cam; Win11'de `DWMWA_WINDOW_CORNER_PREFERENCE`, Win10'da köşe kırpma CSS | Win10'da akrilik/mica yok; cam efekti "kapalı" tercihine düşer |
| Durum senkronu | Tek kaynak Rust: `island_state` (Focus, otomasyon, AI, uyarı); iki pencere `listen("island://state")`; komutlar IPC üzerinden (`focus_start` vb.) | Prototipteki `core/live.ts` + `core/focus.ts` olay şekli korunur |

Spike listesi (13c öncesi): tıklama geçirgenliği + hover, odak çalmama, tam ekran algılama doğruluğu, Win10/11 şeffaflık, iki WebView boş bellek.

## 6. Diğer native konular
- **Routing:** hash rota şeması korunur (derin bağlantılar, Command hedefleri). Tauri'de `tauri://` altında hash routing sorunsuz.
- **Ortak state:** küçük gözlemlenebilir store (prototipteki gibi) veya Zustand; global "her şey" store'u yok. Native durum (metrikler, olaylar) provider abonelikleriyle gelir.
- **Yerel saklama:** `localStorage` yalnız UI tercihleri için geçici; kalıcı veri SQLite (`PreferencesProvider`). Prototipin `validateState` mantığı Rust'ta da (serde + alan doğrulama) uygulanır.
- **WebView2:** Edge (Chromium) motoru; prototip zaten Edge'de test ediliyor. CSS `zoom` (metin ölçeği) Chromium'da standarttır. `color-mix`, `field-sizing` desteklenir; Win10'da Evergreen WebView2 şartı.
- **Offline:** prototip ağ istemiyor (QA'da doğrulandı); fontlar paketli. Native'de de varsayılan sıfır ağ.
- **Hata yönetimi:** her provider çağrısı `Availability` veya IPC hata zarfı döndürür; UI `LoadState` (loading/empty/unknown/unavailable/error + retry) bileşenini kullanır (prototipte `stateView`).
- **Paketleme:** Phase 20 (eski Phase 14; MSI/NSIS, imzalı güncelleme). Phase 02'de yalnız `tauri build` release doğrulaması.

## 7. Phase 02 — önerilen kapsam ve kabul kriterleri
**Sıra:** 02a monorepo + `packages/core` (prototip saf modülleri + birim testleri) → 02b Tauri kabuğu, pencere/tepsi, tipli IPC iskeleti, `PreferencesProvider` (SQLite) → 02c `packages/ui` primitifleri + Dock + Command + boş odalar (fixture adapter ile Home ve Settings) → 02d Ayarlar, İzin Merkezi, Audit Log, i18n → 02e CI, Playwright'a taşınmış klavye akışları, ölçüm betiği (`perf-gpu.mjs` yöntemi + native bellek).

**Kabul kriterleri (öneri, ROADMAP'e işlendi):**
1. Release derlemesi açılıyor; kapatınca tepsiye iniyor, ana WebView yok ediliyor, tepsiden geri açılıyor.
2. Home ve Settings React'te prototip ekran görüntüleriyle görsel olarak eşleşiyor (1920×1080, iki tema, iki dil; fark yalnız gerekçeli).
3. Tercihler SQLite'ta; bozuk/eski kayıt testleri (prototip QA'sındaki üç senaryo) Rust tarafında geçiyor.
4. `packages/core` birim testleri: Focus zaman damgası, aralık birleşimi, otomasyon döngü/geçersiz bağlantı, tercih doğrulama.
5. Dialog odak tuzağı + odak geri yükleme, Dock rovingtabindex, Command klavye akışı Playwright'ta.
6. Boştayken CPU ve bellek ölçülmüş (PB-01/03/05/06), PASS/FAIL gerekçeli; 150–200 MB hedefi **native** ölçümle değerlendiriliyor.
7. Hiçbir IPC komutu risk etiketi + girdi doğrulaması + negatif test olmadan eklenmemiş.

## 8. Graphify yeniden etkinleştirme planı
Toplam harcama (önceki fazlar): 424.990 token. Bu fazda: 0.
- Native kod başlayınca (Phase 02a) yalnız **AST/deterministik** `graphify update .` (ücretsiz) kullanılır: `crates/`, `apps/desktop/src`, `packages/`.
- Semantik (LLM) çıkarım yalnız mimari belgeler değiştiğinde ve kullanıcı onayıyla, tek incremental koşu; `docs/reports/**`, `screenshots/**`, `docs/reports/evidence/**`, `design/experience/**` (referans prototip) dışarıda kalır.
- `.graphifyignore`'a eklenmesi önerilen: `**/dist/**`, `**/target/**`, `**/*.webp`, `**/*.png`, `docs/reports/**`.
- Her faz raporu gerçek token maliyetini yazar.
