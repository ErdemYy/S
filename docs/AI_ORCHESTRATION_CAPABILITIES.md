# AI Orchestration — Sağlayıcı Yetenek Matrisi (Phase 15A)

- **Tarih:** 2026-12-06 · **Kapsam:** Phase 15 (ADR-0025)
- **Yöntem:** Resmî belgeler (aşağıdaki kaynaklar) + bu makinedeki kurulu CLI'ların yalnız `--help` / `--version` çıktısı. Hiçbir AI hesabı, kota veya ücretli API kullanılmadı; hiçbir kimlik bilgisi/oturum dosyası okunmadı.
- **Gösterim:** **R** resmî belgelenmiş · **Y** yerel `--help` ile doğrulandı · **S** S'de uygulandı + sentetik fikstürle doğrulandı · **M** gerçek hesapla manuel doğrulama bekliyor · **D** desteklenmiyor / belgelenmemiş.

## 0. Destek seviyeleri (S'nin uyguladığı)
`launchOnly` < `processObservation` < `sessionObservation` < `taskDispatch` < `structuredResult` < `cancellation` < `resume` < `fullOrchestration`.
S bir sağlayıcıya yalnız **resmî, belgelenmiş ve yerelde doğrulanmış** bir mekanizma varsa `taskDispatch` ve üstünü verir. UI otomasyonu, özel web uç noktası, tersine mühendislik, kimlik bilgisi okuma **yoktur**.

## 1. Özet matris

| Sağlayıcı | Bu makinede | S destek seviyesi | Görev gönderme | Salt okunur kapsam (teknik uygulayan) | Yazma kapsamı | Yapılandırılmış olay | Oturum / resume | İptal | Kullanım / kota |
|---|---|---|---|---|---|---|---|---|---|
| **Claude Code CLI** | `claude.exe` 2.1.337 (native, `%USERPROFILE%\.local\bin`) | `fullOrchestration` (salt okunur + izole çalışma alanında yazma) | `claude -p` (istem stdin'den) **R Y S M** | `--restricted` + `--tools Read,Grep,Glob` + `--permission-mode dontAsk` + `--permission-prompts none` + `--strict-mcp-config` — **Claude Code istemcisi uygular** (işletim sistemi sandbox'ı değil) **R Y** | `--tools Read,Grep,Glob,Edit,Write` + `acceptEdits`; `--restricted` dosya araçlarını çalışma dizinine (S'nin worktree'si) sınırlar; Bash/PowerShell yok **R Y** | `--output-format stream-json --verbose` (`system/init`, `assistant`, `user`, `result`, `permission_denied`) **R S** | `--session-id <uuid>` (S üretir), `--resume <id>` **R Y S** | Ctrl+C (konsol olayı, SIGINT ≈ turu bitirir) **R S M** | `result.total_cost_usd` = istemci **tahmini**; abonelik kotası **D** |
| **OpenAI Codex CLI** | `codex.exe` 0.174.0 (npm paketi içindeki native vendor ikilisi; `.cmd`/`.ps1` sarmalayıcıları kullanılmaz) | `fullOrchestration` (yazma Codex sandbox'ına bağlı) | `codex exec --json -` (istem stdin'den) **R Y S M** | `--sandbox read-only` — **Codex sandbox'ı uygular**; Windows sandbox kurulumu S tarafından doğrulanamaz **R Y M** | `--sandbox workspace-write -C <worktree>`; `--approve-for-me` (modelin kendi onayı) ve `--dangerously-bypass-*` **asla** **R Y** | JSONL: `thread.started`, `turn.started`, `item.*`, `turn.completed` (`usage`), `turn.failed`, `error` **R S** | `thread_id`; `codex exec resume <id> -` **R Y S** | Ctrl+C **S M** | `turn.completed.usage` token sayıları (gerçek, sağlayıcı bildirir); kota **D** |
| **Codex Desktop (Store)** | Tespit: Store paket klasörü adı | `launchOnly` | **D** (belgelenmiş görev API'si yok) | — | — | — | — | — | — |
| **Google Antigravity (IDE)** | Kurulu değil | `launchOnly` + Phase 07 süreç gözlemi | **D** (uygulamaya dış görev gönderme API'si belgelenmemiş; SDK/ACP ayrı ürün) | — | — | — | — | — | — |
| **Antigravity CLI (`agy`)** | Kurulu değil | `launchOnly` (kopyalanabilir görev) | `agy -p --output-format stream-json` **R** (yerelde doğrulanamadı) | **D** — belgelenmiş salt okunur kip yok (`request-review` başsız çalışmada "soft-deny"; `--sandbox` yalnız terminal) | **D** (yazma kapsamı teknik olarak sınırlanamıyor) | `init` / `step_update` / `result` **R** | `--conversation <id>` **R** | **D** | `usage` token **R** |
| **Gemini CLI** | Kurulu değil | `launchOnly` (kopyalanabilir görev) | `gemini -p --output-format stream-json` **R**; ancak yalnız npm/Node sarmalayıcı (native ikili yok) ve resmî sayfada "Antigravity CLI ile değiştirildi (2026-06-18)" uyarısı | `--approval-mode plan` **R** (yerelde doğrulanamadı) | **D** | `init`, `message`, `tool_use`, `tool_result`, `error`, `result` **R** | `--resume <id>` **R** | **D** | `stats` **R** |
| **Ollama** | Kurulu değil | Asistan sağlayıcısı (Phase 11); ajan görevi **D** | — (dosya/araç erişimi olan resmî ajan modu yok) | — | — | — | — | Asistan akış iptali | — |
| **DeepSeek / OpenAI uyumlu** | — | Asistan sağlayıcısı (Phase 11); ajan görevi **D** | — | — | — | — | — | — | — |
| **Sentetik fikstür** (`s-ai-fixture.exe`) | Yalnız test modu (`S_TEST_DATA_DIR` + `S_TEST_AI_FIXTURE`) | Claude ve Codex olay biçimlerini taklit eder | **S** | — | — | **S** | **S** | **S** | **S** |

> Sentetik fikstürle doğrulanan her şey **S'nin orkestrasyon mantığının** doğrulamasıdır; gerçek Claude/Codex entegrasyonunun doğrulaması **değildir** (bkz. QA_OPEN_ITEMS ORC-01…).

## 2. Claude Code CLI — ayrıntı
- **Kimlik:** Kullanıcının mevcut `claude` girişi (`-p`, `--bare` olmadan abonelik girişini kullanır — R). S API anahtarı istemez, `~/.claude` içeriğini okumaz.
- **S'nin kullandığı argüman dizisi** (kabuk yok; `Command::new(<doğrulanmış claude.exe>)` + ayrı argümanlar; istem **stdin**'den, böylece `-` ile başlayan istem bayrak olarak yorumlanamaz):
  - Ortak: `-p --output-format stream-json --verbose --restricted --strict-mcp-config --permission-mode <dontAsk|acceptEdits> --permission-prompts none --session-id <S'nin ürettiği UUID> --max-turns <n> [--model <doğrulanmış ad>]`
  - Salt okunur: `--tools Read,Grep,Glob` · yazma: `--tools Read,Grep,Glob,Edit,Write`
- **Neden `--restricted`:** Bash/PowerShell ve kod çalıştıran araçları, WebFetch'i kaldırır; kullanıcı/proje/yerel ayar dosyalarını **yüklemez** (değiştirmez); dosya araçlarını çalışma dizinine sınırlar; `bypassPermissions`'ı reddeder (Y). Kullanıcının hook'ları, MCP sunucuları ve izin kuralları S görevlerine sızmaz; kullanıcının etkileşimli oturumları etkilenmez.
- **Onay:** `--permission-prompts none` → izin gerektiren her istek otomatik **reddedilir** (Y). S hiçbir zaman sağlayıcı adına "izin ver" demez. Reddedilen araç `permission_denied` olayıyla görünür; görev "kullanıcı gerekli" olarak işaretlenebilir ve kullanıcı resmî etkileşimli oturuma yönlendirilir.
- **Asla:** `--dangerously-skip-permissions`, `bypassPermissions`, `auto` (sınıflandırıcı modeli onaylar), `--permission-prompt-tool`, `--add-dir` (kapsam genişletme), `--settings` ile hook enjeksiyonu.
- **Sürüm kapısı:** `--restricted` ≥ 2.1.248, `--permission-prompts` ≥ 2.1.259 (R). Daha eski sürümde görev gönderme kapalıdır (`updateRequired`).
- **Sonuç:** `result` olayı (`is_error` / `subtype`), çıkış kodu. Başarı = çıkış 0 **ve** hatasız `result`. Modelin "testler geçti" metni doğrulanmış kanıt değildir.
- **Phase 07 hook'ları:** Kullanıcının etkileşimli oturumlarını izlemeye devam eder. S'nin başlattığı görevler `--restricted` nedeniyle kullanıcı hook'larını yüklemez; görev durumu yalnız stream-json'dan gelir (çift sayım olmaz).

## 3. OpenAI Codex CLI — ayrıntı
- **Kimlik:** Kaydedilmiş CLI girişi (ChatGPT veya API anahtarı) — R. S `~/.codex/auth.json` dahil hiçbir dosyayı okumaz.
- **Çalıştırılabilir:** npm paketindeki native `codex.exe` (vendor). `codex.cmd`/`codex.ps1` sarmalayıcıları **çalıştırılmaz** (kabuk). Yol kullanıcı profilinde sabit konumdan çözülür, PATH'ten değil.
- **Argüman dizisi:** `exec --json --color never --sandbox <read-only|workspace-write> -C <dizin> [--skip-git-repo-check yalnız salt okunur + git dışı] -c mcp_servers={} [-m <model>] -` (istem stdin'den).
- **Asla:** `--dangerously-bypass-approvals-and-sandbox`, `danger-full-access`, `--approve-for-me` (onayı otomatik incelemeye devreder = model onaylar), `--trust`, `--dangerously-bypass-hook-trust`, `--add-dir`, `--worktree` (S kendi worktree'sini kendi git kapısından açar).
- **Sandbox:** Kapsamı Codex uygular. Windows'ta Codex sandbox'ının etkin olup olmadığını S doğrulayamaz → yazma görevleri yalnız S'nin açtığı ayrı worktree'de çalışır ve "Codex sandbox'ı uygular, S doğrulamadı" etiketiyle gösterilir (ORC-03, MANUAL).
- **`-c mcp_servers={}`:** kullanıcı yapılandırmasındaki MCP sunucularını (sandbox dışında çalışabilirler) bu çağrı için kapatır. Gerçek Codex ile UNVERIFIED (ORC-04).
- **Kullanım:** `turn.completed.usage` (input/cached/output/reasoning token) gerçek değer olarak saklanır; maliyet tahmini yapılmaz.

## 4. Codex Desktop, Antigravity, Gemini, Ollama
- **Codex Desktop (Store):** CLI ile aynı yeteneklere sahip olduğu varsayılmaz. Yalnız başlatma (Phase 05/13 güvenli başlatıcısı) + görev metnini kopyalama.
- **Antigravity IDE:** Belgelenmiş dış görev gönderme API'si yok. Phase 07 süreç gözlemi + başlatma + kopyalanabilir görev.
- **Antigravity CLI (`agy`):** Başsız kip belgelenmiş ancak bu makinede kurulu değil ve **salt okunur / yazma kapsamı teknik olarak sınırlanamıyor** (belgelenmiş salt okunur kip yok). Bu nedenle S görev göndermez; kurulumu tespit edilirse kopyalanabilir görev sunar. İleride resmî kapsam kontrolü belgelenirse adaptör eklenebilir.
- **Gemini CLI:** Resmî sayfa Antigravity CLI'a geçiş uyarısı taşıyor; yalnız Node/npm sarmalayıcıyla kurulur (native ikili yok; S kabuk sarmalayıcısı çalıştırmaz). Kopyalanabilir görev.
- **Ollama / DeepSeek / OpenAI uyumlu:** Phase 11 Asistan sağlayıcıları; dosya erişimli ajan değiller. Görev planlamada (isteğe bağlı) kullanılabilir; ajan görevi olarak atanamaz.

## 5. Kullanıcının yapması gereken kurulum
- **Claude:** Claude Code native kurulum (`claude.exe` ≥ 2.1.259) ve bir kez etkileşimli `claude` ile giriş. S hiçbir şey kurmaz.
- **Codex:** `npm i -g @openai/codex` (kullanıcı yapar) + bir kez `codex login`. Windows'ta Codex sandbox kurulumu Codex belgelerine göre kullanıcı tarafından yapılır.
- **Diğerleri:** Yalnız başlatma/kopyalama; ek kurulum gerekmez.

## 6. Kaynaklar
- Claude Code: https://code.claude.com/docs/en/headless · https://code.claude.com/docs/en/CLI-reference
- Codex: https://developers.openai.com/codex/noninteractive (→ learn.chatgpt.com/docs/non-interactive-mode) · https://developers.openai.com/codex/cli/reference
- Gemini CLI: https://geminicli.com/docs/cli/headless/ · https://geminicli.com/docs/cli/cli-reference/
- Antigravity: https://antigravity.google/docs/features · https://antigravity.google/docs/cli/headless/ · https://github.com/google-antigravity/antigravity-cli
