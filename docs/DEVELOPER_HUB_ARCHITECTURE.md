# S — Geliştirici Merkezi Mimarisi (Phase 22, ADR-0032, ADR-0033)

## 1. Yapı
```
screens/developer/*   14 görünüm (React, ilk ziyarette yüklenir)
src/terminal/*        ayrı terminal penceresi (terminal.html)
        │ IPC
developer_cmd.rs · terminal_cmd.rs · dev_assistant.rs      (katman 6, iş mantığı yok)
        │
s-developer (5)  →  s-projects (4) · s-system (3) · s-terminal (3) · s-security (2) · s-persistence (1)
s-terminal  (3)  →  s-security (2)
```
`s-terminal` proje, Asistan veya otomasyon bilmez. `s-developer` hiçbir işlevinde komut satırı almaz.

| `s-developer` modülü | Görev |
|---|---|
| `tools` | 28 aracın konumu, sürümü, durumu |
| `env`, `graph` | Manifest, kilit dosyası, sanal ortam; Graphify özeti |
| `gitc`, `github` | Git okuma ve beş onaylı yazma; `gh` ile GitHub okuma |
| `runs`, `results` | Profiller, onay parmak izi, kuyruk, çıktı, test özeti |
| `ports`, `docker` | Port sahipliği ve loopback denetimi; yerel Docker Engine |
| `shells` | Terminal başlatma tanımı (kabuk türü → program + sabit parametre) |

## 2. Yaşam döngüsü ve maliyet
- Motor kurulurken iş parçacığı, süreç, dosya taraması ve bağlantı başlatmaz.
- Görünüm verisini açılınca ve Yenile ile okur. Yoklama yalnız çıktı penceresi açıkken ve program çalışırken vardır (saniyede bir).
- `developer://changed` ve `terminal://changed` olayları veri taşımaz; dinleyen yüzey durumu yeniden okur.
- `developer` ve `terminal` Phase 21 modülleridir, ayrı ayrı kapatılabilir. Çalışan iş varken kapatma `errors.module.busy` döndürür.

## 3. Veri
Şema v12 değişmedi. `app_meta` içinde iki kayıt vardır: `developer.v1` (profiller, son 100 sonuç, iki tercih) ve `terminal.settings`. Program çıktısı saklanmaz; çalışırken en çok 1 MB, bitince son 256 KB ve en çok 10 işlem için bellekte kalır. Profiller S Backup kapsamında değildir (DEV-03).

## 4. Proje okuma sınırları
Yalnız kayıtlı projeler okunur ve kök kaldırılınca erişim aynı anda biter. Sınırlar: derinlik 3, 400 klasör, 80 manifest, dosya başına 1 MB, kilit dosyası 12 MB, 1.500 bağımlılık. Aşılırsa arayüz bunu söyler.

## 5. Git
Bütün çağrılar `vet_repo` → sabit argümanlı `git.exe` yolundadır; kancalar, fsmonitor, harici fark programı ve imzalama kapalıdır. Yazma: `plan_git` (komut, depo, dosyalar, uyarılar) → jeton → `execute_git`. Jeton HEAD, indeks ve çalışma ağacı durumuna bağlıdır; arada değişiklik olursa `dev.err.repoChanged`.

## 6. Çalıştırma profilleri
`queued → running → (stopping) → passed | failed | finished | cancelled | timedOut | interrupted`

Aynı anda en çok 4 işlem, 10 bekleyen. Programlar: cargo, node, npm, pnpm, python, uv, dotnet, go, cmake, java, compose, graphify, arduino-cli. npm/pnpm `.cmd` sarmalayıcısıyla değil, `node.exe` ve paketin kendi giriş dosyasıyla başlar. Durdurma önce Ctrl+C, 5 sn sonra ayrı onayla zorla sonlandırmadır.

## 7. Entegrasyonlar
| Yüzey | Bağ |
|---|---|
| Projeler | Proje ayrıntısında çalışan iş, son sonuç, bağlantı ve terminal |
| Asistan | `get_developer_status`, `open_terminal`, `run_dev_profile`; yalnız kullanıcı, yerel |
| S Command, Home | Bağlantılar; etkin iş, açık terminal, son başarısız sonuç |
| AI Center | Claude/Codex'i terminalde açma bağlantısı. Etkileşimli oturum, S'nin AI görevi değildir ve öyle sayılmaz |
| Etkinlik Merkezi, Island | Test/derleme/servis sonucu; yalnız profil adı. Island bildirimi varsayılan kapalı |
| Automation | `runProfile` adımı |
| Atlas | Proje → S'nin başlattığı çalışan profil ilişkisi. Graphify grafiği Atlas'a yüklenmez; yalnız bağlantı vardır |

## 8. Gelecek fazlar için mevcut sözleşmeler
Yeni kod yazılmadı. İleriki modüllerin kullanacağı tipler zaten vardır; hiçbiri terminal girişi vermez.

| Modül | Kullanacağı tip | Sınır |
|---|---|---|
| Browser | `DevLocalPort` (`registered`, `runId`) | Yalnız kayıtlı loopback adresi |
| Session | `ShellRequest` (kabuk, proje, sanal ortam) | Komut ve çıktı taşımaz |
| Proactive | `DevRunInfo` (durum, sayı, commit) | Çıktı yok |
| Plugin Studio | `s-modules` kapsamları (`developer`, `terminal`) | Üçüncü taraf kapsam verilmez |
| 3D World | `DevRunList.live`, `TermInfo` | Salt okunur durum |
