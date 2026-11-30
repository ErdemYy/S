# S — Core Experience Studio (Phase 01B.1 + 01B.2 + 01B.3)

Bu klasör, S'nin temel mekânsal deneyimini gerçek tarayıcıda incelemek için hazırlanmış **etkileşimli bir prototiptir**. Native uygulama değildir ve ürün kodu sayılmaz.
Ekranda görünen bütün değerler **prototip verisidir**. Prototip gerçek klasör, sistem bilgisi veya hesap okumaz; hiçbir uygulamayı başlatmaz, dosya taşımaz veya silmez. Ağa da çıkmaz.

## Başlatma

Gereksinimler: Node 22 veya üstü ve pnpm. Bağımlılıklar `pnpm-lock.yaml` ile sabitlenmiştir.

```powershell
cd design\experience
pnpm install          # ilk kez
pnpm dev              # http://127.0.0.1:5174/  (yalnız bu bilgisayardan erişilir)
```

Sunucuyu durdurmak için `Ctrl+C` kullanın. Üretim derlemesi için `pnpm build`, ardından önizleme için `pnpm preview` çalıştırın (aynı adres ve port).

İnceleme için URL parametreleri: `?theme=light|dark` · `?lang=tr|en` · `?motion=reduced` · `?home=neutral|development|gamedev|study|focus` · `?dock=left` · `?fresh` (kayıtlı tercihleri yok sayar).
Rotalar: `#/home` · `#/projects` · `#/projects/<id>[/<sekme>]` · `#/workspaces/<oda>` · `#/system/<hardware|processes|services|network|ports|docker|wsl>[/<seçim>]` · `#/storage/<map|rings|tree|files|projects|history|clean>[/<klasör>]` · `#/ai/<office|sessions|providers|prompts|handoff|usage>[/<seçim>]` · `#/knowledge[/graph|list|search/<sorgu>]` · `#/atlas[/map|list/<varlık>]`.

Phase 01B.2 ekranları (System, Storage, AI Center, Knowledge, System Atlas) **demo verisi** kullanır. Kaynak: `src/data/world.ts`, ortak ve tip güvenli fixture katmanı. Bu katman `consistency()` ile kendini denetler. Hiçbir ekran gerçek donanım, dosya, işlem, servis, Docker/WSL veya AI hesabı okumaz ya da değiştirmez. Her ekranda "Demo durumu" seçicisiyle Loading, Empty, Unknown, Unavailable ve Error durumları denenebilir.

Phase 01B.3 ekranları (Automations, Timeline, Focus, Assistant, Settings) tembel yüklenen ayrı parçalardır. Veri: `src/data/automations.ts`, `src/data/activity.ts`, `src/data/assistant.ts`. Ortak durum: `src/core/focus.ts` (zaman damgasına dayalı Focus oturumu; Home, Island, Timeline ve Assistant aynı oturumu görür) ve `src/core/live.ts` (otomasyon/asistan olay yolu). Tercihler `src/core/store.ts` içinde sürümlü (şema 2) ve alan alan doğrulanır; bozuk veya eski kayıtta uygulama varsayılanlarla açılır. Ek rotalar: `#/automations/<editor|list|runs>[/<akış>]` · `#/timeline/<day|week|month>[/<YYYY-AA-GG>[/<olay>]]` · `#/focus` · `#/assistant[/ask/<soru>]` · `#/settings/<bölüm>`.
Hiçbir otomasyon, asistan planı veya ayar işletim sisteminde işlem yapmaz: simülasyonlar yalnız demo durumunu değiştirir. Dil modeli bağlı değildir; Assistant kural tabanlıdır.

## Kısayollar
`Ctrl K` S Command · `Tab` (Command içinde) doğal dil modu · `G H` / `G P` / `G W` / `G S` / `G D` / `G A` / `G K` / `G T` / `G O` / `G L` / `G F` / `G I` / `G ,` (Settings › Klavye üzerinden değiştirilebilir; çakışmalar işaretlenir) · `Ctrl Shift F` Focus: Ana alan / Projeler / Çalışma alanları / Sistem / Depolama / AI / Bilgi / Atlas · `Ctrl Shift F` odak oturumu
Dock: ok tuşları ile gezinme, `Alt` + ok ile yeniden sıralama, `Shift F10` ile menü açma.
3D sahne (odakta): ok tuşları döndürür, `+` / `−` yakınlaştırır, `0` sıfırlar, `Enter` seçili nesneye odaklanır, `Esc` seçimi kaldırır.

## Yapı
| Yol | Ne |
|---|---|
| `src/core` | DOM yardımcıları, store (localStorage), hash router, i18n (TR/EN), hareket, odak sayacı |
| `src/components` | S Dock, S Command, S Island, araç ipucu, bağlam menüsü, bildirim |
| `src/screens` | Home (5 durum), Projects, Project Details, Workspaces, System, Storage, AI Center, Knowledge, System Atlas |
| `src/three/kit.ts` | Ortak minyatür kit: malzemeler, mobilya, prosedürel ekran dokuları, ışık düzeni |
| `src/three/rooms.ts` | Development ve 5 konsept oda; bütün odalar için tek çerçeveleme kuralı |
| `src/three/runtime.ts` | Ortak 3D çalışma zamanı. Yalnızca gerektiğinde render eder; gizli sekmede ve ekran dışında durur. Aynı anda tek sahne yaşar. Patlatılmış görünüm, etiketler ve fps sınırlı durum animasyonu sağlar. |
| `src/three/devScene.ts` | Workspaces oda sahnesi; `runtime.ts` sarmalayıcısıdır. |
| `src/three/hardware.ts`, `src/three/office.ts` | Örnek donanım laboratuvarı ve AI ofis katı |
| `src/data/world.ts`, `src/data/storageState.ts` | Phase 01B.2 demo verisi ve paylaşılan demo depolama durumu |
| `src/data/automations.ts`, `activity.ts`, `assistant.ts` | Phase 01B.3 tipli demo sözleşmeleri: düğüm kataloğu ve doğrulama, 28 günlük etkinlik geçmişi (birleşim tabanlı süreler), kural tabanlı asistan |
| `src/core/focus.ts`, `live.ts` | Ortak Focus oturumu (zaman damgası) ve oturum içi olay yolu |
| `src/styles/{automations,timeline,focus,assistant,settings}.css`, `src/core/i18n-{au,tl,fo,as,se}.ts` | Ekran parçasıyla birlikte tembel yüklenen stil ve metinler |
| `concepts.html`, `src/concepts.ts` | Konsept oda görsellerini tek kare olarak üreten araç |
| `public/concepts/*.webp` | Üretilmiş oda görselleri (şeffaf arka plan) |

three.js yalnızca 3D sahne açıldığında (Workspaces Development, System donanım, AI ofis) ayrı bir parça olarak yüklenir. Ana paket three.js içermez. Knowledge ve Atlas SVG ile çizilir, WebGL kullanmaz.

## Testler
Bu testler sunucu çalışırken yürütülür. `screenshots/` Git dışındadır; seçilmiş kanıtlar `docs/reports/evidence/` altında tutulur. Headless Microsoft Edge kullanılır; WebGL, yazılım tabanlı SwiftShader ile çalışır. Ek bağımlılık gerekmez.

```powershell
node tests/render-concepts.mjs   # public/concepts/*.webp dosyalarını yeniden üretir
node tests/qa.mjs                # Phase 01B.1 regresyonu → screenshots/qa-results.json
node tests/qa-intel.mjs          # Phase 01B.2 → screenshots/qa-intel-results.json
node tests/qa-prod.mjs           # Phase 01B.3 → screenshots/qa-prod-results.json (ONLY=focus,timeline… ile grup seçilebilir)
node tests/shots.mjs 1920x1080 ad=#/rota   # hedefli ekran görüntüsü (Git Bash: MSYS_NO_PATHCONV=1)
node tests/evidence.mjs <klasör> <ad…>     # seçilmiş görüntüleri WebP kanıta çevirir
```
