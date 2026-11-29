# S — Test Stratejisi

İlke: **risk odaklı, anlamlı, doğrulanabilir.** Bir test çalıştırılmadıysa NOT_RUN, ortam engelliyse BLOCKED raporlanır; asla PASS gösterilmez.

## 1. Test katmanları

| Katman | Araç | Kapsam | Ne zaman |
|---|---|---|---|
| Rust birim | `cargo test` | Saf mantık: doğrulama, risk sınıflandırma, plan üretimi, ayrıştırıcılar (git, WSL çıktısı, CLI log), downsampling | Her değişiklik |
| Rust özellik-tabanlı | `proptest` | `ScopedPath` (traversal, `..`, UNC, `\\?\`, 8.3 adları, büyük/küçük harf, Unicode normalizasyonu), argüman kaçışı | security değişikliklerinde zorunlu |
| Rust entegrasyon | `cargo test` (`tests/`) + geçici dizinler (`tempfile`) | Gerçek dosya sistemi: junction/symlink davranışı, Geri Dönüşüm Kutusu, tarama iptali, SQLite migration | Her faz |
| Donanım/OS bağımlı | `#[ignore]` + `cargo test -- --ignored` (yerel) | PDH, NVML, WMI, Docker, WSL gerçek okumaları | Faz kapanışında, makinede |
| Sahte sağlayıcılar | Trait + fake impl | UI ve engine mantığı donanımdan bağımsız test edilir | Her zaman |
| Frontend birim/bileşen | Vitest + Testing Library | Bileşen durumları (E/L/X/P/U), `AvailabilityValue`, i18n, store'lar | Her değişiklik |
| Frontend görsel/etkileşim | Playwright (Vite + mock IPC) | Klavye akışları, ConfirmPlan, tema/dil, reduced motion, ekran görüntüsü regresyonu | Her faz |
| Uçtan uca (gerçek uygulama) | `tauri-driver` + WebDriver (msedgedriver) | Kritik akışlar: başlangıç, izin verme, tarama + iptal, temizlik onayı | Phase 02'de doğrulanacak; faz kapanışlarında |
| Performans | `scripts/measure.ps1` (Phase 02) | [PERFORMANCE_BUDGET](PERFORMANCE_BUDGET.md) ölçümleri | Faz kapanışı, release |
| Güvenlik | `cargo audit`, `cargo deny`, `pnpm audit`, negatif IPC testleri, log redaksiyon testi | Bağımlılık ve sınır testleri | CI + faz kapanışı |
| Erişilebilirlik | `@axe-core/playwright` + manuel ekran okuyucu (Narrator) | Kontrast, etiketler, odak | Faz kapanışı |

## 2. Zorunlu negatif testler (güvenlik sınırı)

- Kapsam dışı yol → `OUT_OF_SCOPE` (her yol alan komut için).
- `..`, kısa ad (`PROGRA~1`), junction üzerinden kaçış, `\\?\GLOBALROOT`, alternatif veri akışı (`file.txt:stream`) → reddedilir.
- Geçersiz/süresi dolmuş/başka plana ait onay jetonu → `CONFIRMATION_INVALID`.
- Korumalı süreç sonlandırma → `FORBIDDEN`.
- Allowlist dışı çalıştırılabilir → `FORBIDDEN`.
- Log çıktısında bilinen gizli dizgi kalıpları bulunmaz.

## 3. Veri dürüstlüğü testleri

- Kaynak yoksa (fake sağlayıcı "yok" döner) UI `Unavailable` gösterir; hiçbir varsayılan sayı (0, %0) gösterilmez.
- Mock IPC modu ekranda "MOCK DATA" rozetini zorunlu gösterir (Playwright ile doğrulanır).

## 4. Manuel QA

Her faz raporu bir manuel QA kontrol listesi içerir (bkz. [ROADMAP](ROADMAP.md)). Ortak liste:
- Açık/koyu tema, TR/EN, %100/%150 ölçek, tek/çift monitör.
- Klavye ile baştan sona akış.
- Pil modunda ve tam ekran oyun sırasında davranış.
- Uygulama gizliyken CPU/GPU kullanımı (Görev Yöneticisi + ölçüm betiği).

## 5. CI (Phase 02'de kurulacak)

GitHub Actions `windows-latest`: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, `cargo deny`, `pnpm lint`, `pnpm typecheck`, `pnpm test`, bindings güncellik kontrolü, bundle boyutu bütçesi. Push/PR otomatik değildir; CI yalnızca kullanıcı push ettiğinde çalışır.

## 6. Phase 00'da gerçekten çalıştırılanlar

Bkz. [PHASE_00_REPORT](reports/PHASE_00_REPORT.md) §8.
