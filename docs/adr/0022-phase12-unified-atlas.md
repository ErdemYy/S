# ADR-0022 — Phase 12 Unified System Atlas (`s-atlas`) and spatial rooms

- **Durum:** Kabul edildi (kullanıcı onayı, 2026-12-05)
- **Tarih:** 2026-12-04
- **İlgili:** ADR-0003 (frontend güvenilmez), ADR-0007 (uydurma veri yok), ADR-0008 (3D render kuralları), ADR-0012 (React), ADR-0013 (sistem okuyucuları), ADR-0014 (proje runtime kanıtı), ADR-0015 (Workspaces), ADR-0017 (AI), ADR-0018 (Knowledge), ADR-0019 (Automation), ADR-0020 (Activity), ADR-0021 (Assistant)

## Bağlam
Onaylı System Atlas ekranı (Phase 01B.2) demo verisiyle çiziliyordu. Native sürümde yalnız ön yüz mağazalarından derlenen bir ilişki listesi vardı (`system/atlasLive.ts`). Her modül kendi verisini tutuyordu, ama ortak bir kimlik, kanıt ve güven sözleşmesi yoktu. Aynı varlık (ör. bir süreç) birden çok yerde farklı adla görünebiliyordu.

Phase 12 ihtiyaçları:
- Tek bir birleşik harita.
- Her ilişkinin doğrulanabilir bir dayanağı olması.
- Sınırlı (bounded) sorgular.
- Proje Görev Atlası.
- Altı Workspaces odasının gerçek 3D sahneye dönüşmesi.

Bunlar için yeni collector yazılmamalıydı.

## Karar
1. **Yeni crate `s-atlas`.**
   - Saf bir grafik çekirdeğidir. Bağımlılıkları yalnız `serde` ve `specta`; I/O, Windows API, SQL veya dosya erişimi yok.
   - Veri kabuktan `AtlasSource` trait'i ile gelir (`ShellAtlasSource`, `apps/desktop/src-tauri/src/atlas_cmd.rs`). Bağımlılık tersine çevrilir, döngü oluşmaz; `s-assistant`'ın `AssistantHost` deseniyle aynıdır.
2. **Yeni collector yok.** Kaynak yalnız engine'lerin mevcut okuyucularıdır:
   - System Engine **önbellekteki** çerçeveleri (`Engine::cached_frames`): Atlas kendisi örnekleme yapmaz. Atlas ekranı açıkken mevcut abonelik mekanizmasıyla konular `slow` hızda örneklenir.
   - Projects `runtime_all` (ADR-0014 kanıt kuralları).
   - Workspaces kayıtları ve doğrulanmış açık pencereler.
   - Storage son taramaları.
   - AI hook oturumları.
   - Knowledge'ın kendi sınırlı grafiği (≤ 600).
   - Automation tanımları ve çalıştırma kayıtları.
   - Focus oturumları (son 7 gün).
   - Asistan için yalnız sağlayıcı adı ve bekleyen onay sayısı.
3. **Sözleşme.**
   - Düğüm alanları: `id`, `kind`, `layer`, `name`, `module`, `state` (live/stale/idle/unavailable), `observedAt`, `projectId`, `confidence`, `href`, `facts`, `count`.
   - Kenar alanları: `id = rel|from|to`, `rel`, `from → to`, `evidence` (observed/declared/inferred), `confidence` (certain/probable/unknown), `module`, `basis` (i18n anahtarı, doğrulanabilir dayanak), `observedAt`, `stale`.
   - Katman durumu: live/empty/notSampled/unavailable.
4. **Kanonik kimlikler.**
   - Biçim: `önek:parça`. `parça` güvenli karakter kümesindeyse (≤ 64) olduğu gibi kalır, değilse FNV-1a özetine dönüşür.
   - Süreç kimliği `proc:<pid>-<başlangıç ms>` biçimindedir; PID yeniden kullanımı ayrı düğüm verir.
   - Aynı varlığı iki modül bildirirse tek düğüm olur. Birleştirmede en güçlü durum ve güven, en yeni gözlem kalır.
5. **Doğruluk kuralları.**
   - Kaynağı olmayan ilişki çizilmez. Projects motorunun "Probable" kanıtı `inferred/probable` olarak gösterilir.
   - Gözlem penceresi (30 sn) geçmiş çalışma zamanı düğümü `stale` olur; gözlenmiş kenar `probable`'a düşer.
   - Kaynağı okunamayan katman `unavailable` / `notSampled` olur; UI 0 göstermez.
   - Sarkan ve kendine dönen kenarlar atılır.
6. **Sınırlı sorgu (`atlas_get_graph`).**
   - Filtreler: katman, boşta düğümleri gösterme, arama (TR katlama), komşuluk (1–3 adım; hub'lardan (bilgisayar, birim, departman, sağlayıcı, monitör, grup, asistan) geçmez), proje görev görünümü (2 adım).
   - Sınır 20–600 düğüm (varsayılan 400). Kalabalık türler adil paya bölünür; kalan **sayılı grup düğümüne** dönüşür, sessizce düşürülmez. Sabitlenen düğümler gruplanmaz.
   - Anlık görüntü önbelleği 1,5 sn'dir.
   - Düğüm ayrıntısı en fazla 200 ilişki döndürür.
7. **Gizlilik.**
   - Adlar yalnız görüntü metnidir. Yol görünümlü değerler son bileşene indirgenir; kontrol karakterleri temizlenir.
   - Belge içeriği, pencere başlığı, istem ve sohbet metni grafiğe girmez.
   - İzin geri alındığında düğümler kaybolur; `atlas_get_node` `notFound` döner. Knowledge kaynağı ve proje kökü kaldırma anlık görüntüyü hemen geçersiz kılar; diğer silmeler sonraki anlık görüntüde (≤ 1,5 sn) yansır.
8. **UI.**
   - Onaylı Atlas görsel dili (`at-*`, kanıt çizgileri) korunur.
   - Yerleşim Knowledge'ın deterministik kuvvet motorudur; `components/forceLayout.ts` paylaşımlı modülüne taşındı. Katmanlar sektör çapalarına çekilir; merkez düğüm (bilgisayar, keşfedilen düğüm veya proje) sabittir ve sonuç yeniden ölçeklenmez, böylece sektör etiketleri anlamını korur.
   - Animasyon döngüsü yoktur ve yerleşim şekil başına bir kez hesaplanır.
   - Erişilebilir 2D liste görünümü vardır.
   - Düğümden gerçek S ekranına gidilir (`href` → `safeHref`).
9. **Odalar (12D).**
   - Altı oda tek paylaşımlı runtime + kit ile (aynı ölçek, malzeme, ışık kuralları) gerçek three.js sahnesidir. Yeni motor, indirilen model veya doku yok.
   - Lazy yüklenir, render yalnız değişimde olur, gizliyken ve boştayken sıfır kare çizilir. Oda değişiminde tüm WebGL kaynakları serbest bırakılır.
   - Kamera başlangıç ve sıfırlama konumu OrbitControls uzaklık sınırlarının hemen içine çekilir (sınırda duran yarıçap sönümlü güncellemede sonsuz kare döngüsü yaratıyordu; Phase 12'de ölçüldü ve düzeltildi).
   - Her nesnenin işlevi mevcut bir S yeteneğine bağlıdır: çalışma alanı etkinleştirme akışı, proje araçları, rota. Gerçek işlevi olmayan nesne "dekor" etiketlidir.
   - Seçim hiçbir şey başlatmaz. AI CLI açmak onay ister.
   - 3D denetçi ile 2D alternatif aynı tabloyu kullanır.

## Sonuçlar
- İki yeni READ_ONLY komut: `atlas_get_graph`, `atlas_get_node`. Her biri `allow-*` izni ve `COMMAND_RISK` etiketi taşır.
- Şema değişikliği yok; CSP, capability ve izin genişlemesi yok.
- MODULE_CATALOG: `s-atlas` katman 5'te listelenir (yalnız kabuk tarafından beslenir; kendisi hiçbir S crate'ine bağımlı değildir).
- Bilinen sınırlar:
  - Docker kaynak tüketimi (DOCKER-01).
  - Uygulama → süreç ilişkisi yalnız S'nin doğruladığı açık pencerelerden kurulur.
  - Knowledge grafiğinin 600 düğüm sınırı Atlas'a da yansır.
  - GPU donanım düğümüne Hardware Lab'den bağlantı yok (adaptör kimliği gerekir).
