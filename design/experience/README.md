# S — Core Experience Studio (Phase 01B.1)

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
Rotalar: `#/home` · `#/projects` · `#/projects/<id>[/<sekme>]` · `#/workspaces/<oda>`.

## Kısayollar
`Ctrl K` S Command · `Tab` (Command içinde) doğal dil modu · `G H` / `G P` / `G W` Ana alan / Projeler / Çalışma alanları · `Ctrl Shift F` odak oturumu
Dock: ok tuşları ile gezinme, `Alt` + ok ile yeniden sıralama, `Shift F10` ile menü açma.
3D sahne (odakta): ok tuşları döndürür, `+` / `−` yakınlaştırır, `0` sıfırlar, `Enter` seçili nesneye odaklanır, `Esc` seçimi kaldırır.

## Yapı
| Yol | Ne |
|---|---|
| `src/core` | DOM yardımcıları, store (localStorage), hash router, i18n (TR/EN), hareket, odak sayacı |
| `src/components` | S Dock, S Command, S Island, araç ipucu, bağlam menüsü, bildirim |
| `src/screens` | Home (5 durum), Projects, Project Details, Workspaces |
| `src/three/kit.ts` | Ortak minyatür kit: malzemeler, mobilya, prosedürel ekran dokuları, ışık düzeni |
| `src/three/rooms.ts` | Development ve 5 konsept oda; bütün odalar için tek çerçeveleme kuralı |
| `src/three/devScene.ts` | Etkileşimli sahne çalışma zamanı. Yalnızca gerektiğinde render eder; sekme gizliyken veya tuval ekran dışındayken durur. |
| `concepts.html`, `src/concepts.ts` | Konsept oda görsellerini tek kare olarak üreten araç |
| `public/concepts/*.webp` | Üretilmiş oda görselleri (şeffaf arka plan) |

three.js yalnızca Development odası açıldığında, ayrı bir parça olarak yüklenir. Ana paket three.js içermez.

## Testler
Bu testler sunucu çalışırken yürütülür. Headless Microsoft Edge kullanılır; WebGL, yazılım tabanlı SwiftShader ile çalışır. Ek bağımlılık gerekmez.

```powershell
node tests/render-concepts.mjs   # public/concepts/*.webp dosyalarını yeniden üretir
node tests/qa.mjs                # screenshots/*.png ve screenshots/qa-results.json
```
