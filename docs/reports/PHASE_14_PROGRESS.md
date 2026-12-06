# Phase 14 — Windows Control Engine — İlerleme notu

- **Dal:** `feature/phase-14-windows-control` (`main` = `d70eea3` üzerinden)
- **Durum:** Geliştirme sürüyor

## Phase 13 kapanışı
| Adım | Durum |
|---|---|
| Island düzeltmeleri (Asistan taslağı, kaydırma, sürükleme sırasında yeniden çizim, sorulan soru) | Tamam |
| AltGr'siz varsayılan kısayollar + bir kerelik taşıma | Tamam (qa-desktop-island 106/106, dört kısayol kayıtlı) |
| ADR-0023 kabul, rapor, QA maddeleri, CHANGELOG, README, ROADMAP | Tamam |
| Commit'ler `ff854de`, `d70eea3` → `main` (fast-forward, normal push) | Tamam |
| CI / CodeQL | `d70eea3`: CI ve "Push on main" yeşil; CodeQL açık uyarı 0 |
| `v0.9.0-beta.1` kaynak pre-release | Yayımlandı (etiket `d70eea3`, ikili dosya yok, eski etiketler değişmedi) |

## Mimari karar (ADR-0024 taslağı)
- **`crates/s-control` (katman 5):**
  - kontrol kimlikleri, yetenek kaydı (kullanılabilirlik, işlemler, durum, risk, onay, son doğrulama, desteklenmeme nedeni);
  - tipli `ControlAction` + Rust doğrulaması + **arka uç risk sınıflandırması**;
  - onay koordinatörü (tek kullanımlık, süreli, plana/parametreye/hedef parmak izine bağlı);
  - `ControlOs` adaptör trait'i: gerçek Windows uygulaması ve test modunda sentetik uygulama;
  - Windows adaptörleri: ekran/parlaklık, ağ/Wi-Fi/radyo, aygıtlar, güç, pano, ekran görüntüsü, Ayarlar URI allowlist'i, pencere eylemleri (`s-window` üzerinden).
- **Ses:** Phase 13 `s-desk` ses iş parçacığı genişletilir (uygulama oturumları, giriş aygıtı envanteri). Paralel ses motoru yok.
- **Kabuk:** `control_cmd.rs` (IPC, risk etiketleri), `ControlHost` (ses, medya, başlatıcı, çalışma alanı, izinli kökler), şema v11 (profiller, sınırlı işlem geçmişi), tercihler `app_meta`.
- **UI:** yeni Control Center ekranı (`#/control`); Island hızlı kartları ve canlı etkinlikleri; Home/Command/Dock/Atlas/Timeline bağlantıları.
- **Asistan:** tipli kontrol araçları + TR/EN niyet kaydı. **Otomasyon:** yeni tetikleyiciler ve eylemler (riskli olanlar her çalıştırmada onaylı).

## Durum (2026-12-06)
- **Tamam:**
  - `s-control`: model, eylemler + risk, motor (onay, eski hedef reddi, 15 sn ekran geri alma, güç geri sayımı / Windows zamanlayıcısı), kayıt, sentetik adaptör, dosya işlemleri (opak kimlik, izinli kök, üzerine yazmama), Akıllı Profiller.
  - Birim testleri 15/15; clippy temiz.
- **Gerçek okuma yoklaması (bu makine, salt okunur):**
  - ekran: 1 dahili, WMI parlaklık okunuyor;
  - ağ: Wi-Fi + radyolar kontrol edilebilir;
  - aygıtlar 37 ms;
  - güç planları 2;
  - pencereler.
- **Düzeltilen:**
  - WMI için `CoSetProxyBlanket` gerekiyordu.
  - Bluetooth AEP sorgusu 30 sn radyo taraması yapıyordu → PnP aygıt düğümleri (bağlantı durumu bilinmiyor olarak).
  - Klavye/fare arabirimleri uygulamalardan kısıtlı → aygıt sınıfı sorgusu.
- **`s-desk`:** uygulama ses oturumları (yeniden numaralandırma, eski kimlik reddi) + giriş aygıtı adları (yakalama akışı açılmaz).
- **Island:** yeni canlı etkinlik türleri (parlaklık, ekran görüntüsü, bekleyen güç, ağ, ekran geri alma) + `notify.control` ayarı.
- **IPC kabuğu:** `control_cmd.rs`, 28 komut, pencereye bağlı izinler; test modunda sentetik adaptör.
- **Arayüz:**
  - Control Center (12 görünüm, `#/control`);
  - Island hızlı kartları + satır içi onay;
  - Settings → S Island yeni kartlar ve `notify.control`.
- **Asistan:** 10 tipli araç (2 okuma + 8 onaylı, `s-control` planı / jetonu) ve TR/EN Yerel Zekâ niyetleri (prompt örneklerinin tamamı birim testli).
- **Otomasyon:** `desktopEvent` tetikleyicisi (şarj, pil, ses aygıtı, ekran düzeni) ve 4 eylem (ses, medya duraklat, parlaklık, kilitle — hepsi her çalıştırmada onaylı, ADR-0019).
- **Bağlantılar:**
  - Atlas (monitör, ses çıkışı, aygıt);
  - Timeline (isteğe bağlı `control.action`);
  - S Command (görünümler, Ayarlar sayfaları, ekran görüntüsü);
  - Home (ses çıkışı, güç planı, bekleyen işlem).
- **Testler:**
  - Rust birim: s-control 15, s-assistant 24, s-automation 19;
  - TS birim 41/41.
- **Tamamlandı:** qa-windows-control 99/99 (son kod), regresyonlar temiz, belgeler ve rapor → `PHASE_14_REPORT.md` (READY FOR REVIEW).

## Sıra
1. `WINDOWS_CONTROL_CAPABILITIES.md` (araştırma) — tamam
2. `s-control` çekirdeği: model, eylemler, risk, onay, sentetik adaptör, birim testleri
3. Windows adaptörleri (alan alan, erken derleme)
4. `s-desk` ses oturumları
5. IPC kabuğu + şema v11 + capability
6. Control Center UI
7. Island entegrasyonu
8. Asistan araçları ve niyetler
9. Otomasyon tetikleyici/eylemleri, profiller
10. Home / Command / Dock / Atlas / Timeline
11. qa-windows-control + hedefli regresyonlar, rapor
