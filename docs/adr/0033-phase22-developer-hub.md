# ADR-0033 — Phase 22 Geliştirici Merkezi

- **Durum:** Kabul edildi (kullanıcı kararı, teknik kapsam, 2026-12-08; nihai ürün incelemesi bütün genişleme fazlarından sonra)
- **Tarih:** 2026-12-08
- **İlgili:** ADR-0006, ADR-0007, ADR-0013 (System okuyucuları), ADR-0014 (Git ve `vet_repo`), ADR-0019 (Automation), ADR-0021 (Asistan), ADR-0031 (modüller), ADR-0032 (terminal)
- **Belge:** `docs/DEVELOPER_HUB_ARCHITECTURE.md` · Kılavuz: `docs/guides/S_DEVELOPER_HUB_GUIDE_TR.md`

## Bağlam
Kullanıcı projelerinin araçlarını, Git durumunu, servislerini, testlerini ve container'larını tek yerde görmek istiyor. Proje dosyaları güvenilmez girdidir: bir `package.json` betiği veya depo ayarı program başlatabilir.

## Karar
1. **`s-developer` (katman 5), tek motor.** Kurulması iş parçacığı, süreç veya tarama başlatmaz. Her görünüm verisini açıldığında okur; yoklama yoktur. İkinci bir proje veritabanı yoktur: proje kimliği ve klasör izni her çağrıda `s-projects` üzerinden çözülür.
2. **Manifestler veridir.** Dosyalar boyut ve derinlik sınırıyla ayrıştırılır, hiçbir araç çalıştırılmaz. `.env` dosyalarının yalnız adı okunur.
3. **Git: `s-security::git_hub`.** Önce `vet_repo`, sonra sabit argümanlı `git.exe`. Beş yazma işlemi vardır: dal oluştur, dala geç, hazırla, hazırdan çıkar, commit. Her biri plan gösterir; tek kullanımlık jeton plan anındaki depo durumuna bağlıdır. Reset, push, clean, stash, merge ve rebase türleri yoktur. Deponun kancaları ve commit imzalama çalıştırılmaz.
4. **GitHub: yalnız resmî `gh`, yalnız okuma.** Varsayılan kapalı; izin verilse de yalnız kullanıcı düğmeye basınca bağlanır. S jeton veya kimlik dosyası okumaz. Giriş, `gh`'nin kendi ekranında terminalde yapılır.
5. **Çalıştırma profili = program + parametre listesi + klasör.** Program 13 bilinen araçtan biridir. Onay; program dosyası, parametreler, klasör, ortam değişkenleri ve varsa manifest betiği metninin parmak izine bağlıdır. Biri değişirse onay düşer.
6. **Çıkış kodu 0 tek başına "geçti" değildir.** Test sonucu aracın özetinden okunur; özet yoksa durum "bitti", sayı "bilinmiyor" olur. Sıradan görev de yalnız "bitti" olur; çıkış kodu yalnız derlemede başarı ölçütüdür.
7. **Docker: tipli isteklerle yerel Engine API.** Genel HTTP geçidi yoktur. Okuma, seçilen container için günlük/kaynak ve onaylı başlat/durdur/yeniden başlat vardır. Container etiketleri ve ortam değişkenleri ön yüze gitmez. Compose yalnız kayıtlı profille; indirme ve derleme kapalıdır.
8. **Port sahipliği süreçten gelir.** Bir port, yalnız S'nin kendi süreç ağacı dinliyorsa S'nindir. HTTP denetimi yalnız kullanıcının profile kaydettiği loopback portlarına yapılır.
9. **Asistan ve otomasyon komut taşımaz.** Asistan'da üç yeni araç vardır ve üçü de dil modeline kapalıdır. Otomasyon adımı yalnız daha önce onaylanmış bir profil kimliği taşır ve her çalışmada onay ister. Uzak cihazlar bu araçlara erişemez.

## Değerlendirilen seçenekler
- **`docker` ve `docker stats` çıktısını okumak:** biçimi değişebilen metin; kullanıcının Docker bağlamına uyup uzak bir Engine'e gidebilir.
- **GitHub REST'e doğrudan bağlanmak:** S'nin jeton saklaması gerekirdi.
- **Serbest programlı profil:** kullanıcı için esnek, ama onay ekranının koruma değeri düşer. İlk sürümde yok (DEV-01).

## Yeni bağımlılıklar
`toml` ve `sha2` doğrudan `s-developer` bağımlılığı oldu (MIT/Apache-2.0). Yeni Rust çerçevesi yok.

## Sonuçlar
- Onaylanan bir profil, proje kodunu kullanıcının Windows haklarıyla çalıştırır. Onay ekranı bunu açıkça söyler; S kodu yalıtmaz.
- S ile yapılan commit imzasızdır ve kancalar çalışmaz (DEV-04).
- Docker Engine'i yönetebilen hesap bilgisayar üzerinde geniş yetki taşır; S bu yüzden üç eylemle sınırlıdır.

## Kaynaklar
- [Docker Engine API](https://docs.docker.com/reference/api/engine/version/v1.49/), [sürüm geçmişi](https://docs.docker.com/reference/api/engine/version-history/)
- [gh ortam değişkenleri](https://cli.github.com/manual/gh_help_environment), [gh ile giriş](https://docs.github.com/en/github-cli/github-cli/authenticating-with-github-cli)
