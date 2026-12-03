# ADR-0018 — Phase 08: Knowledge engine, açık içerik izni, yalıtılmış ayrıştırıcı ve yerel FTS5 indeksi

**Durum:** Kabul edildi (kullanıcı onayı, 2026-12-03; Phase 08 ACCEPTED).

## Bağlam
Knowledge ekranı, kullanıcının belgelerini ve notlarını yerel olarak aranabilir kılmalı ve aralarındaki **açıkça belirtilmiş** ilişkileri göstermelidir. Riskler:
- Bir projenin S'ye kayıtlı olmasını, içeriğinin tamamını okuma izni saymak
- Ön yüzün serbest yol göndererek yetki oluşturması
- Bütün diski veya Documents/Desktop/Downloads'u varsayılan olarak taramak
- Reparse point, junction veya symlink üzerinden izinli kökün dışına çıkmak; bulut yer tutucularını indirtmek
- Sırları (anahtar, `.env`, kimlik bilgisi) indekslemek; yalnız dosya adına güvenmek
- Office/PDF ayrıştırmada makro, dış ilişki, JavaScript veya gömülü içerik çalıştırmak; zip bombası ve bozuk dosyayla belleği/CPU'yu tüketmek
- Ayrıştırıcı hatasının ana süreci (S.exe) çökertmesi
- Sınırsız metin/belge önbelleği; kaynak kaldırılınca içeriğin geride kalması
- Not Markdown'ında HTML/betik/tehlikeli bağlantı
- Belgelerin harici yapay zekâya, telemetriye veya buluta gitmesi

## Karar

### 1. Crate yapısı
- **`s-knowledge`** (katman 4): kaynak kaydı, izinli keşif, indeksleme kuyruğu, arama, belgeler, notlar, etiketler, bağlantılar, proje bilgisi, grafik. Bağımlılıklar: core, persistence, security, `windows`.
- **`s-knowledge-parse`** (kütüphane + `s-knowledge-parse.exe`): yalnız bayt → metin. Dosya açmaz, ağ kullanmaz, yol almaz. PDF için `pdf-extract`, OOXML için kendi sınırlı ZIP okuyucusu + `quick-xml` + `flate2`.

### 2. İzin modeli (kayıt ≠ içerik izni)
- İçerik izni yalnız şu yollarla oluşur: native klasör/dosya seçici **veya** kayıtlı proje kimliği. Ön yüz hiçbir zaman yol göndermez.
- Akış: seçim → **yalnız meta veri** önizlemesi (belge sayısı, türler, dışlanan klasörler, hassas/bulut/bağlantı sayıları, geniş klasör uyarısı) → 5 dakikalık tek kullanımlık jeton → `knowledge_add_source(token)`.
- Proje için iki kapsam: **README + belge klasörleri** (`docs`, `adr`, `reports`, `notes`, `wiki` …; varsayılan) veya **tüm klasör** (yine kod/bağımlılık/derleme çıktısı hariç).
- Yasak kökler: sürücü/paylaşım kökü, kullanıcı profil kökü, `Windows`, `Program Files*`, `ProgramData`, `AppData`, `$Recycle.Bin`. Documents/Desktop/Downloads/OneDrive yalnız açıkça seçilirse ve uyarıyla.
- Test modu istisnası: yalnız doğrulanmış test veri dizininde, `%TEMP%` altındaki doğrudan `s-test-*` klasörleri.

### 3. Keşif ve okuma
- Okuma `CreateFileW(FILE_FLAG_OPEN_REPARSE_POINT)` ile yapılır. Reparse noktası, dizin, bulut yer tutucusu (`RECALL_ON_*`, `OFFLINE`) reddedilir. Son yol `GetFinalPathNameByHandleW` ile kökün içinde doğrulanır.
- Junction/symlink izlenmez (sayılır, `linksSkipped`). Bulut yer tutucuları indirilmez (`cloudOnly`).
- Varsayılan dışlamalar: `.git`, `node_modules`, `target`, Unity `Library`, `.venv`, derleme çıktıları vb.; kaynak kodu uzantıları hiç okunmaz.
- **Hassas içerik iki katmanlı:** dosya adı (anahtar, `.env`, kimlik bilgisi, oturum, yedek kod …) **ve** çıkarılan metnin içeriği (özel anahtar başlıkları, bilinen token biçimleri, kimlik bilgisi atamaları). İsabet → `sensitive`, hiçbir metin saklanmaz.
- Sınırlar (varsayılan): 20 000 belge/kaynak, derinlik 24, Office/PDF ≤ 64 MB, metin ≤ 8 MB, belge başına ≤ 1 000 000 karakter, toplam metin ≤ 512 MB, 2 işçi.

### 4. Yalıtılmış ayrıştırıcı
- Karmaşık biçimler (PDF/DOCX/PPTX/XLSX) S.exe'nin yanındaki `s-knowledge-parse.exe` içinde ayrıştırılır. Komut: sabit yol + tek sabit enum argüman; ortam temizlenir; baytlar stdin'den; pencere yok.
- Job Object: süreç belleği 512 MB, tek etkin süreç (alt süreç yok), iş kapanınca öldür, işlenmeyen istisnada öl. Süre 20 sn, çıktı ≤ 8 MB.
- ZIP: ≤ 5000 girdi, girdi ≤ 64 MB, toplam ≤ 192 MB, sıkıştırma oranı ≤ 200 (1 MB üstü girdilerde). XML akışla okunur, DTD/varlık genişletme yok.
- Yalnız metin parçaları okunur: makro (`vbaProject.bin`), dış ilişkiler, OLE nesneleri, gömülü dosyalar işlenmez. Şifreli OOXML → `passwordProtected`. PDF'de JavaScript, eylem ve ekler yorumlanmaz; yalnız metin operatörleri.
- Bu bir `SafeCommand` istisnasıdır (SECURITY_MODEL §20): kullanıcı girdisi komut satırına hiç girmez.

### 5. Depolama
- Kullanıcı verisi ana DB'de (migration v7): `knowledge_sources`, `knowledge_notes`, `knowledge_tags`, `knowledge_note_tags`, `knowledge_doc_tags`, `knowledge_links`.
- Türetilmiş indeks ayrı dosyada: `knowledge-index.db`, `kx` olarak ATTACH. İçerik: belge meta verisi, sınırlı belge metni (önizleme ve kesitler için), referanslar, FTS5 tabloları. WAL, `synchronous=NORMAL`, `secure_delete=ON`. Şema sürümü değişirse indeks baştan kurulur.
- FTS5 içeriksizdir (`contentless_delete=1`), `unicode61 remove_diacritics 2` + Türkçe 1:1 katlama (İ/ı/ş/ğ/ç/ö/ü). Sorgu terimleri her zaman tırnaklanır; FTS sözdizimi kullanıcı girdisinden çalıştırılamaz.
- Kaynak kaldırma veya indeksi temizleme: ilgili satırlar, metin ve FTS kayıtları silinir; WAL checkpoint edilir. **Fiziksel güvenli silme garanti edilmez** (SSD aşınma dengeleme, yedekler, dosya sistemi kopyaları).

### 6. Arama, ilişkiler, grafik
- Arama: yerel FTS5 anahtar kelime araması. Embedding, LLM ve dış istek yok.
- İlişkiler yalnız belirtilmiş olanlardır: kaynak/proje **içerir**, doğrulanmış Markdown bağlantısı **referans verir**, kullanıcı bağlantısı ve `[[wiki]]` bağlantısı, **etiket**. Benzerlikten ilişki çıkarılmaz.
- Grafik en çok 600 düğüm; öncelik: proje, kaynak, etiket, ADR, not, en çok bağlantılı belgeler; kesildiğinde söylenir.

### 7. Notlar ve açma
- Notlar yalnız S'nin kaydıdır. Not silmek hiçbir dış dosyayı etkilemez; S belge düzenlemez veya silmez.
- Not Markdown'ı AST'ye ayrıştırılır; HTML düğümü yoktur. Bağlantılar yalnız `http/https/mailto` için adres olarak gösterilir, S'den açılmaz.
- Belge açma yalnız Document ID ile: arka uç kaydı, kökü ve yolu yeniden doğrular, `OPENABLE_DOCS` uzantı listesini uygular ve `ShellExecuteW("open")` çağırır. Hassas, kayıp (`missing`) veya desteklenmeyen türdeki belge açılmaz; kanonik yol kökün dışına çıkarsa (ör. sonradan eklenen junction) reddedilir.

### 8. Gizlilik
- Belge içeriği hiçbir harici yapay zekâya, telemetriye, buluta gitmez; otomatik yükleme yok. Assistant uyarlayıcısı yalnız yerel pasaj döndürür (Phase 11 bunu göndermeden önce ayrıca onay istemelidir).
- Audit yalnız kimlik ve sayı tutar (yol, sorgu veya metin değil).
- İndekslenen belgeler Graphify'a verilmez; `.graphifyignore` `*.db` içerir.

## Sonuçlar
- Artı: kayıt ve içerik izni ayrı; ayrıştırıcı çökmesi veya bombası S'yi etkilemez; arama milisaniyeler içinde; tamamen yerel.
- Eksi: OCR yok (taranmış PDF `noText`); eski ikili Office (`.doc/.ppt/.xls`) yok; anlamsal arama yok; yardımcı S.exe'nin yanında olmalı (yoksa karmaşık biçimler `unsupported`).
- İmzasız dağıtımda yardımcıyı aynı kullanıcı değiştirebilir (AI-12 ile aynı sınır); yardımcı yalnız metin döndürebilir, eylem başlatamaz.

## Değerlendirilen alternatifler
- Ayrıştırmayı S.exe içinde yapmak — reddedildi (bomba/çökme ana süreci etkiler, bellek sınırlanamaz).
- Dosya adı listesiyle yetinmek — reddedildi (içerik taraması da zorunlu).
- İçerikli FTS5 tablosu — reddedildi (metin iki kez saklanırdı; içeriksiz + sınırlı `doc_text` seçildi).
- Benzerlik/embedding grafiği — bu fazda kapsam dışı (dış model veya yerel model gerekir; uydurma ilişki riski).
