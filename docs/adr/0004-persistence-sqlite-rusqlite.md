# ADR-0004 — Kalıcılık: SQLite (rusqlite, bundled) + FTS5

- **Durum:** Kabul edildi (Phase 00)

## Karar
Tek yerel SQLite veritabanı; `rusqlite` (`bundled` özelliğiyle sabit SQLite sürümü, FTS5 dahil); WAL modu; migration'lar `s-persistence` içinde sürümlü SQL dosyaları. Erişim yalnızca Rust tarafındadır.

## Gerekçe
- Senkron, küçük, olgun; async ORM (sqlx) gereksiz karmaşıklık ve derleme zamanı DB bağımlılığı getirir.
- FTS5, Knowledge için ayrı arama motoru ihtiyacını ilk aşamada ortadan kaldırır (`unicode61 remove_diacritics 2` ile Türkçe dostu normalize; `İ/ı` için uygulama katmanında ek normalize).
- `tauri-plugin-sql` reddedildi: frontend'e SQL çalıştırma yetkisi verir (ADR-0003).

## Sonuçlar
- ⚠️ Çok büyük indekslerde FTS5 sınırları — gerekirse `tantivy`'ye geçiş ayrı ADR ile (U-05/U-06 ile birlikte Phase 08).
- ⚠️ Uzun sorgular `spawn_blocking`/ayrı bağlantıda çalışmalı.
