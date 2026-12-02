# Phase 03S — İlerleme (Security Hardening & CodeQL Triage)

**Durum:** REVIEW_REQUIRED — tamamlandı; sonuçlar `PHASE_03S_REPORT.md`. Commit/push/release **yapılmadı** (kullanıcı onayı bekleniyor).
**Başlangıç:** 2026-12-01 · HEAD = origin/main = `f63aa3f` · GitHub hesabı `ErdemYy` (doğrulandı).

## 1. Envanter yöntemi
- `gh api --paginate repos/ErdemYy/S/code-scanning/alerts` → **55 uyarı, 55 açık** (sayfalandırma ile; ilk raporla aynı sayı).
- Analizler (commit `f63aa3f`, CodeQL 2.27.6): javascript-typescript 52, rust 3, python 0, actions 0.
- Veri akışı: Rust SARIF indirildi (code flow'lar okundu). JS SARIF'i (≈ 350 KB+) GitHub bağlantısı her denemede kestiği için
  **indirilemedi**; JS akışları kaynak koddan elle izlendi (her uyarı satırı ve kaynağı okundu).
- Önceki rapordaki "25 / 22 / 3" dağılımı **dizin bazlıydı**, kural bazlı değil: `apps/desktop` 25 = üretim kaynağı 23 + test betiği 2;
  `design/experience` 22 = prototip kaynağı 18 + test betiği 4; kalan 5 = `design/brand` 3 (2 × `js/xss`, 1 × sanitization) + `design/studio` 2.

## 2. Kural dağılımı
| Kural | Adet | Önem (security severity) |
|---|---|---|
| js/xss-through-dom | 30 | high |
| js/xss | 8 | high |
| js/bad-code-sanitization | 7 | medium |
| js/incomplete-multi-character-sanitization | 4 | high |
| js/unvalidated-dynamic-method-call | 1 | high |
| rust/hard-coded-cryptographic-value | 2 | critical (kural düzeyi) |
| rust/access-invalid-pointer | 1 | high |

## 3. Uyarı envanteri (55/55 incelendi)
Sınıflar: **CV** = CONFIRMED_VULNERABILITY · **DiD** = DEFENSE_IN_DEPTH · **FP** = FALSE_POSITIVE · NI = NEEDS_INVESTIGATION (yok).
"Kaynak" = CodeQL'in izlediği girdi; "Erişim" = gerçek uygulamada bu girdiyi kim kontrol edebilir.

### 3.1 Üretim frontend'i — `apps/desktop/src` (23)
| ID | Kural | Konum | Kaynak → sink | Erişim / IPC etkisi | Sınıf | Düzeltme |
|---|---|---|---|---|---|---|
| 8 | xss-through-dom | components/dock.ts:41 | `dataset.id` (sürükle-bırak) → dock sırası → `data-id` (kaçışsız) → `innerHTML` | Kimlikler Rust'ta (`s_core::prefs`) izin listesiyle doğrulanır ve modül tablosunda aranır; dışarıdan kontrol yok | DiD | `esc()` (kimlik, ikon, kısayol); seçicilerde `CSS.escape` |
| 9 | xss-through-dom | components/dock.ts:155 | segment `data-v` → ayar popover'ı | Değerler sabit enum; Rust doğrular | DiD | `esc(v)` |
| 48 | incomplete-multi-char-sanitization | components/ui.ts:39 | `logoSvg`: paketlenmiş SVG'den yorum silme | Girdi derleme zamanında gömülen depo dosyası (`?raw`); kullanıcı verisi yok; işlem bir sanitizer değildir | FP | — |
| 10 | xss-through-dom | screens/ai.ts:44 | demo `<select>.value` → `as LoadState` (denetimsiz) → `stateView` sınıf özniteliği | Seçenekler sabit; sahte değer yalnız zaten çalışan betikle verilebilir | DiD | `asLoadState()` izin listesi + `esc()` |
| 11 | xss-through-dom | screens/atlas.ts:93 | aynı (`stateView`) | aynı | DiD | aynı; ayrıca `href` → `safeHref()` |
| 15 | xss-through-dom | screens/knowledge.ts:96 | aynı | aynı | DiD | aynı |
| 21 | xss-through-dom | screens/storage.ts:80 | aynı | aynı | DiD | aynı |
| 22 | xss-through-dom | screens/systemDemo.ts:43 | aynı | aynı | DiD | aynı |
| 23 | xss-through-dom | screens/timeline.ts:71 | aynı | aynı | DiD | aynı |
| 41, 13 | xss, xss-through-dom | screens/automations.ts:76 | kayıtlı otomasyonlar (`s-automations-v1`, yalnız `typeof id === "string"` denetimi) ve şablon `<select>.value` → kimlikler → öznitelikler | Veriyi yalnız uygulamanın kendisi (doğrulanmış `state_set`) veya kullanıcının profiline yazabilen yerel süreç yazar; güven sınırı aşılmaz. **Gerçek doğrulama eksiği** | DiD | Yüklemede katı doğrulama (`sanitizeAutomationDefs`), şablon/bağlantı değerleri izin listesi, 37 öznitelik/seçici kaçışı |
| 42, 14 | xss, xss-through-dom | screens/automations.ts:134 | aynı → kenar SVG'si (`data-edge`) | aynı | DiD | aynı |
| 43, 16 | xss, xss-through-dom | screens/automations.ts:227 | aynı → kısmi yenileme | aynı | DiD | aynı |
| 44, 17 | xss, xss-through-dom | screens/automations.ts:230 | aynı | aynı | DiD | aynı |
| 45, 18 | xss, xss-through-dom | screens/automations.ts:233 | aynı | aynı | DiD | aynı |
| 40, 12 | xss, xss-through-dom | screens/focus.ts:29 | Focus durumu (`status/phase`, kayıtlı) ve ortam tercihi → öznitelikler | Kayıtlı durum + Rust'ta doğrulanan tercih | DiD | `esc()` öznitelikler; seçicide `CSS.escape` |
| 19 | xss-through-dom | screens/settings.ts:45 | bölüm/ikon/kimlik değerleri → öznitelikler | Sabit + doğrulanmış tercihler | DiD | `esc()`; seçicilerde `CSS.escape` |
| 20 | xss-through-dom | screens/settings.ts:169 | aynı (`section()`) | aynı | DiD | aynı |

### 3.2 Test betikleri (7)
| ID | Konum | Değerlendirme | Sınıf |
|---|---|---|---|
| 1 | apps/desktop/tests/perf-system.mjs:41 | Test sabiti `JSON.stringify` ile CDP `Runtime.evaluate` ifadesine gömülür; `JSON.stringify` her zaman geçerli bir JS dize/nesne değişmezi üretir (ES2019+ U+2028/2029 dahil), HTML/`<script>` bağlamı yok; ürün kodu değil | FP |
| 2 | apps/desktop/tests/qa-system.mjs:182 | Yerel ağ bağdaştırıcısı adı (Windows, kullanıcı tanımlı; SSID değil) aynı yöntemle; kendi test oturumu | FP |
| 3, 4, 5, 6 | design/experience/tests/{qa-flows,qa-intel,qa,qa-prod}.mjs | Sabit CSS seçicileri, aynı yöntem | FP |
| 7 | design/studio/tests/qa.mjs:78 | aynı | FP |

### 3.3 Tasarım prototipi — `design/experience/src` (18; yayınlanmaz, tarayıcı demosu)
Üretim kodunun eşleri; aynı sınıf ve aynı düzeltme uygulandı.
| ID | Konum | Üretim eşi | Sınıf |
|---|---|---|---|
| 24, 25 | components/dock.ts:41, 155 | 8, 9 | DiD (düzeltildi) |
| 50 | components/ui.ts:39 | 48 | FP |
| 26, 27, 30, 38, 36, 39 | screens/{ai:44, atlas:86, knowledge:96, storage:80, system:43, timeline:71} | 10, 11, 15, 21, 22, 23 | DiD (düzeltildi) |
| 29, 31, 32, 33, 34 | screens/automations.ts:75, 133, 226, 229, 232 | 13–18 | DiD — **düzeltme gecikmeli uygulandı:** ilk yamada yalnız yükleme doğrulaması prototipe taşınmıştı, bağlama göre kaçış (37 nokta) taşınmamıştı; CodeQL yeniden analizi (`f8b7908`) bunu gösterdi ve ikinci yamada tamamlandı. Kayıt `localStorage` |
| 28 | screens/focus.ts:27 | 12 | DiD (düzeltildi) |
| 35, 37 | screens/settings.ts:37, 133 | 19, 20 | DiD (düzeltildi) |
| 52 | three/rooms.ts:203 (`js/unvalidated-dynamic-method-call`) | — | FP: `buildRoom` çağıranları `RoomId` izin listesiyle doğrular (`concepts.ts:8`, `devScene` tipli). Ek olarak `Object.hasOwn` çalışma zamanı koruması eklendi (her iki projede) |

### 3.4 Marka ve stüdyo araçları (5; yayınlanmaz)
| ID | Konum | Değerlendirme | Sınıf |
|---|---|---|---|
| 46, 47 | design/brand/contact-sheet.html:25, 28 | URL sorgu parametresi doğrulanmadan `innerHTML`'e gidiyordu: gerçek bir DOM XSS deseni. Kapsam: yalnız yerelde açılan, paketlenmeyen ve barındırılmayan logo karşılaştırma sayfası; sömürü kurbanın bu yerel dosyayı hazırlanmış bir sorguyla açmasını gerektirir | **CV (düşük; yalnız geliştirme aracı)** — düzeltildi: yalnız `a`/`b`/`c` kabul edilir |
| 49 | design/brand/build-ico.mjs:13 | Derleme betiği, depodaki kendi SVG'sinden yorum siliyor; sanitizer değil, girdi güvenilir | FP |
| 51 | design/studio/studio.js:97 | Stüdyo sayfası depodaki kendi SVG'sini `fetch` ediyor; aynı | FP |

### 3.5 Rust (3)
| ID | Konum | Değerlendirme | Sınıf |
|---|---|---|---|
| 55 | crates/s-system/src/sampler.rs:405 | `iv` = konu başına örnekleme aralığı (ms) dizisi (`[u32; 12]`, `demand()`); SARIF akışı `iv` → `collect_fast(..., iv, ...)` aralık parametresi. Crate'te kriptografi yok (bağımlılıklar: serde, specta, windows, s-*; şifre/nonce kullanımı yok). Ad tabanlı sezgisel eşleşme | FP |
| 54 | crates/s-system/src/sampler.rs:634 | aynı (`demand(..)[t].max(1000)`) | FP |
| 53 | crates/s-system/src/win/net.rs:44 | SARIF: `null_mut()` başlangıç değeri → `(*t).NumEntries`. Kodda okuma yalnız `GetIfTable2` NO_ERROR döndürdükten **ve** `t` null değilken yapılıyordu. Null dışındaki ön koşullar da incelendi (aşağıda). Belirtilen hata yolu yok | FP (+ DiD sertleştirme) |

## 4. Yapılan değişiklikler (yerel, commit edilmedi)
- `apps/desktop/src/core/safe.ts` (+ prototip kopyası): `isSafeId`, `oneOf`, `safeHref`, `sanitizeAutomationDefs` — saf modül, birim testli.
- Bağlama göre kodlama: HTML öznitelik/sınıf/`href="#i-…"` bağlamında `esc()`; `querySelector` şablonlarında `CSS.escape()`.
- `intel.ts`: `asLoadState()` + `stateView` sınıfında `esc()`; 12 ekranda denetimsiz `as LoadState` kaldırıldı.
- `automations.ts`: yüklemede katı doğrulama; şablon ve bağlantı `<select>` değerleri izin listesiyle.
- `atlas.ts`: bağlantı `href` → `safeHref()` (yalnız `#/…` uygulama rotaları).
- `dom.ts`: `Raw` sınıfı açık alanla yazıldı (davranış aynı; Node tip ayıklayıcısıyla birim testi için).
- `rooms.ts`: `Object.hasOwn` koruması. `contact-sheet.html`: sorgu izin listesi.
- Rust: `navguard.rs` (gezinme koruması + `window.open` reddi), `net.rs` RAII `IfTable`, `ports.rs` satır sayısı arabellek sınırına kırpılır.
- Testler: `tests/unit/security.test.ts` (7), `tests/qa-security.mjs` (native), Rust `navguard` (3) + `ports` (1).

## 5. Yeniden analiz sonrası (CodeQL `f8b7908`)
- 29 uyarı otomatik kapandı. Açık kalanların veri akışları SARIF'ten okundu (JS SARIF bu kez indirildi):
  - Otomasyon akışları: kaynak `<select>.value` (şablon/bağlantı) + üretim `store.ts` URL parametreleri; sink'ler sayısal koordinatlar (`translate(${n.x}px…)`, SVG `d`) — `clone()` JSON gidiş-dönüşü tüm nesneyi kirli sayıyor. Prototipte ayrıca kaçışsız kimlikler (yukarıdaki gecikme).
  - **Kaçırılan kaynak:** üretim `apps/desktop/src/core/store.ts` URL parametreleri de denetimsizdi (prototipteki ile aynı kod) → aynı izin listesi eklendi.
  - `contact-sheet.html`: süzme düzeltmesi tanınmadı → artık sabit liste üzerinde dönülüyor (URL dizesi sink'e hiç ulaşmaz).
  - Yeni #56, #57 (`net.rs` `IfTable::rows`): yalnız null olmayan tabloyla kurulabilen tip; değişmez `NonNull` ile tipe taşındı.
- İkinci yama: `num()` sayısal öznitelik zorlaması, `<select>` değerlerinin katalog sabitine kanonikleştirilmesi, prototip kaçışı, üretim URL izin listesi, `NonNull`.
