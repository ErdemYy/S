# ADR-0010 — Windows araç zinciri: MSVC (VS 2022 Build Tools) ve pnpm

- **Durum:** Kabul edildi (Phase 00)

## Karar
- Rust hedefi `x86_64-pc-windows-msvc` (rustup stable).
- C++ derleyici/bağlayıcı: **Visual Studio 2022 Build Tools** (VCTools iş yükü, x64 araçları, MSVC 14.44, Windows 11 SDK 10.0.26100). VS 2026 Build Tools winget'te mevcut olsa da Tauri belgeleri ve Rust MSVC entegrasyonunda en çok doğrulanmış sürüm 2022'dir.
- **Kullanıcı kararı (Phase 00A, 2026-11-29):** Mevcut VS 2022 Build Tools kullanılacaktır; **VS 2026 kurulmayacaktır.** Bu kararın değişmesi yeni bir ADR gerektirir.
- JS paket yöneticisi: **pnpm** (sıkı bağımlılık çözümü, disk verimliliği; makinede kurulu).
- Node.js: makinedeki mevcut sürüm (v26) kullanılır; `package.json` `engines` alanı Phase 02'de sabitlenir.

## Sonuçlar
- `pnpm tauri info` Phase 00'da tüm ön koşulları doğruladı. Phase 00A'da bu araç zinciriyle release derlemesi başarılı oldu (bkz. PHASE_00_REPORT).
- GNU hedefi (`-gnu`) kullanılmaz: WebView2/Win32 SDK uyumluluğu MSVC ile resmi destekli.
