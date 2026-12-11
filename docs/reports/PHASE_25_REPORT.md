# Phase 25 — S Web Intelligence & Deep Research: Rapor

Tarih: 2026-12-11 · Dal: `feature/phase-25-web-intelligence` · Durum: **teknik kapsam kullanıcı tarafından koşullu kabul edildi** (nihai ürün kabulü değil); eksik Rust doğrulaması 2026-12-11'de tamamlandı. Yalnız yerel commit; push, birleştirme, etiket ve sürüm yok.

**Doğrulanmayanlar (önce bunları bilin):**
- **Brave ve Tavily gerçek hesapla hiç denenmedi.** Yalnız belgelenen yanıt biçimini taklit eden yerel fikstürle sınandı.
- **AI sentezi gerçek bir modelle hiç denenmedi.** Yalnız sentetik yerel modellerle sınandı; sentezin kalitesi bilinmiyor.
- Gerçek web sitelerinde baştan sona araştırma yapılmadı.
- Research Studio'nun görsel kabulü sizde.

İlgili belgeler: `docs/WEB_INTELLIGENCE_ARCHITECTURE.md`, `docs/RESEARCH_PROVIDER_MATRIX.md`, `docs/WEB_INTELLIGENCE_SECURITY_MODEL.md`, `docs/guides/S_WEB_INTELLIGENCE_GUIDE_TR.md`, ADR-0037, `docs/reports/PHASE_25_PROGRESS.md`.

## 1. Phase 24 yerel commit sonucu
`cbd6781 feat: add S Browser with low-memory architecture`, yalnız yerel. Commit öncesinde sır ve kişisel veri taraması yapıldı, ADR-0036 gerçek kapsamla hizalandı, BRW kayıtları korundu.

## 2. Research Engine mimarisi
- Yeni `crates/s-research` (katman 4). Diğer S crate'lerinden yalnız `s-persistence` ve `s-security`'ye bağlıdır; dosya sistemi, terminal veya Windows Control yetkisi yoktur.
- IPC kabuğu `research_cmd.rs` (29 komut) Assistant, Knowledge, Projects, Atlas ve S Browser ilişkisini kurar.
- Akış: taslak → plan → tek kullanımlık onay → sınırlı çalıştırma → rapor. Onay planın SHA-256 özetine bağlıdır; plan değişirse geçersiz olur. Aynı anda tek araştırma çalışır.
- İkinci tarayıcı veya ikinci Assistant motoru yok. Model istekleri mevcut `visual_plan`/`visual_run`, PDF'ler mevcut `s-knowledge-parse.exe` ile işlenir.
- Kullanılmazken iş parçacığı, bağlantı, model veya zamanlayıcı yoktur. Şema v13 (`research_*`).

## 3. Desteklenen gerçek arama sağlayıcıları
| Sağlayıcı | Tür | Doğrulama |
|---|---|---|
| Brave Search | Web | Yalnız fikstür (WI-01) |
| Tavily | Web | Yalnız fikstür (WI-01) |
| OpenAlex, Crossref, arXiv | Akademik | Fikstür + gerçek ağda bir kez |
| GitHub REST | Geliştirici | Fikstür + gerçek ağda bir kez |

PubMed ve Semantic Scholar eklenmedi: resmî belgeleri okunamadı (WI-02). Arama sayfası kazıma yok.

## 4. API erişimi ve maliyet
Bilgiler 2026-12-10 tarihli resmî belgelerdendir.
- **Brave:** anahtar zorunlu, ücretsiz plan yok (1000 istek 5 $). Koşulları gereği sonuçlar yalnız bellekte tutulur.
- **Tavily:** anahtar zorunlu, ayda 1000 ücretsiz kredi.
- **OpenAlex, Crossref, arXiv, GitHub:** anahtarsız çalışır, hız sınırları uygulanır.
- Anahtarlar yalnız Windows Credential Manager'da durur. ChatGPT/Claude aboneliği arama anahtarı sağlamaz.
- Başarısız sağlayıcının yerine izinsiz başkasına geçilmez. Bu fazda ücretli kota kullanılmadı.
- **Anahtarsız genel web araması yoktur.** Anahtar eklemeden akademik ve GitHub araması, kendi adresleriniz ve S Browser'dan gönderilen sayfalar kullanılabilir.

## 5. Quick Search ve Deep Research
| Mod | Sorgu | Kaynak | Açılan sayfa | Süre | Model isteği |
|---|---|---|---|---|---|
| Hızlı | 1 | 8 | 0 | 30 sn | 0 |
| Standart | 3 | 12 | 8 | 2 dk | 2 |
| Derin | 8 | 25 | 20 | 10 dk | 4 |
| Sayfa | 1 | 6 | 4 | 90 sn | 2 |

Sınır dolunca araştırma `Partial` olur ve durur. İlerleme yalnız bilinen iş sayısıdır. Derin modda sınırlar daraltılabilir, genişletilemez.

## 6. Developer Research
- GitHub depo metaverisi (lisans, yıldız, arşiv, son sürüm) ve teknik belgeler. Bütçe: 4 sorgu, 8 sayfa, 3 dk.
- README ve kod okunmaz; hiçbir komut çalıştırılmaz ya da terminale gönderilmez.
- Developer Hub yapılandırma taslağı üretilmez.

## 7. Academic Research
- Başlık, yazar, DOI, yıl, yayın, özet, açık erişim ve sağlayıcının verdiği atıf sayısı.
- Aynı makale DOI ile birleştirilir. Yalnız açık erişimli tam metin açılır; kapalı makale "yalnız metaveri/özet" kalır.
- DOI'nin Crossref'ten canlı doğrulaması akışa bağlı değil (WI-10).

## 8. Source Registry
- Her kaynak gerçek durumuyla saklanır: okundu, yalnız arama sonucu, yalnız metaveri/özet, JavaScript gerekiyor, erişim kısıtlı, engellendi, başarısız.
- Tekilleştirme kanonik adres veya DOI iledir. Eksik tarih ve yazar tahmin edilmez; sayısal güven puanı yoktur.

## 9. Citation Engine
Model çıktısındaki atıfları arka uç denetler:
- araştırmada olmayan kaynak kimliği kaldırılır ve listelenir,
- okunmamış kaynak `NotRead` olarak işaretlenir,
- alıntı kaynağın metninde aranır; yoksa `QuoteNotFound` olur.

Bu denetim alıntının varlığını kanıtlar; **iddianın doğruluğunu kanıtlamaz.**

## 10. Research Studio
Tembel yüklenen ekran: 12 görünüm, TR/EN, açık/koyu. İlk açılış 516 ms. Ham çeviri anahtarı ve konsol hatası olmadığı otomatik doğrulandı. Görsel kabul, ekran okuyucu ve %125–200 ölçek açık (WI-04).

## 11. Collections
Başlık, açıklama, etiket, not ve proje bağı. Koleksiyon silmek araştırmaları silmez. Ekranda "araştırmalarla birlikte sil" seçeneği yok (WI-11).

## 12. Research Reports
- Her araştırma sonunda, modelsiz olduğunu belirten deterministik rapor oluşur.
- Model sentezi ayrı bir onay ister; gönderilecek metnin tamamı gösterilir. Model seçilmemişse sahte rapor üretilmez.
- Düzenlenebilir. Dışa aktarma: Markdown, düz metin, güvenli HTML (CSP, betiksiz), JSON. PDF dışa aktarma yok.

## 13. Browser entegrasyonu
- AI panelinde "Bu sayfayı S'de araştır" ve "İlgili kaynakları bul". Seçilen metin S'ye taslak olarak gider; adresin sorgu kısmı silinir.
- Gizli pencereden gönderilemez (tarayıcı ve S ayrı ayrı reddeder). Yeni yerel köprü yok.
- Açıklama, özetleme ve Knowledge'a kaydetme Phase 24'ten gelir. **Tarayıcıdan karşılaştırma, koleksiyona kaydetme ve rapor açma yok** (WI-17).

## 14. Assistant, Voice ve Vision entegrasyonu
- **Assistant:** TR/EN araştırma istekleri Studio'yu soru doldurulmuş olarak açar; soru sohbet modeline gitmez. "Bu iki kaynağı karşılaştır" komutu yok (WI-17).
- **Voice:** transkript aynı yolu kullanır. Sonucu sesli okuma ve çeviri yok (WI-03). Gerçek mikrofon maddeleri açık kalır.
- **Vision:** OCR metninden "Bu metni araştır". Görüntü gönderilmez; maskelenmemiş metne erişilmez.

## 15. Knowledge, Projects ve Atlas entegrasyonu
- **Knowledge:** rapor yalnız açık eylemle nota dönüşür, kaynaklarıyla.
- **Projects:** araştırma ve koleksiyon kayıtlı projeye bağlanır; proje dosyaları okunmaz.
- **Atlas:** gizlenebilir araştırma katmanı, yalnız gerçek kayıtlar.
- **Home, Activity Center, Island, S Command:** bağlandı. Activity ve Island'da soru veya adres görünmez.
- **Kişisel hafıza:** aktarım yok (WI-09).

## 16. Backup desteği
`research` kategorisi koleksiyonları, araştırmaları ve ayarları yedekler. Sayfa metinleri ve anahtarlar girmez.

## 17. Güvenlik sınırları
- **SSRF:** S adı kendisi çözer, bütün yanıtlar genel IP değilse reddeder ve doğrulanan IP'ye bağlanır; DNS rebinding aralığı kalmaz. Her yönlendirme yeniden denetlenir.
- **Sınırlar:** yanıt boyutu, açılmış sıkıştırma boyutu, süre, istek ve toplam veri.
- **Prompt injection:** kaynak metni veridir; modelin aracı, ağı veya bütçe yetkisi yoktur. Bütün model saldırılarının önlendiği iddia edilmez.
- **HTML:** yalnız metne çevrilir, render edilmez. **PDF:** yalıtılmış süreçte ayrıştırılır.
- Island araştırma komutlarını çağıramaz. Uzak Komut Merkezi kilidi korunuyor (QA doğruladı).
- Bilinen sınırlar: kayıtlar şifresiz (WI-08), proxy yok (WI-05), post-kuantum TLS yok (WI-07).

## 18. Gerçek ve sentetik doğrulamalar
- **Gerçek:** release S.exe ve SBrowser.exe; 2026-12-10'da elle bir kez OpenAlex, Crossref, arXiv, GitHub ve RFC 9110 sayfası; süresi dolmuş sertifikanın ve localhost'un reddi.
- **Sentetik:** fikstür "internet" (127.0.0.1), sahte anahtarlar, yerel sahte modeller. Üretim adres politikası gevşetilmedi.
- **Yapılmadı:** Brave/Tavily hesabı, gerçek model sentezi, ağır gerçek siteler, gerçek mikrofon, görsel kabul.

## 19. Performans ölçümleri
Tek ölçüm, yerel fikstür; internet hızını temsil etmez. Tek bir PDF veya sayfanın süresine getirme ve rapor dahildir.

| Ölçüm | Sonuç |
|---|---|
| S kullanılmazken (araştırma yok) | S.exe 16,0 MB, S ağacı 147,1 MB |
| Bir standart araştırmadan sonra | S.exe 16,3 MB, S ağacı 145,3 MB |
| Bir HTML sayfası (~200 KB) | 29 ms |
| Bir küçük PDF (ayrı süreç dahil) | 1117 ms |
| 10 kaynak (~200 KB) | 40 ms |
| 20 kaynak (derin mod üst sınırı) | 1198 ms; sağlayıcı bekleme aralığı dahil |
| S.exe tepe bellek | 76 MB çalışma kümesi, 30,6 MB özel |
| Büyük araştırmalardan sonra | S.exe 19,6 MB, S ağacı 154,1 MB, ayrıştırıcı süreci 0 |
| İptal gecikmesi | 239 ms |
| Studio ekranları gezildikten sonra Home | S ağacı **201,9 MB** (WI-16) |

Son satırdaki artış WebView2 belleğidir ve geri verilmez; açık maddedir. Ölçülmedi (NOT_RUN): modül kapalıyken S yükü, yalnız çıkarım süresi, tekilleştirme süresi, S ile SBrowser'ın birlikte toplamı.

## 20. S Browser bellek regresyonu
Aynı ölçüm betiği, tek ölçüm, süreç ağacının özel çalışma kümesi:

| Senaryo | Phase 24 | Phase 25 |
|---|---|---|
| Boş sekme | 82,7 MB | 82,0 MB |
| Tek hafif sayfa (statik / JS) | 102,8 / 120,0 MB | 100,1 / 120,4 MB |
| 5 sekme | 197,3 MB | 201,7 MB |
| 10 sekme, uyuyan | 265,7 MB | 280,6 MB |
| 10 sekme, atılmış | 126,5 MB | 132,6 MB |
| Bölünmüş görünüm | 135,6 MB | 145,7 MB |
| Soğuk / ılık açılış | 827 / 597 ms | 622 / 570 ms |

**Belirgin regresyon görülmedi.** Boş ve tek sekme aynı; çok sekmeli senaryolar %2–7 yüksek. Tek ölçümle bunun değişkenlik mi gerçek fark mı olduğu ayırt edilemez. Uyuyan 10 sekme, uyku öncesine (281,4 MB) göre neredeyse hiç bellek kazandırmadı; kazancı "atma" sağlıyor. Tarayıcıda araştırma için yeni süreç, zamanlayıcı veya açılış bağlantısı yok.

## 21. Test sonuçları
| Kontrol | Sonuç |
|---|---|
| `cargo fmt --check` | PASS (2026-12-11; bir test dosyası biçimlendirildi) |
| `cargo clippy --workspace --all-targets -D warnings` | PASS (2026-12-11, son kod) |
| `cargo test --workspace` | **PASS — tek koşu, son kod (2026-12-11):** `cargo test --workspace -j 1 -- --test-threads=1`; 647 geçti, 0 başarısız, 5 ignored (gerçek ağ/aygıt testleri). Kapanıştan önceki durum: 2026-12-10 koşusu 644 geçti / 2 başarısız, düzeltmeden sonra yalnız `s-persistence` 35/35; 2026-12-11'deki ilk deneme bellek yetersizliğinden derlemede durmuştu. |
| `pnpm build` (tauri derlemesi içinde) | PASS (2026-12-11) |
| `pnpm test:unit` | 87/87 (2026-12-11) |
| `cargo deny`, `pnpm audit --prod`, `check-version` | PASS (2026-12-11) |
| `qa-web-intelligence` | **87/87** (son S.exe; 2026-12-11) |
| `qa-browser` | **121 geçti, 0 hata, 1 elle test** (son SBrowser.exe) |
| qa-backup 98/98, qa-assistant 68/68, qa-native 108/108 + 3 elle, qa-atlas-spatial 96/96 | 2026-12-10'daki **önceki derlemede** geçti; yeniden koşulmadı |
| Diğer eski paketler | Koşulmadı; o modüllere yalnız küçük eklemeler yapıldı (Island bildirim türü, Vision bağlantısı, Home satırları) |

- **Düzeltme:** ilerleme kaydındaki "647 geçti / 0 başarısız" tek koşu değil, yukarıdaki iki koşunun toplamıdır.
- Yeniden koşulmayan dört paketten sonra değişenler: sayfa modunda adresin indirilmemesi, AI görev girdisinde fazla alanın reddi, çeviri anahtarlarının taşınması, `serde` yaması. Yeniden koşulan iki paket ile ön yüz birim testleri bunların çoğunu kapsar; tam Rust koşusu da kapanışta geçti.
- Beklenti değişiklikleri: şema 12 → 13 ve yedek kategorisi 18 → 19 (gerçek yeni tablolar ve kategori). `qa-web-intelligence`'a 3 ölçüm kontrolü eklendi. Hiçbir kontrol zayıflatılmadı.
- `qa-browser`'daki önceki hata (`gateway.research.draft`) düzeltildi ve bu koşuda doğrulandı.

## 22. Yeni açık maddeler
WI-01…17 (`docs/QA_OPEN_ITEMS.md`): 16 açık, 1 desteklenmiyor (WI-14). Kapanışta eklenen: WI-18 (gerçek AI sentezi), WI-19 (tek koşuluk tarayıcı ölçümü), WI-20 (Rust doğrulaması, kapandı). İzleyici betiğinin özeti Phase 24 ve 25'i başlangıç sayısına katıyordu; düzeltildi.

## 23. Güncel toplam açık madde sayısı
Kapanıştan sonra **259 kayıt: 203 açık, 34 kapalı, 22 desteklenmiyor** (inceleme anında 256 / 201 / 33 / 22). Phase 24 sonunda 239 kayıt ve 185 açıktı.

## 24. Git durumu
- Dal `feature/phase-25-web-intelligence`, son commit `cbd6781`. Phase 25, kapanışta yerel `feat: add web intelligence and research studio` commit'ine alındı; push yok.
- Yeni bağımlılıklar: `rustls` (ring) ve `rustls-platform-verifier`; ISC lisansı izin listesine eklendi.
- Graphify: `graphify update .` (AST, 0 token): 20 757 düğüm, 50 309 bağ. Döngü 20; araştırma dosyası içeren yok.

## 25. Executable konumları
- `C:\Proje\S\target\release\S.exe` — 33,3 MB, 2026-12-11 10:54
- `C:\Proje\S\target\release\SBrowser.exe` — 3,7 MB, 2026-12-11 10:41

Yardımcılar aynı klasörde kalmalıdır. Araştırmadaki PDF'ler için `s-knowledge-parse.exe` gerekir. Dosyalar imzasızdır ve yayımlanmadı.

---

**S — PHASE 25: TEKNİK KAPSAM KABUL EDİLDİ (yerel commit)**
