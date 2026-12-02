# S — Phase 04 Teslim Raporu: Projects Engine & Project Intelligence

**Durum:** **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-12-02). ADR-0014 rev. 2 kabul edildi. Manuel QA listesi (§13) kullanıcı tarafından **yürütülmedi → NOT_RUN** (PRJ-01, PRJ-02 açık); büyük gerçek kök performansı (PRJ-03) **açık**. Kapanış: §14.
**Başlangıç kapısı:** Phase 03S ACCEPTED/CLOSED; `97cc8a5` CI + CodeQL success, 0 açık uyarı; `v0.1.0-alpha.2` yayında. Ara kayıt: `PHASE_04_PROGRESS.md`. Mimari sapma: **ADR-0014 (önerildi)**.

## 1. Tamamlanan işlevler
| Alt faz | Teslim |
|---|---|
| 04A Engine | `s-projects` (katman 4): `detect`, `scan`, `git`, `runtime`, `engine`. `s-security`: `scope` (ScopedPath), `git` (sabit argümanlı salt okunur), `launch` (tipli başlatıcı). `s-persistence` v3 (`project_roots`, `projects`). |
| 04B Keşif | Native klasör seçici (Rust, IFileOpenDialog) ile **tek proje** veya **ana klasör**; çoklu kök; kökü kaldırma; yeniden tarama; iptal; proje gizleme; keşif kapsamı paneli (son tarama raporu, izlenmeyen bağlantı sayısı). Başlangıçta tarama yok; kayıtlar SQLite'tan. |
| 04C Metadata & Git | 19 tür, kanıt dosyası, diller, paket yöneticisi, derleme sistemi, manifestler, üst düzey yapı, bileşenler, README tek paragraf (düz metin); kategori, not, favori, arşiv. Git: dal, bağımsız HEAD, son commit/tarih/mesaj, staged/unstaged/untracked/çakışma, merge/rebase/cherry-pick/revert/bisect, upstream, ahead/behind (son fetch notuyla), uzak depolar (kimlik bilgisi redaksiyonu), GitHub/GitLab/Bitbucket sahip/depo + güvenli web adresi. |
| 04D Runtime | Phase 03 örnekleyici önbelleğinden (yeni toplayıcı yok): Verified süreç (exe proje klasöründe), Verified port (doğrulanmış sürecin), Verified/Probable kapsayıcı (Compose `working_dir` / yalnız ad). Durumlar: Çalışıyor / Doğrulanmış bileşen yok / Kısmen / Bilinmiyor; eksik girdiler "gap" olarak. |
| 04E UI | React canlı **Projects** (onaylı galeri düzeni: başlık, raflar, posterler, liste görünümü; arama, teknoloji/tür/Git/çalışma/kategori filtreleri, sıralama, favoriler, arşiv; ilk kullanım ekranı; tarama çubuğu) ve **Mission Space** (hero, araç satırı, sekmeler: Genel bakış / Git / Çalışma / Notlar / Etkinlik, ray). Kimliği korunan üretilmiş kapak (token renkleri, monogram, kimliğe bağlı desen; uzak görsel yok). Tarayıcı prototipi etiketli demo ekranlarını korur. |
| 04F Launcher + entegrasyon | Klasör, Terminal, VS Code, Visual Studio, Unity (proje sürümü), JetBrains, Claude CLI, Codex CLI, Web'de aç. Home "devam eden" şeridi gerçek favori/son S etkileşimi projeleri; S Command proje bul/aç/klasör/Git/süreçler/IDE + yerel kural tabanlı cümleler; Atlas canlı katmanında doğrulanmış proje → çalışan bileşen; İzin Merkezi `projectFolders` kaynağı. |

## 2. Gerçek proje keşfi sonucu (bu makine, yalnız toplu değerler)
- Ölçülen kök: 1 ana klasör → **1 proje** (çok bileşenli; Node + React + Rust + Tauri + Git doğru, tek proje olarak). 20 ms, 2 klasör ziyaret, Git okuma 96 ms. İkinci örnek kök makinede yok. Büyük kök ölçülmedi (PRJ-03).
- Sentetik fikstür (native QA): 6 proje doğru (monorepo bir kez, `notes/` proje değil, `node_modules`/`target` atlandı, junction arkasındaki proje bulunmadı), 8 klasör, 2 ms motor süresi.

## 3. Desteklenen türler
Node.js, React, Next.js, Vue, Python, FastAPI, Django, Flask, Rust, Tauri, Unity, Unreal Engine, .NET, Java, Go, C/C++, Docker Compose, Flutter, Git. Kanıtsız tür "Bilinmiyor". Monorepo: `apps/*`, `packages/*`, `services/*` ve üst düzey bileşen klasörleri; Git'i olmayan `frontend/` + `backend/` kardeşleri tek ürün sayılır.

## 4. Git ve runtime doğruluğu
- Gerçek geçici depo (Rust + native QA): dal `main`, son commit mesajı, staged/unstaged/untracked = 1/1/1, upstream yokken ahead/behind **bilinmiyor** (tahmin yok), remote `https://user:…@github.com/…` → kimliksiz URL + doğru sahip/depo/web adresi. `.git` dosyası kök dışını gösterirse okunmaz.
- Runtime: python.exe / node.exe klasör dışında → atanmadı; 3000/8000 portları tek başına → atanmadı; yalnız ad eşleşen Compose → "Olası". Çalışma klasörü kullanılmaz (güvenli okunamaz).

## 5. Launch entegrasyonları
| Araç | Çözüm | Bu makinede |
|---|---|---|
| Klasör | `%WINDIR%\explorer.exe <kök>` | var |
| Terminal | PowerShell 7 ya da Windows PowerShell, `-NoLogo`, cwd=kök, yeni konsol | var |
| VS Code | `%LOCALAPPDATA%\Programs\…` / `%ProgramFiles%\…\Code.exe` | yok (doğru raporlandı) |
| Visual Studio | `%ProgramFiles%\Microsoft Visual Studio\<sürüm>\<sürüm türü>\…\devenv.exe` (kökteki .sln) | — |
| Unity | `ProjectVersion.txt` sürümü → Hub editör klasörü, `-projectPath` | sürüm kurulu değil → gerekçeli kapalı |
| JetBrains | `%ProgramFiles%\JetBrains\*` / `%LOCALAPPDATA%\Programs\*` | — |
| Claude CLI | `%USERPROFILE%\.local\bin\claude.exe` (npm `.cmd` → desteklenmez) | var |
| Codex CLI | npm paketinin `codex.exe`'si / `.local\bin` (`.cmd` → desteklenmez) | yok |
| Web'de aç | yalnız `https://{github,gitlab,bitbucket}/{owner}/{repo}`, ShellExecute | — |
AI CLI'larda onay diyaloğu; istem/bayrak yok. Gerçek açma eylemleri **elle doğrulanacak** (PRJ-01).

## 6. Güvenlik sınırları (özet; ayrıntı SECURITY_MODEL §16, ADR-0014)
Kökler yalnız klasör seçiciden; sürücü kökü/ağ yolu reddi; ScopedPath (kanonik, bileşen bazlı, junction kaçışı reddi, her kullanımda yeniden doğrulama); reparse izlenmez; manifest ≤ 256 KB veri; hiçbir şey çalıştırılmaz; proje klasörüne yazılmaz (QA içerik parmak izi). IPC: 17 yeni komut (10 READ_ONLY, 7 LOW_RISK), yol/exe/URL/komut kabul eden komut yok, `deny_unknown_fields`, kimlik biçimi denetimi, negatif testler. Audit: kök ekle/kaldır, proje kaldır, aç, web'de aç. Yeni Tauri izni/eklentisi yok; CSP değişmedi; React otomatik kaçış, vanilla yüzeylerde `esc()`.

## 7. Test sonuçları (bu faz, gerçek koşular)
| Test | Sonuç |
|---|---|
| `cargo fmt --check` / `clippy --workspace -D warnings` | temiz / 0 uyarı |
| `cargo test --workspace` | geçti: s-core 13, s-persistence 13 (+v2→v3), s-security 14, s-system 30, s-projects 16 (+1 isteğe bağlı ölçüm, ignored), s-desktop 28 |
| `tsc` + `pnpm build` + `pnpm test:unit` | OK · 17/17 |
| **qa-projects.mjs** (yeni, release EXE, izole veri + sentetik fikstür) | **53/53** |
| qa-security.mjs | 33/33 |
| qa-native.mjs | 107/107 · 3 manuel (Phase 04'e göre güncellendi: şema v3, demo `#/projects/s` yerine canlı "bulunamadı" kontrolü) |
| qa-system.mjs | 80/80 (Projeler artık kasıtlı abone olduğundan "abonesiz" ve "System'den çıkış" kontrolleri Odak ekranına taşındı; İzin Merkezi 9 kaynak; Atlas kanıt kuralı) |
| cargo-deny / `pnpm audit --prod` | ok / 0 açık; yeni bağımlılık yok (yalnız `windows` özellikleri: Com, Shell, Shell_Common, WindowsAndMessaging) |
| Prototip paketleri (`design/experience/tests/*`) | **NOT_RUN — gerekçe:** prototip kaynağı bu fazda değişmedi |
| Gerçek kullanıcı DB'si | Her native koşuda SHA-256 ile değişmedi |

## 8. Performans (ölçülen)
| Ölçüm | Değer |
|---|---|
| Keşif (gerçek kök, 1 proje) | 20 ms; Git okuma 96 ms |
| Keşif (fikstür, 6 proje) | 2 ms motor · ~180 ms uçtan uca |
| Projects ekranı boşta (10 sn) | CPU **%0,06** (tüm çekirdekler, süreç ağacı) · özel WS 119 MB (Phase 03 Home 114 MB) |
| Project Details açılış | ~109 ms |
| Tarama sonrası | tarama iş parçacığı biter; Projects aboneliği (süreç 10 sn, port 30 sn, Docker 60 sn) ekrandan çıkınca kalkar (qa-system) |

## 9. Graphify
`graphify update .` (AST) birkaç kez; `s-persistence` `pub use` kaynaklı döngü giderildi; son durum **0 döngü**. Semantik analiz yok. **Token maliyeti: 0.**

## 10. Açık riskler
PRJ-01 gerçek araç başlatma (manuel), PRJ-02 gerçek klasör seçici (manuel), PRJ-03 büyük kök performansı, PRJ-04 `git status` yerel filtreler (ADR-0014), PRJ-05 galeri/Home'da Git değişiklik göstergesi yok (bilinçli), PRJ-07/08 Storage/AI/Island adaptörleri kısmi. ADR-0014 kabul edilirse ARCHITECTURE/MODULE_CATALOG/ROADMAP'teki `gix` ifadeleri güncellenir.

## 11. EXE ve Git durumu
- `target\release\S.exe` — 10 031 616 bayt (imzasız; dağıtılmaz).
- Dal `feature/phase-04-projects-engine` (main `97cc8a5`'ten); 33 değişen + 14 yeni dosya, **commit edilmedi**. main ve tag'ler değişmedi; push yok.

## 12. Kullanıcı manuel QA listesi
1. Projeler › **Klasör ekle** → kendi proje ana klasörünü seç; projeler ve türleri doğru mu? (iptal → hiçbir şey eklenmez; `C:\` seçimi reddedilmeli)
2. Bir projede **Git** sekmesi: dal / değişiklik sayıları `git status` ile aynı mı?
3. **Klasörü aç**, **Terminal** (proje klasöründe açılıyor mu, yazılabiliyor mu?), varsa **VS Code / Visual Studio / JetBrains**.
4. **Claude CLI**: onay diyaloğu → terminal proje klasöründe açılıyor mu; S istem göndermiyor mu?
5. Projede çalışan bir şey başlat (ör. `target\…\*.exe` ya da Compose) → **Çalışma** sekmesi Doğrulandı gösteriyor mu?
6. Not/kategori/favori → yeniden başlatmada korunuyor mu; **Keşif kapsamından çıkar** → dosyalar yerinde mi?
7. Açık/koyu tema ve TR/EN'de Projects ve Mission Space görünümü.

## 13. Kapanış revizyonu (2026-12-02)
**ADR-0014 güvenlik koşulu — kapandı.** Rev. 1 çağrısının deponun yerel filtre sürücüsünü çalıştırdığı sentetik depoda **doğrulandı**. Düzeltme: `s-security::git::vet_repo` izin listesi kapısı (filtre/diff/merge sürücüsü, `core.fsmonitor`, `include(If)`, credential, gpg, partial clone, bilinmeyen anahtar → **Restricted**, git hiç çalışmaz, sayılar UNAVAILABLE + neden); `run()` yalnız `VettedRepo` kanıtıyla; ek: `--ignore-submodules=all`, `protocol.allow=never`, `GIT_NO_LAZY_FETCH=1`, `GIT_CONFIG_*`/`GIT_SSH*`/askpass ortamı temizlenir. gix gerekmedi (ADR-0014 rev. 2).
- Testler: kontrol (düz git filtreyi çalıştırır) ↔ S (çalıştırmaz) karşılaştırmalı; include, fsmonitor, kancalar; index/nesne/çalışma ağacı bayt düzeyinde aynı. s-security 15, s-projects 20 (+1 ignored).

**Git göstergeleri — eklendi.** Durumlar Temiz / N değişiklik / Bilinmiyor / Kullanılamıyor; kullanıcının başlattığı taramada depo başına bir okuma + ayrıntı ekranındaki okumayla güncellenen önbellek (kart başına sorgu yok, ipucunda okuma zamanı). Galeri kartı + liste + Git filtresi (değişiklikli/temiz), Home şeridi.

**Kısmi entegrasyonlar.** `projects/adapters.ts`: ortak `ProjectRef` (S proje id), `storageProjectFolders()`, `aiProjectRefs()`, `islandProjectContext()`. Island prototipinin "workspace" kapsülü S'de açılan son projeyi gösterir/açar. Storage taraması, AI oturum eşleme, native Island **başlatılmadı**.

**Hedefli doğrulama (release EXE, izole veri):** qa-projects **65/65** (hostile depo, rozetler, Git filtresi, Home göstergesi, Island bağlamı), qa-security **33/33**, qa-native **107/107** (Island/Home her ekranda olduğu için). Büyük keşif: sentetik 150 proje + 600 gürültü klasörü → tümü bir kez, 818 klasör, ~107 ms. Rust fmt/clippy temiz; tsc/build; birim 17/17. qa-system ve prototip paketleri **çalıştırılmadı** (s-system ve prototip değişmedi). Projects boşta CPU %0,05, özel WS 131 MB. Gerçek DB değişmedi. Graphify AST, 0 döngü, 0 token.

**EXE:** `target\release\S.exe` (10 063 872 bayt, imzasız, dağıtılmaz).

### Manuel kontrol listesi
1. **Proje ekle / Klasör ekle** → kendi klasörünü seç (iptal ve `C:\` reddi dahil).
2. **Galeri:** türler doğru mu; arama/filtreler; Git rozeti (Temiz / N değişiklik / Kullanılamıyor).
3. **Home:** favori projede Git göstergesi.
4. **Ayrıntılar:** Git sekmesi `git status` ile aynı mı; Çalışma sekmesi; notlar yeniden başlatmada kalıyor mu.
5. **Klasörü aç** ve **Terminal** (proje klasöründe, yazılabilir).
6. **Claude CLI / Codex CLI:** onay diyaloğu çıkıyor mu; terminal proje klasöründe; S istem göndermiyor.
7. **İzin kaldırma:** Keşif kapsamı › Kapsamdan çıkar → kayıtlar gider, dosyalar yerinde.

## 14. Kapanış (2026-12-02)
- Mimari belgelerdeki `gix` ifadeleri ADR-0014 rev. 2 ile hizalandı (ARCHITECTURE, INTEGRATION_CAPABILITIES, MODULE_CATALOG, ROADMAP).
- Manuel kontroller PASS sayılmadı: §13 listesi NOT_RUN; PRJ-01/02/03 QA_OPEN_ITEMS'ta açık.
- Commit, main'e fast-forward ve `git push origin main`; CI/CodeQL sonucu: §15.

## 15. GitHub doğrulaması (2026-12-02)
- `main` = `3d18ebf` (fast-forward; force push yok, backup dalları yerel). CI run `46876241024` **success**; "Push on main" (CodeQL) `46876237507` **success**.
- CodeQL `3d18ebf` analizleri: rust, javascript-typescript, python, actions — **0 açık uyarı**. Yayın engelleyici güvenlik sorunu yok.
