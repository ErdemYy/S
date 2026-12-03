# S — Belge dizini (Türkçe)

> Bu dosya projenin Phase 00–03 dönemindeki teknik README'sidir; ana README artık depo kökündedir ([English](../README.md) · [Türkçe](../README.tr.md)).

S, Windows 11 için local-first, modüler, güvenli ve hafif bir **Personal Command Center**: projeler, çalışma ortamları, sistem durumu, depolama, bilgi, otomasyonlar ve yapay zekâ araçları tek bir **Spatial Command Center** deneyiminde birleşir.

> **Durum (2026-12-03):** Phase 00–07, 03R ve 03S kabul edildi; güncel public alpha `v0.4.0-alpha.1` (önceki: `v0.3.0-alpha.1`, `v0.2.0-alpha.1`, `v0.1.0-alpha.2`, `v0.1.0-alpha.1`). Faz raporları: [reports/](reports/).

## İlkeler
Gerçek veri (uydurma yok) · Local-first · İzin önce · Zarar vermez · Hafif · Klavye hızında · Özgün tasarım. Ayrıntı: [PRODUCT_VISION](PRODUCT_VISION.md).

## Belgeler

| Alan | Belge |
|---|---|
| Ürün | [Vizyon](PRODUCT_VISION.md) · [Gereksinimler](PRODUCT_REQUIREMENTS.md) · [Modül kataloğu](MODULE_CATALOG.md) · [Yol haritası](ROADMAP.md) |
| Mimari | [Mimari](ARCHITECTURE.md) · [Veri modeli](DATA_MODEL.md) · [IPC sözleşmeleri](IPC_CONTRACTS.md) · [Entegrasyon yetenekleri](INTEGRATION_CAPABILITIES.md) · [ADR'ler](adr/README.md) |
| Güvenlik | [Güvenlik modeli](SECURITY_MODEL.md) · [Gizlilik modeli](PRIVACY_MODEL.md) |
| Kalite | [Performans bütçesi](PERFORMANCE_BUDGET.md) · [Test stratejisi](TEST_STRATEGY.md) · [Risk kaydı](RISK_REGISTER.md) |
| Tasarım | [Marka kimliği](BRAND_IDENTITY.md) · [Manifesto](DESIGN_MANIFESTO.md) · [Tasarım sistemi](DESIGN_SYSTEM.md) · [İkonografi](ICONOGRAPHY.md) · [Ekran envanteri](SCREEN_INVENTORY.md) · [Etkileşim modeli](INTERACTION_MODEL.md) · [Brand Review Studio](../design/studio/README.md) |
| Geliştirme | [Ortam](ENVIRONMENT.md) · [Graphify](GRAPHIFY.md) · [CLAUDE.md](../CLAUDE.md) |

## Depo yapısı

```
docs/        ürün, mimari, güvenlik, tasarım belgeleri; adr/; reports/
design/      tokens/ (token kaynağı + üreteç) · brand/ (logolar, ikonlar) · fonts/ (OFL) · studio/ (Brand Review Studio) · references/
spikes/      izole teknik denemeler (ürün kodu değil)
apps/, crates/  — Phase 02'den itibaren
```

## Geliştirme ön koşulları
Windows 11 x64, Rust stable (MSVC), VS 2022 Build Tools (C++ + Windows SDK), WebView2, Node.js + pnpm, Graphify. Ayrıntı ve bilinen engeller: [ENVIRONMENT](ENVIRONMENT.md).
