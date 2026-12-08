# ADR-0028 — Phase 18 Personal Intelligence Pro (`s-intelligence`)

- **Durum:** Önerildi (Phase 18 kabulünde karara bağlanır)
- **Tarih:** 2026-12-07
- **İlgili:** ADR-0003 (ön yüz güvenilmez), ADR-0005 (gizli bilgi), ADR-0006 (iki adımlı işlemler), ADR-0007 (uydurma veri yok), ADR-0018 (Knowledge), ADR-0020 (Timeline & Focus), ADR-0021 (Assistant, dış gönderim onayı), ADR-0022 (Atlas), ADR-0025 (Orchestration), ADR-0027 (Remote — doğrulanmadı, kapalı)
- **Belge:** `docs/PERSONAL_INTELLIGENCE.md`

## Bağlam
S'nin modülleri (Projects, Workspaces, Timeline/Focus, AI Center/Orchestration, Automation, Knowledge, System) kendi kayıtlarını tutuyor ama kullanıcının açıkça söylediği tercihleri, proje kararlarını, "nerede kalmıştım" sorusunu ve günlük özeti birleştiren bir katman yok. Bu katman kişisel veriye en yakın parçadır: gözetim, sahte verimlilik puanı, hafızanın talimat gibi yorumlanması ve dış modele sızma başlıca risklerdir.

## Karar
1. **Yeni crate `s-intelligence` (katman 4)**: yalnız `s-persistence` + `s-security`'ye bağlı saf motor. Diğer modüllerin verisini **okumaz**; kabuk `IntelSource` trait'ini (`intel_cmd.rs::ShellIntelSource`) mevcut motorların salt okunur API'leriyle doldurur. Yeni tarayıcı, gözlemci, toplayıcı yok; LLM ve vektör veritabanı gerekmez (kelime eşleşmesi + kural tabanlı sıralama).
2. **Hafıza = yalnız kullanıcının yazdığı veya onayladığı kayıt.** 11 kapalı kategori; S'nin önerileri (`suggested`) varsayılan **kapalı** (opt-in) ve onaylanana dek hiçbir yerde kullanılmaz. Öneriler yalnız S'nin kendi kayıtlarından (Focus oturumları, AI görevleri, Workspace etkinleştirmeleri) ve kanıtla.
3. **Hassas veri koruması:** kimlik bilgisi/token biçimi her zaman reddedilir; sağlık, finans, kimlik no., özel mesaj sınıfları yalnız kullanıcı kendisi yazıp açıkça onaylarsa saklanır; Assistant'tan gelen kayıtlarda onay yolu yoktur (reddedilir).
4. **Hafıza talimat değildir:** talimat benzeri metin işaretlenir (`instructionLike`) ve bağlam paketinden çıkarılır; bağlam paketi her zaman `external_allowed: false`. Kişisel komutlar Assistant'ta yalnız Local Intelligence ile yanıtlanır (dış sağlayıcı seçili olsa bile); kişisel araçlar `model_callable: false`; yerel turlar model geçmişine girmez. Phase 11 dış gönderim onayı değişmez/atlanmaz.
5. **Bağlam motoru:** bütçe (1500 karakter, ≤10 öğe), alaka + sabitleme + tazelik sıralaması, kaynak gösterimi, 180 gün sonra "eski" işareti. Mevcut istek her zaman saklı tercihten önce gelir; hafıza hiçbir izin vermez.
6. **Analitik dürüstlüğü:** yalnız ölçülen Focus süresi "çalışma"; AI görev süresi insan süresi değildir; uptime çalışma değildir; gözlenmeyen süre sıfır değildir; kapsama < %2 ise "yetersiz veri". Verimlilik puanı yok.
7. **Devam kartları, öneriler, otomasyon önerileri:** yalnız bağlantı (ilgili ekrana yönlendirir); hiçbir şey otomatik çalışmaz, etkinleşmez veya başlatılmaz. Öneriler kanıtlı, kapatılabilir ve susturulabilir.
8. **Depolama:** şema v12 — 5 ek tablo (`intel_memories`, `intel_history`, `intel_goals`, `intel_dismissals`, `intel_settings`), satır başına boyut sınırı (CHECK), motor sınırları (en çok 1000 etkin hafıza, 100 hedef). Geçmiş yalnız eylem + zaman tutar, metni tutmaz. SQLite şifresiz ve silme fiziksel silmeyi garanti etmez — Gizlilik görünümünde açıkça yazılır.
9. **Temizleme iki adımlı:** `intel_plan_clear` → 32-hex tek kullanımlık jeton (2 dk) → `intel_execute_clear`. Dışa aktarma JSON (yalnız kullanıcının kendi indirmesi).
10. **Remote:** kişisel araçlar uzak konuşma kapsamında yoktur; Phase 17 doğrulanmadığı için uzak erişim kapalı kalır.

## Sonuçlar
- Yeni dış bağımlılık yok (serde, serde_json, specta, rusqlite zaten ağaçta).
- Yeni ekran: Personal Intelligence Center (9 görünüm, yalnız masaüstü). Onaylı ekranlar yeniden tasarlanmadı; Home'a ayrı tembel yüklenen kart alanı eklendi.
- Island ve Atlas kişisel katmanı bu fazda uygulanmadı (ayar alanları var, varsayılan kapalı/etkisiz) — PI-xx açık maddeleri.
- Gerçek kullanıcı verisiyle uzun dönem doğruluğu (öneri eşikleri, devam planı kalitesi) MANUAL.
