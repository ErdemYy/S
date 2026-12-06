# Phase 14 — Windows Control Engine — Rapor

- **Tarih:** 2026-12-06
- **Dal:** `feature/phase-14-windows-control` → `main`
- **Durum:** ACCEPTED / CLOSED (kullanıcı onayı, 2026-12-06) — `v0.9.0-beta.2` kaynak pre-release
- **ADR:** 0024 (kabul edildi). Araştırma: `docs/WINDOWS_CONTROL_CAPABILITIES.md`

## 1. Phase 13 kapanışı (tamamlandı)
- **Kullanıcı manuel QA'sı 12/12:** konum, genişleme, medya, albüm kapağı, görselleştirici, durdurma, sonraki şarkı, ses, Claude kartı, Focus + müzik, tepsi, görsel tasarım. Bunlar yeniden test edilmedi.
- **Düzeltmeler:**
  - Asistan taslağı Island daralınca kayboluyordu.
  - Canlı güncellemede kaydırma başa atlıyordu.
  - Kaydırıcı sürüklenirken panel yeniden çiziliyordu.
  - AltGr'siz varsayılan kısayollar (Ctrl+Alt+Shift+A/I/S); eski varsayılanlar bir kez taşınır.
- **Doğrulama:** qa-desktop-island 106/106.
- **Kapanış ve sürüm:**
  - `ff854de`, `d70eea3` → `main` (fast-forward, normal push).
  - CI, "Push on main" ve CodeQL yeşil (açık uyarı 0).
  - `v0.9.0-beta.1` yalnız kaynak kod pre-release olarak yayımlandı; ikili dosya yok. Eski etiketler değişmedi.

## 2. Kapsam ve etkilenen bileşenler
- **Yeni:**
  - `crates/s-control`;
  - kabuk: `control_cmd.rs`, `control_assistant.rs`;
  - ekran: `screens/control-live.ts`, `styles/control.css`;
  - sözlük: `core/i18n-ctl-data.ts` + `i18n-ctl.ts`;
  - testler: `tests/qa-windows-control.mjs`, `tests/unit/control.test.ts`;
  - belgeler: ADR-0024, `WINDOWS_CONTROL_CAPABILITIES.md`.
- **Değişen:**
  - `s-desk`: uygulama ses oturumları, giriş aygıtı adları.
  - `s-island`: hızlı kart türleri, `notify.control`, canlı etkinlik türleri.
  - `s-assistant`: 10 araç, TR/EN niyetler.
  - `s-automation`: `desktopEvent` + 4 eylem.
  - `s-activity`: `control.action` alım türü.
  - Kabuk: komut kaydı, izinler, Island hub'ı, Atlas kaynağı, Otomasyon host'u.
  - Ön yüz: Island, Settings → S Island, S Command, Home, Automation Studio, router/gezinme.

## 3. Yetenekler — doğrulama durumu
Gösterim: **G** = gerçek olarak doğrulandı (bu makinede) · **S** = sentetik olarak doğrulandı (test modu benzetimi) · **M** = manuel QA bekliyor · **K** = kısmi destek · **D** = desteklenmiyor (yalnız Windows Ayarları'na yönlendirme).

| Yetenek | API | Durum |
|---|---|---|
| Yetenek kaydı (35 kontrol, neden ve yönlendirme) | tümü | **G** okuma (111 ms) |
| Ana ses / sessize alma | Core Audio (Phase 13) | **G** okuma · **S** değişiklik · Phase 13'te kullanıcı PASS |
| Uygulama ses karıştırıcısı | `IAudioSessionManager2`, `ISimpleAudioVolume` | **G** okuma (2 oturum) · **S** değişiklik · **M** gerçek değişiklik |
| Ses aygıtı envanteri (çıkış + giriş adı) | MMDevice | **G** (giriş aygıtı açılmaz) |
| Varsayılan ses aygıtını değiştirme | belgelenmiş API yok | **D** → Ayarlar › Ses |
| Monitör envanteri (kip, DPI, yön, desteklenen kipler) | QueryDisplayConfig, EnumDisplaySettingsEx | **G** |
| Dahili panel parlaklığı | WMI `WmiMonitorBrightness(Methods)` | **G** okuma (WMI) · **S** değişiklik · **M** gerçek |
| Harici monitör parlaklığı | DDC/CI | **K** kodlandı; bu makinede harici monitör yok · **M** |
| Çözünürlük / yenileme / yön + 15 sn geri alma | ChangeDisplaySettingsEx (`CDS_TEST`, kalıcı değil) | **S** plan, koru, geri al · **M** gerçek |
| Çoğalt / genişlet | SetDisplayConfig | **K** tek monitörde `unsupported` (gerekçeli) · **M** |
| Gece ışığı, HDR | belgelenmiş API yok | **D** → Ayarlar |
| Bağlantı, bağdaştırıcılar, yerel IP | NLM, GetAdaptersAddresses | **G** |
| Wi-Fi adı / sinyal / görünen ağlar | Native Wifi (24H2 konum izni) | **G** (bu makinede izin var) · izinsiz durum **M** |
| Bilinen ağa bağlanma / bağlantıyı kesme | WlanConnect (kayıtlı profil), WlanDisconnect | **S** · **M** |
| Wi-Fi / Bluetooth radyosu | `Windows.Devices.Radios` | **G** okuma (erişim izinli) · **S** değişiklik · **M** |
| Bluetooth / klavye / fare listesi | DeviceInformation (PnP düğümleri) | **G** (5 aygıt, 22 ms) · bağlantı durumu bilinmiyor (**K**) |
| Aygıt pili | genel belgelenmiş API yok | **D** (hiç tahmin edilmez) |
| Eşleştirme / bağlantı kesme | — | **D** → Ayarlar › Bluetooth |
| Pil, şarj | GetSystemPowerStatus (Phase 13) | **G** |
| Güç planları | PowerEnumerate / PowerSetActiveScheme | **G** okuma (2 plan) · **S** değişiklik · **M** |
| Kilitle / uyku / hazırda beklet | LockWorkStation, SetSuspendState (zorlama yok) | **S** (S geri sayımı + iptal) · **M** |
| Kapat / yeniden başlat (hemen, zamanlanmış), iptal | InitiateShutdownW (Windows zamanlayıcısı), AbortSystemShutdownW | **S** · **M** |
| Uygulama başlatma | Phase 05/13 kayıt defteri + `launcher` | **S** (test modunda başlatılmaz) · Phase 13 kart kullanıcı PASS · **M** gerçek başlatma |
| Pencere: öne getir, küçült/büyüt, yarım ekran, ortala, diğer monitör | s-window + ShowWindow / SetForegroundWindow | **G** test penceresinde (sol yarı ölçüldü: 0,0,960,1032) |
| Pencere kapatma (WM_CLOSE, süreç sonlandırma yok) | PostMessage | **G** plan + eski hedef reddi (test penceresi) |
| Dosya: listele, ara, aç / göster, kopyala, taşı, yeniden adlandır, yeni klasör | izinli kökler, ScopedPath | **G** sentetik `%TEMP%\s-test-*` ağacında (gerçek dosya işlemleri); açma/gösterme **S** |
| Pano yazma / açık istekle okuma, parçalar | Clipboard API | **S** (kullanıcının panosu değişmedi — hash) · **M** gerçek |
| Ekran görüntüsü (ekran / pencere → pano / dosya) | BitBlt, PrintWindow, WIC | **S** (fikstür; kullanıcının ekranı yakalanmadı) · **M** |
| Bölge yakalama | — | **D** → Ekran Alıntısı Aracı |
| Windows Ayarları sayfaları (20) | sabit `ms-settings:` allowlist | **S** (pencere açılmadı); ham URI reddi **G** |
| Control Center (12 görünüm) | — | **G** (render, boşta %0,10–0,21 CPU) |
| Akıllı Profiller | engine | **G** plan/doğrulama · **S** uygulama |
| Island hızlı kartları + canlı etkinlikler | — | **G** okuma izinleri; görsel **M** |
| Asistan (10 araç, TR/EN niyetler) | s-control planı | **G** niyet → kart, onay → tek kullanım (benzetilmiş kilit) |
| Otomasyon (`desktopEvent` + 4 eylem) | Phase 13 olayları | **G** katalog ve onay kuralı · gerçek tetiklenme **M** |
| Atlas, Timeline (isteğe bağlı), Command, Home | — | **G** (Timeline varsayılan kapalı, açılınca yalnız tür) |

## 4. Güvenlik (doğrulandı)
- **Risk Rust'ta belirlenir.** Ön yüzden gelen `risk` alanı ve bilinmeyen alanlar reddedilir (QA + birim). `confirm` / `highRisk` doğrudan çalıştırılamaz.
- **Jetonlar:** tek kullanımlıktır, sürelidir ve eyleme bağlıdır. Sahte, kullanılmış veya reddedilmiş jeton geçmez. Hedef değişince eski hedef reddedilir: pencere, ses oturumu, dosya.
- **Kaynak kuralları:** Asistan kendi kartını onaylayamaz. Otomasyon kapatma, yeniden başlatma, uyku, bağlantı kesme, dosya taşıma ve ekran kipi eylemlerini isteyemez. Otomasyonun dört Windows eylemi her çalıştırmada onay ister (ADR-0019 kuralı; QA bu tutarsızlığı yakaladı ve kod düzeltildi).
- **Island:** dosya, pano okuma, pencere listesi, profil, parça ve kayıt komutlarına erişemez (QA + Rust testi).
- **Yok:** serbest shell, PowerShell, yol/URI/argüman girdisi, kayıt defteri, yönetici yetkisi, zorla kapatma, süreç sonlandırma, kalıcı silme, pano geçmişi, gizli kayıt, güvenlik ayarı değişikliği.
- **Test modu:** hiçbir şey gerçek bilgisayara uygulanmadı. Kullanıcının panosu (hash), S veri klasörü ve kök dışındaki fikstür ağacı değişmedi; pencere eylemi yalnız `testwin.exe` üzerinde yapıldı.
- Ayrıntı: `docs/SECURITY_MODEL.md` §26.

## 5. Doğrulama (son kod üzerinde)
| Kontrol | Sonuç |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo test --workspace` | PASS (356 test; s-control 15, s-assistant 24, s-automation 19, kabuk 49) |
| `pnpm build` (tsc + vite) | PASS |
| `pnpm test:unit` | 41/41 PASS (yeni: control.test.ts 5) |
| `node scripts/check-version.mjs` | PASS (0.9.0-beta.1) |
| `cargo deny check` / notices | PASS / değişiklik yok (306 crate) |
| **qa-windows-control** (yeni, son release S.exe) | **99/99 PASS** |
| qa-automation | 71/71 PASS (son derleme) |
| qa-assistant | 68/68 PASS (araç sayısı 30 → 40) |
| qa-desktop-island | 105/105 PASS |
| qa-atlas-spatial | 96/96 PASS |
| qa-native | 108/108 PASS + 3 MANUAL |

- **Paket zamanlaması:**
  - qa-assistant, qa-desktop-island, qa-atlas-spatial ve qa-native, otomasyon risk düzeltmesinden ve iki küçük değişiklikten önceki derlemede koştu: Kontrol Merkezi'nin Ayarlar CSS'ini yüklemesi ve `CtlError`'ın ayrı modüle taşınması. Bu değişiklikler o paketlerin kapsamına girmiyor. Bağlamalar birebir aynı (hash).
  - qa-windows-control **son kodla derlenen exe üzerinde yeniden koştu: 99/99** (yetenek keşfi 112 ms, kontrol komutu 3 ms, Asistan kartı 7 ms, Kontrol Merkezi boşta RAM 167 MB, CPU %0,15).
  - qa-automation risk düzeltmesinden sonraki derlemede 71/71.

### Kapsam matrisi (eski paketler)
| Paket | Durum | Neden |
|---|---|---|
| qa-native | Çalıştı | Gezinmeye yeni modül eklendi; ortak kabuk (komut kaydı, izinler, durum) değişti. |
| qa-assistant | Çalıştı | 10 araç + niyetler eklendi. |
| qa-automation | Çalıştı | Katalog ve risk kuralları değişti. |
| qa-desktop-island | Çalıştı | Island hızlı kartları, bildirim türleri ve ayarlar değişti. |
| qa-atlas-spatial | Çalıştı | Atlas kaynağına kontrol düğümleri eklendi. |
| qa-timeline-focus | Atlandı | Yalnız eklemeli `control.action` alım türü (varsayılan kapalı). s-activity birim testleri ve qa-windows-control'daki Timeline kontrolü kapsıyor. |
| qa-workspaces, qa-projects, qa-storage, qa-knowledge, qa-ai, qa-security, qa-system | Atlandı | Bu bileşenlerde kod değişikliği yok. Yalnız okunuyorlar: projeler (izinli kök), s-window (pencere doğrulama). |

## 6. Performans (yalnız S süreç ağacı)
| Ölçüm | Değer |
|---|---|
| Yetenek keşfi (tüm alanlar, gerçek adaptörler) | 106–111 ms |
| Kontrol komutu (IPC tur) | 4 ms |
| Asistan niyet → onay kartı (Yerel Zekâ) | 13–104 ms |
| Aygıt listesi | 22–37 ms (önce 60 sn: AEP radyo taraması kaldırıldı) |
| Kontrol Merkezi açık, boşta | RAM 162–170 MB · CPU %0,10–0,21 (16 mantıksal işlemci, 10 sn) |
| Sürekli yoklama | Yok. Okuma yalnız görünüm açılınca, odak dönünce ve işlemden sonra yapılır. Geri sayım sayacı yalnız bekleyen işlem varken ve görünür ekranda çalışır. Island hızlı kartları en fazla 10 sn'de bir okur, yalnız Kontroller sekmesi açıkken. |

## 7. Graphify
- `graphify update .` çalıştı (yalnız AST). Token maliyeti **0**.
- `graphify cycles`: s-control'deki `engine ↔ os` döngüsü `CtlError` ayrı modüle taşınarak kaldırıldı. Yeni döngü yok; crate arası döngü yok.
- Semantik analiz çalıştırılmadı. Kullanıcı aygıt bilgileri, ekran görüntüleri ve pano içeriği Graphify kapsamında değil.

## 8. Ekran görüntüleri
`apps/desktop/tests/out/phase14/` (gitignore'lu; aygıt ve ağ adları içerir, commit edilmez):
- `control-quick.png`
- `control-audio.png`
- `control-display.png`
- `control-power.png`
- `control-profiles.png`

Hepsi koyu tema, TR ve test modunda (bandı görünür).

## 9. Bağımlılıklar
- Yeni doğrudan bağımlılık: `windows-collections` 0.3. Microsoft `windows` ailesindendir, MIT/Apache-2.0 lisanslıdır ve zaten transitifti; `Cargo.lock`'a yeni crate girmedi.
- `windows` özellikleri eklendi: Devices_Radios, Devices_Enumeration, Display, Wmi, Power, Shutdown, DataExchange, Imaging, WiFi, NetworkListManager, Rpc.
- npm değişmedi.

## 10. Açık riskler ve maddeler
Ayrıntı: `docs/QA_OPEN_ITEMS.md` WC-01…13.
- **Gerçek değişiklikler MANUAL:** parlaklık, ekran kipi, radyolar, güç ve gerçek pano / ekran görüntüsü çıktısı.
- **Bluetooth bağlantı durumu bilinmiyor** (PnP düğümü). Aygıt türü yalnız Windows'un gösterdiği addaki açık sözcüklerden çıkarılıyor.
- **Ağ değişikliği tetikleyicisi yok:** olay kaynağı bağlanmadı, uydurulmadı.
- **Dosya kökleri şimdilik yalnız kayıtlı proje klasörleri;** Knowledge kaynakları dahil değil.

## 11. Git durumu
- Dal `feature/phase-14-windows-control`. Tüm Phase 14 değişiklikleri commit'siz; push ve etiket yok.
- Güncel release EXE: `target/release/S.exe` (son kodla derlendi).

## 12. Kapanış planı (kullanıcı ACCEPTED derse)
1. Commit öncesi gizlilik taraması (staged).
2. Mantıksal commit'ler, ardından `S: Phase 14 Windows Control Engine — accepted and closed`.
3. ADR-0024 → "Kabul edildi"; CLAUDE.md güncellenir.
4. Sürüm yalnız kullanıcı onayıyla.
5. Phase 15'e kullanıcı onayı olmadan başlanmaz.

## 13. Kapanış (2026-12-06)
Kullanıcı Phase 14'ü kabul etti. WC-01…13 açık kalır; gerçek donanımda yapılmayan değişiklikler (parlaklık, ekran kipi, radyo, güç, gerçek pano/ekran görüntüsü) MANUAL'dır, PASS sayılmaz.

**Hedefli güvenlik incelemesi** (ekran geri alma, güç iptali, onay sınırları):
- Onay sınırı doğrulandı: risk yalnız Rust'ta; `direct` `Confirm`/`HighRisk`'i reddeder; jeton tek kullanımlık, süreli, eyleme bağlı; yürütmede hedef parmak izi yeniden hesaplanır; kaynak (Asistan/Otomasyon/Island) kuralları plan aşamasında uygulanır.
- **Düzeltildi — ekran geri alma yarışı:** zamanlayıcı bayrak kontrolü ile yuvayı alma arasında kullanıcı "Koru" + yeni değişiklik yaparsa eski zamanlayıcı yeni değişikliği erken geri alabiliyordu. Kontrol + alma artık tek kilit altında ve yalnız kendi değişikliği için (`Arc::ptr_eq`).
- **Düzeltildi — uyku iptali yarışı:** geri sayım biterken gelen iptal, bilgisayarı yine de uyutabiliyordu. Kontrol + alma `CancelPower` ile aynı kilit altında; iş parçacığı yuvayı aldıysa iptal dürüstçe `NotFound` döner.
- **Düzeltildi — çıkış:** S kapanırken korunmamış ekran değişikliği geri alınır, S'nin uyku geri sayımı iptal edilir (`Engine::shutdown`, `RunEvent::Exit`). Windows zamanlayıcısına verilmiş kapatma Windows'ta kalır (kullanıcı planladı, Windows gösterir).
- **Düzeltildi:** `AbortSystemShutdown` başarısız olursa bekleyen kapatma UI'da görünmeye devam eder.
- Yeni birim testleri: `an_old_revert_timer_never_reverts_a_newer_change`, `exit_reverts_pending_display_and_cancels_s_countdown` (s-control 17/17).
- Gizlilik taraması (staged): sır, kişisel e-posta, mutlak kullanıcı yolu, gerçek MAC/IP yok (tek eşleşme sentetik test MAC'i `00:11:22:33:44:55`). `tests/out/phase14/` gitignore'lu.

**Kapanış doğrulaması (son kod, düzeltmelerden sonra):** `cargo fmt --check` PASS · `clippy -D warnings` PASS · `cargo test --workspace` 358 PASS (s-control 17) · `pnpm build` PASS · `pnpm test:unit` 41/41 · `check-version v0.9.0-beta.2` PASS · `cargo deny` PASS · notices 306 crate (değişiklik yok) · `pnpm audit --prod` 0 · **qa-windows-control 99/99** (yeniden derlenen release S.exe; Kontrol Merkezi boşta RAM 166 MB, CPU %0,06). Diğer native paketler yeniden koşulmadı: düzeltmeler yalnız `s-control` motoru ve kabuk çıkış kancasına dokunuyor; Phase 14 inceleme koşuları (§5) geçerli.

Push, CI/CodeQL ve `v0.9.0-beta.2` sürüm sonuçları Phase 15 ilerleme dosyasına (`PHASE_15_PROGRESS.md` §1) yazılır.
