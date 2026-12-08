# Phase 22 — S Developer Hub & Native Terminal — Rapor

**Durum: teknik kapsam ACCEPTED** (kullanıcı kararı, 2026-12-08). Nihai ürün incelemesi bütün genişleme fazlarından sonra yapılır. Yalnız yerel commit; push, merge, etiket ve sürüm yok. TRM-01…05 ve DEV-01…07 açık kalır. Gerçek GitHub, Docker, Claude ve Codex doğrulaması **yapılmadı**.

## 1. Phase 21 yerel commit
`2ed7879` (`feat: add backup engine and extension foundation`), yalnız yerel. Phase 22 `feature/phase-22-developer-hub-terminal` dalında.

## 2. Geliştirici Merkezi
14 görünüm: Genel bakış, Proje ortamı, Git, GitHub, Çalıştırma profilleri, Test ve derleme, Yerel servisler, Terminal, Araçlar, Çalışma ortamları, Bağımlılıklar, Docker, WSL, Graphify. Yalnız kayıtlı projeler okunur; dosyalar veri olarak ayrıştırılır. Görünümler açılınca yüklenir, arka planda tarama yoktur. Projeler, Home, S Command, Asistan, Otomasyon, Etkinlik Merkezi, Atlas, AI Center ve Island ile bağlıdır. Mimari: `docs/DEVELOPER_HUB_ARCHITECTURE.md`, ADR-0033.

## 3. Terminal mimarisi
Windows ConPTY (`s-terminal`), ayrı pencere, xterm.js 6. Sekme, ikiye bölme, arama, yazı boyutu, renk, kaydırma sınırı, komut paleti. Giriş yalnız terminal penceresinden ve oturum kirasıyla kabul edilir. Çıktı yalnız bellekte ve sınırlı tutulur. ADR-0032, `docs/TERMINAL_SECURITY_MODEL.md`.

## 4. Kabuk desteği (bu bilgisayar)
| Kabuk | Sonuç |
|---|---|
| CMD | Gerçek kabukla tam test |
| Windows PowerShell, Git Bash | Açılış, istem ve kapanış gerçek kabukla test; komut yazılmadı (kullanıcının geçmişi değişmesin diye) |
| PowerShell 7, WSL | Kurulu değil veya uygun dağıtım yok; doğru nedenle "kullanılamıyor" (TRM-01) |
| Claude Code, Codex | Bulundu; açılmadı, kota kullanılmadı (TRM-02) |

## 5. Git ve GitHub
- **Git:** durum, dallar, commit'ler, fark, worktree, etiket. Onaylı beş yazma: dal oluştur, dala geç, hazırla, hazırdan çıkar, commit. Push, reset, merge, rebase, stash ve clean yok.
- **GitHub:** resmî `gh` ile salt okuma, varsayılan kapalı. Gerçek hesapla denenmedi (DEV-02).

## 6. Docker ve WSL
- **Docker:** container, image, volume, ağ, compose; isteyince kaynak ve günlük; onaylı başlat/durdur/yeniden başlat. Testler sentetik Engine ile yapıldı.
- **WSL:** dağıtım listesi ve terminal açma. Dağıtımlar değiştirilmez.

## 7. Yerel servisler ve çalıştırma profilleri
Port sahibi süreçten bulunur, port numarasından tahmin edilmez. Profil; bilinen 13 araçtan biri, parametre listesi ve klasördür. İlk başlatma tam olarak ne çalışacağını gösterir; program, betik veya parametre değişirse onay düşer.

## 8. Test ve derleme
Sayılar aracın özetinden okunur. Özet yoksa test "geçti" değil "bitti" olur. Commit ve kaydedilmemiş değişiklik durumu sonuçla saklanır; çıktı saklanmaz.

## 9. Asistan ve otomasyon sınırları
- Asistan durumu okur; onayla boş terminal açar veya daha önce onaylanmış profili başlatır. Terminale yazamaz. Dil modeli bu araçları görmez.
- Otomasyon yalnız onaylanmış profili taşır ve her çalışmada onay ister.
- Uzak cihazın bu işlevlere yolu yoktur; uzak dinleyici kilitli kaldı (qa-remote 125/125).

## 10. Performans (son EXE, 15 sn'lik ölçümler, tek koşu)
"S ağacı" = S.exe + WebView2; kullanıcının programları ayrı sayıldı. CPU, bir çekirdeğin yüzdesidir.

| Durum | S.exe | S ağacı | CPU |
|---|---|---|---|
| Home, Merkez hiç açılmadı | 16,4 MB | 141 MB | %0,63 |
| Merkez açık, boşta | 20,4 MB | 213 MB | %0,73 |
| Merkezden çıkınca | 20,6 MB | 213 MB | %2,19 |
| Terminal penceresi, 2 oturum (30 MB çıktının hemen ardından) | 18,6 MB | 291 MB | %3,85 |
| 5 oturum | 18,2 MB | 209 MB | %1,35 |
| Terminaller kapanınca | 15,6 MB | 161 MB | %0,42 |

- İlk terminal: istem 339 ms'de çizildi (pencere dahil). 30 MB çıktı 2,3 sn; en yavaş kare 12 ms.
- Gecikme: Git 324 ms (küçük depo), araç keşfi 1.149 ms, proje ortamı 12 ms, portlar 6 ms, Docker 6 ms (sentetik), WSL 98 ms.
- **Sınır:** Merkezden çıkınca WebView2 belleği ölçüm süresinde geri verilmedi. Boşta CPU koşudan koşuya %0,4–4 arasında değişti; açılıştan hemen sonra iki eski koşuda %10–12 görüldü. Büyük gerçek depo ve gerçek Docker **ölçülmedi**.

## 11. Güvenlik
Tehdit tablosu ve kanıtlar: `docs/TERMINAL_SECURITY_MODEL.md` §8. Terminal, kullanıcının kendi Windows haklarını sınırlamaz; onaylanan proje kodu yalıtılmaz.

### Testlerin bulduğu ve düzeltilen ürün hataları
1. Yayın sürümünde terminal penceresi boş açılıyordu: xterm.js, dondurulmuş `Object.prototype` ile çakışıyordu. Koruma açık kaldı, çakışan atama derlemede düzeltiliyor.
2. Çalışan program sorulmadan kapatılabiliyordu. Artık iki ekran da o anki duruma bakıp soruyor.
3. Terminal kapanınca penceresiz arka plan programı fark edilmeden kalabiliyordu. Artık bildiriliyor; zorla sonlandırma ayrı onay istiyor.
4. Asistan "terminalde … çalıştır" cümlesine Windows Terminal'i açma önerisi veriyordu. Komut çalışmıyordu, ama öneri yanıltıcıydı; artık eylem yok.
5. Terminal açma isteği bilinmeyen alanı yok sayıyordu; artık reddediyor.
6. npm ile kurulu Codex "kurulu değil" görünüyordu.
7. Sıradan görev, çıkış kodu 0 ile "başarılı" görünüyordu; artık "bitti". GitHub izni artık depo denetiminden önce bakılıyor.

## 12. Doğrulama: gerçek ve sentetik
- **Gerçek:** `S.exe`, ConPTY, CMD/PowerShell/Git Bash süreçleri, Job Object, port listesi, araç keşfi, WSL listesi.
- **Sentetik:** Git depoları ve projeler (`%TEMP%\s-test-*`), Docker Engine (yerel sahte kanal), AI sağlayıcısı.
- **Yapılmadı:** gerçek projede yazma, derleme veya kurulum; gerçek container ya da WSL değişikliği; gerçek GitHub, Claude, Codex oturumu.

### Kontroller (son kod)
| Kontrol | Sonuç |
|---|---|
| fmt, clippy `-D warnings`, `cargo test --workspace` | temiz; 575 geçti, 0 hata, 4 ignored |
| TypeScript, production build, birim testleri | temiz; 80/80 |
| cargo deny, pnpm audit, sürüm tutarlılığı | temiz |
| Gizlilik taraması (120 değişen/yeni dosya) | bulgu yok |
| Graphify | Yalnız AST güncellemesi, 0 token; 18.437 düğüm, 45.241 kenar. Listelenen 20 döngünün hepsi crate içi (üçü yeni crate'lerde); crate'ler arası döngü yok |

**Atlanan 4 Rust testi (`#[ignore]`):**
| Test | Neden |
|---|---|
| `s-ai` `sleeper_child` | Tek başına test değildir; PID yeniden kullanımı testinin başlattığı alt süreçtir |
| `s-projects` `real_root_measurement` | Gerçek bir klasör ister (`S_PERF_ROOT`); yalnız isteğe bağlı ölçüm |
| `s-system` `probe_all_topics_on_this_machine` | Gerçek donanım çıktısı yazdıran tanı aracı |
| `s-system` `dump_tcp_listeners` | Port listesini yazdıran tanı aracı |

### Native kapsam matrisi (hepsi 16:53 tarihli son EXE)
| Paket | Sonuç | Neden |
|---|---|---|
| qa-terminal, qa-developer-hub (yeni) | 69/69, 110/110 | Faz kapsamı |
| qa-orchestration | 116/116 | Job Object kodu `s-security`'ye taşındı |
| qa-assistant, qa-automation | 68/68, 71/71 | Yeni araçlar ve adım |
| qa-projects | 65/65 | Proje ekranı ve başlatma kodu |
| qa-native | 108/108 + 3 MANUAL | Çıkış akışı |
| qa-backup | 98/98 | Modül kaydı |
| qa-unified, qa-desktop-island, qa-atlas-spatial | 97/97, 106/106, 96/96 | Etkinlik, bildirim, Atlas ilişkisi |
| qa-security, qa-remote | 33/33, 125/125 | Yeni pencere ve IPC izinleri, uzak kilit |
| qa-system, qa-workspaces, qa-storage, qa-knowledge, qa-ai, qa-voice, qa-timeline-focus, qa-windows-control, qa-personal-intelligence | Atlandı | Motor kodu değişmedi |
| qa-voice-real, qa-walkthrough | Atlandı | Phase 20A kapsamı |

**Değişen eski beklentiler:** araç sayısı 51 → 54, otomasyon adımı 38 → 39 ve onay listesine `runProfile`, modül 19 → 21. qa-projects'in Island denetimi, Phase 13'ten beri yüklenmeyen prototipe bakıyordu; aynı davranış artık gerçek Island penceresinde denetleniyor.

## 13. Yeni açık maddeler
TRM-01…05 ve DEV-01…07 (`docs/QA_OPEN_ITEMS.md`).

## 14. Toplam
**156 açık + 19 desteklenmiyor** (önceki 144 + 19; 12 yeni, kapatılan yok). Hepsi Phase 33'te yeniden değerlendirilecek.

## 15. EXE
`C:\Proje\S\target\release\S.exe` (2026-12-08 16:53, 28.237.824 bayt, imzasız). Yardımcı EXE'ler aynı klasörde.

## 16. Git
Dal `feature/phase-22-developer-hub-terminal`, üst commit `2ed7879`. Kabulden sonra tek yerel commit: `feat: add developer hub and native terminal`. Reset, stash ve push yapılmadı.

## Geçici klasörler (yalnız inceleme, hiçbir şey silinmedi)
`%TEMP%` içinde doğrudan 1.721 `s-test-*` klasörü var, toplam 1.002 MB. Bağlantı veya kavşak noktası yok. Denetim anında komut satırı veya program yolu bunlara işaret eden süreç yoktu; açık dosya tanıtıcıları ayrıca incelenmedi.

| Grup | Klasör | Boyut | Kaynak |
|---|---|---|---|
| Rastgele son ekli QA verisi | 23 | 428 MB | `tests/native.mjs` |
| `asst` | 803 | 331 MB | `s-assistant` testleri |
| `act` | 388 | 208 MB | `s-activity` testleri |
| `auto` | 50 | 29 MB | `s-automation` testleri |
| `dev-run`, `dev-git`, `dev-scope` | 12 | 6 MB | Phase 22 testleri; sızıntı düzeltildi, sayı artmıyor |
| `orch` | 436 | ~0 | `s-orchestrator` testleri |
| `rmt*`, `orchbin/fix/log`, `ctl-a/b` | 9 | <1 MB | qa-remote, qa-orchestration, `s-control` testleri |

Eski testler her koşuda yeni klasör bırakıyor (DEV-07). **Temizlik planı, ayrı onay ister:** (1) S ve testler kapalıyken listeyi yeniden çıkar; (2) yalnız adı **ve** içeriği yukarıdaki kaynakla eşleşen, bağlantı içermeyen ve 24 saatten eski klasörleri seç; (3) tam listeyi ve boyutu kullanıcıya göster; (4) onaydan sonra Geri Dönüşüm Kutusu'na taşı. Eşleşmeyen klasöre dokunulmaz.
