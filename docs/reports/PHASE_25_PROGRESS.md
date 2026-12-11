# Phase 25 — Web Intelligence & Deep Research: İlerleme Kaydı

Dal: `feature/phase-25-web-intelligence`. Phase 24 yerel commit'i: `cbd6781 feat: add S Browser with low-memory architecture` (push yok).

## Phase 24 kapanışı (2026-12-10)
- ADR-0036 → kabul edildi (teknik kapsam); ROADMAP, CLAUDE.md, PHASE_24_REPORT durumu güncellendi.
- Kapanış notu rapora eklendi: gerçek site doğrulaması yalnız bir DuckDuckGo sayfası; benchmark tek ölçümlük; BRW-18 kanıtı ve 17 açık + 2 desteklenmiyor BRW kaydı korunur.
- Gizlilik taraması (staged): sır, e-posta, kişisel yol yok; iki eşleşme zararsız (manifest sürümü, testteki 192.168.1.10 örneği). Sertifika/anahtar/DB dosyası yok.
- `cargo fmt --check` ve `check-version` commit öncesi yeniden koştu; clippy/test/build/unit/deny/audit Phase 24'te aynı ürün kodu üzerinde koşmuştu (sonrasında yalnız QA dosyası ve belgeler değişti).
- Tracker doğrulandı: 239 kayıt — 33 kapalı, 185 açık, 21 desteklenmiyor.

## Kapsam ve etkilenen bileşenler (faz başında)
- **Yeni:** `crates/s-research` (katman 4), `apps/desktop/src-tauri/src/research_cmd.rs`, Research Studio ekranı (`screens/research`), `qa-web-intelligence.mjs` + fikstürler.
- **Değişen ortak altyapı:** `s-persistence` (şema v13: araştırma tabloları + yedek grubu), `s-backup` (Research kategorisi), IPC kabuğu (komutlar, modül kaydı, ACL), `s-island::notify` (araştırma bildirimi), `s-assistant` (araştırma niyetleri/araçları), `s-browser` + `apps/browser` (geçit: "bu sayfayı araştır"), S Command, Atlas kaynağı, i18n.
- **Etkilenen eski QA:** qa-backup (kategori + şema), qa-native (şema 12 → 13 tek satır), qa-assistant (yeni araçlar), qa-browser (geçit), qa-atlas-spatial (yeni katman) — her biri yalnız gerçekten değiştiyse.

## Kararlar (araştırma sonrası)
- Arama: Brave (anahtar, ücretli/metered; koşullar sonuç saklamayı yasaklar → Brave özetleri yalnız oturum belleğinde), Tavily (anahtar, 1000 ücretsiz kredi/ay). Akademik: OpenAlex, Crossref, arXiv (anahtarsız). Geliştirici: GitHub REST (anahtarsız 60/saat; isteğe bağlı jeton).
- PubMed ve Semantic Scholar: resmî belgeler bu oturumda okunamadı (reCAPTCHA / JS sayfası) → uygulanmadı, uydurulmadı.
- AI sağlayıcılarının web arama araçları: maliyet ve veri paylaşımı nedeniyle uygulanmadı.
- Güvenli fetcher: kendi DNS çözümlemesi + bütün adresler genel değilse ret + doğrulanmış IP'ye sabit bağlantı (rustls, Windows sertifika doğrulayıcı) → DNS rebinding yapısal olarak kapalı. Proxy desteği yok (bilinen sınır).

## Kronoloji
1. Phase 24 kapanışı ve commit.
2. Resmî belgeler okundu (Brave, Tavily, OpenAlex, Crossref, arXiv, GitHub). PubMed/Semantic Scholar okunamadı.
3. Mimari keşif: Assistant `visual_plan/visual_run` (tek kullanımlık, görüntüsüz) araştırma sentezi için yeniden kullanılacak.
4. `s-research` motoru (17 birim testi + elle çalışan gerçek ağ duman testi), şema v13 ve `research` yedek kategorisi, `research_cmd.rs` (29 komut), modül kaydı, Island/Activity/Atlas/Home/S Command, Assistant niyetleri (bağlantı), Vision bağlantısı, S Browser geçidi (`ToS::Research`, gizli pencere reddi), Research Studio (12 görünüm), belgeler (mimari, sağlayıcı matrisi, güvenlik modeli, ADR-0037, rehber), açık maddeler WI-01…16.
5. Native QA (2026-12-10, o anki S.exe ile): qa-web-intelligence 84/84; qa-backup 98/98 (kategori 18 → 19); qa-assistant 68/68; qa-native 108/108 + 3 manuel; qa-atlas-spatial 96/96; qa-browser 120/122 (`gateway.research.draft` FAIL → düzeltildi: Page adresi yalnız etiket, indirilmez; yeniden koşmadı).
6. Gerçek ağ duman testi (elle, bir kez): OpenAlex, Crossref, arXiv, GitHub sonuç döndürdü; RFC 9110 sayfası TLS ile açıldı ve çıkarıldı; localhost reddedildi; süresi dolmuş sertifika TLS hatasıyla reddedildi.
7. Son denetimler: fmt ✓, clippy workspace ✓, `cargo test --workspace` 647 geçti / 0 başarısız (bellek baskısı nedeniyle 2 iş parçacığıyla; iki persistence testi şema 12'ye sabitlenmişti → düzeltildi, v13 testi eklendi; AI görev girdisindeki fazla alanın kabul edilmesi düzeltildi), tsc ✓, `pnpm test:unit` 87/87 (araştırma anahtarları Assistant/Atlas/Vision sözlüklerine taşındı), `pnpm build` ✓, `cargo deny` ✓ (ISC eklendi; yayından çekilmiş serde 1.0.229 → 1.0.230), `pnpm audit` ✓, notices güncel, check-version ✓.

## Kaldığı yer (2026-12-10, kullanıcı oturumu bitirdi)
- Son kodla release derlemesi başlatıldı ve kullanıcı isteğiyle durduruldu. `target/release/S.exe` son değişikliklerden (Page adresi, AI girdi düzeltmesi, i18n taşıması, serde) ÖNCEKİ koddan.
- Sıradaki adımlar: (1) `cd apps/desktop; pnpm tauri build --no-bundle` (CARGO_BUILD_JOBS=3, süre sınırı koymadan; ~30 dk) + `cargo build -p s-browser-app --release`; (2) `node apps/desktop/tests/qa-web-intelligence.mjs`; (3) `node apps/browser/tests/qa-browser.mjs`; (4) `docs/reports/PHASE_25_REPORT.md`; (5) `graphify update .`.
- Commit yok; push/sürüm yok.

## 2026-12-11 — tamamlama
- Son kodla S.exe ve SBrowser.exe derlendi; qa-web-intelligence 87/87, qa-browser 121/122 (1 elle). Ölçümler pakete eklendi; tarayıcı ölçümü yenilendi; WI-17 eklendi. Yukarıdaki "Kaldığı yer" bölümü geçersiz. Sonuç: `PHASE_25_REPORT.md`.
- Açık doğrulama: `cargo test --workspace` son kodda tamamlanmadı (bellek nedeniyle durduruldu). 7. maddedeki "647 / 0" iki koşunun toplamıdır (644 geçti + 2 hata → düzeltme sonrası `s-persistence` 35/35).
