# ADR-0032 — Phase 22 S Terminal: gerçek Windows terminali

- **Durum:** Kabul edildi (kullanıcı kararı, teknik kapsam, 2026-12-08; nihai ürün incelemesi bütün genişleme fazlarından sonra)
- **Tarih:** 2026-12-08
- **İlgili:** ADR-0003 (ön yüz güvenilmez), ADR-0006 (iki adımlı işlemler), ADR-0025 (AI görevleri), ADR-0027 (uzak erişim), ADR-0031 (modüller), ADR-0033 (Geliştirici Merkezi)
- **Belge:** `docs/TERMINAL_SECURITY_MODEL.md`

## Bağlam
SECURITY_MODEL §4 serbest komut çalıştırmayı yasaklar. Kullanıcının kendi yazdığı bir terminal bu kuralla çelişmez, ama terminalin girişi S'nin diğer parçalarına açılırsa kural fiilen kalkar. Bu yüzden asıl karar terminali çizmek değil, girişin sahibini belirlemektir.

## Karar
1. **ConPTY, doğrudan Windows API ile.** `s-terminal` (katman 3) `CreatePseudoConsole` ve `CreateProcessW` çağırır. Program tam yol, parametreler liste olarak verilir; komut metni hiç oluşturulmaz. `.cmd` ve `.bat` başlatılmaz.
2. **Süreç önce Job Object'e girer, sonra çalışır.** Kabuk askıda oluşturulur, Job'a atanır ve ancak ondan sonra başlatılır; böylece başlattığı her şey S'nin tanıdığı ağaçtadır. İki ayrı kapanış kuralı vardır:
   - **Terminal:** Job otomatik öldürmez. Konsol programları sahte konsolla birlikte kapanır (S çökse de). Penceresi olan program (`code .`) kullanıcının önünde açık kalır. Penceresiz bir arka plan programı kalırsa oturum kapanmış sayılmaz ve zorla sonlandırma ayrı onay ister; S'den çıkarken sonlandırılır.
   - **Çalıştırma profili (ADR-0033):** Job `KILL_ON_JOB_CLOSE` taşır; S kapanır veya çökerse Windows bütün ağacı sonlandırır.
3. **Ayrı pencere, ayrı capability.** Terminal `terminal` etiketli bir WebView penceresidir. Okuma, yazma, bağlanma ve boyutlandırma komutları yalnız bu pencereye açıktır. Ana pencere, Island ve Dock terminale yazamaz.
4. **Oturum kirası.** Pencere bir oturuma bağlanınca rastgele bir kira alır; yazma ve okuma yalnız geçerli kirayla olur. Yeni bağlanma eskisini geçersiz kılar.
5. **Yazma yolunun tek çağıranı vardır** (`terminal_write`). Bütün kaynak kodu tarayan bir test ikinci bir çağıranı reddeder.
6. **Terminal açma isteği komut taşımaz.** İstek yalnız kabuk türü, kayıtlı proje, WSL sistemi ve sanal ortam adıdır.
7. **Çizim: xterm.js 6, DOM çizici.** Yalnız görünen oturumların çizicisi vardır. Yeni çıktı, önceki parça çizilince istenir. Pano (OSC 52), başlık ve bağlantı (OSC 8) istekleri etkisizdir.
8. **Bellek sınırlı, disk yok.** Oturum başına 512 KB geçmiş ve 1 MB bekleyen çıktı; en çok 12 oturum. Hiçbir çıktı veya giriş diske, günlüğe, Timeline'a veya Asistan'a gitmez.

## Değerlendirilen seçenekler
| Seçenek | Neden seçilmedi |
|---|---|
| `portable-pty` | Olgun ve MIT lisanslı. Süreci askıda oluşturup Job'a atama ve kapanış sırası üzerinde yeterli denetim vermiyor; gereken Windows kodu zaten küçük |
| Ana pencerede gömülü terminal | Terminal girişi 170'ten fazla komuta yetkili bir sayfayla aynı güven alanında olurdu |
| Windows Terminal'i açmak | Sahiplik, kapanış ve proje ilişkisi bilinemez. Projeler ekranındaki mevcut "terminalde aç" bu yolu zaten sunuyor |
| WebGL çizici | Ek bellek ve GPU bağlamı; DOM çizici yeterli |

## Yeni bağımlılıklar
| Paket | Lisans | Gerekçe |
|---|---|---|
| `@xterm/xterm` 6.0.0 | MIT | Terminal öykünücüsü; bağımlılığı yok |
| `@xterm/addon-fit` 0.11.0, `@xterm/addon-search` 0.16.0 | MIT | Boyutlandırma ve arama |

## Sonuçlar
- Terminal kullanıcının Windows haklarıyla çalışır. S, kullanıcının terminalde yazdığını **sınırlamaz** ve sınırladığını iddia etmez.
- Pencere kapatıldığında kullanıcı isterse programlar çizici olmadan sürer; Geliştirici Merkezi bunları "arka planda" gösterir.
- Geçmiş bellekte olduğu için S kapanınca kaybolur.
- S **çökerse**, kullanıcının terminalde konsoldan ayırarak başlattığı penceresiz programlar açık kalabilir (TRM-03).

## Kaynaklar
- Microsoft Learn: [pseudoconsole oturumu](https://learn.microsoft.com/en-us/windows/console/creating-a-pseudoconsole-session), [ClosePseudoConsole](https://learn.microsoft.com/en-us/windows/console/closepseudoconsole) (26100 öncesinde bekler, sonrasında hemen döner; kapanırken çıktı okunmaya devam edilir), [Job Objects](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects), [KILL_ON_JOB_CLOSE](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-jobobject_basic_limit_information)
- xterm.js: [akış denetimi](https://xtermjs.org/docs/guides/flowcontrol/), [6.0.0 sürüm notları](https://newreleases.io/project/npm/@xterm/xterm/release/6.0.0)
- [`portable-pty` Windows kaynağı](https://docs.rs/crate/portable-pty/latest/source/src/win/mod.rs)
