# S Web Intelligence — Mimari (Phase 25, ADR-0037)

S Web Intelligence, kullanıcının onayladığı, kaynaklı ve sınırlı araştırmayı yapar. İkinci bir tarayıcı veya ikinci bir Assistant motoru yoktur:
- model istekleri Assistant'ın tek istek API'sinden (`visual_plan` / `visual_run`, görüntüsüz) geçer,
- belge metni Knowledge'ın yalıtılmış ayrıştırıcısıyla (`s-knowledge-parse.exe`) çıkarılır,
- S Browser'dan yalnız kullanıcının seçtiği metin taslak olarak gelir.

İlgili belgeler: `RESEARCH_PROVIDER_MATRIX.md`, `WEB_INTELLIGENCE_SECURITY_MODEL.md`, `guides/S_WEB_INTELLIGENCE_GUIDE_TR.md`.

## 1. Parçalar

| Parça | Yer | Görev |
|---|---|---|
| `s-research` (katman 4) | `crates/s-research` | Plan ve bütçe, sağlayıcı adaptörleri, güvenli fetcher, çıkarım, kaynak/kanıt kaydı, atıf denetimi, raporlar, dışa aktarma, koleksiyonlar, sözleşmeler |
| Kalıcılık | `s-persistence::research` (şema v13) | `research_sessions`, `research_collections`, `research_texts`, `research_settings` |
| IPC kabuğu | `apps/desktop/src-tauri/src/research_cmd.rs` | 29 komut, `Host` uygulaması (PDF ayrıştırıcı, olaylar, Island), AI onay akışı |
| Research Studio | `apps/desktop/src/screens/research/` | Tembel yüklenen ekran (12 görünüm) |
| Durum | `apps/desktop/src/core/research.ts` | Olayla yenilenen durum; yoklama yok |

`s-research` bağımlılıkları: `s-persistence`, `s-security` (onay jetonu, CSPRNG), serde/specta ve şu harici paketler:
- `url`, `sha2`, `html5ever` (yalnız tokenizer), `flate2`, `brotli`, `encoding_rs`, `quick-xml` (hepsi zaten bağımlılık grafiğinde),
- yeni: `rustls` (ring) ve `rustls-platform-verifier`.

Başka bir S crate'ine bağlı değildir. Assistant, Knowledge ve Projects ile ilişkiyi kabuk kurar.

## 2. Yaşam döngüsü

```text
Draft → (Plan hazırla) → AwaitingApproval → (Onay jetonu) → Searching → Fetching → Extracting → Comparing
      → Completed | Partial | Cancelled | Failed        (model isteği sırasında: Synthesizing → önceki duruma döner)
```

- **Taslak:** Assistant, Voice, Vision, S Command ve S Browser yalnız taslak (veya önceden doldurulmuş planlayıcı bağlantısı) üretir. Jeton yoktur, ağ isteği yoktur.
- **Plan:** `research_prepare` deterministik planı kurar. Plan şunları gösterir:
  - soru, alt konular ve sorgular,
  - her sağlayıcıya giden sorguların tam metni, alıcı host ve en çok istek sayısı,
  - fiyatlandırma türü ve anahtarın kullanılıp kullanılmayacağı,
  - doğrudan açılacak hostlar ve bütçe.
  SHA-256 özeti planın tamamını kapsar. Onay jetonu tek kullanımlıktır, 30 dakika geçerlidir ve bu özete bağlıdır.
- **Çalıştırma:** Yalnız `research_run(id, token)` ağ isteği başlatır. Aynı anda tek araştırma çalışır. Çalışan araştırma ayrı bir iş parçacığında, sınırlı sayıda indirme işçisiyle yürür; bitince iş parçacığı sona erer.
- **Genişleme yeniden onay ister.** Adres eklemek veya sorguyu ya da sağlayıcıyı değiştirmek planın özetini değiştirir; eski jeton geçersiz olur. Devam çalıştırması daha önce gönderilmiş sorguları (`done_queries`) yeniden göndermez.

## 3. Modlar ve bütçeler (`s_research::limits::budget`)

| Mod | Sorgu | Kaynak | Açılan | Eşzamanlı | Tek yanıt | Toplam | Süre | İstek | Model isteği |
|---|---|---|---|---|---|---|---|---|---|
| Hızlı | 1 | 8 | 0 | 1 | 2 MB | 2 MB | 30 sn | 3 | 0 |
| Standart | 3 | 12 | 8 | 3 | 2 MB | 16 MB | 2 dk | 24 | 2 |
| Derin | 8 | 25 | 20 | 3 | 4 MB | 48 MB | 10 dk | 70 | 4 |
| Geliştirici | 4 | 15 | 8 | 3 | 2 MB | 16 MB | 3 dk | 30 | 2 |
| Akademik | 4 | 25 | 6 | 2 | 8 MB | 40 MB | 5 dk | 36 | 2 |
| Sayfa | 1 | 6 | 4 | 2 | 2 MB | 8 MB | 90 sn | 12 | 2 |

- Derin modda kullanıcı kaynak sayısını ve süreyi daraltabilir, genişletemez.
- Bir sınır dolunca araştırma `Partial` olur ve nedeni (`res.stop.*`) kaydedilir. Kendiliğinden devam etmez.
- İlerleme yalnız bilinen işlerin sayısıdır: sorgu x/y, açılan kaynak x/y ve o an bağlanılan host. Yüzde veya tahmini süre gösterilmez.

## 4. Akış

1. **Arama:**
   - Her (sorgu × sağlayıcı) çifti için sağlayıcının yayımlanmış aralığına uyulur: arXiv 3,1 sn, Crossref 1,1 sn, GitHub 6,1 sn, OpenAlex 0,25 sn, Brave ve Tavily 1,1 sn.
   - Sonuçlar `Hit` olarak gelir. Kaynak eklenirken DOI veya kanonik adres ile tekilleştirilir; tekrar eden sonuç önceki kaydın boş alanlarını doldurur.
2. **Açma sırası:**
   - önce kullanıcının kendi adresleri,
   - sonra açık erişimli tam metinler (yalnız sağlayıcı OA dediyse),
   - en son web sonuçları.
   Depolar ve kapalı makaleler açılmaz; metaverileri kullanılır.
3. **İndirme:**
   - En çok `concurrency` işçi çalışır, aynı hosta aynı anda tek istek gider.
   - Her yönlendirme yeni bir adres gibi doğrulanır; en çok 5 yönlendirme, https'den http'ye düşüş yasak.
   - İçerik türü izin listesi: HTML, düz metin, Markdown, PDF.
4. **Çıkarım:**
   - HTML: html5ever tokenizer ile akış hâlinde işlenir. Script, stil, nav, footer, aside, form ve "furniture" sınıfları atılır; `main`/`article` tercih edilir.
   - Metaveri yalnız sayfanın beyan ettiği yerden alınır: `<meta>`, `rel=canonical`, JSON-LD.
   - Statik HTML'de neredeyse hiç metin yoksa sayfa `Dynamic` işaretlenir; S görünmez bir tarayıcı açmaz.
   - PDF metni `s-knowledge-parse.exe` ile çıkarılır (Job Object, 512 MB bellek sınırı, 60 sn).
5. **Karşılaştırma:**
   - Açılan sayfalar tekrar tekilleştirilir.
   - Kanıt: sorgu kelimelerinin geçtiği en çok 4 cümle, en çok 300 karakter, aynen kopyalanır.
   - Açıklanabilir gözlemler (`Criterion`) eklenir. Gizli güven puanı yoktur.
6. **Rapor:**
   - Araştırma bitince deterministik rapor kendiliğinden oluşur. Raporda "model sentezi içermez" uyarısı vardır.
   - Model sentezi ayrı ve onaylı bir istektir (§6).

## 5. Veri ve saklama

- Araştırma belgesi tek JSON (≤ 1,5 MB) ve liste için ayrı bir özet satırıdır. Okunurken her alan yeniden sınırlanır (`validate_session`).
- Okunan sayfa metni `research_texts` tablosunda ayrı durur. Kaynak başına en çok 120 000 karakterdir.
  - Kapatılabilir (`keep_text`) ve silinebilir.
  - Yedeğe girmez.
- Brave Search sonuçları (koşullar gereği) yalnız bellekte tutulur. Kaydedilirken açılmamış Brave sonuçları atılır, açılan sayfaların Brave özeti silinir.
- Geçmiş kapalıysa araştırmalar yalnız S açıkken bellekte durur. Bellekte en çok 20 araştırma tutulur; önce eski ve bitmiş olanlar düşer.
- Saklama süresi seçenekleri 0, 30, 90, 180 ve 365 gündür. 0, kullanıcı silene kadar saklamak demektir. Süre, Studio ilk açıldığında bir kez uygulanır; zamanlayıcı yoktur.
- Kayıt sınırı: en çok 500 araştırma ve 200 koleksiyon. Sınırda yeni kayıt reddedilir; eski kayıt sessizce silinmez.
- Kayıtlar yerel SQLite'ta şifresizdir; bu, arayüzde ve rehberde açıkça yazar.

## 6. Model istekleri

- `research_ai_plan(id, task)` gönderilecek metni hazırlar. Görevler: plan taslağı (alt konu ve sorgu önerisi), sentez, kaynaklara soru, iki kaynağı karşılaştırma.
  - Metnin tamamı, sağlayıcı, model, alıcı host, dış/yerel bilgisi, ücret olasılığı ve bu araştırmada kalan model isteği hakkı gösterilir.
  - Kaynak metinleri `<<<…>>>` çiti içinde "güvenilmez veri" olarak verilir; çit işaretleri verinin içinden silinir.
  - İstek en çok 23 000 karakterdir (Assistant'ın tek istek sınırı 24 000).
- `research_ai_run(token)` Assistant'ın tek kullanımlık onay jetonunu kullanır. Plan taslağı dışındaki istekler bu araştırmanın model hakkından düşer.
- Model çıktısı veridir. Satır etiketleri (`SUMMARY/FINDING/CONFLICT/LIMITATION/OPEN/CONCLUSION`) ayrıştırılır ve atıflar arka uçta denetlenir:
  - araştırmada olmayan kimlik kaldırılır ve listelenir,
  - açılmamış kaynak `NotRead` olarak işaretlenir,
  - alıntı, kaynağın saklanan metninde aranır (`Verified` / `QuoteNotFound`).
- Local Intelligence sentez yapmaz. Model seçilmemişse sentez düğmesi açık hata verir; sahte yanıt üretilmez.

## 7. Entegrasyonlar

| Yüzey | Ne yapar | Ne yapmaz |
|---|---|---|
| Assistant | TR/EN araştırma niyetleri → Studio bağlantısı (soru önceden dolu). "Son araştırmamı göster", "Knowledge'a kaydet" de bağlantıdır | Plan, arama, kayıt yok; soru sohbet modeline gitmez (`is_personal`) |
| Voice | Transkript Assistant'a gider → aynı bağlantılar | Sesle onay yok |
| Vision | OCR metin görünümünde "Bu metni araştır" bağlantısı (metin soru alanına, en çok 500 karakter) | Görüntü gönderilmez; maskelenmemiş ham metne erişim yok |
| S Browser | "Bu sayfayı S'de araştır" / "İlgili kaynakları bul" → `ToS::Research` → Page modu taslağı (adresin sorgu ve parça kısmı silinir) | Gizli pencereden gönderilmez (iki uçta ret); DOM, form ve çerez yok; aramayı tarayıcı başlatmaz |
| Knowledge | Rapor açık kullanıcı eylemiyle Knowledge notu olur (`s-research` etiketi, kaynak listesiyle) | Otomatik aktarım yok |
| Projects | Plan ve koleksiyon kayıtlı bir projeye bağlanabilir (kimlik doğrulanır) | Proje dosyası okunmaz/yazılmaz; sorgulara proje içeriği eklenmez |
| Atlas | Araştırma katmanı: proje → koleksiyon → araştırma → okunan kaynak → Knowledge notu | Yalnız gerçek kayıtlar; kaynak düğümü ilk 10 araştırma × 8 kaynak |
| Activity Center | started/completed/partial/cancelled/failed (tür + zaman) | Soru, adres, kaynak yok |
| Island | İsteğe bağlı "Araştırma bitti/başarısız" | İçerik yok |
| Home | Süren araştırma başlığı, kayıt ve koleksiyon sayısı (`settings.home`) | — |
| S Command | 7 bağlantı | Arama başlatmaz |
| Backup | `research` kategorisi: koleksiyonlar, araştırmalar, ayarlar (AddMissing) | Sayfa metinleri, anahtarlar, çerezler, ham sağlayıcı yükleri |
| Personal Intelligence | — | Araştırma hafızaya kendiliğinden girmez; tarama geçmişi kaynak olmaz |

## 8. Gelecek sözleşmeleri (yalnız tipler, `contracts.rs`)

- `NoteDraft`: Phase 27 Note Studio için.
- `TopicRef`, `MonitoringPlan` ve `ResearchEvent::SourceUpdated`: Phase 29 Proactive için. Phase 25'te izleme, zamanlayıcı veya tarayıcı yoktur.
- `Capability`: Phase 30 Plugin Studio için. Plan ve çalıştırma kullanıcı onayını korur.

## 9. Kaynak yönetimi

- **Kullanılmazken:** iş parçacığı, bağlantı, model veya zamanlayıcı yoktur. TLS yapılandırması ilk HTTPS isteğinde bir kez kurulur.
- **Bellek ve ağ sınırları:**
  - Her yanıt akış hâlinde okunur ve sınırlanır.
  - Sıkıştırma çözülürken de aynı sınır uygulanır (bomba koruması).
  - Bağlantı başına tek istek gönderilir; havuz yoktur.
- **Bitince ve iptalde:**
  - Çalıştırma bitince işçiler `std::thread::scope` ile sonlanır.
  - Metin, geçmiş açıksa veritabanına yazılıp bellekten bırakılır.
  - İptal bayrağı en geç 250 ms'de bir denetlenir.
- **Studio:** tembel yüklenir. Kaynak listesi 20'şer gösterilir, araştırma listesi 20'şer sayfalanır. Görünmez pencerede yoklama yoktur.
