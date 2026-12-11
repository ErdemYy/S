# ADR-0037 — Phase 25 S Web Intelligence: onaylı plan, sabit IP'li güvenli fetcher, kaynaklı rapor

- **Durum:** Kabul edildi (teknik kapsam; Phase 25, 2026-12-11)
- **Tarih:** 2026-12-10
- **İlgili:**
  - ADR-0003 (tipli IPC), ADR-0005 (sırlar), ADR-0006 (onay jetonu), ADR-0007 (uydurma veri yok),
  - ADR-0018 (Knowledge ayrıştırıcısı), ADR-0021 / ADR-0035 (dış gönderim onayı, tek istek API'si),
  - ADR-0030 (yedek), ADR-0031 (modül kaydı), ADR-0036 (S Browser geçidi).
- **Belgeler:** `docs/WEB_INTELLIGENCE_ARCHITECTURE.md`, `docs/RESEARCH_PROVIDER_MATRIX.md`, `docs/WEB_INTELLIGENCE_SECURITY_MODEL.md`.

## Bağlam
Kullanıcı kaynaklı internet araştırması, akademik ve teknik kaynak incelemesi, koleksiyonlar ve rapor istiyor. Ağa çıkan her bileşen SSRF, veri sızıntısı, ücretli kota tüketimi ve prompt injection riski taşıyor. S'de zaten şunlar var:
- tarayıcı (Phase 24),
- tek istek model API'si ve onayı (Phase 23),
- yalıtılmış belge ayrıştırıcısı (Phase 08).
Bunların ikincisi yazılmamalı.

## Karar
1. **Yeni crate `s-research` (katman 4):** saf motor ve kendi ağ istemcisi. Hiçbir S crate'ine bağlı değildir (yalnız `s-persistence`, `s-security`). Assistant, Knowledge, Projects, Atlas ve Browser ile ilişkiyi kabuk (`research_cmd.rs`) kurar.
2. **Plan → onay → çalıştırma:**
   - Deterministik plan sorguların tam metnini, sağlayıcıları, hostları ve bütçeyi gösterir.
   - Onay jetonu tek kullanımlıktır ve planın SHA-256 özetine bağlıdır.
   - Plan genişlerse yeni onay gerekir.
   - Aynı anda tek araştırma çalışır.
   - Bütçe dolarsa araştırma `Partial` olur; sınırsız arka plan işi yoktur.
3. **Güvenli fetcher:**
   - S adı kendisi çözümler; bütün adresler genel değilse reddeder.
   - Doğrulanan IP'ye bağlanır, TLS'i bunun üzerinde kurar (rustls + Windows sertifika doğrulayıcı).
   - Yönlendirmede her adımı yeniden denetler.
   - Boyut, sıkıştırma, süre ve istek sınırlıdır; proxy ve çerez yoktur.
   WinHTTP yerine bu yapı seçildi, çünkü WinHTTP'nin kendi çözümlemesi denetimle bağlantı arasında DNS rebinding penceresi bırakıyor.
4. **Sağlayıcılar:**
   - Uygulananlar: Brave, Tavily, OpenAlex, Crossref, arXiv, GitHub; yalnız resmî API ve sabit istek biçimiyle.
   - Brave sonuçları koşullar gereği yalnız bellekte tutulur.
   - PubMed ve Semantic Scholar uygulanmadı: belgeleri okunamadı. AI web arama araçları maliyet ve veri paylaşımı nedeniyle uygulanmadı. Arama motoru kazıma yoktur.
   - Başarısız sağlayıcının yerine izinsiz başka bir sağlayıcı kullanılmaz.
5. **Model:**
   - İkinci bir sağlayıcı sistemi yoktur. Assistant'ın `visual_plan` / `visual_run` API'si görüntüsüz kullanılır.
   - Kaynaklar güvenilmez veri olarak çitlenir. Çıktının atıfları arka uçta denetlenir: bilinmeyen kimlik kaldırılır, alıntı kaynakta aranır.
   - Local Intelligence sentez yapmaz; deterministik rapor her zaman mümkündür.
6. **Kalıcılık:**
   - Şema v13: `research_sessions` (JSON + özet), `research_collections`, `research_texts` (ayrı, kapatılabilir, yedeğe girmez), `research_settings`.
   - Yedekte `research` kategorisi (AddMissing).
7. **Entegrasyonlar yalnız taslak veya bağlantı üretir** (Assistant, Voice, Vision, S Command, S Browser). Gizli pencere gönderemez. Knowledge'a kaydetmek açık kullanıcı eylemidir.
8. **Modül:** `research`, isteğe bağlı. Yetenekler: `research.read`, `research.search` (Confirm), `research.share` (Confirm).

## Sonuçlar
- Yeni bağımlılıklar `rustls` (ring sağlayıcısı) ve `rustls-platform-verifier`; ring'in ISC lisansı izin listesine eklendi (MIT eşdeğeri, OSI). Diğer kullanılan paketler zaten bağımlılık grafiğindeydi.
- Proxy arkasındaki ağlarda araştırma çalışmaz (WI-05). Post-kuantum anahtar değişimi yok (WI-07).
- Otomatik QA yerel fikstürlerle yapıldı. Anahtarsız dört sağlayıcı ve bir RFC sayfası gerçek ağda elle bir kez denendi; Brave, Tavily ve genel site doğrulaması MANUAL (WI-01).
- Şema sürümü 13'e çıktı. Eski QA paketlerindeki şema beklentisi tek satırla güncellendi.

## Reddedilen seçenekler
- **WinHTTP ile önce çözümleyip sonra bağlanmak:** TOCTOU / DNS rebinding penceresi bırakır.
- **reqwest/ureq:** Ek bağımlılık getirir; IP sabitleme ve sınırlar kendi kodumuzda daha denetlenebilir.
- **Görünmez WebView ile JavaScript'li sayfa çekmek:** S Browser'ın güvenlik sınırını ve bellek bütçesini bozar. Bunun yerine kullanıcı sayfayı S Browser'dan gönderir.
- **AI web arama araçları:** Ücretli, sorguyu modele verir, atıf denetimi zayıflar.
