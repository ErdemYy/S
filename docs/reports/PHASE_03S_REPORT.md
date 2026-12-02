# S — Phase 03S Teslim Raporu: Security Hardening & CodeQL Triage

**Durum:** **ACCEPTED / CLOSED** (kullanıcı kabulü + kapanış doğrulamaları, 2026-12-02). Güvenlik yamaları `f8b7908`, `a427621`; sürüm `v0.1.0-alpha.2` (yalnız kaynak kod). Kapanış ayrıntıları §16. Phase 04'e başlanmadı.
**Tarih:** 2026-12-01 → 2026-12-02 · Başlangıç: HEAD = origin/main = `f63aa3f` · GitHub hesabı `ErdemYy` (doğrulandı).
Uyarı bazında tam envanter: `PHASE_03S_PROGRESS.md` §3.

## 1. Özet
| | Sayı |
|---|---|
| Başlangıçtaki CodeQL uyarısı (açık) | **55** (sayfalandırmayla alındı; önceki raporla aynı) |
| Güncel uyarı sayısı (GitHub) | **55** (değişmedi; düzeltmeler push edilmediği için yeniden analiz yok) |
| İncelenen | **55 / 55** |
| CONFIRMED_VULNERABILITY | **2** (#46, #47 — yalnız yerel geliştirme aracı, düşük; düzeltildi) |
| DEFENSE_IN_DEPTH | **38** (üretim 22 + prototip 16; hepsi düzeltildi) |
| FALSE_POSITIVE | **15** (gerekçeli; kapatma önerisi §6, onay bekliyor) |
| NEEDS_INVESTIGATION | **0** |

**Üretim uygulamasında istismar edilebilir, doğrulanmış bir güvenlik açığı bulunmadı.** Hiçbir üretim uyarısında dış (güven sınırı ötesi) bir saldırganın kontrol ettiği veri yolu yoktur. Yine de iki gerçek kod kusuru düzeltildi: kayıtlı otomasyonların yüklenirken doğrulanmaması ve DOM'dan okunan demo durum değerinin denetimsiz biçimde özniteliğe yazılması.

**Önceki dağılımın düzeltmesi:** "25 / 22 / 3" sayıları kural bazında değil, dizin bazındaydı. `apps/desktop` 25 = üretim kaynağı 23 + test betiği 2. `design/experience` 22 = prototip kaynağı 18 + test betiği 4. Kalan 5 uyarı: `design/brand` 3 (2 × `js/xss`, 1 × `incomplete-multi-character-sanitization`) + `design/studio` 2 (1 × sanitization, 1 × test `bad-code-sanitization`).

## 2. Risk sınıflandırması (öncelik sırasına göre)
1. **Native üretimde erişilebilir yüksek risk:** yok.
2. **Kullanıcı kontrollü verinin DOM'a gitmesi (üretim):** 22 DiD.
   - Otomasyon tanımları (`s-automations-v1`) yüklemede yalnız `typeof id === "string"` ile denetleniyordu. Kimlikler kaçışsız biçimde özniteliklere yazılıyordu.
   - Demo `<select>` değeri `as LoadState` ile denetimsiz kullanılıyordu.
   - Dock/Focus/Settings kimlik ve enum değerleri kaçışsızdı.
   - Bu verileri yazabilen yalnız uygulamanın kendisi (Rust'ta doğrulanan `state_set`) veya kullanıcının profiline zaten yazabilen yerel bir süreçtir.
3. **IPC ile birleşebilecek sorunlar:** §5. Kötü durumda etki S'nin kendi tercih/demo durumuyla sınırlıdır. Bu fazda gezinme koruması eklendi.
4. **Rust:** 3 uyarının üçü de yanlış pozitif. `net.rs` RAII ile, `ports.rs` sınır kırpmasıyla sertleştirildi.
5. **Prototip:** 16 DiD + 1 FP; eşdeğer düzeltmeler uygulandı. Marka aracında 2 CV (yerel `contact-sheet.html`, URL parametresi → `innerHTML`) düzeltildi.
6. **Kanıtlanmış yanlış pozitifler:** 15 (§6).

## 3. Frontend düzeltmelerinin teknik yaklaşımı
- **Bağlama göre kodlama:**
  - Metin, tırnaklı öznitelik, sınıf ve `href="#i-…"` → `esc()` (5 karakter: `& < > " '`).
  - `querySelector` şablonları → `CSS.escape()`. HTML kaçışı seçicide yanlış kodlayıcı olduğu için düzeltildi; 22 seçici.
  - Bağlantılar → `safeHref()`: yalnız `#/…` uygulama rotaları; `javascript:`, `data:`, `file:`, `vbscript:`, `http:`, `//…` reddedilir.
- **Kaynakta daraltma** (`src/core/safe.ts`; saf modül, iki projede aynı dosya):
  - `isSafeId`: `^[A-Za-z0-9][A-Za-z0-9._:-]{0,95}$`.
  - `oneOf`: enum izin listesi.
  - `sanitizeAutomationDefs`: kimlikler güvenli token olmalı, spec katalogda bulunmalı. Kenarlar mevcut düğümlere bağlanmalı. Metinler kırpılır (ad 120, açıklama 500, parametre 80 karakter). Parametreler yalnız dize veya sonlu sayı olabilir. En fazla 200 tanım/düğüm.
- **DOM değerleri:** demo durum `<select>` → `asLoadState()` (12 ekran). Otomasyon şablon ve bağlantı `<select>` değerleri izin listesiyle denetlenir. Prototipteki `?theme/lang/motion/home/dock` URL parametreleri izin listesine alındı.
- **Bilinçli olarak yapılmayanlar:**
  - Genel amaçlı regex HTML sanitizer yazılmadı ve yeni bağımlılık eklenmedi (DOMPurify gerekmedi; HTML olarak gösterilen kullanıcı içeriği yok).
  - `innerHTML` körlemesine kaldırılmadı: sabit şablonlar ve SVG ikonları korundu.
  - React tarafında `dangerouslySetInnerHTML` kullanımı: **0**.
- **Diğer:**
  - `rooms.ts`: `Object.hasOwn` koruması eklendi; miras alınan özellik çağrılamaz.
  - `dom.ts`: `Raw` sınıfı açık alanla yeniden yazıldı. Davranış aynı; Node'un tip ayıklayıcısıyla birim test edilebilmesi için gerekti.

## 4. Rust güvenlik incelemesi
- **#54, #55 `hard-coded-cryptographic-value` (`sampler.rs:405, 634`) — FP.**
  - `iv` = konu başına örnekleme aralığı (ms) dizisi, `[u32; 12]`.
  - SARIF akışı: `demand()` → `iv` → `collect_fast(..., iv, ...)` aralık parametresi.
  - `s-system` bağımlılıklarında kriptografi yok (serde, specta, windows, s-*); şifre/nonce kullanımı yok.
  - Uyarı ad tabanlı sezgisel bir eşleşme. Değişken adı uyarıdan kaçmak için **değiştirilmedi**.
- **#53 `access-invalid-pointer` (`win/net.rs:44`) — FP + sertleştirme.**
  - Null dışındaki ön koşullar da incelendi:
    - **Dönüş değeri:** `(*t)` yalnız `GetIfTable2` NO_ERROR döndürdükten **ve** `t != null` olduktan sonra okunuyordu.
    - **Ömür:** tablo, son kullanımdan sonra tek bir `FreeMibTable` ile serbest bırakılıyordu.
    - **Hizalama:** tablo OS ayırıcısından gelir; `MIB_IF_ROW2` doğal hizalı.
    - **Sınırlar:** `NumEntries` OS sözleşmesiyle `Table[ANY_SIZE]` uzunluğunu verir.
    - **Taşma:** `u32 → usize` genişletmesi var, aritmetik yok.
  - **Sertleştirme:** `IfTable` RAII tipi eklendi.
    - Tablo her yolda tam bir kez serbest bırakılır (erken dönüş ve unwind dahil).
    - Satır dilimi tabloya ödünç bağlıdır: derleyici, serbest bırakıldıktan sonra kullanımı reddeder.
- **Ek (uyarı yok, benzer desen):** `ports.rs` `rows<T>` OS'un verdiği satır sayısını arabellek kapasitesine kırpar. Sentetik birim test: başlık 1 000 000 satır iddia ediyor, arabellekte 2 satır yer var → 2.
- **Kapsam dışı:** kalan ≈ 100 `unsafe` bloğun satır satır denetimi yapılmadı (SEC-03).

## 5. Native IPC güvenliği
- **Capability (`main.json`):**
  - Yalnız `main` penceresi ve yerel köken (uzak `remote` tanımı yok).
  - 23 tipli S komutu + başlık çubuğunun ihtiyacı kadar `core:window/event` izni.
  - **shell / fs / sql / http / opener eklentisi yok.**
- **Komutlar:** 15 READ_ONLY, 8 LOW_RISK; DESTRUCTIVE veya PRIVILEGED yok.
  - Her girdi Rust'ta doğrulanır (`settings_set` alan alan yeniden kurulur; `state_set` anahtar izin listesi + kontrol karakteri reddi).
  - `COMMAND_RISK` listesi bir testle capability'ye karşı denetlenir.
  - Sistem erişimi salt okunur; serbest shell yok (yalnız `SafeCommand::WslListRunning`).
- **Kötü durum (ön yüzde betik çalışırsa):** S'nin kendi tercih ve demo durumunu değiştirebilir, S'nin kendi geçmişini silebilir, uygulamayı kapatabilir, S'nin zaten gösterdiği salt okunur telemetriyi okuyabilir. Native yetki yükseltmesi, dosya erişimi veya süreç sonlandırma yok.
- **Yeni gezinme koruması** (`src-tauri/src/navguard.rs`, `lifecycle.rs`):
  - `on_navigation` yalnız `http(s)://tauri.localhost` ve `tauri://localhost` kabul eder; port olmamalı, alt alan adı hilesi kabul edilmez. Debug derlemede ayrıca `127.0.0.1:1420` kabul edilir.
  - `on_new_window` → her zaman Deny.
  - Bu, betik enjeksiyonu senaryosunda üst düzey gezinmeyle veri sızdırma kanalını da kapatır.
  - Yeni izin açılmadı; CSP gevşetilmedi (`unsafe-inline`/`unsafe-eval` eklenmedi).
- **Release CSP (ölçüldü, `qa-security.mjs`):**
  - Satır içi olay işleyicisi ve `<script>` engelleniyor (`script-src-attr`/`script-src-elem` ihlali).
  - `eval` ve `new Function` → `EvalError`.
  - IPC dışı `fetch` engelleniyor (dış köken ve uygulama kökeni).
  - Not: CDP `Runtime.evaluate` varsayılan olarak `allowUnsafeEvalBlockedByCSP: true` ile çalışır. İlk denemedeki "eval engellenmedi" sonucu bu test artefaktıydı. Test `false` ile düzeltildi ve CSP'nin `eval`'i engellediği doğrulandı.

## 6. Yanlış pozitifler — GitHub'da kapatma önerisi (onay bekliyor, dismiss YAPILMADI)
| Alert | Kural | Gerekçe | Önerilen GitHub nedeni |
|---|---|---|---|
| 48, 50 | js/incomplete-multi-character-sanitization (`ui.ts:39`) | Derleme zamanı gömülen depo SVG'sinden (`?raw`) yorum siliniyor. Kullanıcı verisi yok ve işlem bir sanitizer değil | false positive |
| 49 | aynı (`design/brand/build-ico.mjs:13`) | Yerel derleme betiği, depodaki kendi dosyası | used in tests / false positive |
| 51 | aynı (`design/studio/studio.js:97`) | Stüdyo sayfası depodaki kendi SVG'sini `fetch` ediyor | false positive |
| 1–7 | js/bad-code-sanitization (test betikleri) | Sabitler veya yerel bağdaştırıcı adı `JSON.stringify` ile CDP `Runtime.evaluate` ifadesine gömülüyor. `JSON.stringify` her zaman geçerli bir JS değişmezi üretir (ES2019+); HTML bağlamı yok; ürün kodu değil | used in tests |
| 52 | js/unvalidated-dynamic-method-call (`rooms.ts:203`) | Çağıranlar `RoomId` izin listesiyle doğruluyor (`concepts.ts:8`). Ayrıca `Object.hasOwn` koruması eklendi. Yeniden analizde kapanabilir | false positive (açık kalırsa) |
| 54, 55 | rust/hard-coded-cryptographic-value | §4: kriptografi yok, `iv` = aralık | false positive |
| 53 | rust/access-invalid-pointer | §4: yalnız NO_ERROR ve null olmayan işaretçi sonrası okuma; RAII sertleştirmesi | false positive (açık kalırsa) |

Düzeltilen 40 uyarının (DiD + CV) CodeQL yeniden analizinde kapanması **hedeflenir ama doğrulanmadı**: analiz yalnız push sonrası çalışır. CodeQL `esc()` gibi yerel kaçış fonksiyonlarını her zaman sanitizer olarak tanımayabilir. Açık kalanlar yeniden analizden sonra tek tek değerlendirilecek; toplu kapatma yapılmayacak, kurallar devre dışı bırakılmayacak, analiz kapsamı daraltılmayacak.

## 7. Güvenlik regresyon testleri (yeni)
- **`apps/desktop/tests/unit/security.test.ts`** (node --test, 7 test, sentetik veri):
  - HTML metakarakterleri metin olur (öğe ve tırnaklı öznitelik bağlamı).
  - Zararsız metin ve Türkçe karakterler değişmez.
  - `html\`\`` etiketli şablonda yalnız `raw()` ham kalır.
  - `isSafeId` kabul ve ret durumları.
  - `oneOf` izin listesi.
  - `safeHref` protokol reddi (`javascript:` büyük/küçük harf ve sekme varyasyonları, `data:`, `file:`, `vbscript:`, `//`).
  - `sanitizeAutomationDefs` (kötü kimlik/düğüm/spec düşer, sarkan kenar düşer, kırpma, Türkçe metin korunur).
- **`apps/desktop/tests/qa-security.mjs`** (release S.exe, izole `%TEMP%\s-test-*`, 28 kontrol):
  - Sentetik düşmanca otomasyonlar `state_set` ile **yalnız test DB'sine** yazılır ve yeniden başlatmada yüklenir.
  - Üç görünümde enjekte öğe veya işleyici oluşmaz.
  - Güvensiz kimlikli tanımlar düşer; düşmanca ad metin olarak görünür; Türkçe karakterler sağlam.
  - Güvensiz kenar düşer; panel ve dry-run temiz.
  - Bu sırada **hiçbir yıkıcı veya ayrıcalıklı native komut çağrılmaz**: tüm IPC çağrıları kaydedildi.
  - 4 ekranda sahte `<select>` değeri özniteliğe yansımaz.
  - CSP 5 kontrol; gezinme koruması 4 kontrol (dış bağlantı, `file:`, `window.open` → `null`, uygulama yanıt veriyor).
  - Normal veri regresyonu: System canlı veri, otomasyon listesi.
  - Çıkış; üretim klasörü SHA-256 ile değişmedi.
- **Rust:** `navguard` 3 test (12 yabancı köken reddi, dev sunucusu yalnız debug'da); `ports` sınır testi 1.

## 8. Test sonuçları (gerçek koşular, sıralı; paralel çalıştırılmadı)
| Test | Sonuç |
|---|---|
| `cargo fmt --all -- --check` | temiz |
| `cargo clippy --workspace --all-targets -D warnings` | 0 uyarı |
| `cargo test --workspace` | **83 geçti**, 0 başarısız, 2 ignored (önce 79; +4 yeni) |
| `pnpm build` (apps/desktop: tsc + vite) | OK |
| `pnpm build` (design/experience) | OK |
| `pnpm test:unit` | **16/16** (9 mevcut + 7 güvenlik) |
| Release derleme `pnpm tauri build --no-bundle` | OK |
| `qa-security.mjs` | **28/28** (ilk koşu 25/27; 2 başarısızlık CDP eval artefaktıydı, §5) |
| `qa-native.mjs` | **109/109** · 3 manuel |
| `qa-system.mjs` | **80/80** · 2 bilgi |
| Prototip 01B.1 `qa.mjs` | **142/142** |
| Prototip 01B.2 `qa-intel.mjs` | **173/173** |
| Prototip 01C/D `qa-flows.mjs` | **41/41** |
| Prototip 01B.3 `qa-prod.mjs` | **206/206** |
| Prototip QA, `store.ts` URL parametresi değişikliğinden **sonra** | **NOT_RUN**: yeniden koşu kullanıcı tarafından durduruldu. Bu değişiklik prototip QA'larından sonra yapıldı. Typecheck OK; aşağıdaki görsel karşılaştırma `?theme=`/`?lang=` ile 52 ekranı başarıyla açtı |
| `cargo deny check` | advisories / bans / licenses / sources ok |
| `pnpm audit --prod` | 0 açık |
| Gerçek kullanıcı veri tabanı | Her native koşuda SHA-256 parmak iziyle **değişmedi** (qa-security, qa-native, qa-system) |

## 9. Görsel regresyon
- **Değiştirilen ekranlar, önce/sonra** (prototip, 1600×1000):
  - 13 ekran × 2 tema × 2 dil = 52 görüntü: Home/Dock, Automations editör/liste/çalıştırmalar, Focus, Settings, Settings › Dock, AI, Storage, Knowledge, Atlas, Timeline, System.
  - "Önce" görüntüleri, yalnız prototip kaynak değişiklikleri geçici olarak stash'lenerek çekildi; değişiklikler hemen geri yüklendi ve diff aynı olduğu doğrulandı.
  - Maksimum fark **%0,45**. Aynı kodun iki koşusu arasındaki gürültü (göreli saatler, Home 3D) maksimum **%0,89**. Sonuç: **görsel regresyon yok**.
  - Örnekler gözle incelendi (Automations açık-EN, Focus koyu-TR): düzen ve Türkçe karakterler doğru.
  - Betik tek seferlik araçtır, depoya eklenmedi.
- **Native ve onaylı prototip** (`visual.mjs`): değerler Phase 02 tablosuyla aynı düzeyde (ör. Automations 6,2 / 4,1 / 3,0 %; AI 7,6 / 6,4 %).
  - `home-light` %32,6 bir **ölçüm hatasıdır**: açık tema native örneği 2560×1440'ta, prototip 1920×1080'de çekiliyor; iki görüntünün düzeni aynı.
  - Bu, mevcut harness'ta önceden var olan bir sorun; QA-VIS-03 olarak kaydedildi, düzeltilmedi.

## 10. Bağımlılık ve sır taraması
- Yeni bağımlılık **yok** (Rust ve npm). cargo-deny ve `pnpm audit --prod` temiz.
- **Gitleaks: BLOCKED / NOT_RUN.** Önceki oturumda engellendi; aşılmaya çalışılmadı.
- Kendi regex taramam (çalışma ağacı, 522 dosya) yalnız 2 yanlış pozitif buldu (`128x128@2x.png` dosya adı). Bu tarama **gitleaks'e eşdeğer değildir**: entropi tabanlı tespit yapmaz.
- GitHub secret scanning: 0 uyarı. Bu sonuç sır bulunmadığını **kanıtlamaz**; yalnız tanınan sağlayıcı kalıplarını kapsar.
- Kamuya açık belgelere istismar yükü veya adım adım sömürü ayrıntısı yazılmadı. Sentetik test verileri yalnız testlerde, "pwn03s" işaretiyle.

## 11. Değiştirilen dosyalar (yerel, commit edilmedi)
- **Rust:**
  - `apps/desktop/src-tauri/src/{navguard.rs (yeni), lib.rs, lifecycle.rs}`
  - `crates/s-system/src/win/{net.rs, ports.rs}`
- **Üretim ön yüzü:**
  - `apps/desktop/src/core/{safe.ts (yeni), dom.ts}`
  - `components/{dock.ts, intel.ts}`
  - `screens/{ai, atlas, automations, focus, knowledge, settings, storage, systemDemo, timeline}.ts`
  - `three/rooms.ts`
- **Prototip:** `design/experience/src/` altında aynı 14 dosya + `core/store.ts` + `core/safe.ts` (yeni). Ayrıca `design/brand/contact-sheet.html`.
- **Testler:** `apps/desktop/tests/{qa-security.mjs, unit/security.test.ts}` (yeni).
- **Belgeler:**
  - `docs/SECURITY_MODEL.md` §15, `SECURITY.md`, `docs/QA_OPEN_ITEMS.md` (SEC-01…06, QA-VIS-03)
  - `CLAUDE.md` (03R ACCEPTED/CLOSED, aktif faz 03S)
  - `docs/reports/PHASE_03R_REPORT.md` (kapanış)
  - `PHASE_03S_PROGRESS.md`, bu rapor
- Toplam: 37 değişen + 7 yeni dosya.

## 12. Graphify
- `graphify update .` (AST, LLM yok) birkaç kez çalıştırıldı.
- İlk koşuda `graphify cycles` `navguard.rs` için uzunluk-1 bir öz-döngü raporladı: test modülündeki `use super::is_app_url`. Diğer dosyaların kullandığı `use super::*` kuralına geçildi; sonuç **0 döngü**.
- Semantik analiz çalıştırılmadı. **Token maliyeti: 0.**

## 13. Git durumu
- `main` = `origin/main` = `f63aa3f`. Değişiklikler yalnız çalışma ağacında; **commit/push yok**.
- `v0.1.0-alpha.1` etiketi ve release'i değiştirilmedi.
- `backup/*` dalları yerel; force push yok.

## 14. Açık maddeler
| Madde | Durum |
|---|---|
| SEC-01 CodeQL yeniden analizi | push bekliyor |
| SEC-02 15 FP için dismiss | kullanıcı onayı bekliyor |
| SEC-03 kalan `unsafe` blokların denetimi | açık |
| SEC-04 gitleaks | BLOCKED |
| SEC-05 `freezePrototype` | öneri |
| SEC-06 `__sqa`/`__s3d` tanı kancaları | önceki istisna |
| QA-VIS-03 `visual.mjs` açık tema boyut hatası | test harness |

## 15. Önerilen alpha.2 kapsamı (onaydan sonra)
1. Tek güvenlik yaması commit'i (`S: Phase 03S Security Hardening & CodeQL Triage`), yalnız `git push origin main`.
2. CI sonucu ve CodeQL yeniden analizi; kapanan ve açık kalan uyarıların gerekçeli tablosu bu rapora eklenir.
3. Onaylanan yanlış pozitiflerin tek tek, gerekçeli dismiss'i.
4. Sürüm `0.1.0-alpha.2` (Cargo workspace + package.json, `check-version.mjs`), CHANGELOG "Security" bölümü.
5. `v0.1.0-alpha.2` **yalnız kaynak kodlu** pre-release: EXE/installer yok, alpha.1 korunur.

## 16. Kapanış ve v0.1.0-alpha.2 (2026-12-02)
> §1–15 ilk inceleme anının durumudur; kesin sonuçlar bu bölümdedir.

### 16.1 Son hedefli testler (store.ts URL parametreleri ve ikinci yama)
| Test | Sonuç |
|---|---|
| `design/experience/tests/qa-urlparams.mjs` (yeni; geçerli/geçersiz/desteklenmeyen değerler, tema+dil, HTML enjeksiyonu, gezinme) | **31/31** |
| Etkilenen prototip paketleri (URL parametresi kullananlar) `qa.mjs` / `qa-intel.mjs` / `qa-prod.mjs` | **142/142 · 173/173 · 206/206** |
| İkinci yamadan sonra `qa-prod.mjs` / `qa-flows.mjs` / `qa-urlparams.mjs` | **206/206 · 41/41 · 31/31** |
| `a11y.mjs` (URL parametresi kullanır) | ad eksiği 0, yinelenen id 0, %200'de taşma 0; açık temada Home/Projects/Project'te 4/9/1 kontrast uyarısı — 03S değişiklikleri geri alınarak ölçüldü, **aynı** → önceden var (A11Y-11) |
| `pnpm test:unit` | **17/17** (+`num()`) |
| Release yeniden derleme + `qa-security.mjs` | **33/33** (+5 üretim URL parametresi kontrolü) |
| `qa-native.mjs` / `qa-system.mjs` | **109/109** (3 manuel) / **80/80** |
| `cargo fmt --check`, `clippy -D warnings`, `cargo test` | temiz / 0 uyarı / **83 geçti**, 2 ignored |
| `pnpm build` (app + prototip), `check-version` | OK |
| Gerçek kullanıcı veri tabanı | Her native koşuda SHA-256 ile **değişmedi** |

QA-VIS-03 korunuyor: farklı boyutlu görüntü karşılaştırması (`home-light`) görsel regresyon kanıtı olarak kullanılmadı; geçerli kanıt aynı boyutlu önce/sonra karşılaştırmasıdır (§9).

### 16.2 Yeniden analizde bulunan eksikler (dürüst kayıt)
CodeQL'in `f8b7908` analizi ilk yamanın üç eksiğini gösterdi; hepsi `a427621` ile giderildi:
1. **Prototip `automations.ts` bağlama göre kaçışı almamıştı** (yalnız yükleme doğrulaması taşınmıştı). §3.3'teki "düzeltildi" ifadesi o an için yanlıştı.
2. **Üretim `apps/desktop/src/core/store.ts` URL parametreleri** de denetimsizdi (yalnız prototiptekini düzeltmiştim) → izin listesi.
3. Otomasyonlarda sayısal koordinatlar (`style` / SVG `d`) ve `<select>` değerleri → `num()` zorlaması ve katalog sabitine kanonikleştirme. `contact-sheet.html` sabit liste üzerinde dönüyor. `net.rs` `IfTable` → `NonNull` (yeni #56/#57 bu yeni koddaydı).

### 16.3 GitHub
| | |
|---|---|
| Güvenlik commit'leri | `f8b7908` (ana yama), `a427621` (yeniden analiz sonrası) — yalnız `git push origin main`; yerel = uzak doğrulandı |
| CI | `f8b7908` → success (run 46826567579); `a427621` → success (run 46829442238) |
| CodeQL (yeni commit) | `f8b7908`: JS 24, Rust 4 sonuç. **`a427621`** (analizler 2294914139 JS / 2294946217 Rust): JS 11, Rust 2 — tümü aşağıda kapatılan 13 yanlış pozitif |
| Otomatik kapanan (fixed) | **44**: #8–47, #52, #53, #56, #57 (#56/#57 ara analizde ortaya çıkıp ikinci yamayla kapandı) |
| Gerekçeli kapatılan (dismissed) | **13** — aşağıda |
| Açık kalan | **0** |
| Yeni ortaya çıkan | #56, #57 (`rust/access-invalid-pointer`, `net.rs` yeni `IfTable` kodu) → `NonNull` ile kapandı. `a427621`'de yeni uyarı yok |

**Dismiss kaydı** (her biri ayrı API çağrısı; gerekçe GitHub yorumuna yazıldı):
| Alert | Kural | Neden (GitHub) | Teknik gerekçe ve kanıt | Neden gerçek açık değil |
|---|---|---|---|---|
| 1, 3, 4, 5, 6, 7 | js/bad-code-sanitization | used in tests | `perf-system.mjs:41`, `qa-flows.mjs:23`, `qa-intel.mjs:29`, `qa.mjs:33`, `qa-prod.mjs:33`, `studio/tests/qa.mjs:78`: test değeri `JSON.stringify(sel)` ile `page.eval(...)` ifadesine gömülür | Test sabiti, kendi test oturumunda CDP `Runtime.evaluate`; `JSON.stringify` her zaman geçerli JS değişmezi; HTML bağlamı yok; paketlenmez |
| 2 | js/bad-code-sanitization | used in tests | `qa-system.mjs:182`: yerel bağdaştırıcı adı (`Get-NetAdapter`, kullanıcı tanımlı; SSID değil) `JSON.stringify` ile | Aynı; uzak kaynak yok |
| 48, 50 | js/incomplete-multi-character-sanitization | false positive | `ui.ts:39` `logoSvg`: `logoRaw` = `design/brand/final/s-logo.svg?raw` (derleme zamanı gömülü) | Sanitizer değil; girdi depo dosyası; kullanıcı/uzak veri yok |
| 49 | aynı | used in tests | `design/brand/build-ico.mjs:13`: `readFileSync` ile depodaki SVG | Yerel derleme betiği; güvenilir girdi; paketlenmez |
| 51 | aynı | false positive | `design/studio/studio.js:97`: aynı kökenden depodaki logo SVG'si `fetch` edilir | Güvenilir girdi; paketlenmez |
| 54, 55 | rust/hard-coded-cryptographic-value | false positive | `sampler.rs:405/634`: `iv` = `demand()`'ın `[u32; 12]` aralık dizisi → `collect_fast(..., iv, ...)` | `s-system`'de kriptografi bağımlılığı/kullanımı yok; ad sezgiseli |

CodeQL kuralları ve analiz kapsamı **değiştirilmedi**; DiD/CV kapsamındaki hiçbir uyarı dismiss edilmedi (hepsi kod düzeltmesiyle kapandı).

### 16.4 Sır taraması
Gitleaks **BLOCKED** (aşılmaya çalışılmadı). Kendi regex taramam (524 dosya) yalnız dosya adı yanlış pozitifleri buldu — gitleaks'e eşdeğer değildir. GitHub secret scanning 0 uyarı — bu da sır olmadığını kanıtlamaz.

### 16.5 Sürüm ve release
- `0.1.0-alpha.2`: Cargo workspace + `apps/desktop/package.json` (+ `Cargo.lock` yalnız 5 workspace crate satırı); `tauri.conf.json` package.json'u okur; `check-version.mjs v0.1.0-alpha.2` tutarlı. README/README.tr, `docs/INDEX.tr.md`, hata şablonu güncellendi; CHANGELOG `[0.1.0-alpha.2]` "Security" bölümü.
- Release: https://github.com/ErdemYy/S/releases/tag/v0.1.0-alpha.2 — pre-release, **yalnız kaynak kod**, yüklenen dosya yok. `v0.1.0-alpha.1` tag'i ve release'i değiştirilmedi.
- Bağımlılık değişmedi → lisans uyumu değişmedi (cargo-deny ve `pnpm audit --prod` temiz).

### 16.6 Graphify
`graphify update .` (AST) kaynak değişikliklerinden sonra; `graphify cycles` → 0. Semantik analiz yok. **Token maliyeti: 0.**

### 16.7 Kapanış doğrulaması (yayın sonrası)
- Sürüm commit'i `97cc8a5`: CI success (run 46831206393), CodeQL success (run 46831205337; JS 11 / Rust 2 sonuç = dismiss edilmiş 13 FP), **0 açık uyarı**.
- `v0.1.0-alpha.2` etiketi `97cc8a5` üzerinde; release yayında (pre-release, 0 dosya). `v0.1.0-alpha.1` değişmedi. Uzakta yalnız `main` + iki etiket.
