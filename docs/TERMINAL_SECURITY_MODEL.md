# S Terminal — Güvenlik Modeli (Phase 22, ADR-0032)

## 1. Ne korunur, ne korunmaz
**Korunan sınır:** terminale yalnız bilgisayarın başındaki kullanıcı, terminal penceresinden yazabilir. Asistan, dil modeli, otomasyon, uzak cihaz, web içeriği ve ileride gelecek eklentiler yazamaz, ekranı okuyamaz ve terminalin haklarını devralamaz.

**Korunmayan:** kullanıcının terminalde kendi yaptıkları. Kabuk, kullanıcının Windows haklarıyla çalışır; S bunları daraltmaz ve daralttığını iddia etmez. S yönetici hakkı istemez ve yükseltme yapmaz. Aynı Windows hesabında çalışan kötü niyetli bir program S'ye ihtiyaç duymadan da kabuk başlatabilir; bu model ona karşı değildir.

## 2. Giriş yolu
```
klavye / onaylı yapıştırma → terminal penceresi (xterm.js) → terminal_write(id, kira, metin) → s-terminal → ConPTY
```
| Katman | Kural |
|---|---|
| Tauri capability | `terminal_write/read/attach/resize` yalnız `terminal` penceresinde. Bu pencerenin proje, Asistan, otomasyon veya geliştirme komutlarına izni yok |
| Komut içi denetim | Her komut çağıran pencerenin etiketini ayrıca doğrular |
| Kira | Rastgele, oturuma ve bağlanmaya özel; yeni bağlanma eskisini düşürür |
| Boyut | Tek yazma en çok 64 KB |
| Kaynak testi | Depoda `Terminals::write` çağıran ikinci bir yer olursa test başarısız olur |

Açma isteği (`ShellRequest`) yalnız kabuk türü, kayıtlı proje, WSL sistemi ve sanal ortam taşır. Komut, program yolu veya klasör alanı yoktur; bilinmeyen alan reddedilir.

## 3. Diğer modüllerin sınırı
| Modül | Yapabildiği | Yapamadığı |
|---|---|---|
| Asistan (kullanıcının kendi cümlesi) | Onayla, bir projede **boş** terminal açmak; onaylanmış bir profili yeniden onayla başlatmak | Terminale yazmak, ekranı okumak, serbest komut |
| Dil modeli | Hiçbiri (üç araç da modele kapalı) | – |
| Otomasyon | Onaylanmış profil; her çalışmada onay | Terminal açmak veya yazmak |
| Uzak cihaz | Hiçbiri; dinleyici ayrıca kilitli | Otomasyonun bilgisayarda beklediği onayı vermek |
| AI görevleri (Phase 15) | Kendi ayrı süreçleri | Terminal oturumlarına erişmek |

## 4. Güvenilmez çıktı
Programın bastığı her şey güvenilmezdir.
- **Pano (OSC 52):** okuma da yazma da yok. Pano eklentisi yüklenmez, dizi ayrıca yutulur.
- **Başlık:** sekme ve pencere adını program değiştiremez.
- **Bağlantı (OSC 8):** hiçbiri açılmaz; metin ile hedef farklı olabilir.
- **Yeniden çizim:** geçmiş, giriş kapalıyken çizilir. Eski bir sorgu dizisi kabuğa yanıt olarak yazılamaz.
- **Arayüz:** oturum adı, program adı ve hata metni kaçışlanır. Sayfada uzak içerik yoktur; CSP ana pencereyle aynıdır. `Object.prototype` dondurulmuş kalır; xterm.js'in bununla çakışan tek ataması derlemede güvenli tanıma çevrilir (`vite.config.ts`).

## 5. Yapıştırma ve kopyalama
Yapıştırılan metinden kontrol karakterleri, kaçış dizileri ve yazı yönü değiştiren görünmez karakterler çıkarılır. Birden çok satır varsa metin önce gösterilir ve onay istenir. Üst sınır 200.000 karakterdir. S panoyu kendiliğinden okumaz; kopyalama yalnız kullanıcı isteyince yapılır.

## 6. Süreç yaşam döngüsü
- Kabuk askıda oluşturulur, Job Object'e atanır, sonra başlatılır. S'nin kendi test ve iç değişkenleri aktarılmaz.
- npm ile kurulu Codex, `.cmd` dosyası atlanarak `node.exe` ve Codex'in kendi giriş dosyasıyla başlar.
- Program `.exe` olmalıdır; `.cmd` ve `.bat` reddedilir, çünkü parametreleri güvenle tırnaklanamaz.
- **Kapatma:** çalışan program varsa adı gösterilip sorulur → konsol kapatılır → 6 sn beklenir. Kabuk veya penceresiz bir arka plan programı kalırsa tek kullanımlık jetonla ayrı onay istenir. Yalnız S'nin başlattığı ağaç sonlandırılır.
- **S'den çıkış:** çalışan iş varsa sorulur (ayar kapatılabilir). Onaydan sonra konsollar kapatılır, penceresiz artıklar sonlandırılır.
- **S'nin çökmesi:** konsol programları sahte konsolla birlikte kapanır. Konsoldan ayrılmış penceresiz programlar kalabilir (TRM-03).

## 7. Gizlilik
- Giriş ve çıktı yalnız bellektedir: oturum başına 512 KB geçmiş, 1 MB bekleyen çıktı. Veritabanı, Timeline, denetim kaydı, günlük, yedek ve Graphify terminal içeriği almaz.
- Saklanan tek şey yazı boyutu, renk, kaydırma sınırı ve çıkışta sorma ayarıdır.
- **Asistan'la paylaşma:** kullanıcı metni seçer ve "Seçimi Asistan taslağına ekle" der (en çok 4.000 karakter). Metin yalnız yazma kutusuna gelir. Harici sağlayıcıya gönderim, Phase 11'in tam önizlemesi ve onayıyla olur.
- Kabukların kendi geçmişi (örneğin PowerShell'in `ConsoleHost_history.txt` dosyası) kabuğun özelliğidir; S yönetmez.

## 8. Tehdit incelemesi
| Tehdit | Önlem | Kanıt |
|---|---|---|
| Komut / parametre enjeksiyonu | Komut metni yok; tam yol ve parametre listesi | `arguments_are_quoted_like_windows_reads_them`, `a_shell_start_never_carries_a_command`, qa-developer-hub "arguments arrive exactly" |
| Yol geçişi | Kayıtlı proje + `ScopedPath` | qa-developer-hub "unknown project", "folder outside" |
| Sahte araç (proje veya geçici klasördeki `git.exe`) | PATH'in proje, geçici ve göreli bölümleri atlanır | `project_and_temp_folders_never_provide_tools` |
| Kötü niyetli depo ayarı | `vet_repo`; program başlatan ayar varsa ret | qa-developer-hub "a repository that wants to start a program" |
| Kötü niyetli paket betiği | Veri olarak okunur; metni onay ekranında; değişirse onay düşer | `changed_scripts_need_a_new_approval` |
| IPC yetkisi, oturum ele geçirme | Pencereye bağlı capability, etiket denetimi, kira | qa-terminal "boundary" |
| Kaçış dizisi, pano | §4, §5 | qa-terminal "untrusted output", "paste" |
| Sınırsız çıktı | Halka tamponlar, çizici geri basıncı | `memory_is_bounded_attached_or_not`, qa-terminal "output limits" |
| Süreç sahipliği | Job üyeliği; PID'den tahmin yok | qa-terminal "closing", "quit" |
| Kimlik bilgisi sızması | `.env` açılmaz; jeton okunmaz; sır adlı değişken reddedilir | qa-developer-hub "privacy" |
| Docker ile yetki yükseltme | Üç eylem; oluşturma, exec ve genel istek yok | `only_listed_requests_exist` |
| İzinsiz WSL | Yalnız listelenen sistem; `--user root` yok | `a_shell_start_never_carries_a_command` |
| Uzaktan terminal | Araç izin listesi dışında; dinleyici kilitli | `no_scope_reaches_terminals_or_run_profiles` |
| İstem enjeksiyonu, AI'nin komut çalıştırması | Araçlar modele kapalı; rapor metni talimat değil | `phase22_developer_wording_is_closed_and_carries_no_command`, qa-developer-hub "free command refused" |
