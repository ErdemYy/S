# AI sağlayıcı yetenekleri (Phase 07A araştırması)

Tarih: 2026-12-02. Kaynak yalnız resmî belgeler. S hiçbir sağlayıcının özel protokolünü, oturum dosyasını, geçmişini, hesap
bilgisini veya özel endpoint'ini okumaz. Tersine mühendislik ve tarayıcı otomasyonu yok. Belge sürümleri hızlı değişiyor;
alanlar **S tarafında yalnız izin verilen alt küme** ile kullanılır, bilinmeyen alanlar yok sayılır.

Durum sözlüğü: **Gerçek** (resmî olay entegrasyonu, uçtan uca çalışır) · **Kurulum gerekir** (kullanıcı onayıyla hook eklenmeli)
· **Yalnız başlatıcı** · **Yalnız süreç tespiti** (süreç var ≠ AI çalışıyor) · **Desteklenmiyor** · **MANUAL** (gerçek araçla doğrulanmadı).

## 1. Özet

| Sağlayıcı | Tespit | Resmî olay kaynağı | Phase 07'de S'nin yaptığı |
|---|---|---|---|
| Claude Code | `%USERPROFILE%\.local\bin\claude.exe` (native) veya npm shim | Hooks (`~/.claude/settings.json`) | Kurulum, kullanıcı onaylı hook kurulumu/kaldırma; olay köprüsü; proje başlatma |
| OpenAI Codex | CLI: npm paketi veya `.local\bin\codex.exe`; Store uygulaması: `WindowsApps\OpenAI.Codex_*` | Hooks (`~/.codex/hooks.json`, Codex içinde `/hooks` ile güven onayı gerekir); eski `notify` | Kurulum, kullanıcı onaylı hook kurulumu/kaldırma (Codex tarafında güven onayı kullanıcıda); CLI varsa proje başlatma |
| Google Antigravity | `%LOCALAPPDATA%\Programs\Antigravity\Antigravity.exe` | Hooks belgelenmiş (`hooks.json`); IDE'de çalıştığı resmî olarak doğrulanmamış | Kurulum + yalnız süreç tespiti. Hook kurulmaz |
| Gemini CLI | npm shim `gemini.cmd` | Hooks (`~/.gemini/settings.json`) | Kurulum tespiti; olay entegrasyonu bu fazda yok (makinede kurulu değil, doğrulanamaz) |
| Ollama | `%LOCALAPPDATA%\Programs\Ollama\ollama.exe` | Yerel REST API (`127.0.0.1:11434`) | Kullanıcı açarsa yalnız loopback sabit GET sorguları (sürüm, yüklü modeller, bellekteki modeller) |
| Özel sağlayıcı | Kullanıcı tanımlı ad | S olay şeması (§7) | Aynı köprü sözleşmesi; eklenti pazarı yok |

## 2. Claude Code

Kaynak: <https://code.claude.com/docs/en/hooks>, <https://code.claude.com/docs/en/hooks-guide>.

| Konu | Bulgu |
|---|---|
| Kurulum tespiti | Native kurulum `~/.local/bin/claude.exe`; npm kurulumu `%APPDATA%\npm\claude.cmd` (shim; S doğrudan çalıştırmaz) |
| CLI | `claude` (etkileşimli). S yalnız proje klasöründe argümansız başlatır. `--dangerously-skip-permissions` asla kullanılmaz |
| Hooks/olaylar | `SessionStart`, `SessionEnd`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PermissionRequest`, `Notification`, `Stop`, `StopFailure`, `SubagentStart/Stop` ve diğerleri |
| Yapılandırma | `~/.claude/settings.json` → `hooks.<Olay>[] = { matcher, hooks: [{ type: "command", command, timeout, async }] }`. Kaynaklar arası **birleştirilir** (kullanıcı hook'ları korunur) |
| Ortak girdi (stdin JSON) | `session_id`, `transcript_path`, `cwd`, `permission_mode`, `hook_event_name` |
| Olay alanları | `SessionStart.source`; `SessionEnd.reason`; `PreToolUse.tool_name/tool_input`; `Notification.notification_type/message`; `Stop.last_assistant_message`; `UserPromptSubmit.prompt` |
| Oturum kimliği | `session_id` (sağlayıcının kendi kimliği; S yerel kimliği ayrı tutar) |
| Proje bağlamı | `cwd` → S'nin kayıtlı proje köküyle eşleşirse proje kimliği; `cwd` saklanmaz |
| Çalışma durumu | `UserPromptSubmit`/`PreToolUse` → Working; `Stop` → Completed; `StopFailure` → Failed |
| Onay bekleme | `PermissionRequest`, `Notification(permission_prompt)` → WaitingForUser; `idle_prompt` → Ready |
| Kullanım | Hook girdisinde token/maliyet yok. S kullanım göstermez |
| Kimlik doğrulama | Claude'un kendisinde; S dokunmaz, okumaz |
| Gizlilik | `prompt`, `tool_input`, `tool_response`, `last_assistant_message`, `message`, `transcript_path` **S yardımcısında atılır**, köprüye hiç gönderilmez |
| Uyumluluk | Hook alanları sürüme göre değişir; bilinmeyen olay/alan yok sayılır. Varsayılan komut zaman aşımı 600 sn; S 5 sn ve `async` kullanır |
| Kısıtlar | Hook'lar kullanıcının tam yetkisiyle çalışır; etkileşimli oturumda çalışma alanı güven onayından önce çalışmaz. Windows'ta komut Git Bash, yoksa PowerShell ile çalışır |

## 3. OpenAI Codex

Kaynak: <https://developers.openai.com/codex/hooks> (yönlendirme: `learn.chatgpt.com/docs/hooks`), <https://developers.openai.com/codex/config-advanced>, <https://developers.openai.com/codex/config-reference>.

| Konu | Bulgu |
|---|---|
| Kurulum tespiti | CLI: npm paketi içindeki `codex.exe` veya `~/.local/bin/codex.exe`. Masaüstü (Microsoft Store) uygulaması: `%LOCALAPPDATA%\Microsoft\WindowsApps\OpenAI.Codex_*` klasörünün varlığı. Sürüm okunmaz |
| CLI | `codex` (etkileşimli). S yalnız proje klasöründe argümansız başlatır; onay modu değiştirilmez |
| Hooks/olaylar | `SessionStart`, `SessionEnd`, `UserPromptSubmit`, `PreToolUse`, `PermissionRequest`, `PostToolUse`, `Stop`, `PreCompact`, `PostCompact`, `SubagentStart/Stop`, `Interrupt` |
| Yapılandırma | `~/.codex/hooks.json` (veya `config.toml` içinde `[hooks]`), Claude ile aynı yapı. Kullanıcı hook'ları `/hooks` ile **gözden geçirilip güvenilmeden çalışmaz** (hash'e bağlı) |
| Ortak girdi | `session_id`, `transcript_path`, `cwd`, `hook_event_name`, `model`; bazı olaylarda `turn_id`, `tool_name` |
| Eski `notify` | Yalnız `agent-turn-complete`; JSON **komut satırı argümanı** olarak gelir ve `input-messages`/`last-assistant-message` (içerik) taşır. S bu nedenle `notify` kullanmaz |
| Oturum kimliği | `session_id` |
| Kullanım/hesap | Abonelik ve kota sorgulanmaz, tahmin edilmez |
| Oturum dosyaları | `CODEX_HOME` altında transcript/geçmiş bulunur; S **okumaz, taramaz** |
| Kısıtlar | Store uygulamasının hook'ları çalıştırdığı bu makinede doğrulanmadı (MANUAL). Store uygulamasını başlatma bu fazda yok |

## 4. Google Antigravity

Kaynak: <https://antigravity.google/docs/hooks>.

| Konu | Bulgu |
|---|---|
| Kurulum tespiti | `%LOCALAPPDATA%\Programs\Antigravity\Antigravity.exe` |
| Hooks | Belgede App/CLI/IDE için `hooks.json` anlatılıyor. Topluluk raporu IDE'de çalışmadığını söylüyor; resmî doğrulama yok |
| S davranışı | Hook kurulmaz. Yalnız kurulum ve süreç tespiti: "Süreç tespit edildi" AI etkinliği değildir, Working gösterilmez |
| Kullanım/oturum | Resmî yerel API yok → Desteklenmiyor |

## 5. Gemini CLI

Kaynak: <https://geminicli.com/docs/hooks/>, <https://geminicli.com/docs/hooks/reference/>.

| Konu | Bulgu |
|---|---|
| Kurulum tespiti | `%APPDATA%\npm\gemini.cmd` (npm shim) |
| Hooks | `SessionStart`, `SessionEnd`, `BeforeAgent`, `AfterAgent`, `BeforeModel`, `AfterModel`, `BeforeTool`, `AfterTool`, `PreCompress`, `Notification`; `~/.gemini/settings.json` |
| S davranışı | Yalnız tespit. Bu makinede kurulu olmadığı için entegrasyon doğrulanamaz → olay entegrasyonu sonraki faza bırakıldı |

## 6. Ollama

Kaynak: <https://docs.ollama.com/api/introduction>, <https://docs.ollama.com/api-reference/get-version>, <https://docs.ollama.com/api/tags>, <https://docs.ollama.com/api/ps>.

| Konu | Bulgu |
|---|---|
| Kurulum tespiti | `%LOCALAPPDATA%\Programs\Ollama\ollama.exe` |
| API | `GET /api/version`, `GET /api/tags` (yerel modeller), `GET /api/ps` (bellekteki modeller), varsayılan `localhost:11434` |
| S davranışı | **Varsayılan kapalı.** Kullanıcı açarsa yalnız `127.0.0.1:11434` üzerinde bu üç sabit GET; 1,5 sn zaman aşımı; yanıt 256 KiB ile sınırlı. Model indirme, inference, `/api/generate`, `/api/pull` yok. Genel proxy yok |
| Kullanım | Bellekteki modellerin boyutu (`size`, `size_vram`) gerçek veridir; maliyet yoktur |

## 7. S olay köprüsü (özel sağlayıcı sözleşmesi)

- Taşıyıcı: Windows named pipe `\\.\pipe\s-ai-bridge-<kullanıcı-SID özeti>`. ACL yalnız geçerli kullanıcı. Uzak istemciler reddedilir (`PIPE_REJECT_REMOTE_CLIENTS`). İlk örnek bayrağı nedeniyle başka süreç adı önceden alırsa köprü kapalı kalır.
- İstemci: yalnız S'nin yardımcı programı `s-ai-hook.exe`. Sunucu bağlanan sürecin yolunu doğrular (S ile aynı klasördeki `s-ai-hook.exe`). Yardımcı da sunucu sürecinin aynı klasördeki `S.exe` olduğunu doğrular. Paylaşılan gizli anahtar yoktur: ne repoda ne komut satırında ne logda güvenlik materyali bulunur.
- Çerçeve: 2 bayt uzunluk + en çok 2 KiB JSON. Alanlar: `v`, `id` (128 bit rastgele), `ts`, `provider`, `event`, `session`, isteğe bağlı `cwd`, `tool`, `kind`. Bilinmeyen alan → ret.
- Kurallar: izinli olay listesi; tekrar eden `id` → ret; 5 dk'dan eski veya 1 dk'dan ileri `ts` → ret; global 40/sn, oturum başına 15/sn; bağlantı başına 2 sn zaman aşımı; kuyruk 256 (dolunca yeni olay düşer, sayılır).
- Olaylar **hiçbir eylem tetiklemez**: yalnız durum ve geçmiş günceller.
