# ADR-0017 — Phase 07: AI engine, onaylı hook kurulumu ve yalnız-kabul eden yerel olay köprüsü

**Durum:** Kabul edildi (kullanıcı onayı, 2026-12-03). Kapanışta kanal kimlik doğrulaması PID yeniden kullanımına karşı sıkılaştırıldı (SECURITY_MODEL §19).

## Bağlam
AI Center, kullanıcının bilgisayarındaki AI araçlarının (Claude Code, Codex, Antigravity, Gemini CLI, Ollama) durumunu gerçek veriyle göstermelidir. Riskler:
- özel protokolleri tersine mühendislikle çözmek
- oturum/transcript dosyalarını taramak
- istem ve kod içeriğini toplamak
- kullanıcının ayar dosyalarını bozmak
- ağdan erişilebilen bir dinleyici açmak
- yerel kanala başka bir sürecin sahte olay yazması
- iletişim için gizli anahtarın depo, CLI argümanı veya loga sızması
- süreç görmeyi "AI çalışıyor" diye sunmak

Araştırma `docs/AI_PROVIDER_CAPABILITIES.md` içindedir; yalnız resmî belgelere dayanır.

## Karar

### 1. Crate yapısı
- Yeni crate: `s-ai`, katman 4; bağımlılıkları core, persistence, security, `windows` ve tokio (`net`, `rt`, `time`, `io-util`, `sync`, `macros`).
- Aynı crate içinde ikinci bir ikili: `s-ai-hook.exe`.
- serde_json `preserve_order` açıktır; kullanıcının ayar dosyalarında anahtar sırası korunur.

### 2. Entegrasyon düzeyleri

| Araç | Entegrasyon | Gerekçe |
|---|---|---|
| Claude Code | Resmî hook'lar | Belgelenmiş |
| Codex | Resmî hook'lar | Belgelenmiş |
| Antigravity | Yalnız kurulum + süreç tespiti | Resmî hook'ları var ama belgelenmiş harici olay kanalı yok |
| Gemini CLI | Desteklenmiyor | Bu makinede kurulu değil, doğrulanamadı; sonraki faz |
| Ollama | Yalnız 127.0.0.1:11434 üzerinde GET `/api/version`, `/api/tags`, `/api/ps` | Kullanıcı "Bağlan" demeden hiç bağlanılmaz |

- Model indirme, inference ve ücretli API çağrısı yoktur.
- Süreç tespiti yalnız sayı/CPU/bellek gösterir ve "AI etkinliği kanıtı değildir" der.

### 3. Hook kurulumu
- **Önizleme:** iki adımlı akış: `ai_plan_hooks` önizleme → tek kullanımlık 120 sn jeton → `ai_execute_hooks`. Önizleme şunları gösterir:
  - dosya
  - olaylar
  - kullanıcının hook sayısı
  - eklenecek komut
- **Dosya değişikliği kontrolü:** plan, dosyanın FNV özetini tutar. Önizlemeden sonra dosya değiştiyse yürütme reddedilir.
- **Yazma:**
  - Yalnız S'nin işleyicisi (`s-ai-hook.exe`) eklenir veya kaldırılır.
  - Kullanıcının hook'ları ve diğer anahtarları aynen kalır.
  - Yazmadan önce yanına `.s-backup-<ms>` yedeği alınır.
  - Yazma geçici dosya + yeniden adlandırma ile yapılır; BOM yazılmaz.
  - Geçerli JSON olmayan dosyaya dokunulmaz.
- **Hedef dosyalar:** yalnız `~/.claude/settings.json` ve `~/.codex/hooks.json`. Proje veya yönetici ayar dosyaları değiştirilmez.
- **Codex:** yeni hook'ları kullanıcı Codex içinde `/hooks` ile güvenmeden çalıştırmaz; arayüz bunu söyler.

### 4. Yardımcı ikili
`s-ai-hook.exe <claude|codex>`:
- stdin'i en çok 1 MiB okur.
- Yalnız şu alanları çıkarır:
  - `hook_event_name`
  - `session_id`
  - `cwd`
  - `tool_name`; `[A-Za-z0-9_.:-]{1,64}` değilse "other" olur
  - `notification_type`
- İstem, yanıt, araç girdisi/çıktısı, mesaj ve transcript yolu çerçeveye hiç girmez.
- Her durumda çıkış kodu 0'dır ve çıktı vermez; AI aracını engellemez, karar vermez.

### 5. Köprü
- **Kanal:** kullanıcıya özel isimli kanal (named pipe). Ağ soketi yoktur.
- **Kanal ayarları:**
  - `first_pipe_instance`: ad başka süreçteyse kanal açılmaz.
  - `reject_remote_clients`.
  - DACL `D:P(A;;GA;;;<kullanıcı SID>)`.
  - Ad, SID özetinden türetilir. Test modunda ad test dizinine bağlı bir sonek alır.
- **Paylaşılan sır yoktur; kimlik süreç görüntüsüyle doğrulanır:**
  - Sunucu, istemci PID'inin görüntüsünün S.exe'nin yanındaki `s-ai-hook.exe` olduğunu doğrular.
  - Yardımcı, sunucu PID'inin görüntüsünün kendi yanındaki `S.exe` olduğunu doğrular.
  - Böylece depoya, CLI argümanına veya loga yazılacak bir güvenlik materyali yoktur.
- **Çerçeve:**
  - 2 bayt uzunluk + JSON, en çok 2048 bayt.
  - `deny_unknown_fields`.
  - Zaman penceresi −5 dk / +1 dk.
  - Kimlik tekrarı reddi (4096 kimlik).
  - Hız sınırı: genel 40/sn, oturum başına 15/sn.
  - Eşzamanlı en çok 8 bağlantı, 2 sn okuma süresi, 1 bayt ack.
- **Yalnız kabul:** köprü yalnız olay kabul eder. Komut, istem, onay veya yanıt göndermez.
- **Onay şartı:** kullanıcı o sağlayıcı için gözlemi açmadıysa olaylar reddedilir.

### 6. Durum modeli
- **Durumlar:** `detected`, `ready`, `working`, `waitingForUser`, `testing`, `completed`, `failed`, `disconnected`, `stale`, `unknown`.
- **Sunum kuralları:**
  - "Çalışıyor" yalnız istem veya araç olayıyla gelir.
  - 30 dk olaysız açık oturum "bayat" gösterilir.
  - "Test" yalnız kullanıcının işaretidir.
  - Departman yalnız kullanıcının seçimidir; atanmayan oturum toplantı odasında durur.
  - Oturum S bağlanmadan önce başladıysa başlangıç `null` kalır.
- **Proje eşleşmesi:** `cwd`, kayıtlı proje köklerine yol önekiyle eşlenir. `cwd` saklanmaz; yalnız proje kimliği saklanır.

### 7. Saklama (migration v6)
- Tablolar: `ai_provider_prefs`, `ai_sessions` (en çok 500), `ai_events` (en çok 5000, `kind ≤ 40`, `detail ≤ 64`), `ai_settings`.
- Varsayılan saklama 14 gün, en çok 90 gün.
- Kullanıcı sağlayıcı başına veya tümünü temizleyebilir.
- Audit kaydı yalnız tür, sağlayıcı ve sayı içerir.

### 8. IPC
12 komut:
- READ_ONLY: overview, refresh, events, plan, discard.
- LOW_RISK: observe, connect, department, testing, retention, clear.
- CONFIRMATION_REQUIRED: `ai_execute_hooks`.

Ayrıntı `IPC_CONTRACTS.md` §14'tedir. `system_subscribe` yeni `Ai` istemcisini alır; AI Center açıkken süreç örneklemesi için kullanılır.

## Sonuçlar
- Gerçek Claude ve Codex hook'larının gerçek araçla uçtan uca çalışması kullanıcı ortamında **MANUAL** doğrulanır. QA gerçek yardımcı + gerçek köprü + sentetik stdin kullanır; kullanım limiti tüketilmez. Codex masaüstü (Store) uygulamasının hook'ları çalıştırıp çalıştırmadığı doğrulanmadı.
- Görüntü yolu doğrulaması, S klasörüne yazabilen bir sürecin sahte yardımcı koymasını engellemez. Bu, kullanıcının kendi dosyalarını değiştirebilen yerel kod saldırgan kabul edildiğinde zaten sınır dışıdır (SECURITY_MODEL §19).
- Antigravity, Gemini ve kullanım/kota verisi bu fazda yoktur; arayüz "desteklenmiyor" veya "veri yok" der, tahmin göstermez.
