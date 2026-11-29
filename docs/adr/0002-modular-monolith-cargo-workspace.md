# ADR-0002 — Modüler monolit, Cargo workspace crate'leri

- **Durum:** Kabul edildi (Phase 00)

## Bağlam
13 ürün yüzeyi ve ~12 native sorumluluk alanı var. Harici backend, mikroservis ve zorunlu Docker istenmiyor.

## Karar
Tek süreçli modüler monolit. Her engine ayrı bir crate (`crates/s-*`); katmanlı bağımlılık kuralı [MODULE_CATALOG](../MODULE_CATALOG.md) §1'de. Crate'ler yalnızca ilgili faz geldiğinde oluşturulur. IPC kabuğu (`apps/desktop/src-tauri`) engine'leri birleştirir ve iş mantığı içermez.

## Sonuçlar
- ✅ Derleme zamanında sınır zorlaması (crate görünürlüğü), bağımsız test, paralel derleme.
- ✅ Graphify ve `cargo tree` ile bağımlılık grafiği doğrulanabilir.
- ⚠️ Crate sayısı arttıkça derleme süresi; ortak bağımlılıklar `[workspace.dependencies]` ile sabitlenir.

## Alternatifler
- Tek crate içinde modüller: sınırlar disipline kalır, zorlanmaz.
- Yan süreç (sidecar) servisler: gereksiz karmaşıklık ve saldırı yüzeyi. Yalnızca PRIVILEGED yardımcı için (Phase 14) değerlendirilebilir.
