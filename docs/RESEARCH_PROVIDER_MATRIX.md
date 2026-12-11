# Araştırma Sağlayıcı Matrisi (Phase 25)

Resmî belgeler 2026-12-10'da okundu. Fiyat ve kotalar sağlayıcı tarafından değiştirilebilir; S bakiyenizi göremez ve bu değerleri yalnız bilgi olarak gösterir. **Doğrulama kapsamı:** otomatik QA yalnız belgelenen yanıt biçimlerini taklit eden yerel fikstürlerle yapıldı. Anahtarsız OpenAlex, Crossref, arXiv ve GitHub 2026-12-10'da elle **bir kez** gerçek ağda denendi ve sonuç döndürdü. Anahtar isteyen **Brave ve Tavily gerçek hesapla denenmedi** (WI-01).

| Sağlayıcı | Durum | Erişim | Kimlik | Kota / maliyet (belgeye göre) | Veri paylaşımı | Lisans / koşullar | S'de |
|---|---|---|---|---|---|---|---|
| **Brave Search API** | Uygulandı | `GET https://api.search.brave.com/res/v1/web/search?q=&count=` | `X-Subscription-Token` (zorunlu) | Ücretsiz plan yok. Arama 1000 istek başına 5 $; plana bağlı aylık kredi (sayfa "$5" ve "up to $20" diyor, çelişkili) | Sorgu metni ve anahtar | Koşullar §3(b)(i): sonuçlar yalnız işlem için geçici saklanabilir; (xiii) AI eğitimi ve kıyaslama yasak | Anahtar Credential Manager'da. Sonuçlar yalnız bellekte; açılmamış sonuç kaydedilmez. `Pricing::Metered`. Aralık 1,1 sn |
| **Tavily** | Uygulandı | `POST https://api.tavily.com/search` (JSON gövde) | `Authorization: Bearer tvly-…` (zorunlu) | Ayda 1000 ücretsiz kredi; basic arama 1 kredi, advanced 2. Sonrası ücretli | Sorgu metni, en çok sonuç, `search_depth: basic` | — | `include_raw_content: false`, `include_answer: false`. `Pricing::FreeTier` |
| **OpenAlex** | Uygulandı | `GET https://api.openalex.org/works?search=&per_page=&select=` | İsteğe bağlı `api_key` | Anahtarsız temel sorgu ve günlük küçük bütçe, 10 istek/sn; ücretsiz anahtar 10× bütçe, 30 istek/sn. Sonrası kullanım bazlı | Sorgu metni | Veri CC0 | Özet ters dizinden yeniden kurulur (sınırlı). `Pricing::FreeTier`. Aralık 0,25 sn |
| **Crossref** | Uygulandı | `GET https://api.crossref.org/works?query.bibliographic=&rows=&select=`, `/works/{doi}` | Yok (ortak havuz) | Ortak havuz: sorgu 1/sn, eşzamanlılık 1 | Sorgu metni | Metaverinin çoğu telifsiz; bazı özetler telifli olabilir | "Polite" havuz kullanılmaz, çünkü e-posta göndermek gerekir (gizlilik). `Pricing::Free`. Aralık 1,1 sn |
| **arXiv** | Uygulandı | `GET https://export.arxiv.org/api/query?search_query=all:&max_results=` (Atom) | Yok | Kullanım koşulu: 3 saniyede en çok bir istek, tek bağlantı | Sorgu metni | Metaveri CC0; e-print içeriği kişisel/araştırma kullanımı | Aralık 3,1 sn. PDF yalnız açık erişim kaynağı olarak, S'nin ayrıştırıcısıyla okunur |
| **GitHub REST** | Uygulandı | `GET https://api.github.com/search/repositories`, `/repos/{o}/{r}/releases/latest` | İsteğe bağlı Bearer jeton | Anahtarsız: saatte 60 istek, aramada dakikada 10 | Sorgu metni, depo adı | — | Yalnız metaveri (yıldız, lisans, arşiv, son push, son sürüm). README ve kod okunmaz, çalıştırılmaz. Aralık 6,1 sn |
| PubMed (NCBI E-utilities) | **Uygulanmadı** | — | — | — | — | — | Resmî belge sayfası bu oturumda reCAPTCHA arkasında kaldı. Uydurmamak için eklenmedi (WI-02) |
| Semantic Scholar | **Uygulanmadı** | — | — | — | — | — | Resmî API sayfası JS ile oluşuyor, içeriği okunamadı (WI-02) |
| AI sağlayıcılarının web arama araçları (OpenAI/Anthropic/Gemini) | **Uygulanmadı** | — | — | Arama başına ek ücret | Sorgu ve bağlam modele gider | — | Maliyet ve veri paylaşımı nedeniyle eklenmedi |
| Arama motoru sonuç sayfası kazıma | **Yapılmaz** | — | — | — | — | Koşullara aykırı | Bilinçli olarak yok |
| Elle kaynak (kullanıcının adresi) | Uygulandı | Kullanıcının yazdığı http(s) adresi | — | — | Yalnız o siteye GET isteği | Sitenin kendi koşulları | Planda "doğrudan açılacak siteler" olarak listelenir |
| S Browser sayfası | Uygulandı | Kullanıcının seçtiği metin, geçit üzerinden | — | — | Hiçbir yere gönderilmez (yerel) | — | Page modu. Sayfa yeniden indirilmez; metin plandaki SHA-256 özetiyle doğrulanır |

## Notlar

- **Abonelikler:** ChatGPT veya Claude aboneliği bir arama API anahtarı sağlamaz. Bu, Studio'da yazılıdır.
- **Başarısız sağlayıcı:** Bir sağlayıcı başarısız olursa izinsiz başka bir (ücretli) sağlayıcıya geçilmez. Plan yalnız kullanıcının seçtiği veya modun varsayılanlarından kullanılabilir olanları kullanır.
- **Sağlayıcı durumları:**
  - `Available` / `NotConfigured`: anahtar yok veya sağlayıcı kapalı.
  - `AuthRequired`: 401/403.
  - `RateLimited`: 429.
  - `Unavailable`: diğer hatalar.
  - `Unsupported`.
  Durumlar yalnız bu S oturumunda yapılan gerçek isteklerden türetilir.
- **User-Agent:** `S-Research/<sürüm>`. Kullanıcı adı, makine adı, e-posta veya depo adresi gönderilmez.
- **Kaynak tüketimi:** Bir araştırma en çok 3 indirme işçisi ve her biri için tek yanıt arabelleği (≤ 8 MB) kullanır. Ölçümler raporda.
