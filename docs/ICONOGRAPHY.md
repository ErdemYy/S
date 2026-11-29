# S — İkonografi

Kaynak: `design/brand/build-icons.mjs` (geometri) → `design/brand/icons/*.svg` + `sprite.svg` + `index.json`. Phase 01A çekirdek seti 22 ikondan oluşur. Hepsi **S için özgün çizildi**; üçüncü taraf ikon kütüphanesi kullanılmadı, bu yüzden lisans bağımlılığı yok. Marka işareti (S logosu) ikon seti içinde **kullanılmaz**.

## 1. Geometri

| Kural | Değer |
|---|---|
| Izgara | 20 × 20 birim (`viewBox="0 0 20 20"`) |
| Canlı alan | 16 × 16 (her yanda 2 birim boşluk); yuvarlak formlar 13–13,5 çapında optik denge |
| Çizgi | 1,5 birim, `round` uç ve birleşim; 16 px'de 1,75'e kadar kalınlaştırılabilir (`tokens.json` → `icon.strokeSmall`) |
| Köşe | Dikdörtgenlerde 1,25–1,5 yarıçap; uygulama/kapsül formları istisna |
| Renk | Yalnızca `currentColor`; dolgu yalnızca küçük işaret noktalarında |
| Açılar | 0°, 45°, 90° tercih; serbest eğri yalnızca daire/elips parçası |
| Boyutlar | 16 (yoğun liste), 20 (varsayılan), 24 (Dock), 32 (boş durum) |

## 2. Gruplar

| Grup | İkonlar |
|---|---|
| Navigasyon | home, projects, workspaces, ai, system, storage, knowledge, automations, timeline, focus, command, island, settings |
| Eylem | search |
| Durum | ok, warning, error, info, unknown, permission |
| Nesne | app, repo |

Durum ikonları **biçimleriyle de** ayrışır; renk tek başına anlam taşımaz: ok = daire + onay, warning = üçgen, error = sekizgen, info = daire + i, unknown = kesik çizgili daire, permission = kilit.

Bilinçli kaçınmalar: AI için yıldız veya parıltı yok (iki kesişen daire, "iş birliği" kullanılır). Komut için Apple ⌘ glifi yok (terminal istemi kullanılır).

## 3. Durumlar

| Durum | Görünüm |
|---|---|
| Varsayılan | `text-secondary` |
| Üzerinde (hover) | `text-primary` + `hover-overlay` zemin, hareket yok |
| Aktif / seçili | `selection-bg` zemin + %45 `selection-indicator` kenar; Dock'ta altta 4 px Signal nokta |
| Odak | 2 px `focus-ring` çerçeve, 2 px offset |
| Devre dışı | `text-disabled`, imleç `not-allowed` |

## 4. Erişilebilirlik
- İkon tek başına düğme ise `aria-label` zorunlu. Görünür etiket yoksa ipucu (tooltip) odakta da görünür.
- Dekoratif ikonlarda `aria-hidden="true"`.
- Tıklama hedefi en az 32 × 32 (Dock 44 × 44); ikon 20 px olsa bile.
- Dock tek sekme durağıdır; ok tuşlarıyla gezilir (roving tabindex), Home/End desteklenir.

## 5. Uygulama ve proje simgeleri
- Üçüncü taraf uygulama simgeleri, ilgili uygulamanın kendi ikonundan (exe kaynakları) okunur; S yeniden çizmez.
- Proje simgesi: kullanıcının kapak görseli veya teknoloji baş harfleri + kullanıcı rengi. Varsayılan `repo`/`app` ikonu.
- Simgesi okunamayan öğe uydurma ikonla değil, nötr `app` ikonuyla gösterilir.

## 6. Yeni ikon ekleme
1. Geometriyi `build-icons.mjs` içine ekle (20 ızgara, 1,5 çizgi).
2. `node design/brand/build-icons.mjs` çalıştır.
3. Brand Review Studio'da 16/20/24 px ve iki temada kontrol et.
4. Gerekirse grubu ve Türkçe etiketi `index.json` üzerinden doğrula.
