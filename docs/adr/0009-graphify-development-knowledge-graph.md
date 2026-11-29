# ADR-0009 — Graphify zorunlu geliştirme bilgi grafiği

- **Durum:** Kabul edildi (Phase 00)

## Karar
Graphify (`graphifyy` PyPI paketi, CLI `graphify`) proje deposunun mimari bilgi grafiğini üretmek için zorunlu geliştirme aracıdır. Grafik `graphify-out/` altında tutulur; her faz sonunda ve önemli kaynak değişikliklerinden sonra güncellenir. Kullanım kuralları [GRAPHIFY](../GRAPHIFY.md) ve `CLAUDE.md` içindedir. Graphify S ürününe gömülmez.

## Sonuçlar
- ✅ Claude CLI oturumları mimariyi grafik üzerinden sorgulayabilir (`graphify query`, MCP); modül sınırı ihlalleri ve import döngüleri (`graphify cycles`) görünür olur.
- ⚠️ Belge/semantik çıkarım LLM maliyeti taşır; kod çıkarımı (AST) ücretsizdir. Hassas içerik `.graphifyignore` ile hariç tutulur.
- ⚠️ Sürüm değişikliği riski (R-19) — sürüm ENVIRONMENT.md'de kayıtlıdır.
