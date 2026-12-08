# S Remote Command Center — Mimari (Phase 17)

Durum: Phase 17 (ADR-0027). Güvenlik kuralları: `docs/REMOTE_SECURITY_MODEL.md`. Kullanıcı kılavuzu: `docs/guides/IPHONE_REMOTE_SETUP_TR.md`.

## 1. Teknoloji değerlendirmesi (2026-12-07)

| Teknoloji | Windows | iPhone | Paketsiz uygulama | Güvenlik sınırı | Kurulum | Bağımlılık / lisans | Kaynak | Karar |
|---|---|---|---|---|---|---|---|---|
| **hyper 1.x sunucu** (doğrudan) | Evet | — | Evet | Yalnız `127.0.0.1` dinler; tüm kurallar S'de | Yok | Ağaçta zaten var (reqwest→tauri); yalnız `server`/`http1` özellikleri; MIT | Etkinken 1 iş parçacığı, kapalıyken 0 | **Seçildi** |
| Axum | Evet | — | Evet | hyper ile aynı | Yok | + tower, matchit, axum-core (MIT) | Biraz fazla | Gereksiz katman — seçilmedi |
| Rust içinde TLS (rustls + rcgen) | Evet | Kendi imzalı sertifika iPhone'da güvenilmez | Evet | iPhone'a **kök CA profili** kurdurmak gerekir; o CA'nın özel anahtarı PC'de durur ve telefonun tüm trafiğini taklit edebilir | Ağır, hataya açık | rustls + ring/aws-lc + rcgen | Orta | **Reddedildi** (güvenlik riski > fayda) |
| **Tailscale Serve** | Evet (kullanıcının Tailscale istemcisi) | Evet (Tailscale iOS) | Evet | Yalnız tailnet; geçerli `*.ts.net` sertifikası; hedef yalnız `http://127.0.0.1`; kimlik başlıklarını sahteciliğe karşı temizler | Kullanıcı bir kez `tailscale serve --bg --https=443 http://127.0.0.1:<port>` çalıştırır | S'ye bağımlılık eklemez | S tarafında 0 | **Önerilen uzak/yerel ağ yolu** |
| Tailscale Funnel | — | — | — | Genel internete açar | — | — | — | **Yasak** (kullanılmaz, önerilmez) |
| Düz WireGuard / başka özel VPN | Evet | Evet | Evet | VPN tek başına kimlik değildir | Kullanıcının TLS sonlandırıcısı gerekir | — | — | Desteklenir ama yalnız HTTPS ters vekil + izinli ana makine adıyla |
| WebSocket | Evet | Evet | Evet | Çapraz site WS ele geçirme riski; ayrı Origin kuralları | — | tungstenite eklenirdi | — | Seçilmedi |
| **fetch akışı (SSE biçimi)** | Evet | iOS Safari 14.5+ | Evet | Normal `fetch` → aynı CSRF başlığı ve çerez kuralları | — | Yok | Bağlantı başına küçük tampon | **Seçildi** (EventSource özel başlık gönderemez) |
| iOS/Android PWA | — | Ana ekrana ekleme (Safari) | — | Service worker yalnız statik kabuk | — | — | — | **Seçildi** |
| WebAuthn / passkey | — | RP kimliği alan adı ister (`*.ts.net` olur) | — | Güçlü; ancak doğrulayıcı kütüphane (webauthn-rs → OpenSSL) ağır | — | Ağır | — | **Ertelendi** (REM-05); cihaz çerezi + masaüstü onayı kullanılır |
| Web Push (iOS 16.4+) | — | Yalnız ana ekrana eklenmiş web uygulamasında, kullanıcı dokunuşuyla izin | — | Apple/Google push servisine veri gider | VAPID + harici servis | — | — | **Uygulanmadı** (REM-07); yalnız uygulama içi bildirim |
| Tarayıcı konuşma tanıma (`webkitSpeechRecognition`) | — | Kısmi; ana ekran uygulamasında tutarsız; ses Apple sunucusuna gidebilir | — | Bulut olabilir | — | Yok | — | **İsteğe bağlı, varsayılan kapalı**, açık gizlilik notuyla |

Kaynaklar: Tailscale Serve (tailscale.com/kb/1312/serve, CLI başvurusu), WebKit "Web Push for Web Apps on iOS and iPadOS", caniuse "Speech Recognition API", Apple geliştirici forumları. Belgelenmeyen davranışlar (Serve'ün `Host` başlığını koruyup korumadığı, akış yanıtları) S tarafında varsayıma dayanmayacak biçimde ele alındı: `Host` katı izin listesiyle, `Origin` ayrıca doğrulanır.

## 2. Seçilen mimari

```
iPhone (Safari / ana ekran PWA)
   │  HTTPS (geçerli *.ts.net sertifikası)            ← yalnız tailnet; Funnel yok
   ▼
Tailscale Serve (kullanıcının bilgisayarı, kullanıcı açar)
   │  http://127.0.0.1:<port>
   ▼
S.exe ── s-remote sunucusu (hyper, yalnız loopback, varsayılan kapalı)
   │   kimlik (çerez) → oturum → cihaz kapsamı → hız sınırı → idempotency → onay bağlama
   ▼
Remote Gateway (kabuk, `remote_gw.rs`) — tipli `Op` → mevcut motorlar
   System · Projects · Orchestrator · Assistant · Activity/Focus · Automation · Control · Workspaces · Knowledge · Desk
```

- **Bağlantı kipleri:** (1) *Bu bilgisayar* — `http://localhost:<port>` (geliştirme/test); (2) *Özel ağ (Tailscale Serve)* — aynı Wi-Fi'de de mobil internette de aynı yol; Tailscale aynı ağda doğrudan eşler arası bağlanır. Doğrudan LAN dinleyicisi **yoktur** (bilinçli: güvenilir HTTPS yalnız özel CA kurdurularak sağlanabilirdi).
- **Varsayılan kapalı.** Kapalıyken dinleyici, iş parçacığı, olay aboneliği yoktur. Açıkken tek bir `s-remote` iş parçacığı (tokio current-thread) çalışır; ağır motor çağrıları sınırlı engellenebilir havuzda (en çok 4) yürür.
- **`s-remote` crate'i (katman 5):** saf ve test edilebilir çekirdek — ayarlar, eşleştirme, cihaz kaydı, oturumlar, izin kaydı, onay koordinatörü, idempotency, hız/bağlantı sınırları, olay tamponu, uzak audit, HTTP yönlendirme ve doğrulama. Motorlara bağımlı değildir; kabuk `Gateway` trait'ini uygular (s-voice'taki `Host` kalıbı). Kalıcılık `app_meta` (`remote.settings`, `remote.state`, `remote.audit`) — şema değişmez.
- **Gateway:** Uzak istemci Tauri IPC'ye erişemez. Her uç nokta sabit bir `Op` değerine çözülür; Gateway yalnız bu `Op`'ları mevcut motor çağrılarına çevirir. Motorların kendi doğrulamaları ve onay jetonları aynen kullanılır; yerel jetonlar telefona hiç gönderilmez.
- **Statik PWA:** `remote.html` ve varlıkları S.exe'ye gömülü Vite çıktısından (Tauri varlık çözücüsü) servis edilir; izin listesi dışındaki dosyalar 404.
- **Olay akışı:** `GET /api/v1/events` — `fetch` ile okunan `text/event-stream`. Sistem ölçümleri yalnız en az bir akış `system` konusuna abone ve görünürken örnekleyiciden (`Client::Remote`) alınır; istemci gizlenince akışı kapatır, abonelik düşer.
- **Masaüstü:** Ayarlar › Uzak Erişim — aç/kapa, port, bağlantı kipi, adres, Tailscale Serve komutu (S çalıştırmaz), QR eşleştirme, cihazlar, izinler, oturumlar, audit, bildirim tercihleri, sorun giderme.

## 3. API yüzeyi (sürüm `v1`)

Kimliksiz: `GET /` ve statik kabuk, `GET /api/v1/hello` (yalnız `apiVersion`), `POST /api/v1/pair/claim` (eşleştirme sırrı gerekir), `GET /api/v1/pair/status` (talep çerezi gerekir).

Kimlikli (oturum çerezi + `X-S-Remote: 1`; yan etkili isteklerde ayrıca `Idempotency-Key`): `session`, `logout`, `home`, `system`, `projects`, `projects/{id}`, `ai/tasks`, `ai/tasks/{id}`, `ai/drafts`, `ai/tasks/{id}/plan`, `ai/tasks/{id}/cancel`, `approvals`, `approvals/{id}`, `assistant/send`, `assistant/conversations/{id}`, `focus`, `focus/{action}`, `media/{action}`, `volume`, `apps`, `apps/{id}/plan`, `workspaces`, `workspaces/{id}/plan`, `automations`, `automations/{id}/dry-run`, `automations/{id}/plan`, `knowledge/search`, `notifications`, `events`.

Her uç noktanın kapsamı ve risk sınıfı `crates/s-remote/src/api.rs` içindeki tek tabloda (`ROUTES`) tanımlıdır; istemcinin gönderdiği risk/izin bilgisine bakılmaz.
