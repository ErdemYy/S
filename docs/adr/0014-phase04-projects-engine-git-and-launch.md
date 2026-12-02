# ADR-0014 — Phase 04 Projects Engine: Git okuma, keşif kapsamı ve proje başlatıcı

**Durum:** Kabul edildi (rev. 2, kullanıcı onayı 2026-12-02).

## Bağlam
- Planlanan `gix` yerine dosya okuma + `git.exe` seçilmişti. Rev. 1, `git status`'un deponun **yerel** yapılandırmasındaki filtreleri çalıştırabileceğini "bilinen sınır" olarak bırakmıştı. Kullanıcı bunu kabul etmedi: keşfedilen bir deponun yapılandırması S aracılığıyla kod çalıştıramamalı.
- Doğrulama (Phase 04 kapanışı): `[filter "x"] clean = …` + `.gitattributes` içeren sentetik depoda, rev. 1'in çağrısı filtreyi **çalıştırdı** (işaret dosyası oluştu). Sorun gerçekti.

## Karar (rev. 2)
1. **Yapılandırma kapısı (`s-security::git::vet_repo`)** — her `git.exe` çağrısından önce deponun kendi `config` (ortak dizin) ve `config.worktree` dosyaları ayrıştırılır; yalnız izin listesindeki anahtarlar kabul edilir (çekirdek depo ayarları, `remote.*.url/fetch/…`, `branch.*`, `user.name/email`, `lfs` sürüm anahtarları, `color/advice/alias/…`). Şunlardan **herhangi biri** depoyu "Restricted" yapar ve S orada **hiç git çalıştırmaz**: `filter.*`, `diff.*`/`merge.*` sürücüleri, `core.fsmonitor`, `core.sshCommand`, `core.worktree`, `core.pager` vb. bilinmeyen `core.*`, `include`/`includeIf`, `credential.*`, `gpg.*`, `http.*`, `extensions.partialclone`, `remote.*.promisor`, LFS transfer ajanları, devam satırı, bilinmeyen bölüm/anahtar, reparse noktası ya da 256 KB üstü dosya. `run()` yalnız kapının ürettiği `VettedRepo` kanıtıyla çağrılabilir (tip düzeyinde zorunlu).
2. **Restricted durumunda:** dal, HEAD, upstream yapılandırması, uzak depolar ve süren işlemler yine dosyalardan okunur (program çalışmaz). Değişiklik sayıları, ahead/behind ve son commit **UNAVAILABLE** + neden (`filter.clean` gibi ilk engelleyen anahtar).
3. **Ek sertleştirme (tüm çağrılar):** `--no-optional-locks` / `GIT_OPTIONAL_LOCKS=0` (index yazılmaz), `--ignore-submodules=all` (alt modül süreçleri yok), `core.fsmonitor=false`, `core.hooksPath=NUL`, `core.untrackedCache=false`, `protocol.allow=never` + `GIT_NO_LAZY_FETCH=1` (hiçbir ağ/taşıma, kısmi klonda tembel indirme yok), `--no-pager`, `--no-show-signature`; `GIT_DIR`, `GIT_CONFIG_*`, `GIT_SSH*`, `*_ASKPASS`, `GIT_EXEC_PATH` miras alınmaz; istem kapalı; 6 sn zaman aşımı; 512 KB çıktı sınırı; PATH'ten git yok. Kabuk/enterpolasyon yok.
4. **Güven sınırı:** kullanıcının kendi global/sistem Git yapılandırması (ör. kendi kurduğu Git LFS filtresi) kullanıcının ortamıdır ve kısıtlanmaz; depoya ait yapılandırma güvenilmez kabul edilir. Klonlanan depolar `.git/config` taşımaz; risk, kopyalanmış/arşivden açılmış `.git` klasörleridir — kapı bunu kapatır.
5. **gix değerlendirmesi:** gerek kalmadı. Kapı + bayraklarla tüm depo kaynaklı yürütme yolları kapandı ve testle doğrulandı; gix `status` büyük bir bağımlılık ağacı ekler ve onun da filtre sürücüsü yürütmesi ayrıca kısıtlanmalıdır. Yeni bağımlılık yok.
6. Keşif kapsamı ve başlatıcı kararları rev. 1 ile aynı (klasör seçici, ScopedPath, kapalı `ToolId`, tipli argümanlar, `.cmd` yok, audit).

## Kanıt (sentetik fikstürler, `crates/s-projects/src/git.rs` testleri + `qa-projects.mjs`)
| Senaryo | Düz `git status` (kontrol) | S |
|---|---|---|
| Yerel `filter` sürücüsü + `.gitattributes` | işaret dosyası **oluşur** | oluşmaz; Restricted (`filter.clean`) |
| `include` ile dışarıdan filtre | — | oluşmaz; Restricted |
| `core.fsmonitor = ./script` | — | oluşmaz; Restricted |
| `post-index-change`, `post-checkout`, `pre-commit` kancaları (zararsız yapılandırma) | — | kanca çalışmaz; sayılar okunur; index, nesneler ve çalışma ağacı **bayt düzeyinde aynı** |
| Release EXE, izole veri (native QA) | — | işaret yok; galeri "kullanılamıyor"; ayrıntıda neden |

## Sonuçlar
- Git for Windows yoksa veya depo Restricted ise sayılar dürüstçe "kullanılamıyor".
- ARCHITECTURE/INTEGRATION_CAPABILITIES/MODULE_CATALOG/ROADMAP'teki `gix` ifadeleri bu kararla güncellendi (Phase 04 kapanışı).
