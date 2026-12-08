# ADR-0029 — Phase 19 Unified Experience & Cross-module Integration

- **Durum:** Önerildi (Phase 19 kabulünde karara bağlanır)
- **Tarih:** 2026-12-07
- **İlgili:** ADR-0003 (ön yüz güvenilmez), ADR-0006 (iki adımlı işlemler), ADR-0007 (uydurma veri yok), ADR-0022 (Atlas), ADR-0023 (Island), ADR-0026 (Voice), ADR-0027 (Remote — doğrulanmadı, kapalı), ADR-0028 (Personal Intelligence)
- **Belge:** `docs/UNIFIED_INTEGRATION_MATRIX.md`

## Bağlam
Phase 18 sonunda modüller tek tek çalışıyor ama aynı kavram farklı yerlerde farklı tanımlanıyordu: "aktif proje" için Home ön yüzü, Island ve S Command ayrı kurallar kullanıyordu. Bekleyen onaylar her ekranda ayrı duruyordu. Gizlilik ayarları modüllere dağılmıştı. Kişisel Zekâ'nın Island/Atlas ayarlarının hiçbir etkisi yoktu. Island'daki Assistant taslağı pencere yok edilince kayboluyordu.

## Karar
1. **Tek bağlam, yeni motor yok.** Saf kurallar `s-intelligence::unified` içinde: aktif proje kuralı, akış tekilleştirme, onay sıralaması, gizlilik durumu, tipli bağlantı doğrulaması ve kişisel katman.
   - Aktif proje sırası: Focus → etkin çalışma alanı → son kullanılan. Gerekçe (`basis`) kullanıcıya gösterilir.
   - Kabuk (`unified_cmd.rs`) bu kurallara yalnız mevcut motorların salt okunur API'lerinden veri verir. Yeni toplayıcı, tarayıcı veya ikinci saklama yok.
   - Ön yüzde tek abone deposu vardır: `core/context.ts`. Motor olaylarıyla debounce edilir; yalnız abone varken ve pencere görünürken okur.
2. **Merkez yalnız gösterir.** Etkinlik, Onay, Gizlilik ve Çalışma planları `#/center` altında toplanır.
   - Onay dizininde jeton yoktur. Karar, işlemin sahibi olan ekranda verilir ve sahip motor kendi tek kullanımlık planını yeniden doğrular.
   - Toplu onay yoktur. Uzak onay "güvenlik nedeniyle kapalı" olarak gösterilir.
   - Çalışma alanı ve model indirme onayları satır içidir (sıra yok).
3. **Etkinlik akışı türetilir.** Kaynaklar: Timeline, bekleyen onaylar, önbellekteki sistem uyarıları ve kullanıcının açtığı öneriler.
   - Uygulama/pencere başlığı satırı akışa girmez. Ses kaydı ve mesaj içeriği hiçbir zaman girmez.
   - Okunmadı işareti yalnız ileri gider (`unified.activity_seen` meta anahtarı).
4. **Gizlilik Merkezi 11 kategoriyi gösterir.** Her kategori gerçek durumunu ve onu değiştiren denetimin tipli rotasını taşır; açıklama metinleri arayüzde sabittir.
   - Bir izni kaldırmak motor düzeyinde etkilidir: kişisel arama, bağlam, Atlas ve Assistant aynı anda kesilir.
   - Kişisel Zekâ'daki her değişiklik Atlas önbelleğini düşürür.
5. **Kişisel katmanlar kullanıcıya bağlıdır.**
   - **Atlas:** Profil, Tercih, Hafıza, Karar, Hedef ve Aşama düğümleri ile Prefers, Remembers, Pursues, Step ve EvidencedBy ilişkileri. Etiketler kategori adıdır, hiçbir zaman hafıza metni değildir. Kanıt hedefi grafikte yoksa kenar düşer. Katman ayarla kapatılabilir ve görünümde gizlenebilir.
   - **Island:** ayrı "Kişisel" sekmesi yalnız sayı ve devam edilecek projeyi gösterir; kompakt kapsül kişisel veri okumaz. Varsayılan kapalıdır.
6. **Island oturumu kabuk belleğindedir.** Taslak (≤ 4000 karakter) ve geçici sohbet kimliği Hub'da tutulur, diske yazılmaz.
   - "S'de devam et" kapalı `Route::AssistantSession` ile çalışır: sohbet varsa `#/assistant/c/<id>` açılır, yoksa taslak yüzde-kodlu olarak önceden doldurulur ve gönderilmez.
7. **Derin bağlantılar tiplidir.** Rust `valid_href` yalnız `#/` ile başlayan güvenli bölümleri kabul eder, ön yüz `safeRoute` aynı kuralı uygular. Dosya yolu, URL veya kabuk komutu hiçbir zaman bağlantı olamaz.
8. **Sesli giriş** Home, AI Center ve Otomasyon'da mevcut S Voice motorunu kullanır (`voice_start("button")` → Assistant). Yeni mikrofon yolu yoktur. Ses yüksek riskli bir işlemi onaylayamaz.

## Sonuçlar
- **Yeni IPC komutları (9):**
  - `unified_get_context`, `unified_list_activity`, `unified_mark_activity_seen`, `unified_list_approvals`, `unified_get_privacy`, `unified_search_personal`: yalnız MAIN.
  - `unified_island_personal`, `desktop_island_session_get`, `desktop_island_session_set`: yalnız ISLAND.
  - Hepsinin risk etiketi var; girdi doğrulaması ve negatif test eklendi.
- **Yeni bağımlılık yok.** Şema değişmedi; yalnız yeni bir meta anahtarı eklendi.
- **Phase 17 durumu değişmedi.** Uzak erişim kilitli, yeni kişisel veri mobile açılmaz.
- **Açık maddeler** `docs/QA_OPEN_ITEMS.md` › Phase 19 (UNI-01…) altında.
