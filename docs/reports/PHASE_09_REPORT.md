# Phase 09 — Automation Engine & Visual Workflow Studio · Rapor

Tarih: 2026-12-03 · Dal: `feature/phase-09-automation` · Durum: **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-12-03).
ADR: [0019](../adr/0019-phase09-automation-engine.md) (**kabul edildi**) · İlerleme: `PHASE_09_PROGRESS.md`.

## 1. Phase 08 kapanışı — durum (kapandı)
| Adım | Durum |
|---|---|
| Phase 08 kapanış commit'i + main + normal push (`710f1fe`, `961c77e`) | ✅ |
| CI düzeltmesi (`f85f0e0`, main, normal push) | ✅ `helper.rs`: süre spawn öncesinden ölçülür; süre aşıldıktan sonra gelen sonuç `Timeout` sayılır (gerçek sınır sıkılaştı, gevşemedi). s-knowledge 15/15, hedefli test 8× tekrar ✅ |
| CI + CodeQL (`f85f0e0`) | ✅ success / ✅ success; açık CodeQL uyarısı 0 |
| `v0.5.0-alpha.1` etiketi + kaynak pre-release | ✅ (ikili dosya yok) |

## 2. Kapsam ve etkilenen bileşenler
- **Yeni:** `crates/s-automation`, `s-persistence/automation.rs` + migration v8, `src-tauri/automation_cmd.rs` (22 komut), `src/automation/{live,specs}.ts`, `screens/automations-live.ts`, `core/i18n-au-live.ts`, `ProjectAutomations.tsx`, `tests/qa-automation.mjs`.
- **Paylaşılan modüllerde küçük değişiklikler:**
  - `s-system`: `cached_vitals()` eklendi; salt okunur, toplama başlatmaz.
  - `s-ai`: kabul edilen olay için `on_signal` geri çağrısı.
  - IPC kabuğu: yeni komutlar ve yeni state alanı.
  - `projects_open` ve `workspaces_execute` artık olay yayınlıyor.
  - `storage_cmd` görünürlüğü değişti.
  - Home, S Command, Atlas, Island ve Project Details ekranlarına satır ve kısayol eklendi.
- **Tarayıcı prototipi:** Automations simülasyonu etiketli olarak aynen kalır. Native'de canlı Studio çalışır.

## 3. Tetikleyiciler, eylemler, onay
**Tetikleyiciler (11):** elle; belirli saat (gün kümesi / tek sefer); sınırlı periyodik (≥ 15 dk, günde ≤ 24); sürekli yüksek CPU; yüksek bellek; düşük disk; doğrulanmış sistem uyarısı; proje S'den açıldı; çalışma alanı etkinleşti (sonuç filtresi); doğrulanmış AI olayı (tamamlandı / hata / onay bekliyor); Focus olayı (başladı / tamamlandı / iptal).

Bunlara ek olarak akış düğümleri vardır: koşul (Kleene; bilinmeyen veri skip veya fail), bekleme, onay, başarı, hata, bitiş.

| Eylem | Risk | Çalışma |
|---|---|---|
| S bildirimi, aktivite kaydı, S ekranı aç, kayıtlı projeyi S'de aç, Focus başlat / durdur | low | otomatik (yalnız S içi) |
| Çalışma alanı planı hazırla, sistem özeti, depolama özeti | read / low | otomatik (hiçbir şey açmaz) |
| Proje klasörünü aç (Explorer), IDE'de aç, kayıtlı uygulamayı aç, çalışma alanını uygula, Knowledge belgesini aç, depolama taraması | **confirm** | **her çalıştırmada** tek kullanımlık onay |
| Onay düğümü | — | her çalıştırmada onay |

- **Yasak (katalogda yok):** shell/betik, yol/URL/HTTP, silme, süreç sonlandırma, servis, kayıt defteri, git yazma, docker, AI istemi. AI CLI'ları başlatılmaz.
- **AI tetikleyicisi:** AI olayıyla tetiklenen akış onaylı veya dış etkili adım içeremez (`aiRisky`).

## 4. Kuru çalıştırma ve gerçek çalıştırma
- **Kuru çalıştırma:** yalnız `&dyn Probe` (salt okunur) alır. Doğrulama, tetikleyicinin şu anki durumu, sıradaki saat, her adımın hazır / eksik / yasak / bilinmeyen durumu, çözülmüş hedef ve onay sayısı raporlanır. Çalıştırma kaydı, jeton ya da yan etki oluşmaz (qa: kayıt sayısı ve bekleyen onay değişmedi).
- **Gerçek çalıştırma:**
  - Akış DB'den yeniden okunur ve yeniden doğrulanır.
  - Kuyruk: en çok 2 eşzamanlı çalıştırma, akış başına 1.
  - Her adım sonuç, kanıt kaynağı ve süreyle kaydedilir.
  - `confirm` adımında çalıştırma `waitingForApproval` durumuna geçer.
  - İptal sonraki adımları durdurur; açılmış bir şey kapatılmaz.
  - S kapanırsa süren çalıştırma `interrupted` olur ve yeniden çalıştırılmaz.

## 5. Güvenlik sınırları
Ayrıntı: SECURITY_MODEL §21.
- **Jeton:** motorda üretilir, yalnız bellekte tutulur. Çalıştırma + düğüm + sürüm + parametre parmak izine bağlıdır, tek kullanımlıktır, ≤ 5 dk geçerlidir. Kayıt bekleyen jetonları iptal eder. DB ve WAL'da bulunmadığı test edildi.
- **Ön yüz:** jeton üretemez. Rota etkileri kapalı bir kümeden seçilir. Metinler `esc` ile basılır.
- **Girdi doğrulaması:** bilinmeyen düğüm türü ya da alan IPC sınırında reddedilir.
  - Bu fazda bulunan ve düzeltilen açık: serde, iç etiketli enum'ların birim varyantlarında fazladan alanı sessizce yok sayıyordu (`{"type":"manual","run":"calc.exe"}`).
  - Düzeltme: `strict_spec` gidiş-dönüş kontrolü.
  - Birim ve native testlerle doğrulandı.
- **Fırtına ve özyineleme korumaları:** debounce, bekleme süresi, oran sınırı, olay tekrar bastırma, etki alanı özyineleme koruması, genel duraklatma.
- **Bu fazda bulunan ve düzeltilen yarış:**
  - Koordinatör `tick`/`pump` sonrasında kaybolan bildirim yüzünden kuyruktaki çalıştırma bir sonraki kalp atışına (≤ 5 dk) kadar bekleyebiliyordu.
  - Düzeltme: kilit altında kontrol edilen yüklem (`rearm` / kuyruk).
- **Test modu:** başlatma eylemleri süreç başlatmaz (kanıt `test`). AI olayları sentetiktir.

## 6. Testler ve kapsam matrisi
Tümü **son kod üzerinde**, release yapısıyla çalıştırıldı.

| Paket | Sonuç | Neden |
|---|---|---|
| `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings` | ✅ | zorunlu |
| `cargo test --workspace` | ✅ 246/246 (s-automation 18) | zorunlu; s-persistence migration testi v9 başarısız adıma güncellendi (şema satırı) |
| `pnpm build`, `tsc`, `pnpm test:unit` | ✅ / ✅ / 21/21 | zorunlu |
| `check-version` | ✅ | |
| **qa-automation** (yeni) | ✅ **70/70** | katalog, şablonlar, 15 doğrulama negatifi, kayıt / çakışma, kuru çalıştırma, çalıştırma, onay (onay, ret, tek kullanım, düzenleme sonrası geçersizlik, jeton DB'de yok), iptal, tetikleyici / bekleme süresi / duraklatma, IPC negatifleri, UI, yeniden başlatmada `interrupted`, izolasyon |
| qa-native | ✅ 107/107 · 3 MANUAL | IPC kabuğu, Home, S Command ve Island değişti; şema beklentisi v8 |
| qa-ai | ✅ 77/77 | `s-ai` ingest yolu değişti (sinyal); şema beklentisi v8 |
| qa-projects | ✅ 65/65 | `projects_open` olay yayınlıyor |
| qa-workspaces | ✅ 68/68 | `workspaces_execute` olay yayınlıyor |
| qa-storage | ATLANDI | yalnız iki işlevin görünürlüğü (`pub(crate)`) değişti; davranış aynı |
| qa-system | ATLANDI | `cached_vitals` yalnız ekleme ve salt okunur; örnekleyici değişmedi |
| qa-knowledge | ATLANDI | s-knowledge değişmedi |
| qa-security, perf-*, visual | ATLANDI | ortak güvenlik / CSP / pencere kodu değişmedi; görsel QA MANUAL (AU-08) |

## 7. Performans
Ölçümler S süreç ağacında per-process yapıldı.

| Ölçüm | Değer |
|---|---|
| Doğrulama, 48 düğüm, motor | 0,043 ms |
| Doğrulama, 48 düğüm, IPC dahil | p95 4,1 ms |
| Kuru çalıştırma planı, motor | 0,054 ms |
| Kuru çalıştırma planı, IPC dahil | p50 3,5 ms |
| Tetikleyici işleme | 0,7 µs/olay (5000 olaylık fırtına, koruma aktif; sınırlı olay yükü) |
| İptal gecikmesi, motor | 10 ms |
| İptal gecikmesi, IPC dahil | 6 ms |
| Zamanlayıcı boşta CPU (Studio açık, 3 etkin akış, 10 sn) | %0,03 (16 mantıksal işlemci) |
| S süreç ağacı RAM (Studio açık) | 154 MB |

## 8. Graphify
- `graphify update .` yalnız AST üzerinden çalıştı; **token maliyeti 0**. Semantik çıkarım çalıştırılmadı.
- `graphify cycles` yalnız crate içi modül döngüleri (`lib.rs` üzerinden) gösteriyor. Bu, mevcut crate'lerle aynı kalıp; crate'ler arası döngü yok.

## 9. Açık riskler ve MANUAL QA
`QA_OPEN_ITEMS` AU-01…08:
- Gerçek Claude/Codex hook olayıyla AI tetikleyicisi
- Gerçek başlatmalar (Explorer, IDE, uygulama, belge, çalışma alanı)
- Gerçek uyku / uyanma ve yaz saati geçişi
- Gerçek sistem yükü eşikleri
- Proje ve çalışma alanı tetikleyicileri uçtan uca
- **Assistant uyarlayıcısı açık** (Assistant hâlâ prototip)
- Timeline yalnız oturum aktivitesini alıyor; kalıcı geçmiş Çalıştırmalar görünümünde
- İki tema × iki dil görsel kontrolü

**Manuel QA listesi:**
1. Studio'da şablondan akış oluştur, proje seç, kaydet, etkinleştir.
2. "Proje klasörünü aç" adımlı akışı çalıştır → onay kartı → Onayla → Explorer açılır.
3. Aynı akışı reddet.
4. Saat tetikleyicisini 2 dk sonraya kur.
5. Focus başlatınca akışın tetiklendiğini gör.
6. Claude Code oturumu bitince "AI oturumu tamamlandı" bildirimini gör.
7. Klavyeyle Liste görünümünde düzenle.
8. Açık ve koyu temada, tr ve en dilde ekranı kontrol et.

## 10. Git durumu ve kapanış
- Phase 08 düzeltmesi `feature/phase-09-automation` dalına fast-forward ile alındı (çalışma ağacındaki 44 yol korundu).
- Kapanış öncesi kapılar son kod üzerinde: fmt ✅, clippy ✅, `cargo test --workspace` 246/246 ✅, `pnpm build` ✅, `test:unit` 21/21 ✅, `check-version v0.6.0-alpha.1` ✅. Yeni dış bağımlılık yok (`cargo deny`/`pnpm audit` CI'da).
- Gizlilik taraması (yol, e-posta, token, anahtar, MAC/IP) temiz.
- Phase 09 kapanış commit'i main'e fast-forward ile alınır, normal push; CI/CodeQL ve `v0.6.0-alpha.1` sonucu Phase 10 raporunda (§1).

**Phase 09 — ACCEPTED / CLOSED (2026-12-03).**
