# Phase 05 — Workspaces Engine & Native Window Management

**Durum:** ACCEPTED / CLOSED (kullanıcı onayı, 2026-12-02). ADR-0015 kabul edildi. WS-01…06 ve önceki açık QA maddeleri açık kalır; §8'deki manuel kontroller kullanıcı tarafından koşulmadı ve PASS sayılmaz. Son CSS değişikliği (`workspaces-live.css`, 16:12) yalnız ekran görüntüsüyle görsel olarak doğrulandı; qa-workspaces (68/68) bu değişiklikten önce koşuldu; değişiklikten sonra otomatik test koşulmadı. Kapanış commit'i, CI ve `v0.2.0-alpha.1` kanıtı: `PHASE_06_REPORT.md` §1.

## 1. Phase 04 kapanışı
- Mimari belgelerdeki `gix` ifadeleri "dosya okuma + `vet_repo` kapısından geçen sabit argümanlı `git.exe`" (ADR-0014 rev. 2) ile hizalandı; ADR-0014 kabul edildi.
- Commit'ler `b4743f1` (uygulama) ve `3d18ebf` (kapanış); main'e fast-forward + normal push (force yok, backup dalları yayınlanmadı).
- CI `46876241024` başarılı; Push on main `46876237507` başarılı; CodeQL `3d18ebf` (rust, js-ts, python, actions) 0 açık uyarı.
- PRJ-01/02 MANUAL, PRJ-03 (büyük gerçek kök) açık kaldı.
- `PHASE_04_REPORT.md` §15 (CI kanıtı) commit edilmedi; Phase 05 ile birlikte gidecek.

## 2. Yapılanlar
| Alan | Uygulama |
|---|---|
| 05A `s-window` (yeni, katman 3) | Monitör topolojisi: çalışma alanı, DPI, negatif koordinat, yedek monitör, imza. Normalize geometri. 8 hazır düzen. Başlıksız pencere envanteri. `(HWND, PID, başlangıç zamanı)` doğrulamalı `place`. Sistem/UAC/yükseltilmiş/yanıtsız sınıflandırma. |
| 05B uygulama kaydı (`s-security::apps`) | 18 bilinen uygulama: sabit yollar + App Paths. Kullanıcı exe'si: native seçici → `vet_custom` → tek kullanımlık aday → onay → `c…` kimliği; parmak izi değişirse yeniden onay. |
| Onay (`s-security::confirm`) | Sunucu tarafı plan, 128 bit jeton, tek kullanım, 120 sn. |
| Persistence v4 | `workspaces`, `custom_apps`, `workspace_snapshots`, `workspace_activations`; v3 verisi korunur. |
| 05A/E `s-workspaces` (yeni, katman 5) | Kayıt işlemleri: oluştur, düzenle, kopyala, favori, arşiv, sil (yalnız S kaydı). Altı oda şablonu (yalnız kurulu uygulamalar, AI hariç). Proje bağlama. Odak tercihi. 10 durum. Plan → onay → başlat → geri çekilmeli bekleme (150→600 ms, 20 sn) → yerleştir → adım raporu. İptal. Tek etkin çalıştırma. Bayat plan reddi. Düzen kaydı/geri yükleme. Geçmiş (50). |
| IPC | 25 komut: 13 READ_ONLY, 10 LOW_RISK, 2 CONFIRMATION_REQUIRED. İlerleme olayı `workspaces://progress`. Negatif seri durumdan çıkarma testleri. `bindings.ts` üretildi. |
| 05D Layout Studio | Gerçek monitör şeması. Sürükle / köşeden boyutlandır. Klavye (ok, Shift+ok, Alt %1). Hazır düzenler Rust'tan. Geçersiz kutu kaydedilmez. Bağlı olmayan monitör işaretlenir. Fiziksel/mantıksal px gösterilir. |
| 05F canlı Workspaces (React, ADR-0012) | Onaylı `.ws/.rooms/.stage3d/.inspector` düzeni ve mevcut three.js sahnesi korundu. Demo başlatma listesi yerine gerçek kayıtlar geldi. Plan diyaloğu (seç/AI onayı), ilerleme + iptal, düzenleyici, düzen kayıtları eklendi. |
| 3D nesneler | Ana monitör → düzen; yan monitör → proje ayrıntısı; klavye → projede terminal; bilgisayar → System; kupa → Focus; "AI çalışma alanı" (2D listede) → onaylı Claude/Codex CLI. Lamba ve sandalye "dekor" olarak işaretli. Sahnede saat ve AI nesnesi yok, bu yüzden Focus kupaya bağlandı, AI yalnız listede. Beş konsept oda aynı canlı panele sahip. |
| Entegrasyonlar | **Home:** son etkinleştirilen + favori hızlı geçiş. **Project Details:** bağlı çalışma alanları + oluştur/düzenle/etkinleştir. **S Command:** etkinleştir, düzeni göster, seçili projenin çalışma alanı, "Development'a geç". **Island prototipi:** gerçek ilerleme, kısmi/başarısız durum, iptal. **Atlas:** Çalışma alanı→Proje/Uygulama/Monitör (beyan), Uygulama→Süreç (gözlenen pencere). **Timeline:** yalnız S etkinleştirmeleri, ayrı blok. **Focus:** kullanıcı seçtiyse etkinleştirme sonrası başlar (25/50 dk). |

## 3. Güvenlik
- Ön yüz exe yolu, HWND, komut satırı göndermez; pencereler oturumluk `h…` jetonu.
- Seçimler yalnız planın aday pencerelerinden.
- AI CLI her seferinde ayrı onay; istem gönderilmez.
- Başlık, içerik, ekran görüntüsü, tuş kaydı yok.
- Pencere kapatma/küçültme yok; `SWP_NOACTIVATE`.
- Yükseltilmiş pencereler "izin yok"; yönetici yetkisi yok.
- CSP ve capability izin türleri değişmedi; geniş fs/shell/http/sql yok; Windows güvenlik ayarlarına dokunulmadı.
- Ayrıntı: ADR-0015 (kabul edildi), SECURITY_MODEL §17, IPC_CONTRACTS §12.

## 4. Testler (faz sonu, sıralı)
| Kontrol | Sonuç |
|---|---|
| `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings` | PASS |
| `cargo test --workspace` | 152 PASS, 3 ignored (önceden var olanlar). Yeni testler: s-window 12, s-workspaces 13, s-security +apps/confirm, s-persistence v3→v4 + kayıt/cascade, s-desktop 29 (risk tablosu, negatifler). |
| `tsc`, `pnpm build`, `pnpm test:unit` | PASS; 17/17 |
| `qa-workspaces.mjs` (yeni, release EXE, izole veri) | **68/68** |
| `qa-projects.mjs` | 65/65 |
| `qa-security.mjs` | 33/33 |
| `qa-native.mjs` (Home/Command/Island değişti) | 107/107 + 3 MANUAL (ayrıntı aşağıda) |
| `qa-system.mjs` (`atlasLive` değişti) | 80/80 |
| `check-version`, `cargo deny check` | PASS |
| `pnpm audit`, `third-party-notices` | NOT_RUN — JS bağımlılığı değişmedi; Rust'ta yalnız iç crate'ler ve `windows` özellikleri eklendi |
| `design/experience/tests/*` | NOT_RUN — prototip paketleri değişmedi; değişen native yüzeyler qa-native ile koşuldu |

qa-native ayrıntıları:
- İlk koşu 104/107.
- İki kontrol v3 şemasını sabit kodluyordu; v4 tablolarıyla güncellendi.
- "Tepsiye gizle → WebView süreçleri bırakıldı" kontrolü 1,5 sn penceresinde bir kez kaldı, yeniden koşuda geçti. Bu bir zamanlama kararsızlığı; izleniyor.

qa-workspaces kapsamı:
- 14 IPC negatifi: sahte/bozuk jeton, exe enjeksiyonu, bilinmeyen alan, taşan düzen…
- Seçici → aday → onay akışı.
- Başlatma, tam yerleştirme (DWM çerçevesi = hedef) ve min-size için dürüst "Ayarlandı".
- Jeton tekrarı reddi.
- Yinelenen başlatma yok (reuse).
- Bayat plan ve revizyon çakışması.
- Düzen kaydı → taşı → geri yükle.
- İki pencere → seçim (seçimsiz atla, plan dışı jeton reddi).
- İptal (126 ms, program kapanmaz).
- Geçmişte başlık/yol yok.
- UI: kaçış, diyalog iptali, Layout Studio klavyesi.
- Silme yalnız kayıt.
- Kullanıcının diğer pencereleri 5/5 aynı çerçevede.
- Kullanıcı DB'si SHA-256 değişmedi.
- Test pencerelerini yalnız harness kapatır.

Otomatik QA yalnız zararsız test penceresi kopyalarını başlatır (`crates/s-window/examples/testwin.rs`); gerçek uygulama başlatılmadı.

## 5. Performans (release, bu makine: tek monitör 1920×1080, DPI 96)
| Ölçüm | Değer |
|---|---|
| Plan süresi | 9–13 ms |
| 2 test penceresi: başlat + bekle + yerleştir | 832–911 ms |
| Yalnız yerleştirme (2 pencere, reuse) | 17 ms |
| Workspaces boşta (konsept oda, 10 sn) | CPU %0,03–0,17 · özel WS 164 MB (ağaç) |
| Development 3D boşta (render-on-change) | CPU %0,00–0,04 · özel WS 203–206 MB |
| Ana JS chunk | 121,5 kB gzip (bütçe ≤ 250) |
| `workspaces-live` chunk | 33,2 kB (9,2 kB gzip, lazy) |
| Temizlik | çıkışta S süreci kalmadı; test pencereleri harness tarafından kapatıldı |

Pencere yoklaması (polling) ve arka plan işçisi yok: ilerleme yalnız onaylı bir etkinleştirme sırasında olayla gelir.

## 6. Graphify / bağımlılık
- `graphify update .` (AST) çalıştırıldı; döngü yok.
- Semantik çıkarım çalıştırılmadı. Token maliyeti **0**.
- Yeni dış bağımlılık yok.

## 7. Bilinen sınırlar / açık maddeler
- **WS-01:** çok monitör/DPI yalnız sentetik birim testleriyle doğrulandı; gerçek donanım doğrulaması **değil**.
- **WS-02/03:** gerçek uygulamalar ve native seçici MANUAL.
- **WS-04:** konsol araçları yerleştirilmez.
- **WS-05:** büyütülmüş geri yükleme odak alabilir.
- **WS-06:** yükseltilmiş pencereler desteklenmez.
- Bozuk kayıt / bozuk düzen kaydı yalnız Rust testleriyle doğrulandı (native QA'da NOT_RUN).
- Focus otomatik başlatma 25/50 dk ön ayarlarıyla sınırlı.
- Atlas'ta Çalışma alanı→Monitör yalnız bağlı monitörler için gösterilir.
- Island native değil (Phase 13).
- Docker/WSL otomasyonu Phase 09.

## 8. Manuel QA listesi (kısa)
1. Gerçek uygulamalarla Development şablonu: VS Code/Chrome/Edge açık ve kapalıyken etkinleştir. Açık olanın yeniden başlatılmadığını, yerleşimi ve adım raporunu kontrol et.
2. Electron uygulaması (Discord/VS Code) iki pencereyle → "seç" adımı.
3. Yönetici olarak açılmış bir uygulama → "izin yok", taşınmaz.
4. İkinci monitör bağla / çıkar → plan uyarısı, yedek monitör, bayat plan reddi; karışık DPI'da boyut.
5. Native "Program seç…" diyaloğu: kısayol, `cmd.exe`, `%WINDIR%` altı reddi; geçerli exe onayı.
6. Claude/Codex CLI adımı: varsayılan kapalı, işaretlenince görünür konsol, istem yok.
7. Layout Studio: sürükleme, boyutlandırma, klavye, hazır düzenler, kaydet/geri dön; 125–150 % ölçekte.
8. Düzen kaydı → pencereleri elle taşı → geri yükle ("eksikleri başlat" açık/kapalı).
9. Home hızlı geçiş, S Command "Development'a geç", Island ilerleme + iptal, Timeline bloğu, Atlas ilişkileri.
10. Etkinleştirme sırasında iptal: açılan uygulamalar açık kalmalı.

## 9. Teslimler
- Release EXE: `target/release/S.exe` (imzasız; yayınlanmaz).
- Rapor: bu dosya.
- İlerleme: `docs/reports/PHASE_05_PROGRESS.md`.
- ADR-0015 (kabul edildi).
- `QA_OPEN_ITEMS` WS-01..06.

**S — PHASE 05 WORKSPACES ENGINE ACCEPTED / CLOSED**
