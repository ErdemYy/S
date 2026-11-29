# ADR-0007 — Veri erişilebilirliği ve köken

- **Durum:** Kabul edildi (Phase 00)

## Bağlam
Ürün ilkesi P1: sahte değer, uydurma grafik, var olmayan ajan aktivitesi yasak. Birçok veri (sıcaklık, abonelik limiti, AMD sensörleri) donanıma/izne bağlı olarak erişilemez.

## Karar
- Her gösterilebilir değer `Availability<T>` (`Available | Stale | Unknown | Unavailable | PermissionRequired`) ve `Provenance { source, method, sampled_at }` taşır.
- Frontend hiçbir değeri tahmin etmez, varsayılan 0 göstermez, enterpolasyonla boşluk doldurmaz.
- Mock IPC katmanı geliştirmede kullanılabilir, ancak ekranda zorunlu "MOCK DATA" rozetiyle.
- Desteklenen entegrasyonlar [INTEGRATION_CAPABILITIES](../INTEGRATION_CAPABILITIES.md) matrisinde tanımlanır; matriste olmayan veri gösterilmez.

## Sonuçlar
- ✅ Kullanıcı güveni; her sayı denetlenebilir.
- ⚠️ Daha fazla UI durumu tasarlanmalı (DESIGN_SYSTEM §8: AvailabilityValue, ProvenanceInspector).
