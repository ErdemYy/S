# Phase 08 — Knowledge Engine & Local Knowledge Graph · Rapor

**Durum:** ACCEPTED / CLOSED (kullanıcı onayı, 2026-12-03). ADR-0018 kabul edildi. Kapanış: `main` + `v0.5.0-alpha.1` (bkz. §11).

## 1. Phase 07 kapanışı ve `v0.4.0-alpha.1`
- Phase 07 ve ADR-0017 kabul edildi. AI-01…12 açık; Claude, Codex ve Ollama doğrulanmış sayılmadı. AI Center 234 MB optimizasyon adayı (AI-11).
- Kanal güvenlik incelemesi: PID yeniden kullanımı kapatıldı (SECURITY_MODEL §19, AI-12).
- **Commit'ler (`main`):**
  - `35b352c` — s-ai testi, CI'daki 8.3 kısa TEMP yoluna uyarlandı
  - `971fa9b` — test assertion mesajları kontrol edilen veriyi basmıyor (CodeQL #61)
  - `9d20eef` — qa-ai değerlendirilen koda gömülü değerler kaçışlanıyor (CodeQL #58–60)
- **CI:** 47089201714 ✅, CodeQL 47089201568 ✅, açık uyarı **0**.
- **Yayın:** etiket `v0.4.0-alpha.1` → `9d20eef`. Pre-release, yalnız kaynak, **0 ek dosya** (imzasız EXE yok). https://github.com/ErdemYy/S/releases/tag/v0.4.0-alpha.1

## 2. Yapılanlar
- **`s-knowledge`** (katman 4) ve **`s-knowledge-parse`** (+ `s-knowledge-parse.exe`), ADR-0018.
  - **İzin:** seçici veya kayıtlı proje → yalnız meta veri önizlemesi → 5 dk tek kullanımlık jeton → kaynak. Proje kaydı içerik izni değildir (varsayılan README + belge klasörleri). Sürücü kökü, profil kökü, Windows, Program Files, ProgramData, AppData yasak; Documents/Desktop/Downloads yalnız açık seçim + uyarı.
  - **Okuma:** reparse/junction/symlink izlenmez, bulut yer tutucusu indirilmez, son yol tutamaçtan doğrulanır. Kod, bağımlılık, `.git`, derleme çıktısı okunmaz. Sırlar ad **ve** içerikle dışlanır.
  - **Yalıtılmış ayrıştırıcı:** Job Object (512 MB, tek süreç), 20 sn, çıktı ≤ 8 MB. ZIP/oran/boyut sınırları. Makro, dış ilişki, gömülü nesne, PDF JS çalıştırılmaz/izlenmez.
  - **İndeks:** migration v7 (6 `knowledge_*` tablo, kullanıcı verisi) + ayrı türetilmiş `knowledge-index.db` (FTS5 içeriksiz, Türkçe katlama, WAL, `synchronous=NORMAL`, `secure_delete`). Artımlı, iptal edilebilir, 2 işçi, metin bütçesi atomik.
  - Notlar (güvenli Markdown, etiket, favori, `[[wiki]]`, bağlantılar), Project Knowledge, ≤ 600 düğümlü grafik (yalnız belirtilmiş ilişkiler), Assistant için yerel geri getirme.
- **30 IPC komutu** (IPC_CONTRACTS §15); her biri risk etiketli, Rust'ta doğrulanır, negatif testli. `s-security::launch::open_document` (yalnız Document ID + uzantı listesi).
- **React Knowledge ekranı** (onaylı `.know` düzeni, ADR-0012): genel bakış, arama (kesitler metin + nötr vurgu), belgeler + ayrıntı sayfası, grafik, notlar, kaynaklar ve izinler. Tarayıcı prototipi demo evreni korur.
- **Entegrasyonlar:** Home bilgi satırı; Project Details "Bilgi" bölümü (izin önizlemesi dahil); S Command (3 gezinme + yerel arama sonuçları); Atlas (izin verilmiş kaynak → proje, belge sayısı); Ayarlar izin merkezi (kaynaklar + indeks boyutu); Asistan (yerel pasajlar, LLM yok).

## 3. QA sırasında bulunan ve düzeltilen hatalar
- Markdown: `-` listesinin hemen ardından gelen `1.` listesi birleşiyordu.
- ATTACH edilen indeks `synchronous` ayarını devralmıyordu (belge başına fsync); NORMAL yapıldı.
- Hassas/desteklenmeyen belgeler her indekslemede yeniden yazılıyordu; artık yalnız değişince.
- Grafik: yıldız biçimli veride (1 kaynak + 599 belge) tüm düğümler tek noktaya çöküyordu; derece paylaşımlı yay + adım sınırı ile düzeltildi.
- Sürücü/paylaşım kökü yasak değildi; yasaklandı (birim testli).
- Genel bakış yalnız hataları "okunamayan" sayıyordu; artık "indekslenmeyen" (+ hata sayısı).
- Arama vurgusu Signal Orange kullanıyordu; nötr vurguya alındı.

## 4. Doğrulama

| Kontrol | Sonuç |
|---|---|
| `cargo fmt --check`, `clippy -D warnings` | ✅ |
| `cargo test --workspace` | ✅ 225 geçti / 0 hata (4 ignored) |
| `cargo deny check`, `pnpm audit --prod` | ✅ / ✅ 0 açık |
| tsc, `pnpm build`, `pnpm test:unit` | ✅ / ✅ / 21/21 (+4 güvenli Markdown) |
| `check-version` | ✅ 0.4.0-alpha.1 tutarlı |
| **qa-knowledge** (yeni, son kod) | **92/92** |
| qa-native / qa-security / qa-projects | 107/107 (+3 manual) / 31/31 / 65/65 |
| qa-storage / qa-ai / qa-workspaces / qa-system | 69/69 / 77/77 / 68/68 / 80/80 |

- **qa-knowledge kapsamı:** başlangıçta indeksleme yok; 16 geçersiz IPC çağrısı reddi; kayıtlı proje içerik izni değil; sahte/yeniden kullanılmış jeton reddi; altı biçim; bozuk/bomba/şifreli; Türkçe katlama; FTS sözdizimi metin sayılır; ad + içerik tabanlı sır dışlama (DB/WAL dosyalarında da yok); kod/bağımlılık/`.git`/junction dışı; DOCX dış ilişki/makro; düşmanca dosya adı/başlık/kesit/not (XSS yok, tehlikeli bağlantı yok); `[[wiki]]`; notlar; artımlı yeniden indeksleme; tek dosya; altı görünüm; Home; kaldırmada metnin DB/WAL'den silinmesi; iptal; temizleme; fikstürler ve kullanıcının üretim S klasörü değişmedi (SHA-256).
- **Regresyon notları:**
  - Etkilenen kapsam genişletildi: IPC kabuğu, persistence (v7), s-security, ortak seçici ve 6 ekran değişti.
  - Güncellenen beklentiler: qa-native şema v7 + 6 `knowledge_*` tablosu; qa-ai şema v7; qa-security native `#/knowledge` artık demo seçicisi olmayan canlı ekran (düşmanca dizgeler qa-knowledge'da). Assertion zayıflatılmadı.
  - qa-storage iki koşuda boşta CPU %4,1/%4,3 ile 68/69 verdi. Aynı akışta süreç bazlı ölçüm %0,07 gösterdi (S ve WebView2 süreçleri ~0); değiştirilmemiş suite yeniden 69/69 (%0,46). Dış sistem yükü olarak değerlendirildi. qa-ai'nin ilk koşusunda boşta CPU %1,37 ölçüldü; yeniden koşuda %0,59.
  - Regresyon suite'leri, yalnız bilgi kurallarını etkileyen son sürücü kökü düzeltmesinden **önceki** derlemede koşuldu. qa-knowledge, unit, tsc ve `s-knowledge` testleri son kodda koşuldu.

## 5. Performans (ölçüldü, sentetik)
- **2000 Markdown:** 3,7–7,4 sn (272–535 belge/sn, 4 koşu). Süreç ağacı RAM'i boşta 111 MB, indekslemede tepe 117 MB; CPU yalnız %1,6–2,2 (16 işlemci). Darboğaz işlemci değil, G/Ç/bekleme; optimizasyon adayı (KN-10).
- **14 dosyalık karışık fikstür** (24 MB zip bombası dahil): 221–347 ms.
- **Değişmeyen yeniden indeksleme:** 0 belge yeniden okundu (127 ms). Değişen dosyada yalnız o belge yeniden okundu.
- **Arama:** p50 3,1 ms, p95 4,3 ms (motor süresi, 2004 belge).
- **İptal:** 113 ms.
- **İndeks boyutu:** 1,8 MB metin için 3,2 MB.
- **Grafik:** 600 düğüm IPC 40 ms; ekran çizimi 345 ms (yerleşim 88–165 ms).
- Boşta yoklama yok; durum yalnız iş sürerken 700 ms'de bir sorgulanır.

## 6. Bağımlılıklar ve Graphify
- **Yeni doğrudan bağımlılık:** `pdf-extract` 0.12.1 (MIT, bakımda), yalnız yardımcıda.
  - Getirdikleri: `lopdf` 0.42 (MIT) ve yazı tipi/CMap/şifre çözme crate'leri (`aes`, `cbc`, `md-5`, `sha2`, `rand` vb.; MIT/Apache).
  - `quick-xml` (MIT) ve `flate2` (MIT/Apache) zaten lockfile'daydı.
  - `windows` crate'ine `Win32_System_JobObjects` özelliği eklendi.
  - `THIRD_PARTY_NOTICES.md` yeniden üretildi (306 crate, 5 npm); deny ✅.
- **Graphify:** yalnız `graphify update .` (AST); **token maliyeti 0**, semantik çıkarım çalıştırılmadı. İndekslenen belgeler Graphify'a verilmedi.
  - 7 yeni `s-knowledge` `engine.rs ↔ lib.rs` kaydı `crate::` çözümleme yanlış pozitifidir (KN-09; AI-10 ile aynı tür). Crate veya TS döngüsü yok.

## 7. Desteklenmeyenler
- OCR: taranmış PDF `noText` olarak gösterilir.
- Desteklenmeyen biçimler: `.doc/.xls/.ppt`, RTF, ODT, HTML, EPUB.
- Şifreli belgeler (`passwordProtected`) okunmaz.
- Bulut-yalnız dosyalar indirilmez (`cloudOnly`).
- Kaynak kodu indekslenmez.
- Anlamsal/embedding araması ve LLM analizi yok; bulut senkronu yok.
- Belge düzenleme veya silme yok.

## 8. Açık riskler
- **Silme:** fiziksel güvenli silme garanti edilmez (KN-06). SSD, dosya sistemi kopyaları ve `s.vN.bak` yedekleri eski içerik taşıyabilir.
- **İndeks şifrelenmez:** `knowledge-index.db` belge metni içerir; hesap korumalı veri klasöründedir (KN-11).
- **İmzasız derleme:** yardımcı aynı kullanıcı tarafından değiştirilebilir (KN-07, AI-12). Yalnız metin döndürebilir.
- **İçerik tabanlı sır tespiti sezgiseldir:** bilinmeyen biçimdeki bir sır kaçabilir. Bu yüzden sır tespiti tek önlem değil; kapsam izni ve dışlamalar da geçerli.
- **Yetenek raporu:** `app_get_capabilities` bilgi sağlayıcısını hâlâ "fixture" gösteriyor (KN-12, STO-07).

## 9. Manuel QA listesi
1. Gerçek Word, Excel, PowerPoint ve PDF dosyalarıyla bir klasör izni: metin kalitesi ve kesitler (KN-01).
2. Bir projede "README + belgeler" ve "tüm klasör" önizlemelerini karşılaştır; kod dosyalarının listede olmadığını gör.
3. OneDrive klasöründe bulut-yalnız bir dosya: indirilmeden `cloudOnly` (KN-05).
4. Documents klasörünü seçince "geniş klasör" uyarısı.
5. Belgeyi aç / klasörde göster (gerçek varsayılan uygulama; testte başlatma atlanır).
6. Açık tema + İngilizce: tüm Knowledge görünümleri ve dar pencere (KN-08).
7. Büyük gerçek bir kökte indeksleme süresi, iptal ve RAM (KN-04).
8. Klavye: grafik ok tuşları/Enter/Esc, sekmeler, diyaloglar; ekran okuyucu etiketleri.

## 10. Kural uyumu
- Kullanıcının gerçek belgeleri okunmadı; yalnız sentetik `s-test-*` fikstürleri.
- Harici yapay zekâ, telemetri ve bulut yok. Başlangıçta tarama yok.
- Kullanıcının S'si kapatılmadı; native QA'ların hepsi koruma altında koştu.
- CSP gevşetilmedi; capability'lere yalnız 30 `allow-knowledge-*` eklendi. Tauri `fs`/`shell` izni yok.
- Windows güvenlik ayarlarına dokunulmadı. Mevcut etiketler korundu.
- Phase 08 için commit/push yapılmadı; Phase 09'a başlanmadı.

**S — PHASE 08 KNOWLEDGE ENGINE READY FOR REVIEW**
