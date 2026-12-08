# ADR-0027 — Phase 17 Remote Command Center (`s-remote`)

- **Durum:** Önerildi (Phase 17 kabulünde karara bağlanır)
- **Tarih:** 2026-12-07
- **İlgili:** ADR-0003 (ön yüz güvenilmez), ADR-0005 (gizli bilgi), ADR-0006 (iki adımlı işlemler), ADR-0007 (uydurma veri yok), ADR-0021 (Assistant onayları), ADR-0023 (Island), ADR-0024 (Windows Control), ADR-0025 (Orchestration), ADR-0026 (Voice)
- **Belgeler:** `docs/REMOTE_ARCHITECTURE.md`, `docs/REMOTE_SECURITY_MODEL.md`

## Bağlam
Kullanıcı S'yi telefonundan güvenle izlemek ve sınırlı biçimde yönetmek istiyor. S paketlenmemiş, imzasız bir masaüstü uygulamasıdır; yönetici yetkisi yoktur (`asInvoker`). iPhone yalnız güvenilir HTTPS üzerinden PWA, Secure çerez, mikrofon ve service worker sunar. Kendi imzalı sertifika iPhone'da ancak kök CA profili kurularak güvenilir olur.

## Karar
1. **Yeni crate `s-remote` (katman 5)**: yalnız `s-core` ve `s-security`'ye bağlı saf çekirdek + hyper 1.x HTTP/1.1 sunucusu. Motorlara erişim kabuğun `Gateway` trait'i üzerinden tipli `Op` değerleriyle. Kalıcılık `app_meta` üzerinden `Host` arayüzüyle; şema değişmez.
2. **Dinleyici yalnız `127.0.0.1`**, varsayılan kapalı. Uzak/yerel ağ erişimi kullanıcının kendi kurduğu **Tailscale Serve** (tailnet-only, geçerli `*.ts.net` sertifikası) veya eşdeğer bir HTTPS ters vekil üzerinden. S; Tailscale'i kurmaz, yapılandırmaz, Funnel'ı asla önermez. Doğrudan LAN dinleyicisi ve S içinde TLS yok (kök CA riski).
3. **Kimlik:** QR (URL parçası) ile tek kullanımlık eşleştirme + masaüstü onayı + karşılaştırma kodu → `HttpOnly; Secure; SameSite=Strict` `__Host-` çerezleri; sunucuda yalnız özetler; cihaz kimlik bilgisi döndürme ve yeniden kullanım tespiti. Passkey ertelendi.
4. **Yetki:** cihaz başına kapsam kümesi; varsayılan düşük riskli salt okunur; güç uzaktan verilemez. Rota tablosu tek kaynak.
5. **Onay:** mevcut motor onayları yeniden kullanılır; uzak onay kaydı yerel jetonu sunucuda tutar ve cihaz + oturum + eylem + parametre + hedefe bağlıdır.
6. **Olaylar:** `fetch` akışı (SSE biçimi); WebSocket yok. Sistem verisi mevcut örnekleyiciden (`Client::Remote`), yalnız izleyen akış varken.
7. **Mobil istemci:** aynı Vite projesinde ayrı `remote.html` girişi (React + S token'ları), S.exe'ye gömülü varlıklardan servis edilir. Service worker yalnız statik kabuk.
8. **Ses:** telefonun ses kaydı masaüstüne gönderilmez; isteğe bağlı tarayıcı konuşma tanıma (varsayılan kapalı, bulut olabileceği açıkça yazılı) veya klavye dikte; transkript her zaman düzenlenebilir önizleme, otomatik gönderim yok; masaüstü mikrofonu uzaktan açılamaz.
9. **Bildirim:** yalnız uygulama içi (açıkken akış). Web Push uygulanmadı.

## Sonuçlar
- Yeni bağımlılıklar: `hyper` (server, http1), `hyper-util` (tokio), `http-body-util`, `tokio` (rt, net, time, sync) — ağaçta zaten var; `sha2` (ağaçta var); `qrcode` (QR SVG, MIT/Apache-2.0).
- Gerçek iPhone, gerçek Tailscale Serve ve gerçek mobil ağ doğrulaması MANUAL (REM-xx).
- Otomatik testler gerçek mobil cihazı, VPN'i veya kullanıcı hesabını değiştirmez; masaüstü Edge headless + Node istemcisiyle sentetik doğrulama yapılır.
