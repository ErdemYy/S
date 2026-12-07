# Phase 15 — AI Task Orchestration & Multi-Agent Intelligence — Rapor

- **Durum:** **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-12-06; kapanış koşulları ORC-03, ORC-10, ORC-11 ve eksik performans ölçümleri karşılandı). ADR-0025: **Kabul edildi**.
- **Sürüm:** `v0.9.0-beta.3` (yalnız kaynak kod pre-release).
- **Tarih:** 2026-12-06

## 1. Phase 14 kapanışı
ACCEPTED/CLOSED olarak kayda geçti. Commit'ler `eb1523b`, `be562f5` ve `759331b` (CodeQL NonNull düzeltmesi). CI yeşil, CodeQL'de açık uyarı 0. `v0.9.0-beta.2` yalnız kaynak koddan oluşan bir pre-release olarak yayımlandı. Ayrıntı: `PHASE_15_PROGRESS.md` §1.

## 2. Yapılanlar
- **`s-orchestrator`** (katman 5). İçeriği:
  - görev, ajan ve ekip modeli; sağlayıcı yetenek kaydı ve tipli argv;
  - olay ayrıştırıcı (Claude stream-json, Codex JSONL);
  - DAG, kuyruk ve limitler;
  - plan, ardından tek kullanımlık onay;
  - S worktree'si;
  - Job Object + Ctrl+C ile iptal, ayrı onaylı Durdur;
  - yeniden başlatmada kurtarma; inceleme merkezi.
  - `s-ai-fixture.exe` sentetik test sağlayıcısıdır.
- **Diğer crate'ler:**
  - `s-security::git`: `task_read` ve `task_worktree_add`.
  - `s-projects`: `task_repo`.
  - Şema v11: `orch_*` tabloları; jeton saklanmaz.
- **Kabuk:** 29 `orch_*` komutu (risk etiketi, Rust doğrulaması), `orch://event` olayı, audit. Island capability'si yalnız `get_briefs` ve `cancel_task`.
- **UI ve entegrasyonlar:**
  - AI Center → Görevler (pano/liste, form, plan, worktree, Durdur), İnceleme, Ekipler/Ayarlar.
  - Intelligence Office departmanları gerçek görev durumunu gösterir.
  - Island görev durumlarını gösterir ve iptal edebilir.
  - Asistan: `get_ai_tasks` ve `draft_ai_task` (yalnız salt okunur taslak); `cancel_ai_task`'ı model çağıramaz.
  - Otomasyon: `aiTaskEvent`; AI kaynaklı akış Confirm riskli eylemlere ulaşamaz.
  - Timeline: isteğe bağlı `ai.task` kaydı; Focus süresine eklenmez.
  - Atlas: `aiTask` düğümü ve `runsOn`/`dependsOn`/`worksOn`/`assigned` ilişkileri.
  - Home satırı, Project Details görev listesi ve S Command'a 4 giriş eklendi.
- **Belgeler:**
  - ADR-0025 eklendi.
  - Güncellenenler: `SECURITY_MODEL` §27, `IPC_CONTRACTS` §22, `MODULE_CATALOG`, `QA_OPEN_ITEMS` (ORC-01…11), `ROADMAP`, `CHANGELOG` (Unreleased), `CLAUDE.md`.

## 3. Sağlayıcılar
| Sağlayıcı | Gerçekten çalıştırılabilir | Resmî entegrasyon | Fikstürle doğrulandı | Manuel bekleyen | Desteklenmeyen | Kullanıcı kurulumu |
|---|---|---|---|---|---|---|
| Claude Code CLI | Evet: salt okunur + worktree yazma | `-p` stream-json, `--restricted`, `dontAsk`/`acceptEdits`, `--strict-mcp-config` | argv, stdin istemi, olaylar, sonuç, iptal/Durdur, hız limiti, sahte "testler geçti" iddiası | ORC-01, ORC-05 | Kota/kalan limit (ORC-07) | CLI kurulu ve oturum açık olmalı (S kurmaz, giriş yapmaz) |
| Codex CLI | **Hayır (fail-closed, ORC-03)** | Adaptör kodda duruyor; otomatik görev kapalı | Taslak reddi, hiçbir süreç başlamaması | — | Sandbox etkinliği çıktıdan doğrulanamıyor | Görevi kopyalayıp Codex'in kendi etkileşimli oturumunda çalıştırma |
| Antigravity, Gemini | Hayır | Yalnız başlatma / görevi kopyalama | Taslak ve ajan reddi | — | Görev gönderimi (ORC-06) | — |
| Ollama | Hayır (yalnız Asistan) | — | Taslak reddi | — | Görev hedefi değil | — |

## 4. Testler (son kod üzerinde)
| Katman | Sonuç |
|---|---|
| `cargo fmt --check`, `clippy --workspace -D warnings` | PASS |
| `cargo test --workspace` | 378 geçti, 0 hata, 4 yok sayıldı (s-orchestrator 19: hepsi yeni) |
| `tsc`, `pnpm test:unit` | PASS, 44/44 (yeni `orchestration.test.ts`: tr/en eşleşmesi, arka ucun ürettiği tüm `orch.*` anahtarları, metnin yalnız React metni olarak gösterilmesi) |
| `pnpm build` | PASS (`pnpm tauri build --no-bundle` içinde) |
| `check-version`, `cargo deny check` | PASS. Yeni dış bağımlılık yok; yalnız iç crate eklendi ve `windows` için `Win32_System_Console` özelliği açıldı |
| **qa-orchestration (yeni)** | **116/116** (kapanış koşulları dahil: ORC-03 fail-closed, ORC-10 ardışık iptal + çıkış süresi, performans) |

qa-orchestration'ın neleri kapsadığı:
- Gerçek S.exe ve sentetik fikstür; sentetik git deposu (`%TEMP%\s-test-*`).
- Doğrulama ve atlatma bayrağı reddi; Island'ın erişemediği komutlar.
- Plan, tek kullanımlık jeton ve düzenleme sonrası eski planın reddi.
- Kanıt ile iddianın ayrılması; uç durumlar: sonuç olayı yok, bozuk çıktı, istem enjeksiyonu.
- Hız limiti sonrası duraklatma.
- Bağımlılıklar ve manuel kapı; kuyruk.
- Ctrl+C ile iptal; asılı süreçte onaylı Durdur.
- Yeniden başlatmada `Interrupted`; hiçbir görev yeniden çalışmaz.
- Worktree: kullanıcının ağacının, dalının ve commit edilmemiş değişikliğinin değişmediği doğrulandı. Diff alındı. Kabul etmek merge anlamına gelmez. Tehlikeli yapılandırmalı depo reddedildi.
- Asistan taslağı; Atlas; gizlilik; temizleme; render ve boşta CPU.

QA'nın ilk koşusunda bulunup düzeltilen hatalar (her biri için birim testi eklendi):
- Yalnız boşluktan oluşan talimat kabul ediliyordu.
- Görev gönderilemeyen bir sağlayıcı (Antigravity, Gemini, Ollama) için taslak oluşturulabiliyordu.
- Planlayıcıda kayıp uyanma yarışı vardı.

QA beklentisinde iki düzeltme yapıldı: plan tabanı artık kısa SHA ile karşılaştırılıyor, ve "Asistan önerdi" uyarısı plan kaynağına değil göreve bağlı kontrol ediliyor.

### Eski native paketler
| Paket | Durum | Neden |
|---|---|---|
| qa-assistant | Çalıştı, 68/68 | intent, araçlar ve kabuk değişti (araç 40 → 43, şema 11) |
| qa-desktop-island | Çalıştı, 106/106 | IslandView ve Island UI değişti |
| qa-automation | Çalıştı, 71/71 | Katalog (+`aiTaskEvent`) ve `aiRisky` kuralı değişti |
| qa-atlas-spatial | Çalıştı, 96/96 | `atlas_cmd` ve `s-atlas` modeli değişti |
| qa-timeline-focus | Çalıştı, 87/87 | `s-activity` ingest/sorgu değişti |
| qa-ai | Çalıştı, **77/77** (ORC-11 düzeltmesinden sonra) | AI Center UI değişti. **2 hata Phase 15'ten önceye ait** (ORC-11): native `#/timeline` (Phase 10) ve `#/atlas` (Phase 12) ekranları değişti, qa-ai ise Phase 09'dan beri çalıştırılmadığı için hâlâ eski prototip seçicilerine (`#tl-ai`, `.at-live__sec`) bakıyor. Hook ve köprü kontrollerinin hepsi PASS. |
| qa-native, qa-workspaces, qa-projects, qa-storage, qa-knowledge, qa-security, qa-system, qa-windows-control | Atlandı | Bileşen kodu değişmedi. `s-projects`'e yalnız `task_repo` okuyucusu eklendi (qa-orchestration'da kullanıldı). `s-security::git`'e yeni fonksiyonlar eklendi, mevcutlar değişmedi. |

Tek satırlık beklenti güncellemeleri:
- qa-ai, qa-assistant, qa-timeline-focus: şema 10 → 11.
- qa-assistant: araç sayısı.
- qa-automation: katalog sayısı.

## 5. Performans (ölçüldü)
| Ölçüm | Değer |
|---|---|
| Plan IPC (yürütülebilir dosya denetimi + DAG + önizleme dahil) | 10–17 ms |
| Onay → çalışıyor | 76–89 ms |
| İptal (Ctrl+C → süreç çıkışı → Cancelled) | 153–229 ms |
| Task Studio ilk render | 77–93 ms |
| Task Studio açık, boşta (S süreç ağacı, 10 sn) | %0,03–0,07 CPU / 16 mantıksal işlemci; 156–206 MB özel çalışma kümesi |

Süreç bazında boşta ölçüm (tek örnek, görünür ekran, 16 işlemci):

| Ekran | Toplam CPU | S.exe |
|---|---|---|
| Task Studio | %0,77 | %0,03 |
| Office | %1,15 | — |
| Control | %0,73 | — |
| Home (onaylı ekran, saat animasyonu) | %2,39 | — |

Ölçüm notları:
- **Planlayıcı:** boştayken 1 sn'lik yoklama yerine 30 sn'lik yavaş geçiş kullanılıyor. Kayıp uyanmayı önlemek için bir `dirty` bayrağı eklendi. Bunun yan etkisi olarak birim test süresi 8 sn'den 0,75 sn'ye indi.
- **QA'daki yüksek değerler:** bir QA koşusu %1,05, bir başkası %2,65 ölçtü. Neden, yoğun gezinmenin hemen ardından (1,5 sn) ölçülmesiydi. Yerleşme süresi 5 sn'ye çıkarıldı ve son koşu %0,07 ölçtü.
- **Kapanışta eklenen ölçümler (qa-orchestration, sentetik fikstür):**
  - Olay alma: 3000 olay 242 ms (yaklaşık 12.400 olay/sn), S CPU süresi 0,45 sn.
  - 3 eşzamanlı görev (limit geçici olarak 3): 94 ms'de üçü de çalışıyor; S %2,58 (her görev 200 ms'de bir olay üretirken, açık Task Studio dahil); 3 görevi iptal 658 ms.
  - Intelligence Office: görünür %0,14, simge durumunda %0,04. WebView2 simge durumunda `visibilityState` değerini `visible` bildirdiği için kontrol maliyet üzerinden yapılıyor.
  - Çalışan görevle çıkış: yaklaşık 0,5 sn (prob) / 1,4 sn (QA, tüm süreç ağacı); ardışık iptaller 0,4–0,6 sn.
- **NOT_RUN:** kuyruk ve bağımlılık değerlendirmesinin ayrı ölçümü (plan gecikmesinin içinde).

## 6. Güvenlik sınırları
ADR-0025 ve `SECURITY_MODEL` §27'deki sınırlar:
- Yalnız resmî headless arayüzler kullanılır.
- Atlatma veya tam erişim bayrağı, `--add-dir` ve argv'de istem yoktur.
- Kimlik bilgisi, CLI ayarları, MCP ayarları ve hook'lar okunmaz veya değiştirilmez. CLI kurulmaz.
- Oluşturma ve çalıştırma ayrı onaylardır. Düzenleme ya da çalıştırılabilir dosyanın değişmesi onayı geçersiz kılar.
- Yazma yalnız onaylı S worktree'sinde yapılır. Merge, push, checkout ve stash yoktur.
- Zorla sonlandırma yalnız ayrı onaylı Durdur ile ve yalnız ilgili görevin süreç ağacında yapılır.
- Çıktı veri olarak ele alınır. İddia kanıt sayılmaz.
- Kota uydurulmaz. Otomatik yeniden deneme veya sağlayıcı değişimi yoktur.
- CSP gevşetilmedi.

Testlerde gerçek hesap, kota veya ücretli API kullanılmadı. Kullanıcının projelerine dokunulmadı.

## 7. Riskler ve açık maddeler
- **ORC-01…05:** gerçek CLI davranışı MANUAL veya UNVERIFIED. Gerçek sürüm şeması fikstürden farklıysa ayrıştırıcı `OutputInvalid` verir; görev yanlışlıkla başarılı sayılmaz.
- **ORC-03 (çözüldü, fail-closed):** Claude görevleri `init` raporuyla doğrulanır, uyuşmazlıkta `PolicyViolation`. Codex otomatik görevi kapalı (yalnız kopyala + kendi oturumu).
- **ORC-10 (çözüldü):** kök neden, miras alınan "Ctrl+C'yi yok say" özniteliği. Çalışan görevle çıkış 3,4 sn → yaklaşık 0,5 sn; ardışık iptaller yaklaşık 0,4–0,6 sn.
- **ORC-11 (çözüldü):** qa-ai 77/77.
- **Performans (eklendi):** 3000 olay 242 ms (yaklaşık 12.400 olay/sn); 3 eşzamanlı görev 94 ms'de çalışıyor, S %2,58; simge durumundaki Office %0,04.
- Worktree bir sandbox değildir. Bu, UI'da uyarı olarak gösteriliyor.

## 8. Graphify
- `graphify update .` (yalnız AST) çalıştırıldı: 13.290 düğüm, 31.997 kenar.
- `graphify cycles`: 20 döngü. Hepsi crate içi ve `lib.rs` yeniden dışa aktarımından kaynaklanıyor; s-orchestrator'da 2 tane var, kalıp eski crate'lerle aynı. Crate'ler arası döngü yok.
- Semantik çıkarım çalıştırılmadı. **Token maliyeti: 0.**

## 9. Git durumu
- Dal `feature/phase-15-ai-orchestration` mantıksal commit'lerle main'e alındı; `git push origin main`, ardından `v0.9.0-beta.3` etiketi ve kaynak kod pre-release. Push sonrası CI (`47693742721`) **success**; CodeQL `1220507` için rust / javascript-typescript / python / actions analizlerini tamamladı, açık uyarı **0**. Pre-release: https://github.com/ErdemYy/S/releases/tag/v0.9.0-beta.3 (varlık yok).
- İmzasız EXE yayınlanmadı. Force push kullanılmadı.
