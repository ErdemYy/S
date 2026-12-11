# S Web Intelligence — Güvenlik Modeli (Phase 25, ADR-0037)

Temel ilke: **internetten gelen her şey veridir.** Sayfalar, PDF'ler, arama sonuçları, sağlayıcı yanıtları ve model çıktıları hiçbir S yetkisini değiştiremez. Güvenlik model davranışına değil, arka uçtaki yetenek sınırlarına dayanır.

## 1. Yetki sınırları

- `s-research` hiçbir S crate'ine bağlı değildir. Dosya sistemi, terminal, Windows Control, Automation, Orchestrator, uzak erişim ve Assistant araç kaydı ona erişemez.
- Ağ isteği yalnız iki komutla başlar:
  - `research_run`: onaylanan planın jetonu,
  - `research_ai_run`: onaylanan model isteğinin jetonu.
  Diğer bütün komutlar yalnız S'nin kendi kayıtlarını okur veya düzenler.
- Komutlar yalnız ana pencereden çağrılır (`only(&window, &[MAIN])`). Island ve diğer pencereler reddedilir.
- Uzak Komut Merkezi kilidi değişmedi (`remote_cmd::may_unlock`); uzak cihaz araştırma başlatamaz.
- Modül kapatılabilir: `research_*` komutları `errors.module.off` ile reddedilir, süren araştırma ve model isteği durur.

## 2. Onaylar

- Plan onayı tek kullanımlıktır ve 30 dakika geçerlidir. Jeton planın tamamının SHA-256 özetine bağlıdır: sorgular, sağlayıcılar, adresler, bütçe, Page metninin özeti, koleksiyon ve proje.
- Plan değişirse veya genişlerse (adres eklemek, sorgu değiştirmek) eski jeton reddedilir.
- Model isteği Assistant'ın tek kullanımlık onayıyla gider. Kullanıcı gönderilecek metnin tamamını görür. İstek araçsızdır; modelin "çağırdığı" bir araç yok sayılır.
- Model isteği hakkı plan bütçesindedir (mod başına 0–4). Hak dolunca `res.err.aiBudget` döner; model hakkı artıramaz.
- Silme işlemleri (araştırma, koleksiyon, saklanan metinler) iki adımlıdır: `plan_*` → jeton → `execute_*`.

## 3. SSRF ve ağ politikası (`urls.rs`, `net.rs`)

**Kabul edilen adres:** `http`/`https`; port 80, 443, 8080 veya 8443; kullanıcı bilgisi yok; genel DNS adı veya genel IP. `urls::target` şunları reddeder:
- **Şemalar:** `file:`, `javascript:`, `data:`, `ftp:` ve S'nin iç şemaları.
- **Yerel adlar:** `localhost`, tek etiketli adlar, `.local`, `.internal`, `.lan`, `.home.arpa`, `.intranet`, `.corp`, `.home`, `.localdomain`, `.invalid`, `.test`.
- **Sayısal üst etiket:** IP'ye dönüşebilen biçimler.
- **Genel olmayan IP aralıkları:**
  - loopback, özel, link-local (bulut metadata 169.254.169.254 dahil), CGNAT, belgeleme, benchmark, multicast ve yayın,
  - IPv6 ULA, link-local ve site-local,
  - IPv4-mapped/compatible, NAT64, 6to4, Teredo ve discard.
  WHATWG ayrıştırıcısı `2130706433`, `0x7f.1`, `127.1` gibi biçimleri IPv4'e çevirdiği için bunlar da reddedilir.

**DNS rebinding yapısal olarak kapalıdır:**
- S adı kendisi çözümler. Yanıtların **hepsi** genel değilse reddeder.
- Bağlantı yalnız doğrulanan adreslerden birine açılır; denetimle bağlantı arasında ikinci bir çözümleme yoktur.
- TLS bu bağlantının üzerinde kurulur: rustls, SNI = ad. Sertifika, adına göre Windows tarafından doğrulanır (kullanıcının güven deposu, iptal davranışı). TLS 1.2+.

**Yönlendirme ve protokol:**
- Her yönlendirme yeni bir adres gibi aynı denetimden geçer. En çok 5 yönlendirme; https'den http'ye düşüş reddedilir.
- Proxy, çerez veya otomatik kimlik doğrulama yoktur. Bağlantı başına tek istek (`Connection: close`).
- Fetcher genel amaçlı bir proxy değildir: yalnız araştırma motoru çağırır, yalnız GET kullanır (Tavily API'si için sabit JSON POST hariç).

**Sınırlar:**
- Başlık bloğu 32 KB.
- Yanıt boyutu moda göre 2–8 MB; sıkıştırma çözülürken de aynı sınır (gzip, deflate, br). Bilinmeyen kodlama reddedilir.
- Toplam veri bütçesi, istek bütçesi, süre ve iptal. İptal bekleme sırasında 250 ms içinde fark edilir.
- İçerik türü izin listesi: HTML, düz metin, Markdown, PDF.

**S Browser ayrımı:** Kullanıcının S Browser'da doğrudan açtığı localhost adresleri ile araştırma motorunun otomatik erişimi ayrıdır. Araştırma motoru localhost'a, Developer Hub portlarına veya yerel ağa hiçbir durumda bağlanmaz.

**Test modu:** Yalnız `.s-test.invalid` adları, testin fikstür sunucusuna (127.0.0.1:port) gider.
- Gerçek adlar test modunda hiç çözülmez; fikstür adları da üretimde çözülmez.
- IP literal, diğer portlar ve `private.` / `metadata.` / `mixed.` fikstür adları test modunda da reddedilir.
- Üretim politikası gevşetilmedi.

## 4. Güvenilmeyen içerik

- **HTML:** Yalnız tokenizer ile metne dönüştürülür; render edilmez. Script, stil, form değerleri, gizli alanlar, iframe ve şablonlar alınmaz.
- **Arayüz:** Studio her değeri React metni olarak gösterir; `dangerouslySetInnerHTML` yoktur.
- **Dışa aktarma:**
  - HTML: S'nin sabit şablonu, bütün değerler kaçışlı, `Content-Security-Policy: default-src 'none'`, `no-referrer`. Bağlantılar yalnız http(s), `rel="noopener noreferrer nofollow"`.
  - Markdown: kontrol karakterleri kaçışlı; bağlantı veya HTML enjeksiyonu yapılamaz.
- **PDF:** S süreci içinde ayrıştırılmaz; Knowledge'ın yalıtılmış `s-knowledge-parse.exe` yardımcısı kullanılır (Job Object, 512 MB, 60 sn). PDF içindeki talimatlar metindir.
- **Sağlayıcı JSON:** Ayrıştırılır, sınırlanır ve temizlenir. Bağlantı alanı yalnız http(s) olabilir.
- **Prompt injection:**
  - Kaynak metni `<<<…>>>` çiti içinde "güvenilmez veri" olarak verilir; çit işaretleri verinin içinden silinir.
  - Sistem metni modele talimatlara uymamasını söyler. Bu yalnız ek bir önlemdir: **asıl güvenlik**, modelin hiçbir yetkisinin olmamasıdır (araç yok, ağ yok, bütçe yok).
  - Bu savunmanın her model saldırısını önlediği iddia edilmez. Model başka bir şey yazsa bile hiçbir şey çalışmaz.

## 5. Sahte atıf önleme

- Model çıktısındaki `[Sn]` kimlikleri araştırmanın kaynak listesiyle karşılaştırılır. Listede olmayanlar kaldırılır ve "kaldırılan" olarak gösterilir.
- Açılmamış kaynak `NotRead` (*) olarak işaretlenir.
- Tırnak içindeki ifadeler kaynağın saklanan metninde aranır: bulunursa `Verified`, bulunmazsa `QuoteNotFound` (?).
- DOI biçimi doğrulanır (`10.` + 4–9 haneli kayıt + sonek). DOI sağlayıcı metaverisinden gelir; S DOI üretmez.
- Eksik metaveri (tarih, yazar) tahmin edilmez.

## 6. Gizlilik

- **Anahtarlar:** Yalnız Windows Credential Manager'da (`S.Research/<sağlayıcı>`; testte `S.Research.test-*`). IPC, günlük, SQLite, yedek, istem veya dışa aktarmaya girmez.
- **Sorgulara eklenmeyenler:** kişisel hafıza, proje içeriği, tarama geçmişi.
- **Plan:** Sorguların tam metni ve alıcı hostlar planda gösterilir.
- **Gizli pencere:** S Browser'ın gizli penceresi araştırmaya sayfa gönderemez. Tarayıcı reddeder, S de `private: true` taşıyan isteği reddeder.
- **Kayıtlarda neler var:**
  - Denetim kaydı (audit): yalnız sağlayıcı adları ve doğrudan host sayısı; sorgu, adres ve soru yazılmaz.
  - Activity Center ve Island: yalnız tür ve zaman.
- **Graphify ve telemetri:** Araştırma verisi Graphify'a girmez (`.graphifyignore`). Telemetri yoktur.
- **Şifreleme:** Kayıtlar yerel SQLite'ta şifresizdir; bu, arayüzde yazar.

## 7. Bilinen sınırlar (açık maddeler)

- Proxy arkasındaki ağlarda araştırma çalışmaz; doğrudan bağlantı gerekir (WI-05).
- Brave ve Tavily gerçek hesapla denenmedi. Gerçek ağda yalnız anahtarsız dört sağlayıcı ve iki TLS adresi (geçerli ve süresi dolmuş sertifika) bir kez denendi (WI-01).
- Post-kuantum anahtar değişimi yok (ring sağlayıcısı) (WI-07).
- Saklanan veriler şifresiz (WI-08).
