# Phase 06 — Storage Intelligence Engine · Rapor

**Durum:** **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-12-02). ADR-0016 **kabul edildi**. Temizlik yürütmesi preview-only (dry-run) kalır. Kapanış ve `v0.3.0-alpha.1` kanıtı: `PHASE_07_REPORT.md` §1. Gerçek tam disk taraması (STO-02), tarama sırasında tepe RAM (STO-08) ve §13 manuel kontroller **açık**; PASS sayılmaz.

## 1. Phase 05 kapanışı ve sürüm
- Phase 05 **ACCEPTED/CLOSED**, ADR-0015 kabul edildi. WS-01…06 açık kaldı; §8 manuel kontroller koşulmadı, PASS sayılmadı. Son CSS değişikliği yalnız görsel olarak doğrulandı: qa-workspaces 68/68 o değişiklikten önce koşmuştu.
- CLAUDE.md'ye kalıcı "Minimum tekrar, maksimum doğrulama" politikası eklendi.
- Commit'ler `main` üzerinde:
  - `8c7e5ab` — *S: Phase 05 Workspaces Engine & Native Window Management — accepted and closed*
  - `7750dd8` — *S: v0.2.0-alpha.1 — Projects & Workspaces* (sürüm metaverisi, CHANGELOG, README tr/en, SECURITY.md)
- Push yalnız `git push origin main` ve `git push origin v0.2.0-alpha.1`; force push yok, eski etiketlere dokunulmadı.
- CI: 46901427836 ✅, 46903049197 ✅. CodeQL: 46901425213 ✅, 46903048821 ✅, açık uyarı 0.
- Release: https://github.com/ErdemYy/S/releases/tag/v0.2.0-alpha.1 — pre-release, yalnız kaynak kod, **0 ek dosya** (imzasız EXE/installer yok).

## 2. Depolama özellikleri
- **Kökler:** klasör (native seçici), yerel sürücü (`X:\`), kayıtlı proje. Birden çok kök; kaldırma yalnız S kayıtlarını siler.
- **Tarama:** kapsam diyaloğu taramadan önce gösterilir. İlerleme (dosya/klasör/boyut/süre) gösterilir; iptal, yeniden tarama ve geçmiş var. Başlangıçta tarama yok.
- **Görünümler:** Harita (treemap), Halkalar (sunburst), Klasörler (tembel ağaç), Dosyalar (arama / uzantı / boyut / yaş / klasör filtresi, sayfalama, "Gezginde göster"), Projeler, Geçmiş (sürücü doluluk grafiği + tablo, son iki taramanın karşılaştırması), Temizlik.
- Onaylı File Universe düzeni korundu: `.stor`, sürücü çubuğu, sekmeler, aynı CSS sınıfları. Yalnız kapsam çubuğu, durum çipleri ve küçük yardımcılar yeni (`storage-live.css`, yalnız token).
- **Klavye:** karo/yay üzerinde Enter ile içeri girilir, Backspace ve merkez ile yukarı çıkılır. Diyaloglar odak tuzağı kullanır ve Esc ile kapanır.
- Tarayıcı prototipi "Demo" etiketli demo ağacını göstermeye devam eder; native sürüm yalnız gerçek veri gösterir.

## 3. Tarama mimarisi
- `crates/s-storage` (katman 4; core, persistence, security). Modüller:
  - `fsx`: Win32 meta veri okuması
  - `scan`: DFS yürüyüşü
  - `tree`: arena ağacı, görünümler, sayfalama
  - `classify`: sınıflandırma
  - `cleanup`: aday, parmak izi, plan
  - `engine`: kökler, önbellek, jeton, geçmiş
- Dizin `FILE_FLAG_OPEN_REPARSE_POINT | BACKUP_SEMANTICS` ile açılır (`\\?\` uzun yol). Girdiler `GetFileInformationByHandleEx(FileIdBothDirectoryInfo)` ile okunur; dosya başına açma yok, içerik okuma yok.
- **Sınırlar:**
  - 300k klasör + 120k dosya düğümü; aşılırsa derin klasörler üst düğüme katılır, toplamlar kesin kalır.
  - Her klasörde en büyük 12 dosya ayrı düğüm, gerisi "diğer dosyalar".
  - Bellekte en çok 3 ağaç; 15 dk süre sınırı.
  - İptal her klasörde ve her 2 048 girdide denetlenir.
- **Sınır güvenliği:**
  - Junction, symlink ve mount point sayılır, izlenmez.
  - Bulut yer tutucuları indirilmez, ayrı sayılır.
  - Ağ/optik/RAM sürücüler reddedilir; yönetici yetkisi istenmez.

## 4. Boyut yöntemi
- **Mantıksal boyut:** dosya uzunluklarının toplamı; her ad sayılır.
- **Diskte boyut:** dizin girdisindeki `AllocationSize` toplamı. NTFS'te aynı dosya kimliği tarama içinde bir kez sayılır (sabit bağ ayıklama, en çok 2M kimlik; aşılırsa "kısmen").
- Sürücü taramasında görünmeyen kullanılan alan "taranmamış alan" olarak gösterilir.
- Her klasörün çocukları klasör toplamına eşittir (sentetik "diğer" / "taranmamış" düğümleriyle). Treemap ve sunburst aynı yanıtı kullanır.
- **Sınır:** yazılmakta olan dosyalarda NTFS dizin girdisi gecikebilir (Explorer ile aynı değer).

## 5. Sınıflandırma
- **Kategoriler:** Source / UserData / Dependency / GeneratedBuild / Cache / Temporary / System / Unknown.
- **Risk düzeyleri:** Low / Caution / High / Protected / Unknown. Her aday gerekçe anahtarları ve yeniden oluşturma maliyeti taşır.
- Yalnız kanıtla:
  - Node: `node_modules` / `.next` / çatı derleme çıktıları / önbellek, `dist` (High)
  - Rust: `target` (Cargo.toml + CACHEDIR.TAG)
  - Python: `.venv` (`pyvenv.cfg`), `__pycache__`, araç önbellekleri
  - pnpm deposu
  - Unity (Assets + ProjectSettings): Library, Temp, Logs, obj, Build (High)
  - Unreal (`.uproject`): Intermediate, DDC, Binaries (High), Saved (High)
- **Korunanlar:** kaynak, `.git`, Unity/Unreal kaynak klasörleri, Windows sistem klasörleri.
- **Risk yükseltmeleri:**
  - Çalışan proje → High
  - Son 24 saatte değişen Low → Caution
  - Okunamayan → Unknown
- Docker/WSL yalnız System ekranında okunur; burada dokunulmaz.

## 6. Gerçek ve dry-run temizlik
- **Phase 06'da yalnız dry-run.** Plan → 120 sn tek kullanımlık jeton → yürütme.
- Her iki adımda yeniden doğrulanır: yol kanonikliği, kök içi, reparse yok, kimlik ve içerik parmak izi. Yürütme öğeleri doğrular ve raporlar; `moved = 0`.
- **Gerekçe (ADR-0016 §9):** Windows dosya işlemi API'si "yalnız Geri Dönüşüm Kutusu, değilse başarısız ol" garantisi vermez. Bir klasörü taşımak, doğrulamadan sonra içine yazılan dosyaları da dışlayamaz.
- Kalıcı silme fallback'i yok; Geri Dönüşüm Kutusu otomatik boşaltılmaz; Docker prune yok; WSL dosyalarına dokunulmaz.
- Bu durum Temizlik ekranında, plan diyaloğunda, S Command'da ve Ayarlar › Sistem'de açıkça yazılı.

## 7. Güvenlik sınırları
- 21 yeni IPC komutu (IPC_CONTRACTS §13). Risk dağılımı: READ_ONLY 14, LOW_RISK 6, CONFIRMATION_REQUIRED 1. Her komutun risk etiketi, capability izni ve Rust doğrulaması var.
- Ön yüz yol göndermez. `FileQuery` `deny_unknown_fields`.
- Audit kayıtları yol içermez. SQLite'a yalnız özet yazılır.
- "Gezginde göster": System32 `explorer.exe`, tek argüman, `safe_arg_path` denetimi.
- CSP gevşetilmedi; capability izin türleri değişmedi; yönetici yetkisi yok. Ayrıntı: SECURITY_MODEL §18.
- Yeni dış bağımlılık yok (yalnız iç crate `s-storage`). `cargo deny` / `pnpm audit` / notices tetiklenmedi.

## 8. Entegrasyonlar
- **Home:** düşük disk uyarısı + son tarama satırı.
- **S Command:** büyük dosyalar / proje boyutları / geçmiş / temizlik önizlemesi. Yalnız gezinme; silme yok.
- **Atlas:** proje → sürücü, taranan kök boyutu.
- **Assistant:** depolama sorusu native'de S özetlerinden yanıtlanır, demo veri kullanılmaz.
- **Ayarlar › Sistem:** izinli kökler, geçmiş istatistiği/temizleme, temizlik modu.
- **Project Details:** depolama özeti + "Projeyi analiz et".
- **Kalıcılık:** migration 5; v4→v5 testi verileri korur. Saklama sınırları:
  - kök başına 30, toplam 400 tarama özeti
  - sürücü örneği en sık 3 saatte bir, 180 gün, en çok 20 000 satır

## 9. Testler (son kod üzerinde)
| Kontrol | Sonuç |
|---|---|
| `cargo fmt --check` · `cargo clippy --workspace --all-targets -D warnings` | ✅ |
| `cargo test --workspace` | 173 geçti, 0 başarısız, 3 önceden yok sayılan. s-storage 16 (sentetik ağaçlar: boyut, hiyerarşi, junction/kök sınırı, sabit bağ, ACL ile reddedilen klasör, iptal/sınır, plan doğrulama, çalışan proje, geçmiş, kök doğrulama); s-persistence 17 (v3/v4→v5); s-desktop 32 (yeni: girdi/sorgu/jeton negatifleri) |
| `tsc` · `pnpm build` · `pnpm test:unit` | ✅ · ✅ · 17/17 |
| `check-version` | ✅ 0.2.0-alpha.1 tutarlı |
| **qa-storage** (yeni, release EXE, izole veri) | **69/69** + 3 bilgi — son derlemede yeniden koşuldu |
| qa-native (şema v5 + tablo listesi güncellendi) | 107/107 + 3 MANUAL |
| qa-security (`#/storage` demo seçici kontrolü qa-storage'a taşındı) | 32/32 |
| qa-projects (Project Details değişti) | 65/65 |
| qa-workspaces (Home/Command/Atlas değişti) | 68/68 |

- qa-native/security/projects/workspaces, Storage modülündeki döngü düzeltmesinden önceki derlemede koşuldu. Düzeltme yalnız dosya taşımaydı (davranış değişmedi); son derlemede qa-storage + tsc + unit yeniden koşuldu.
- Her QA koşusunda kullanıcının üretim S klasörü SHA-256 ile karşılaştırıldı: değişmedi.
- QA sırasında bulunup düzeltilen hatalar:
  - 64 KiB altı dosyalar hiç listelenmiyordu (arama ve düşmanca ad testi başarısızdı). Artık her klasörün en büyük 12 dosyası, boyut eşiği olmadan, listeleniyor.
  - Klasör bütçesi dosya düğümlerini de sayıyordu. Artık ayrı sayılıyor.

**Olay notu (dürüstlük; neden kesinleşmedi):** İlk qa-storage denemesinde (18:14) kullanıcının üretim veritabanı v2'den v5'e migrate edildi; otomatik yedek `s.v2.bak` oluştu.
- Kanıt: üretim DB'si 18:14:37'de açıldı. QA'nın başlattığı örnek pencere açamadan çıktı, yani tek-örnek eklentisi başlatmayı zaten çalışan bir S'ye yönlendirdi. Test-veri dizini korumasının birim testi bu kabukta geçiyor. Sonraki dört native QA koşusunda üretim klasörü değişmedi.
- Sonuç: **muhtemel** neden, QA dışında açılmış bir S örneğidir. Bu kesinleşmiş bir bulgu değildir: o anki süreç listesi kaydedilmedi; QA'nın başlattığı örneğin üretim dizinini açması tamamen dışlanamaz.
- Önlem (kapanışta genişletildi): ortak sürücü `tests/native.mjs` artık **tüm** native QA paketlerini, test dışı bir S çalışıyorsa başlamadan durduruyor (çıkış kodu 2). Çalışan S kapatılmıyor. Doğrulama: izole `s-test-*` verisiyle başlatılmış bir S açıkken qa-security çıkış 2 ile durdu.
- Kapanış doğrulaması (salt okunur; dosyaların kopyası üzerinde): üretim DB'si şema v5, 5 migration, `integrity_check = ok`. Tercih (1), yerel durum (1) ve metrik geçmişi (17) satırları `s.v2.bak` ile aynı; v5 tabloları boş. Özgün dosyaların SHA-256'sı kontrol öncesi ve sonrası aynı. `s.v2.bak` silinmedi, geri yüklenmedi.

## 10. Performans
| Ölçüm | Değer |
|---|---|
| 24 000 dosya / 420 klasör sentetik ağaç taraması | 132–184 ms (3 koşu) |
| İptal gecikmesi | 7 ms (< 1 sn hedefi) |
| Depolama ekranı boşta (10 sn) | CPU %0,00–0,55 · özel WS 130 MB (süreç ağacı) |
| Ana JS chunk | 121,5 → 123,8 kB gzip (+2,3; bütçe ≤ 250). Ekran `storage-live` 10,5 kB + `i18n-storage` 9,1 kB gzip, lazy |
| Tarama sırasında tepe bellek | NOT_MEASURED: tarama örnekleme aralığından (400 ms) kısa sürdü (STO-08, açık) |
| Gerçek tam sürücü taraması | NOT_RUN: kullanıcı diski taranmadı (STO-02) |

## 11. Graphify
- `graphify update .` (AST, LLM'siz) koşuldu; token maliyeti **0**. Semantik analiz yok.
- `graphify cycles`: Storage.tsx ↔ Views.tsx döngüsü `shared.tsx` ile giderildi. Kalan `fsx.rs → fsx.rs` aynı dosyadaki `mod win { use super::*; }` kaynaklı bir araç yanlış pozitifidir, gerçek döngü değildir.

## 12. Riskler ve açık maddeler
- STO-01 gerçek Geri Dönüşüm Kutusu taşıma yok (bilinçli).
- STO-02 tam sürücü (MANUAL).
- STO-03 bulut/sıkıştırılmış dosyalar (MANUAL).
- STO-04 Gezgin (MANUAL).
- STO-05 açık tema + EN (MANUAL).
- STO-06 gerçek düğüm sınırı (KISMİ).
- STO-07 `app_get_capabilities` sağlayıcı modu (project/workspace/storage hâlâ "fixture", Phase 04'ten süren).
- Diskte boyutun yazılmakta olan dosyalarda gecikmesi.
- WS-01…06 (Phase 05) açık kalır.

## 13. Manuel QA listesi
1. Kendi bir proje klasörünü ekle → kapsam diyaloğu → tara → harita/halka/ağaç/dosya toplamları Explorer "Özellikler" ile tutarlı mı?
2. C: sürücüsünü ekle ve tara: süre, "taranmamış alan", iptal.
3. OneDrive klasörü: yalnız bulutta duran dosyalar indirilmemeli (simge değişmemeli).
4. "Gezginde göster" (dosya seçili açılmalı).
5. Temizlik: node_modules/target seç → önizleme → "Önizlemeyi çalıştır" → hiçbir dosya taşınmamalı.
6. Açık tema ve İngilizce görünüm.
7. Ayarlar › Sistem › Depolama geçmişini temizle.

## 14. EXE ve git durumu
- EXE: `target\release\S.exe` (yerel derleme, imzasız, yayınlanmaz).
- Git: `feature/phase-06-storage-intelligence`, HEAD `7750dd8`. Yeni crate, IPC kabuğu, React Storage, entegrasyonlar, testler ve belgeler **commit edilmemiş** çalışma ağacında. Push yok.
