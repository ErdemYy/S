# Phase 07 — AI Center & Intelligence Office · Rapor

**Durum:** **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-12-03). ADR-0017 **kabul edildi**. Kapanışta kanal kimlik doğrulaması PID yeniden kullanımına karşı sıkılaştırıldı (SECURITY_MODEL §19, AI-12). AI Center 234 MB optimizasyon adayı (AI-11). AI-01…12 açık; gerçek Claude/Codex/Ollama doğrulanmış sayılmaz. Kapanış ve `v0.4.0-alpha.1` kanıtı: `PHASE_08_REPORT.md` §1.

## 1. Phase 06 kapanışı ve `v0.3.0-alpha.1`
- **Kabul ve belgeler:**
  - Phase 06 ve ADR-0016 kabul edildi; temizlik preview-only kalır.
  - STO-01…09 açık kalır. STO-09, `fsx.rs` Graphify kaydının gerekçesidir.
- **Veritabanı (salt okunur doğrulama):**
  - Gerçek v5 DB: `integrity_check = ok`; satır sayıları `s.v2.bak` ile tutarlı; SHA değişmedi.
  - `s.v2.bak` silinmedi, geri yüklenmedi.
  - Olay notunda neden "muhtemel" olarak yazıldı, kesinleşmiş gibi sunulmadı.
- **Ortak QA koruması** (`tests/native.mjs`): test dışı bir S çalışıyorsa her native suite exit 2 ile durur; kullanıcının S'si kapatılmaz.
- **Commit'ler (`main`):**
  - `22c26e2` — *S: Phase 06 Storage Intelligence Engine — accepted and closed*
  - `d887751` — *S: v0.3.0-alpha.1 — Storage Intelligence*
  - `70b730e` — yanked `pin-project-lite` 0.2.18 → 0.2.19; cargo-deny CI'yı bu düzeltti.
- **CI ve yayın:**
  - CI 46932819066 ✅, CodeQL 46932840670 ✅, açık uyarı 0.
  - Etiket `v0.3.0-alpha.1` → `70b730e`.
  - Release pre-release, yalnız kaynak, **0 ek dosya**. Önceki etiket ve release'lere dokunulmadı.

## 2. Sağlayıcı durumu (bu makinede)

| Sağlayıcı | Sonuç | Ayrıntı |
|---|---|---|
| Claude Code | **Gerçekten çalışır (yerel QA)** — gerçek araçla MANUAL (AI-01) | Resmî hook'lar; önizleme → jeton → kurulum/kaldırma; gerçek yardımcı + gerçek köprü ile uçtan uca doğrulandı (sentetik stdin) |
| Codex | **Kullanıcı kurulumu gerekli** + doğrulanmadı (AI-02) | Aynı köprü çalışıyor. Ancak bu makinede yalnız Store uygulaması var, CLI yok. Codex hook'ları `/hooks` güveni ister; uygulamanın hook'ları çalıştırıp çalıştırmadığı doğrulanmadı. |
| Antigravity | **Yalnız süreç** | Kurulum + süreç sayısı/CPU/bellek; olay entegrasyonu yok; "AI etkinliği kanıtı değildir" |
| Gemini CLI | **Desteklenmiyor** (sonraki faz) | Kurulu değil, doğrulanamadı |
| Ollama | **Yalnız fixture** (kullanıcı bağlarsa loopback) | Kurulu değil. Birim testleri sentetik dinleyiciyle; "Bağlan" olmadan hiç bağlanılmaz; model indirme yok, inference yok |

Kullanım/kota verisi hiçbir sağlayıcıda yok; tahmin gösterilmez (AI-07).

## 3. Yapılanlar
- **`s-ai` crate** (katman 4): tespit, hook planı/yazımı, `s-ai-hook.exe`, köprü, durum modeli, cwd → proje eşleşmesi, Ollama.
  - Yardımcı yalnız olay türü, oturum kimliği, araç adı ve cwd çıkarır. İstem, yanıt, araç girdisi, mesaj ve transcript hiç gönderilmez. Her durumda exit 0 ve sessizdir.
  - Köprü:
    - Kullanıcıya özel named pipe; ağ yok.
    - `first_pipe_instance` + `reject_remote_clients` + kullanıcı SID DACL.
    - **Sır yok**: iki yönlü süreç görüntüsü doğrulaması.
    - Çerçeve sınırları, tekrar/hız sınırı.
    - Yalnız olay kabul eder; onaysız sağlayıcı reddedilir.
- **Migration v6:** `ai_provider_prefs`, `ai_sessions`, `ai_events`, `ai_settings`. Saklama 14 gün varsayılan (≤ 90); temizleme ve audit var.
- **12 IPC komutu** (IPC_CONTRACTS §14). `system_subscribe` istemcisi `ai`.
- **React AI Center** (ADR-0012), onaylı `.aic` düzeni korunarak:
  - Ofis: 8 departman + toplantı odası lobisi, 3B/2B, yerinde durum güncellemesi. Yalnız `working` animasyonludur; reduced motion'da animasyon yok.
  - Oturumlar, etkinlik (sayfalı), sağlayıcılar (hook önizleme diyaloğu, gözlem duraklatma, Ollama bağlantısı, projede başlatma = `projects_open`).
  - Gizlilik ve izin merkezi.
  - Departman ve "test" işareti yalnız kullanıcı seçimidir.
- **Entegrasyonlar:**
  - Home: AI satırı.
  - S Command: 5 gezinme + "onay bekleyen"; hiçbir eylem AI'ya bir şey göndermez.
  - Atlas Canlı: yalnız hook ile eşleşmiş oturum → proje.
  - Project Details: oturumlar.
  - Timeline: ayrı AI bloğu.
  - Island: uygulama içi kapsül; native ada Phase 13.
- **Tarayıcı prototipi** demo ofisini korur (`buildDemoOffice`).

## 4. Doğrulama (son kod)

| Kontrol | Sonuç |
|---|---|
| `cargo fmt --check`, `clippy -D warnings` | ✅ |
| `cargo test --workspace` | ✅ 198 geçti / 0 hata (3 ignored) |
| `cargo deny check`, `pnpm audit --prod` | ✅ / ✅ 0 açık |
| tsc, `pnpm build`, `pnpm test:unit` | ✅ / ✅ / 17/17 |
| `check-version` | ✅ 0.3.0-alpha.1 tutarlı |
| **qa-ai** (yeni) | **77/77** |
| qa-native | 107/107 (+3 manual) |
| qa-security | 31/31 |
| qa-system | 80/80 |

- **qa-ai kapsamı:**
  - Onaysız olay reddi.
  - Önizleme hiçbir şey yazmaz.
  - Sahte/iptal edilmiş/yeniden kullanılmış jeton reddi; önizlemeden sonra değişen dosyada ret.
  - Kullanıcı hook'u ve ayarlarının korunması; BOM yok; yedek.
  - Durum geçişleri; cwd → proje eşleşmesi; ortadan başlayan oturumda başlangıç `null`.
  - IPC ve DB'de istem, araç girdisi, mesaj, transcript ve cwd yok.
  - Bozuk/büyük/düşmanca girdi.
  - Klasör dışı yardımcı kopyası ve yabancı süreç (node) kanala yazamaz.
  - 15 geçersiz IPC çağrısı reddedilir.
  - UI ve entegrasyonlar.
  - Kaldırma ve temizleme.
  - Kullanıcının üretim S klasörü ve **gerçek** `~/.claude/settings.json` / `~/.codex/hooks.json` dosyaları değişmedi (SHA-256).
- **Regresyon notları:**
  - qa-native/qa-security/qa-system, `ai-live` içindeki son saf ön yüz yeniden düzenlemesinden (`shared.tsx`, döngü kırma) **önceki** derlemede koşuldu. qa-ai ve unit testler son derlemede koşuldu.
  - Güncellenen beklentiler:
    - qa-native: şema v6 + 4 `ai_*` tablosu.
    - qa-security: native `#/ai` artık demo seçicisi olmayan canlı ekran. Phase 06'daki `#/storage` ile aynı; düşmanca dizgeler qa-ai'de test ediliyor.
  - Assertion zayıflatılmadı.

## 5. Performans (ölçüldü)
- Olay gecikmesi (yardımcı başlatma → overview): medyan ~31 ms, en çok 33 ms.
- Ofis boşta (çalışan oturum yok, 10 sn): CPU %0.03 (süreç ağacı, tüm çekirdekler); özel çalışma kümesi 234 MB (ağaç, WebView2 dahil).
- Çalışan oturum yokken render döngüsü kapalı; gerçek `working` olayı animasyonu açar.
- 3B sahne 2B'ye geçince serbest bırakılır.

## 6. Bağımlılık ve Graphify
- **Bağımlılıklar:** yeni harici crate yok. Mevcut `tokio` (`net`, `time`, `io-util`, `macros`), `windows` (`Win32_Security_Authorization`) ve `serde_json` (`preserve_order`) özellikleri eklendi. MIT/Apache, bakımda. `THIRD_PARTY_NOTICES.md` yeniden üretildi (269 crate, 5 npm); deny ✅.
- **Graphify:** yalnız `graphify update .` (AST); **token maliyeti 0**, semantik çıkarım çalıştırılmadı.
  - `AiCenter ↔ Views` döngüsü gerçekti; `shared.tsx` ile giderildi.
  - Kalan `s-ai` `engine.rs ↔ lib.rs` kayıtları `crate::` çözümleme yanlış pozitifidir (AI-10, STO-09 ile aynı tür).

## 7. Açık maddeler
AI-01…AI-10 (`docs/QA_OPEN_ITEMS.md`). Öne çıkanlar:
- Gerçek Claude oturumu (AI-01) ve Codex Store uygulaması (AI-02) MANUAL.
- Açık tema / EN görsel kontrol MANUAL (AI-08).
- Ollama gerçek sunucu NOT_RUN (AI-05).
- Gerçek Claude/Codex hiç çalıştırılmadı: kullanım limiti tüketilmedi, ücretli API çağrısı yok.

## 8. Kural uyumu
- Tersine mühendislik, tarayıcı otomasyonu, özel endpoint, Codex oturum dosyası taraması ve `--dangerously-skip-permissions` yok.
- Model indirme ve inference yok.
- Dış ağda dinleyen servis yok; güvenlik materyali yok.
- CSP ve capability'ler gevşetilmedi (yalnız 12 `allow-ai-*`).
- Windows güvenlik ayarlarına dokunulmadı.

**S — PHASE 07 AI CENTER READY FOR REVIEW**
