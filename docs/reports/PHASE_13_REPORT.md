# Phase 13 — Native S Island & Desktop Integration — Rapor

- **Tarih:** 2026-12-05
- **Dal:** `feature/phase-13-island` → `main`
- **Durum:** ACCEPTED / CLOSED (kullanıcı onayı, 2026-12-05)
- **ADR:** 0023 (kabul edildi)

## 1. Phase 12 kapanışı ve Phase 11 sürümü
- Phase 12 kapanış commit'i `d5b06fe` `origin/main`'de. CI ve "Push on main" yeşil (`gh run list` ile doğrulandı).
- `v0.8.0-alpha.1` (Phase 11) etiketi mevcut. Eski etiketlere dokunulmadı. Phase 12 + 13 birlikte `v0.9.0-beta.1` kaynak pre-release olarak yayımlandı (§14).

## 2. Kapsam ve etkilenen bileşenler
- **Yeni:**
  - crate'ler: `crates/s-island` (saf kurallar, katman 4) ve `crates/s-desk` (Windows hizmetleri, katman 5);
  - kabuk: `desktop_cmd.rs`;
  - sayfalar: `island.html`, `dock.html`, `src/island/*`;
  - ayarlar: `screens/settings-desktop.ts`, `i18n-desk.ts`;
  - capability'ler: `capabilities/island.json`, `dock.json`;
  - QA: `tests/qa-desktop-island.mjs`, `tests/unit/desktop.test.ts`.
- **Değişen ortak altyapı:**
  - IPC kabuğu: `lib.rs`, `state.rs`, `lifecycle.rs`, `commands.rs`;
  - capability açıklaması: `main.json`;
  - test yardımcıları: `native.mjs`. .NET `MainWindowHandle` artık Island'ı seçebildiği için ana pencere başlıkla bulunuyor; bu yardımcıyı kullanan 8 test betiği güncellendi.
- **Değişen engine'ler:**
  - `s-system`: Island aboneliği (`Client::Island`) ve `active_alerts()`;
  - `s-ai`: salt okunur `sessions()`;
  - `s-workspaces`: yeni `launcher` modülü (eklemeli; mevcut engine değişmedi);
  - `s-assistant`: 3 yeni araç ve TR/EN niyetler.

## 3. Gerçek çalışan özellikler (bu makinede doğrulandı)
- **Native Island penceresi:**
  - bağımsız, çerçevesiz, üst-orta konumlu (merkez sapması 0 px, üst +8 px);
  - her zaman üstte;
  - görev çubuğu ve Alt+Tab dışı (`WS_EX_TOOLWINDOW`).
- **Boyut ve açılma:**
  - Varsayılan **küçük** (184×34), minimal.
  - Kullanıcı isteğiyle: üzerine gelince önizleme ve büyüme; tıklayınca 380×268 panel açılır.
  - Genişleme ve önizleme ön plan penceresini değiştirmedi (QA, gerçek CDP fare hareketiyle).
- **Gerçek Focus motoru → Island:**
  - başlat, duraklat, mola ve tamamla;
  - tamamlanınca yol veya not içermeyen bildirim;
  - bayat durum kalmıyor.
- **Medya (GSMTC):** Kullanıcının gerçek oturumu salt okunur görüldü; başlık loglanmadı.
- **Sistem sesi ve çıkış aygıtı:** okundu.
- **Pil:** varlığı Windows ile tutarlı.
- **Görselleştirici:** Onayla açıldığında loopback iş parçacığı kare üretti; mikrofon yok.
- **Genel kısayollar:**
  - Ctrl+Alt+Space kayıtlı.
  - Ctrl+Alt+A / I / S bu makinenin Türkçe-Q düzeninde **AltGr çakışması** olarak dürüstçe raporlandı ve kaydedilmedi (ISL-04).
  - Tek tuş ve Win kombinasyonları reddedildi.
  - Kapatınca bütün kayıtlar kaldırıldı.
- **Tam ekran bastırması:**
  - QA sırasında kullanıcının gerçek, borderless tam ekran bir oyunu Island'ı birincil monitörde bastırdı.
  - Yalnız ön plan dikdörtgeni okundu; oyun sürecine dokunulmadı.
  - Test bu durumu kanıt olarak kaydetti, ardından yalnız test DB'sinde bastırmayı kapattı.
- **Island'dan "S'yi aç":** Tepsideki ana pencereyi geri getiriyor.
- **Island kapatma:** pencere ve abonelikler gidiyor.
- **Island kapalıyken tepsi:** WebView yok (Phase 02 garantisi, qa-native).

## 4. Sentetik olarak doğrulananlar
- **Pencereye bağlı yetenekler:** 28 negatif kontrol. Island ayar değiştiremez, ana pencere komutlarını çağıramaz, kendini gösteremez ve tam ekran girdisi gönderemez. Dock yalnız kendi komutları.
- **Ayar doğrulama:**
  - sınırlar;
  - istisnalarda yalnız çıplak `.exe`;
  - Dock'ta yalnız geçerli kimlik;
  - kalıcılık (`app_meta desktop.settings`).
- **Başlangıç:** Yalnız izole `HKCU\Software\S-test-<etiket>\Run`. Gerçek Run anahtarı parmak iziyle değişmedi.
- **Asistan (yalnız hazırlandı, hiç uygulanmadı):**
  - "Sesi %30 yap" → `set_system_volume` kartı;
  - medya niyeti → `control_media` kartı;
  - uygulama niyeti → kart veya dürüst "kurulu değil / hangisi?" yanıtı;
  - hepsi reddedildi; denetim kaydında başlatma, medya veya ses satırı yok.
- **Saf kurallar (Rust birim testleri):**
  - öncelik hakemi;
  - bildirim politikası: sessiz saat, tekilleştirme, oran sınırı, redaksiyon;
  - çoklu monitör, DPI ve negatif koordinat yerleşimi; çıkarılan monitörde geri dönüş;
  - kısayol ayrıştırma;
  - tam ekran sınıflandırıcı;
  - TR/EN medya, ses ve uygulama niyetleri.

## 5. Manuel / doğrulanmadı (PASS gösterilmez)
Ayrıntı: `docs/QA_OPEN_ITEMS.md` ISL-01…13.
- **Spotify, tarayıcı veya YouTube'da gerçek oynat/duraklat/sonraki etkisi:** QA kullanıcının çalmasına dokunmadı (ISL-03).
- **Asistandan gerçek uygulama başlatma ve gerçek ses değişikliği** (ISL-09).
- **Gerçek HKCU Run ile yeniden başlatma** (ISL-08).
- **Çoklu monitör hot-plug ve farklı DPI:** tek monitör var (ISL-05).
- **Exclusive tam ekran oyunlar ve genel tam ekran davranışı** (ISL-02).
- **Gerçek müzikte görselleştirici görünümü ve uzun süreli CPU** (ISL-06).
- **Gerçek Claude/Codex oturumunda Island AI durumu:** AI durumu ekran görüntüsü alınmadı (ISL-12).
- **Diğer klavye düzenleri ve AltGr** (ISL-04).
- **Görsel incelemeler:** açık tema, EN, diğer boyut ve stil birleşimleri (ISL-01).

## 6. Desteklenmeyenler (bilinçli)
- **Windows bildirim merkezi (toast):** İmzasız, paketlenmemiş uygulamada güvenilir değil. Bildirimler yalnız Island'da gösteriliyor ve `nativeToasts: false` olarak raporlanıyor (ISL-07).
- **Antigravity:** bilinen uygulama değil; yalnız kullanıcının kaydettiği özel uygulama olarak başlatılabilir (ISL-11).
- **Kapsam dışı (prompt §22):**
  - otomatik AI istemi, çoklu ajan, sesli asistan, uzaktan erişim;
  - genel parlaklık kontrolü, kapatma, süreç sonlandırma, kayıt defteri optimizasyonu;
  - Windows hizmeti, oyun enjeksiyonu, kurulum paketi ve kod imzalama.

## 7. Güvenlik (doğrulandı)
- Island'ın capability'si ana pencereden kopyalanmadı. Her komut Rust'ta pencere etiketini de denetliyor.
- CSP gevşetilmedi. Yeni shell, fs veya HTTP izni yok.
- Klavye kancası, mikrofon ve ses kaydı yok. Başka sürece kanca veya enjeksiyon yok. Hizmet ve yönetici yetkisi yok.
- Bildirimlere yol, içerik, istem veya anahtar yazılmıyor (redaksiyon testli).
- Albüm görseli ağdan indirilmiyor.
- Her native pakette kullanıcının S veri klasörü değişmedi.
- Ayrıntı: `docs/SECURITY_MODEL.md` §25.

## 8. Doğrulama (son kod üzerinde)
| Kontrol | Sonuç |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo test --workspace` | PASS (336 test; s-island + s-assistant yeni testleri dahil) |
| `pnpm build` (tsc + vite, 3 sayfa) | PASS |
| `pnpm test:unit` | 36/36 PASS (yeni: hata anahtarı tutarlılığı) |
| `node scripts/check-version.mjs v0.9.0-beta.1` | PASS |
| `cargo deny check` / `pnpm audit --prod` / notices | PASS / 0 açık / yeniden üretildi, değişiklik yok (306 crate) |
| **qa-desktop-island** (yeni, son release S.exe) | **106/106 PASS** (kısayolların dördü kayıtlı) |
| qa-native | 108/108 PASS + 3 MANUAL |
| qa-system | 80/80 PASS |
| qa-assistant | 68/68 PASS |

- **qa-native, qa-system ve qa-assistant zamanlaması:** Bu paketler son iki küçük ön yüz düzeltmesinden önce koştu: Island'daki `desk.err.stale` hata anahtarı eşlemesi ve Ayarlar'daki seçim kutusu sarmalayıcısı. Bu değişiklikler o paketlerin kapsamında değil. qa-desktop-island ve birim testleri bunlardan sonra son exe ile yeniden koştu.
- **qa-system'deki iki Atlas beklentisi:** Phase 12'den kalma bayat beklentilerdi. Phase 12'de qa-system atlanmıştı; Atlas `#/atlas` canlı haritasına taşınmıştı. Aynı amaçla yeni Atlas'a göre güncellendi: canlı harita ve her ilişkide kanıt ile dayanak. Assertion zayıflatılmadı.

### Kapsam matrisi (eski paketler)
| Paket | Durum | Neden |
|---|---|---|
| qa-native | Çalıştı | Ortak IPC kabuğu ve yaşam döngüsü değişti. Tepsi davranışı Island için güncellendi. Test yardımcıları değişti. |
| qa-system | Çalıştı | `s-system` örnekleyicisine Island aboneliği eklendi. |
| qa-assistant | Çalıştı | 3 yeni araç (sayı 27 → 30) ve niyetler değişti. |
| qa-workspaces | Atlandı | Yalnız eklemeli `launcher` modülü eklendi; engine ve ekran değişmedi. Parmak izi doğrulaması Rust testlerinde, ret yolları qa-desktop-island'da (Dock). |
| qa-ai | Atlandı | Yalnız salt okunur `sessions()` erişimcisi eklendi; hook ve köprü değişmedi. |
| qa-automation | Atlandı | Yalnız bir eşleme fonksiyonu `pub` yapıldı. İptal yolu aynı. |
| qa-timeline-focus | Atlandı | Focus motoru değişmedi. Island → Focus akışı qa-desktop-island'da gerçek motorla test edildi. |
| qa-projects, qa-storage, qa-knowledge, qa-atlas-spatial, qa-security | Atlandı | Bu bileşenlerde kod değişikliği yok. |

## 9. Performans (yalnız S süreç ağacı)
| Ölçüm | Değer |
|---|---|
| Boşta, Island görünür (Home) | RAM 147–174 MB özel çalışma kümesi · CPU %0,07–0,41 (16 mantıksal işlemci, 10 sn) |
| Island sayfası JS heap | 1,3–1,8 MB · paket ≈ 28 KB JS (ana paket yüklenmez) |
| Girdi → Island'da yeni görünüm | medyan 90–103 ms (eşik 250 ms) |
| Tepside, Island görünür | RAM 124–147 MB · 7 süreç (ISL-10) |
| Ön yüz sayacı | yalnız Focus çalışırken veya medya çalarken (1 sn) |

## 10. Ekran görüntüleri
`apps/desktop/tests/out/phase13/` dizininde. Bu dizin gitignore'lu ve **commit edilmez**: medya başlığı, aygıt adı ve monitör bilgisi içeriyor.
- `island-compact-idle.png`, `island-compact-focus.png`: küçük kapsül.
- `island-expanded-focus.png`: Focus paneli.
- `island-expanded-quick.png`: medya ve ses kontrolleri.
- `island-expanded-assistant.png`: Asistan hızlı girişi.
- `settings-island.png`, `settings-island-2.png`: Ayarlar → S Island.

Hepsi koyu tema ve TR. AI durumu görüntüsü yok (ISL-12).

## 11. Graphify
- `graphify update .` çalıştı (yalnız AST, LLM yok). Token maliyeti **0**.
- `graphify cycles`: yalnız crate içi modül döngüleri; crate arası döngü yok. `s-desk` içinde 3 tane var: `power.rs` öz-referansı, `lib ↔ model` ve `lib → win/startup → win/mod → model → lib`. Hepsi aynı crate içindeki `use crate::…` yeniden dışa aktarım deseninden geliyor; diğer crate'lerdeki mevcut döngülerle aynı türden. `s-island` içinde döngü yok.
- Semantik analiz yapılmadı. Kullanıcı verisi Graphify kapsamında değil.

## 12. Bağımlılıklar
- Yeni doğrudan bağımlılıklar: `windows-core` 0.62 ve `windows-future` 0.3. İkisi de Microsoft'un `windows` ailesinden, MIT/Apache-2.0 lisanslı ve aktif bakımlı. Yeni transitif crate yok; `Cargo.lock`'a yalnız yeni workspace üyeleri eklendi.
- npm bağımlılığı değişmedi.

## 13. Açık riskler
- **Tepside RAM:** Island açıkken tepside WebView2 tarayıcısı yaşıyor, ≈ 147 MB (ISL-10). Engelleyici değil; Phase 20 adayı (ROADMAP revizyonu).
- **Kısayol çakışması:** Varsayılan kısayolların üçü Türkçe-Q düzeninde AltGr ile çakışıyor (ISL-04). Varsayılanların değişmesi kullanıcı kararı.
- **Exclusive tam ekran:** Windows bildirmezse algılanamayabilir (ISL-02).

## 13a. Son kapsam incelemesi (prompt §23 teslimatları)
| Teslimat | Durum |
|---|---|
| Phase 12 kapanışı / Phase 11 sürüm doğrulaması | Tamam (§1) |
| Native bağımsız S Island; compact ve expanded | Tamam — gerçek, QA |
| Gerçek Focus durumu | Tamam — gerçek motorla uçtan uca QA |
| Gerçek AI durumu | Kısmi — Phase 07 hook köprüsüne bağlı, hakem kuralları birim testli; native uçtan uca ve ekran görüntüsü **NOT_RUN** (ISL-12) |
| Gerçek Automation durumu | Kısmi — otomasyon motoru olaylarına bağlı, hakem kuralları birim testli, iptal reddi native QA'da; çalışan bir akışla native uçtan uca **NOT_RUN** (ISL-13) |
| Asistanla doğal dil uygulama başlatma | Tamam — onay kartı QA'da; gerçek başlatma MANUAL (ISL-09) |
| Global kısayollar | Tamam — AltGr çakışması dürüstçe raporlanıyor (ISL-04) |
| Native Dock | Tamam — isteğe bağlı, varsayılan kapalı |
| Monitör ve DPI | Tamam — tek monitörde gerçek; çoklu monitör birim testli, MANUAL (ISL-05) |
| Fullscreen suppression | Tamam — gerçek oyunla gözlendi; exclusive kip sınırı (ISL-02) |
| Windows bildirimleri | Desteklenen yedek: Island içi bildirim; toast desteklenmiyor (ISL-07) |
| Medya entegrasyonu | Tamam — okuma gerçek; uygulama içi kontrol etkisi MANUAL (ISL-03) |
| Kullanıcı kontrollü startup | Tamam — izole anahtarda QA; gerçek Run MANUAL (ISL-08) |
| Desktop Integration Settings | Tamam |
| Hedefli güvenlik ve yaşam döngüsü testleri | Tamam (§4, §8) |
| Güncel release EXE | Tamam (`target/release/S.exe`) |
| Güncellenmiş ROADMAP | Tamam — 2026-12-05 revizyonu: Phase 14–20 yeni sıralama, eski Phase 14 kapsamı Phase 20'ye taşındı |
| Ekran görüntüleri (compact, expanded, Focus, Assistant, AI) | AI durumu hariç alındı (§10) |

## 13b. Kullanıcı manuel QA ve kapanış düzeltmeleri (2026-12-05)
Kullanıcı gerçek kullanımda 12/12 PASS verdi: Island konumu, genişleme, gerçek medya bilgileri, albüm kapağı, müziğe tepki veren görselleştirici, müzik durdurma, sonraki şarkı, ses kontrolü, Claude başlatma onay kartı, Focus + müzik eşzamanlı, tepside Island, görsel tasarım ve animasyonlar (ACCEPTED). Bunlar yeniden test edilmedi.

Kullanıcının bildirdiği sorunlar ve düzeltmeler:
- **Asistan taslağı kayboluyordu:** Island daralınca giriş kutusu DOM'dan kalkıyordu. Taslak artık bellekte tutulur, yeniden açınca geri gelir; imleç konumu korunur. Island penceresi gizlenip yok edilirse (kullanıcı "gizle") taslak bilinçli olarak tutulmaz.
- **Kaydırma başa atlıyordu:** Canlı güncellemeler paneli yeniden çiziyordu. Kaydırma konumu sekme başına korunur; kaydırıcı sürüklenirken yeniden çizim bırakılana kadar bekler.
- **Sorulan soru görünmüyordu:** Asistan sekmesinde yanıtın üstünde sorulan metin gösterilir.
- **AltGr çakışması (ISL-04):** Varsayılanlar Ctrl+Alt+Shift+A/I/S; eski varsayılanlar bir kez taşınır.

Doğrulama: taslak ve kaydırma davranışı son release exe üzerinde hedefli bir CDP betiğiyle doğrulandı (daraltınca giriş kutusu yok → yeniden açınca taslak geri geldi; canlı güncellemeden sonra kaydırma 80 px'te kaldı). Bu betik depoya eklenmedi; davranış kullanıcının manuel kullanımında da doğrulanacak. Kısayol taşıma kuralı `s-island` birim testinde.

Hâlâ açık (PASS değil): gerçek Claude başlatma sonucu (ISL-09), AI oturum olayı (ISL-12), Automation uçtan uca (ISL-13), çoklu monitör (ISL-05), Windows başlangıcı (ISL-08), exclusive tam ekran (ISL-02).

## 14. Git durumu
- Dal `feature/phase-13-island` mantıksal commit'lerle `main`'e entegre edildi; normal push (force yok). `v0.9.0-beta.1` etiketi ve kaynak pre-release (başlık: "S v0.9.0-beta.1 — Spatial Experiences & Native S Island"); EXE yüklenmedi. CI/CodeQL sonucu Phase 14 ilerleme notunda.
- Ekran görüntüleri ve `tests/out/` Git dışında.
- Güncel release EXE: `target/release/S.exe` (son kodla derlendi, qa-desktop-island bununla koştu).

## 15. Kapanış
- Kullanıcı Phase 13'ü kabul etti (Phase 14 promptu §1). ADR-0023 kabul edildi; CLAUDE.md güncellendi.
- `v1.0.0` yalnız Phase 20'de.

**S — PHASE 13 NATIVE S ISLAND & DESKTOP INTEGRATION ACCEPTED / CLOSED**
