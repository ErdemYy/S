# S Remote — Güvenlik Modeli (Phase 17, ADR-0027)

Genel kurallar `docs/SECURITY_MODEL.md` §29'a bağlanır. Bu belge uzak erişime özgü tehditleri ve önlemleri tanımlar.

## 1. Güven sınırları
- **Ağ güvenilmez.** VPN/tailnet içinde olmak kimlik doğrulama değildir; Tailscale kimlik başlıkları (`Tailscale-User-*`) **kullanılmaz**.
- **Mobil istemci güvenilmez.** Her istek arka uçta doğrulanır; istemcinin gönderdiği izin, risk, hedef veya onay bilgisine güvenilmez.
- **Masaüstü kullanıcısı tek yetki kaynağıdır.** Eşleştirme onayı, izin değişikliği ve yüksek riskli işlemler yalnız S masaüstü penceresinden (Tauri IPC, çağıran pencere denetimi).

## 2. Dinleyici
- Yalnız `127.0.0.1:<port>`; IPv6/LAN/`0.0.0.0` bağlaması kodda yoktur. UPnP, port yönlendirme, güvenlik duvarı kuralı, servis, başlangıç kaydı **oluşturulmaz**. Tailscale ayarlarına S dokunmaz; komut kullanıcıya gösterilir.
- Kapalıyken dinleyici ve iş parçacığı yok (qa-remote port taramasıyla doğrular). Kapatma tüm oturumları, akışları ve bekleyen onayları düşürür.
- Sınırlar: eşzamanlı bağlantı 32, cihaz başına akış 2, toplam akış 8; başlık 16 KiB, gövde 32 KiB; istek okuma zaman aşımı 10 sn; API yanıtı 20 sn; akış kalp atışı 20 sn, yavaş tüketicide bağlantı kapanır (tampon 256 olay).

## 3. Host / Origin / CSRF / DNS rebinding
- `Host` katı izin listesi: `127.0.0.1:<port>`, `localhost:<port>` ve kullanıcının girdiği tek özel ağ adı (ör. `pc.tailnet.ts.net`, isteğe bağlı `:443`). Diğer her `Host` → 421 (DNS rebinding).
- Kimlikli API: `X-S-Remote: 1` başlığı zorunlu (CORS ön kontrolü hiç onaylanmaz → çapraz site gönderilemez). `Origin` varsa izinli kökenlerden biri **ve** `Host` ile aynı ana makine olmalı. `Sec-Fetch-Site: cross-site` → 403.
- Yan etkili istekler `POST` + `Content-Type: application/json` + `Origin` zorunlu.
- CORS başlığı hiç gönderilmez (joker yok). `OPTIONS` → 405.

## 4. Eşleştirme
- Masaüstünde kullanıcı başlatır: 128 bit eşleştirme kimliği + 256 bit sır, **120 sn** geçerli, tek oturum, tek talep.
- QR: `https://<host>/#pair=<id>.<sır>` — sır URL **parçasında** (fragment): sunucuya, loglara ve `Referer`'a gitmez (`Referrer-Policy: no-referrer`). PWA parçayı okur okumaz `history.replaceState` ile siler. Tarayıcı geçmişinde kalsa bile tek kullanımlık ve kısa ömürlüdür; ayrıca masaüstü onayı gerekir.
- Talep: sır sabit zamanlı karşılaştırılır; eşleştirme başına 5 hatalı deneme → eşleştirme yakılır; küresel talep sınırı dakikada 20. Talep edilen eşleştirme tekrar kullanılamaz.
- Karşılaştırma kodu: sunucunun talep başına ürettiği 6 haneli kod hem telefonda hem masaüstünde görünür; kullanıcı eşleştiğini görüp onaylar (tek faktör değildir — sır + masaüstü onayı + kod).
- QR'da kalıcı parola veya uzun ömürlü jeton yoktur.

## 5. Kimlik, oturum, çerezler
- Onaydan sonra iki çerez: `__Host-s_dev` (cihaz kimlik bilgisi, 30 gün kayan) ve `__Host-s_sid` (oturum, 8 sa mutlak / 1 sa boşta). Hepsi `HttpOnly; Secure; SameSite=Strict; Path=/`. localStorage'a jeton yazılmaz.
- Sunucuda yalnız SHA-256 özetleri tutulur (`app_meta`); düz jeton kalıcı yere yazılmaz.
- Oturum bitince cihaz çerezi yeni oturum açar ve **döndürülür** (eski değer geçersiz). Döndürülmüş eski bir cihaz jetonunun yeniden kullanılması hırsızlık sayılır → cihaz iptal edilir, audit + Island bildirimi (replay / token theft).
- **Döndürme toleransı (Phase 20A):** döndürmeden sonraki 10 sn içinde eski kimlikle gelen istek hırsızlık sayılmaz (aynı anda giden istekler veya kaybolan yanıt). Yeni kimlik hiç kullanılmadıysa yanıt yeniden üretilir; kullanıldıysa 409 `sessionRefresh` döner ve istemci güncel çerezle aynı idempotency anahtarıyla yeniden dener. 10 sn'den sonra eski kimlik → cihaz iptali. Bedel: çalınmış bir çerez bu kısa pencerede hemen iptale yol açmaz.
- Canlı akışlar oturumla birlikte biter: boşta/mutlak süre, çıkış ve iptal akışı da kapatır.
- Session fixation: oturum kimliği yalnız sunucu üretir; eşleştirme/oturum yenilemede her zaman yeni değer.
- Cihaz iptali: kayıt, oturumlar, açık akışlar ve o cihazın bekleyen onayları aynı anda düşer.

## 6. Yetki modeli
- Kapsamlar: `systemRead`, `aiRead`, `projectRead`, `focusRead`, `notificationsRead`, `media`, `appLaunch`, `workspace`, `assistant`, `aiPlan`, `aiExecute`, `automation`, `focusControl`, `windowsControl`, `knowledge`, `power`.
- Yeni cihaz: yalnız `systemRead`, `aiRead`, `focusRead`, `notificationsRead`.
- `power` uzaktan **verilemez** (yerel onay gerekir); ağ bağlantısını kesebilecek işlemler (radyo kapatma, Wi-Fi ayrılma) uzak yüzeyde yoktur.
- Her uç noktanın kapsamı sunucudaki rota tablosundadır; her istekte kontrol edilir (IDOR: kimlikler yalnız mevcut motorların kendi kayıtlarında aranır; başka cihazın onay kimliği → 404).
- Uzak Asistan: konuşma cihaza bağlanır, araçlar cihaz kapsamına göre süzülür (s-assistant konuşma kapsamı); kapsam dışı araç çalışmaz, plan önerilmez.

## 7. Onaylar
| Sınıf | Örnek | Kural |
|---|---|---|
| Salt okunur | sistem, görevler, projeler | Kapsam |
| Düşük risk | medya, ses, Focus duraklat/devam | Kapsam + idempotency |
| Açık uzak onay | uygulama başlatma, çalışma alanı, AI görev yürütme, otomasyon çalıştırma, Asistan planları, harici LLM gönderimi | Plan → uzak onay kaydı → telefonda ikinci dokunuş |
| Yerel onay | güç, izin değişiklikleri, Knowledge kaynak yetkilendirme, ağ güvenliği, yüksek riskli denetim | Uzaktan reddedilir (`localRequired`) |

Uzak onay kaydı: tek kullanımlık, 120 sn, **cihaz kimliği + oturum kimliği + eylem + parametre özeti + gerçek hedef kimliği**ne bağlı. Yerel motor jetonu sunucuda kalır. Değişmiş parametre, başka cihaz/oturum, süresi dolmuş veya kullanılmış kayıt → reddedilir ve kayıt yakılır. Kayıt düşerse (çıkış, izin değişikliği, süre dolması, iptal) motorun kendi jetonu da iade edilip geçersiz olur. Ses ile onay yoktur.

## 8. Tekrar ve çoğaltma
- Yan etkili her istek `Idempotency-Key` (16–64 karakter) taşır; (cihaz, anahtar) için sonuç 10 dk saklanır, tekrar gönderim **yeniden yürütmez**, aynı sonucu döndürür. Anahtar, yol ve gövdenin özetine bağlıdır: aynı anahtarla farklı istek → 422 `idempotencyMismatch`. İstemci yan etkili isteği otomatik yeniden göndermez; sonuç bilinmiyorsa `Unknown` gösterir ve sunucuyu yeniden sorgular.

## 9. Yanıt güvenliği
- Başlıklar: CSP (`default-src 'self'; script-src 'self'; connect-src 'self'; frame-ancestors 'none'; object-src 'none'; base-uri 'none'; form-action 'none'`), `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, `Cross-Origin-Opener-Policy: same-origin`, `Cross-Origin-Resource-Policy: same-origin`, `Permissions-Policy` (kamera/konum kapalı; mikrofon yalnız kendi kökeni), API'de `Cache-Control: no-store`.
- Hatalar yalnız sabit kod + i18n anahtarı; yol, iç hata metni, yığın izi yok.
- Service worker yalnız statik kabuğu önbelleğe alır; `/api/` asla. Çevrimdışı veride "canlı" görünüm yok.

## 10. Audit ve gizlilik
- Uzak audit yalnız: cihaz kısa kimliği, eylem kategorisi, zaman, onay durumu, sonuç kategorisi. Yazılmaz: eşleştirme sırrı, jetonlar, istem metni, pano, ses, belge içeriği, tam yollar, IP adresi.
- Saklama: kullanıcı seçer (1/7/30/90 gün, en çok 1000 kayıt); temizlenebilir.
- Graphify: `remote.*` kalıcı kayıtları SQLite'tadır ve taranmaz; `.graphifyignore` değişikliği gerekmedi (yeni dosya türü yok).

## 11. Tehdit → önlem
| Tehdit | Önlem |
|---|---|
| Kimlik atlama | Kimliksiz yalnız statik kabuk, `hello`, eşleştirme talebi/durumu |
| Bozuk erişim denetimi / IDOR | Rota tablosu kapsamı, onay kaydı cihaza bağlı |
| CSRF / çapraz site WS | `X-S-Remote` + Origin + SameSite=Strict; WebSocket yok |
| XSS | CSP, React metin çıktısı, `innerHTML` yok |
| Origin sahteciliği / DNS rebinding | Host izin listesi + Origin=Host |
| Session fixation / replay / jeton hırsızlığı | Sunucu üretimli oturum, döndürme + yeniden kullanım tespiti |
| Eşleştirme kaba kuvvet | 256 bit sır, 5 deneme, küresel sınır, 120 sn |
| SSRF / yol geçişi / komut enjeksiyonu | Proxy/fetch/dosya API'si yok; statik dosyalar izin listesinden; serbest yol kabul edilmez |
| Sınırsız gövde / akış taşkını | Gövde/başlık sınırı, bağlantı ve akış sınırları, sınırlı tampon |
| Kötü niyetli istemci | Tipli girdi doğrulama (`deny_unknown_fields`), uzunluk sınırları |
| Eski onay | 120 sn, tek kullanım, hedef yeniden doğrulama motor tarafında |
| Cihaz taklidi | Çerez yalnız HttpOnly; özet saklama; iptal anında geçerli |
| Yetkisiz dosya erişimi | Dosya uç noktası yok; Knowledge yalnız kullanıcının uzaktan açtığı kaynaklar |
