# ADR-0008 — 3D isteğe bağlı, lazy ve talep üzerine render

- **Durum:** Kabul edildi (Phase 00)

## Karar
- Three.js + React Three Fiber yalnızca 3D görünüm açıldığında dinamik import ile yüklenir; ana bundle'a girmez.
- `frameloop="demand"`; animasyon yalnızca etkileşim veya gerçek veri değişiminde.
- Pencere gizli/simge durumunda, sekme görünmezken veya kullanıcı başka odadayken Canvas **unmount** edilir (yalnız durdurulmaz).
- Pil modu, reduced motion ve düşük donanım tespitinde 3D varsayılan kapalı; her 3D görünümün 2D/liste eşi vardır (P7).

## Sonuçlar
- ✅ PB-11 ve boşta CPU/GPU bütçeleri korunur.
- ⚠️ Yeniden mount maliyeti (sahne kurulumu) — varlıklar küçük tutulur, önbelleklenir.
