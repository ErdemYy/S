# Phase 12 — İlerleme (READY FOR REVIEW, 2026-12-05)

- **Dal:** `feature/phase-12-atlas`. Commit ve push yok (kullanıcı onayı bekleniyor). Sürüm yok; `v0.9.0-beta.1` yalnız Phase 12 + 13 birlikte kabul edilince.
- **Rapor:** `PHASE_12_REPORT.md`.

## Yapılanlar
1. Phase 11 kapanışı tamamlandı: main push edildi, `v0.8.0-alpha.1` kaynak pre-release, CI ve CodeQL yeşil.
2. `s-atlas` saf grafik çekirdeği (ADR-0022) ve kabukta `ShellAtlasSource`. Yeni collector yok.
   - İki READ_ONLY komut: `atlas_get_graph`, `atlas_get_node`.
3. Canlı Birleşik Sistem Atlası ekranı (harita + erişilebilir liste) ve Proje Görev Atlası.
4. Altı Workspaces odası paylaşımlı runtime ile gerçek 3D sahne. Nesneler mevcut yeteneklere bağlı; işlevsizler "dekor". Her odada 2D alternatif.
5. Hardware Lab ve AI Office'ten Atlas bağlantısı. AI Office'te yanıt bekleyen oturum göstergesi.
6. Yaşayan Ana Sayfa (yalnız gerçek veri). "Asistana sor" bağlantıları Storage, Automations ve Timeline'da; soru yalnız ön-doldurulur.
7. Gerçeklik denetimi: Settings → About'ta tüm kaynaklar native; canlı ekranlarda "Demo verisi" çipi yok.
8. Doğrulama sırasında bulunan ve düzeltilen hatalar:
   - Grup düğümleri `limit`'i aşıyordu (20 → 27).
   - Üç oda boştayken sürekli kare çiziyordu (kamera uzaklık sınırında; Workspaces boşta CPU %3,79).
   - Atlas yerleşimi yeniden ölçekleme yüzünden sektörlerden kopuyordu.
   - Knowledge kaynağı / proje kökü kaldırma, Atlas önbelleğini hemen geçersiz kılmıyordu.
9. Testler:
   - qa-atlas-spatial 96/96, qa-workspaces 68/68, qa-native 107/107 + 3 MANUAL.
   - Workspace `cargo test` geçti, birim testleri 30/30.

## Kalan
- Kullanıcı görsel ve fare QA'sı (ATL-01, ATL-02).
- Kullanıcı kararı: ACCEPTED → commit, `main` birleşimi (Phase 13 sonrasında beta).
