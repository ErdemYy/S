# Phase 11 — S Assistant & Personal Intelligence — Rapor

- **Durum:** ACCEPTED / CLOSED (kullanıcı onayı, 2026-12-04). Kapanış: §11.
- **Dal:** `feature/phase-11-assistant` → main.
- **ADR:** ADR-0021 (Kabul edildi).

## 1. Phase 10 kapanışı (tamamlandı)
- `acd8b03` main'e push edildi. CI ✅. CodeQL ✅ ve 0 açık uyarı.
- `v0.7.0-alpha.1` yalnız kaynak pre-release olarak yayımlandı (0 ek dosya). Phase 08/09 sürümleri doğrulandı.
- Gözlemci pozitif kaydı düzeltildi ve doğrulandı: qa-timeline-focus 87/87.
  - Not: Bu QA, yalnız clippy kaynaklı bir `if` birleştirmesinden **önceki** sürüm derlemesinde koştu. Değişiklik anlamsal olarak aynıdır.

## 2. Kapsam ve etkilenen bileşenler
- **Yeni:**
  - `crates/s-assistant` (katman 5)
  - `s-persistence` şema v10: 3 tablo
  - `src-tauri/assistant_cmd.rs`: 18 komut ve `ShellAssistantHost`
  - `screens/assistant-live/` (React), `assistant/live.ts`, `i18n-asl.ts`, `assistant-live.css`
  - `tests/qa-assistant.mjs`, `tests/unit/assistant.test.ts`
- **Değişen ortak kod:**
  - `automation_cmd.rs`: `ShellHost`'a audit etiketi eklendi (varsayılan değişmedi).
  - `lib.rs`, `state.rs`, `build.rs`, `capabilities/main.json` ve `commands.rs`: komut kaydı.
  - `bindings.ts` yeniden üretildi.
  - Island (`island.ts`, `app.css`): onay rozeti.
  - Mission.tsx ve Search.tsx: "Asistana sor" bağlantısı.
  - `main.ts`: native Asistan yüklemesi; marka satırındaki "Demo verisi" çipi canlı Asistan rotasında gizlenir.
- **Home değiştirilmedi.** Onaylı ekran olduğu için yeniden tasarlanmadı. Asistana erişim Dock, S Command ve Island rozeti üzerindendir (AS-06).
- **Kapsam dışı (yapılmadı):**
  - sınırsız ajan
  - çoklu ajan
  - shell
  - kaynak kodu değiştirme
  - gerçek dosya silme
  - git push
  - servis kontrolü
  - bulut senkronu
  - native S Island
  - Phase 12

## 3. Teslim edilenler
- **Yerel Zekâ:**
  - TR/EN deterministik niyetler: sistem durumu, RAM/CPU, proje bulma/özet/git, çalışma alanı, depolama, belge arama, AI oturumları, otomasyon, haftalık özet, Focus, ekran açma.
  - Yalnız kayıtlı varlıklarla eşleşir. Belirsizse sorar. Tanınmayan isteği tahmin etmez, öneri listesi gösterir.
- **Sağlayıcılar:** Ollama yalnız loopback (`127.0.0.1:11434`) kullanır. OpenAI, Anthropic, Gemini ve OpenAI uyumlu sağlayıcılar WinHTTP kullanır. Ayrıntılar:
  - akış
  - araç çağrısı
  - kullanım bilgisi
  - iptal
  - zaman aşımı
  - yetenek matrisi
- **27 tipli araç:** Şemaları katıdır. 2 araç yalnız kullanıcı onayıyla çalışır. Okumalar gerçek engine sonuçlarını kullanır.
- **Onay kartları:**
  - Kart tek kullanımlıktır, 10 dk geçerlidir, plana/parametreye/konuşmaya bağlıdır ve onay anında canlı yeniden doğrulanır.
  - Yeni istek eski kartı geçersiz kılar.
  - Kartla yapılabilecek eylemler: proje klasörü açma, belge açma, çalışma alanı planı/uygulama, otomasyon çalıştırma, Focus başlat/duraklat/devam/bitir, depolama taraması.
- **Gizlilik:**
  - Dış paylaşım varsayılan olarak kapalı.
  - Her dış mesajda önizleme ve onay; maliyet uyarısı gösterilir.
  - `<untrusted>` blokları; `tainted` kart uyarısı.
  - "Bu sohbeti kaydetme", saklama süresi, tek sohbet silme, iki adımlı tüm geçmiş temizliği.
- **Sırlar:** Yalnız Windows Credential Manager'da tutulur. IPC yalnız `keyStored` döndürür. Hata metinleri redakte edilir.
- **UI:**
  - Sohbet listesi, bağlam (proje/belge/türler), akış ve durdurma, yeniden deneme.
  - Araç etkinliği ve kaynaklar.
  - Sağlayıcı paneli (anahtar alanı, bağlantı testi, model, uç nokta, yetenekler) ve gizlilik paneli.
  - Güvenli Markdown: tablo ve kod gösterilir; HTML yok, kod çalıştırılmaz, bağlantı tıklanamaz.

### Sağlayıcı doğrulama durumu
| Sağlayıcı | Doğrulama | Durum |
|---|---|---|
| Yerel Zekâ | Gerçek engine'ler, native QA | **Gerçek** |
| Ollama | Gerçek TCP üzerinden **sentetik** sunucu: akış, araç çağrısı, iptal, model listesi | Sentetik. Gerçek model MANUAL (AS-02) |
| OpenAI | Tel biçimi sentetik akışla; WinHTTP yerel sunucuyla | Sentetik. Gerçek hesap MANUAL (AS-01) |
| Anthropic | Aynı | Sentetik. MANUAL (AS-01) |
| Gemini | Aynı | Sentetik. MANUAL (AS-01) |
| OpenAI uyumlu | Uç nokta/SSRF kuralları gerçek; tel biçimi OpenAI ile ortak | Araç çağrısı/kullanım **unverified** (AS-03) |

Gerçek veya ücretli API, Claude veya Codex hesabı hiçbir testte kullanılmadı. Kullanıcının Credential Manager kayıtları okunmadı ve değişmedi.

## 4. Güvenlik sınırları (doğrulandı)
- **Model çıktısı eylem yapamaz.** Kanıt: QA'da modelin istediği araçların sonuçları:
  - `run_shell` reddedildi.
  - Kullanıcıya özel `apply_approved_workspace_plan` reddedildi.
  - Yol/`..` parametreleri reddedildi.
  - `start_focus` yalnız karta dönüştü; Focus başlamadı.
- **Kart jetonu güvenli.** Sahte, biçimsiz, ikinci kez kullanılan, geçersiz kılınmış ve reddedilmiş jetonlar reddedildi. Onaylı Focus bir kez çalıştı ve audit kaydı içerik içermiyor.
- **Prompt injection.** Belgeden gelen talimat eylem yapamaz ve kart `tainted` olur (birim testi). Araç sonuçları modele veri olarak işaretlenir (QA).
- **Dış sağlayıcı.**
  - Gönderimden önce onay önizlemesi gelir. Onaylanmadıkça hiçbir istek gitmez.
  - Paylaşım kapalıyken bağlam `withheld` olur.
  - Sahte onay jetonu reddedilir.
  - Ollama `-cloud` modelleri dış sağlayıcı sayılır.
- **SSRF.** Şu uç noktalar reddedildi:
  - `http`
  - özel IP, `169.254.x`, `localhost`
  - kullanıcı bilgisi içeren adres
  - sayısal/hex host (`2130706433`, `0x7f.1`)
  - `file:`
  
  WinHTTP yönlendirmeyi reddeder ve iptal edilebilir (birim testi).
- **Anahtar sızmaz.** Sahte anahtar DB'de, audit_log'da, IPC yanıtında ve sentetik sunucuya giden isteklerde bulunmadı. Test hedefi oluşturuldu ve silindi; kullanıcının kayıtları değişmedi.
- **XSS.** Model metnindeki `<img onerror>`, `<script>` ve `javascript:` öğeleri metin olarak basıldı. Hiçbir eleman oluşmadı, hiçbir şey çalışmadı.
- **Katı IPC girdisi.** Bilinmeyen alanlar, 4 001 karakterlik metin ve kontrol karakteri reddedildi. CSP, capability ve izinler genişletilmedi; her yeni komut ayrı `allow-*` izni ve `COMMAND_RISK` etiketi taşır.

## 5. Doğrulama
| Kontrol | Sonuç | Not |
|---|---|---|
| `cargo fmt --all -- --check` | PASS | |
| `cargo clippy --workspace --all-targets -D warnings` | PASS | |
| `cargo test --workspace` | **291 geçti, 0 başarısız** | s-assistant 19, s-persistence 22, s-desktop 43 |
| `cargo deny check` | PASS | Yeni üçüncü taraf crate yok (306 crate / 5 npm). Yalnız `windows` özellikleri ve aynı sürümde rusqlite dev-dep eklendi |
| tsc + `pnpm build` + `pnpm test:unit` | PASS (24/24) | |
| **qa-assistant** (son sürüm derlemesi) | **68/68 PASS** | Sentetik Ollama, yalıtılmış DB, test Credential Manager hedefleri |
| qa-native | 107/107 + 3 MANUAL | Neden: ortak Island bileşeni ve şema v10. Şema beklentisi (v10 + 3 tablo) güncellendi |
| qa-automation | 71/71 | Neden: `ShellHost` değişti |

- **Test zamanlaması.** qa-native ve qa-automation, son derlemeden bir önceki derlemede koştu. Son derlemede yalnız ön yüzde iki değişiklik var: `main.ts` canlı rota listesine `assistant` eklendi ve CSS'e çip gizleme kuralı eklendi. Rust kodu aynı.
- **Atlanan eski paketler:** qa-workspaces, qa-storage, qa-ai, qa-knowledge, qa-timeline-focus, qa-projects, qa-security. Bu paketlerin bileşen kodu değişmedi; Asistan bu engine'lerin mevcut API'lerini salt okur veya mevcut onaylı yollarını çağırır. Yalnız qa-ai ve qa-timeline-focus'taki şema sürümü satırı (9 → 10) güncellendi.

## 6. Performans (yalnız S; sağlayıcı gecikmesi hariç)
| Ölçüm | Değer | Kaynak |
|---|---|---|
| Yerel niyet çözümleme | ~6 µs | `cargo test --release` (PERF satırı) |
| Bağlam hazırlama | ~11 µs | Aynı |
| Yerel tur + araç dağıtımı (sahte host) | ~21 ms | Aynı |
| Yerel tur, gerçek S (IPC + gerçek okuma), 5 çalıştırma | medyan 15 ms, en fazla 18 ms | qa-assistant |
| İptal gecikmesi | 94 ms | qa-assistant (önceki derleme koşusu) |
| Akış sırasında UI | Metin artarak büyüdü; yerleşim ölçümü < 50 ms | qa-assistant |
| Asistan ekranında boşta | RAM 148 MB, CPU %0,13 (10 sn, 16 mantıksal işlemci) | S süreç ağacı |
| Knowledge geri getirme | Ayrıca ölçülmedi (NOT_RUN) | Phase 08'in `retrieve` yolunu kullanır |

## 7. Graphify
- `graphify update .` çalıştı (yalnız AST, LLM yok). Token maliyeti **0**.
- `graphify cycles`: 20 crate içi modül döngüsü raporlandı (lib.rs ↔ alt modül içe aktarımları). Hiçbiri `s-assistant` içinde değil; hiçbiri crate arası değil.
- Semantik çıkarım çalıştırılmadı. Sohbetler, anahtarlar ve Knowledge belgeleri kapsama girmez.

## 8. Açık maddeler
Ayrıntılar `docs/QA_OPEN_ITEMS.md` içinde (AS-01…10):
- **AS-01:** gerçek OpenAI/Anthropic/Gemini hesabıyla doğrulama. MANUAL.
- **AS-02:** gerçek Ollama modeliyle doğrulama. MANUAL.
- **AS-03:** OpenAI uyumlu sağlayıcıda araç çağrısı. UNVERIFIED.
- **AS-04:** gerçek TLS. MANUAL.
- **AS-05:** Asistan ekranı görsel QA (iki tema × iki dil). MANUAL. Ekran görüntüleri: `tests/out/phase11/`.
- **AS-06:** Island rozeti ve "Asistana sor" bağlantıları görsel QA. MANUAL. Home değiştirilmedi.
- **AS-07:** Storage, Automation ve Timeline ekranlarından doğrudan bağlantı yok; otomasyon taslağı yok. KISMİ.
- **AS-08:** GPU/VRAM bilinmiyor.
- **AS-09:** fiziksel güvenli silme yok.
- **AS-10:** yapılandırılmış çıktı kullanılmıyor.
- **TF-08 kapandı.**
- **Gözlem (önceden var, kapsam dışı):** Marka satırındaki genel "Demo verisi" çipi yalnız System, Automations ve artık Assistant rotalarında gizleniyor. Diğer canlı ekranlarda (Projects, Knowledge, Timeline vb.) görünmeye devam ediyor. Ayrı bir düzeltme önerilir.

## 9. Git durumu
- Dal `feature/phase-11-assistant`; HEAD `acd8b03`.
- 43 değişmiş veya yeni dosya; commit edilmemiş.
- Push yok, etiket yok.
- Sürüm EXE: `target/release/S.exe` (17 058 304 bayt, 2026-12-04 13:43). İmzasız; yayımlanmaz.

## 10. Kapanış planı (kullanıcı ACCEPTED derse)
1. ADR-0021 → Kabul edildi; CLAUDE.md ve rapor durumu güncellenir.
2. Commit öncesi kontroller ve staged gizlilik taraması.
3. Mantıksal commit'ler, ardından `S: Phase 11 S Assistant & Personal Intelligence — accepted and closed`.
4. `git push origin main`; CI ve CodeQL doğrulanır.
5. `v0.8.0-alpha.1` yalnız kaynak olarak yayımlanır (`check-version.mjs` geçmeli).

## 11. Kapanış (2026-12-04)
- **Kullanıcı kararı:** ACCEPTED. ADR-0021 kabul edildi. AS-01…10 açık kalır; gerçek bulut sağlayıcıları ve gerçek Ollama modeli **doğrulanmış sayılmaz**.
- **Kapanış incelemesinde bulunan ve düzeltilen açık:** Dış gönderim onayı metne, bağlama, sağlayıcıya ve modele bağlıydı. Ancak **paylaşım politikası ve özel uç nokta** tur sırasında canlı ayardan okunuyordu.
  - **Risk:** Önizlemeden sonra paylaşım açılırsa, önizlemede "gönderilmeyecek" görünen veri onaylı turla dışarı gidebilirdi. OpenAI uyumlu uç nokta değişirse, istek onaylanmamış bir sunucuya gidebilirdi.
  - **Düzeltme:** Önizleme anındaki politika ve uç nokta onaya bağlandı. Biri değişirse `confirm_send` → `asl.err.changed` döner ve istek gönderilmez.
  - **Tur sırasında:** Onaylı politika, canlı ayarla kesiştirilir. Bağlam ve sonraki araç sonuçları yalnız ikisinin de izin verdiği kategorilerle gider; tur ortasında kapatılan paylaşım hemen etkili olur.
  - **Test:** `consent_is_bound_to_sharing_policy_endpoint_and_gates_later_tool_results`. Senaryolar: genişleyen politika → `Changed`, hiç istek gitmez; izinli araç sonucu gider, izinsiz olan (`list_registered_projects`) `withheld` olur ve içeriği istek gövdesinde bulunmaz; uç nokta değişimi → `Changed`. Düzeltmeden önceki kodda bu test başarısız olurdu.
- **Güvenlik ve gizlilik incelemesi (hedefli):**
  - `s-assistant` ve kabukta içerik loglayan çağrı yok.
  - Audit kayıtlarında yalnız tür, sağlayıcı ve sonuç var.
  - `S_TEST_OLLAMA_PORT` ve test Credential Manager hedefi yalnız test modunda kullanılıyor.
  - Asistan ön yüzünde `localStorage`/`innerHTML` yok; Island rozeti `esc` ile basılıyor.
  - Ek bulgu yok.
- **Son kod üzerinde yeniden çalıştırılanlar:**

  | Kontrol | Sonuç |
  |---|---|
  | fmt / clippy | PASS |
  | `cargo test --workspace` | 292 geçti |
  | `cargo deny` | PASS |
  | `pnpm audit --prod` | 0 açık |
  | `test:unit` | 24/24 |
  | `check-version v0.8.0-alpha.1` | PASS |
  | Sürüm derlemesi + **qa-assistant** | **68/68** |

- **Önceki derlemede çalıştırılanlar (doğru kayıt):**
  - qa-native 107/107 ve qa-automation 71/71, son ön yüz değişikliğinden (Demo çipi) **önceki** derlemede koştu.
  - Onay bağlama düzeltmesi bu iki paketin kapsamındaki kodu etkilemez; yeniden çalıştırılmadı.
- **Sürüm:** `0.8.0-alpha.1` (Cargo workspace = package.json). README, README.tr, ROADMAP ve CHANGELOG güncellendi. CI, CodeQL ve yayın sonucu: `PHASE_12_REPORT.md` §1.
