# Phase 17 — Remote Command Center — Rapor

- **Durum:** **VERIFIED IN ISOLATION / NOT CLOSED.** Güvenlik doğrulaması izole ortamda geçti. Kapanış için gerçek telefon (REM-06), kalan regresyonlar (REM-07…09) ve kullanıcı kararı gerekir.
- **ADR-0027:** önerildi. Commit, push, etiket ve `v0.9.0-beta.5` yok.
- **Tarih:** 2026-12-07 · Güvenlik: `docs/REMOTE_SECURITY_MODEL.md` · Kurulum: `docs/guides/IPHONE_REMOTE_SETUP_TR.md`

## 1. Ne var?
- `crates/s-remote`: yalnız `127.0.0.1` dinleyen sunucu; eşleştirme, oturum, kapsam, onay, idempotency, canlı akış, denetim kaydı.
- Telefon uygulaması (`remote.html`): Home, Sistem, AI görevleri, Onaylar, Asistan, Kontroller, Focus, Projeler, Otomasyonlar, Bilgi, Bildirimler, Ayarlar.
- Dış bağlantı S'de değildir: kullanıcı kendi Tailscale Serve ayarını kurar. S, Tailscale'e dokunmaz.

## 2. Kilit kararı (Phase 20A)
**Güncel durum (2026-12-08, Phase 21 başlangıcı): dinleyici ürün sürümünde kilitlidir (fail-closed).** Phase 20A'da kaldırılan kilit kullanıcı kararıyla geri alındı. Ayar ekranı, saklanan kayıt, ortam değişkeni veya IPC komutu normal çalıştırmada dinleyiciyi açamaz; eşleştirme reddedilir. Kilidi yalnız yalıtılmış test veri dizini **ve** `S_TEST_REMOTE_UNLOCK=1` birlikte kaldırır (`remote_cmd::may_unlock`). Nihai doğrulama Phase 33'tedir.

> 125/125 sonucu kilit **kaldırılmadan önceki** sürümde, test anahtarıyla alındı. Son sürümde yeniden koşu REM-09'da açıktır.

## 3. Doğrulama
| Ne | Sonuç |
|---|---|
| `qa-remote.mjs` — gerçek S.exe, izole veri | **125/125** |
| `s-remote` birim testleri | 34/34 |
| Telefon ekranları — Edge emülasyonu + yerel TLS vekili, 5 ekran boyutu | Geçti (yukarıdaki sayıya dahil) |
| Gerçek iPhone / Android, gerçek Tailscale | **NOT_RUN** (REM-06) |

Sentetik olanlar: telefon emülasyondur, HTTPS yerel vekildir, AI görevi test sağlayıcısıyla çalışır. Ses, medya ve uygulama başlatma test modunda benzetimdir; bilgisayarda hiçbir şey değişmez.

Kapsanan güvenlik konuları: kapalıyken dinleyici yok, yalnız loopback, Host/Origin/CSRF, kimlik ve yetki, tek kullanımlık ve süreli eşleştirme, hız sınırı, çerez nitelikleri, oturum süresi, cihaz iptali, açık akışların kesilmesi, tekrar oynatma, idempotency, onay bağlama, Bilgi kaynağı sınırları, önbellek ve kayıt gizliliği.

## 4. Doğrulamada bulunan hatalar
14 kayıt: `20A-01…14` (`docs/QA_OPEN_ITEMS.md`). En önemlileri:
- **20A-01 (yüksek):** masaüstünden bir telefonun erişimi kaldırılamıyordu.
- **20A-03:** canlı akış oturumdan uzun yaşayabiliyordu.
- **20A-06:** idempotency anahtarı isteğe bağlı değildi.
- **20A-13:** web uygulaması bildirimi sunulmuyordu; çevrimdışı açılış çalışmıyordu.

## 5. Açık
- REM-06 gerçek telefon (donanım) · REM-07 Assistant/Island/native regresyonları · REM-08 son fmt/clippy/test · REM-09 son sürümde yeniden koşu · REM-12 GitHub kapanışı (kullanıcı onayı).
- Bilinçli sınırlar: Web Push yok; güç işlemleri telefondan yapılamaz; döndürme sonrası 10 sn tolerans (güvenlik modeli §5).
