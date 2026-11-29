# S — Personal Command Center

S, Windows 11 için local-first, modüler, güvenli ve hafif bir **Personal Command Center**: projeler, çalışma ortamları, sistem durumu, depolama, bilgi, otomasyonlar ve yapay zekâ araçları tek bir **Spatial Command Center** deneyiminde birleşir.

> **Durum:** Phase 00 kapandı. Phase 01A (Brand Identity & Design Foundation) incelemede. Henüz kullanılabilir bir uygulama yok. Raporlar: [Phase 00](docs/reports/PHASE_00_REPORT.md) · [Phase 01A](docs/reports/PHASE_01A_REPORT.md). Tasarım incelemesi: [Brand Review Studio](design/studio/README.md).

## İlkeler
Gerçek veri (uydurma yok) · Local-first · İzin önce · Zarar vermez · Hafif · Klavye hızında · Özgün tasarım. Ayrıntı: [PRODUCT_VISION](docs/PRODUCT_VISION.md).

## Belgeler

| Alan | Belge |
|---|---|
| Ürün | [Vizyon](docs/PRODUCT_VISION.md) · [Gereksinimler](docs/PRODUCT_REQUIREMENTS.md) · [Modül kataloğu](docs/MODULE_CATALOG.md) · [Yol haritası](docs/ROADMAP.md) |
| Mimari | [Mimari](docs/ARCHITECTURE.md) · [Veri modeli](docs/DATA_MODEL.md) · [IPC sözleşmeleri](docs/IPC_CONTRACTS.md) · [Entegrasyon yetenekleri](docs/INTEGRATION_CAPABILITIES.md) · [ADR'ler](docs/adr/README.md) |
| Güvenlik | [Güvenlik modeli](docs/SECURITY_MODEL.md) · [Gizlilik modeli](docs/PRIVACY_MODEL.md) |
| Kalite | [Performans bütçesi](docs/PERFORMANCE_BUDGET.md) · [Test stratejisi](docs/TEST_STRATEGY.md) · [Risk kaydı](docs/RISK_REGISTER.md) |
| Tasarım | [Marka kimliği](docs/BRAND_IDENTITY.md) · [Manifesto](docs/DESIGN_MANIFESTO.md) · [Tasarım sistemi](docs/DESIGN_SYSTEM.md) · [İkonografi](docs/ICONOGRAPHY.md) · [Ekran envanteri](docs/SCREEN_INVENTORY.md) · [Etkileşim modeli](docs/INTERACTION_MODEL.md) · [Brand Review Studio](design/studio/README.md) |
| Geliştirme | [Ortam](docs/ENVIRONMENT.md) · [Graphify](docs/GRAPHIFY.md) · [CLAUDE.md](CLAUDE.md) |

## Depo yapısı

```
docs/        ürün, mimari, güvenlik, tasarım belgeleri; adr/; reports/
design/      tokens/ (token kaynağı + üreteç) · brand/ (logolar, ikonlar) · fonts/ (OFL) · studio/ (Brand Review Studio) · references/
spikes/      izole teknik denemeler (ürün kodu değil)
apps/, crates/  — Phase 02'den itibaren
```

## Geliştirme ön koşulları
Windows 11 x64, Rust stable (MSVC), VS 2022 Build Tools (C++ + Windows SDK), WebView2, Node.js + pnpm, Graphify. Ayrıntı ve bilinen engeller: [ENVIRONMENT](docs/ENVIRONMENT.md).
