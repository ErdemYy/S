# spikes/tauri-smoke — Phase 00 araç zinciri testi

**Ürün kodu değildir.** Amaç: Windows 11 + MSVC + WebView2 + Tauri 2 zincirinin bu makinede derlenip çalıştığını ve S'nin IPC sınır kalıbını (eklentisiz, CSP'li, Rust tarafında doğrulama) doğrulamak.

İçerik:
- `src-tauri/src/lib.rs` — `smoke_ping` (girdi doğrulamalı) ve `smoke_report` (yalnızca `S_SMOKE_REPORT` ortam değişkeni ayarlıysa sonucu o dosyaya yazar, boyut sınırlı) komutları + 4 birim testi.
- `src/main.ts` — pozitif ve negatif IPC çağrısı, ardından sonucu `smoke_report` ile native tarafa bildirme (otomatik doğrulama için).
- `create-tauri-app 4.7.5` `vanilla-ts` şablonundan türetildi; `opener` eklentisi kaldırıldı, `withGlobalTauri: false`, CSP tanımlı, bundle kapalı.

Çalıştırma:
```powershell
pnpm install
cargo test --manifest-path src-tauri/Cargo.toml   # Rust birim testleri
pnpm build                                         # frontend
pnpm tauri build --no-bundle                       # release ikilisi
```

Sonuçlar: [PHASE_00_REPORT](../../docs/reports/PHASE_00_REPORT.md) §8 ve [PERFORMANCE_BUDGET](../../docs/PERFORMANCE_BUDGET.md) §6. Smart App Control açıkken Rust derlemesi engellenir (bkz. `docs/ENVIRONMENT.md` §4).

Phase 02'de gerçek uygulama `apps/desktop` altında sıfırdan kurulduğunda bu klasör silinebilir.
