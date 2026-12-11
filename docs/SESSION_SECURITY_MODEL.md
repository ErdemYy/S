# S Session Studio — Güvenlik Modeli (Phase 26)

İlke: **oturum kaydı güvenilmez veridir ve hiçbir yetki vermez.** Veritabanından, yedekten veya arayüzden gelen her belge yeniden doğrulanır; her referansı, sahibi olan motor hazırlama planlanırken ve çalışırken yeniden denetler.

## 1. Ne saklanmaz
Pencere başlığı, ekran görüntüsü, pano, tuş, terminal çıktısı, komut geçmişi, süreç belleği, çerez, parola, API anahtarı, ortam değişkeni değeri, gizli pencere, sekme başlığı, belge içeriği. Belgede bunlar için alan yoktur ve bilinmeyen alan reddedilir.

Sekme adresleri yalnız kullanıcı "Açık sekmeleri oku" deyip tek tek seçerse saklanır. `?` ve `#` sonrası varsayılan olarak silinir. Kullanıcı adı veya parola içeren adres reddedilir.

**Bilinen sınır:** kayıtlar S'nin şifresiz veritabanındadır (adresler ve notlar dahil). Çalışma notuna yazılan bir sır da düz metin durur.

## 2. Tehditler ve önlemler
| Tehdit | Önlem | Kanıt |
|---|---|---|
| Keyfî program çalıştırma | Uygulama yalnız `k:<bilinen>` veya kayıtlı kimlik; yol veya komut alanı yok | `documents_are_strict`, QA records |
| Değişmiş dosya | `apps::recheck` (boyut + zaman); uymazsa başlatılmaz | QA duplicates |
| Terminal girdisi / komut yineleme | Kabuk türü kapalı küme; hiçbir yol terminale yazmaz | `session.test.ts`, QA restore |
| Onaysız servis | Motor, önizleme ne derse desin servisi "onay bekliyor"a alır; Geliştirici Merkezi parmak izini yeniden denetler | `restore_runs_the_approved_plan_and_services_wait`, QA service |
| Container / imaj | Compose profili oturumla başlatılamaz | QA preview |
| Bayat veya değiştirilmiş plan | Tek kullanımlık jeton + özet + revizyon; yeni önizleme eskisini siler | `approvals_are_bound_to_what_was_shown`, QA |
| Çift başlatma | Pencere yeniden kullanımı, açık terminal/servis/sekme denetimi, adım başına tek onay | QA duplicates |
| Yarım kalan işlem | Günlük başlamadan yazılır; yeniden açılışta `interrupted`, hiçbir adım yinelenmez | QA recovery |
| Kullanıcı uygulamasını kapatma | Kapatma kodu yok; iptal yalnız başlamayanı durdurur | QA cancel |
| Tarayıcı profil sızıntısı | Yalnız normal profil penceresi; gizli pencerede boru yok; yalnız adres | QA browser |
| AI kotası | Oturum AI görevi oluşturmaz, çalıştırmaz | `session.test.ts` |
| Yetkisi kalkmış belge | `doc_path` izin denetimi + ad eşleşmesi | QA preview |
| Kötü yedek | Aynı doğrulama; günlük yedeğe girmez; özel uygulama parmak izi silinir (Phase 21) | s-persistence, qa-backup |
| Uzak kötüye kullanım | Uzak API'de oturum ucu yok; Island yetkisi yok; uzak kilit değişmedi | `session.test.ts`, QA idle |

## 3. Onay düzeyleri
1. **Planın onayı**: uygulama açma, pencere yerleştirme, sekme açma, boş terminal.
2. **Ayrı onay** (hazırlama sırasında, ayrıntı kartıyla): her geliştirme servisi, AI komut satırı terminali.
3. **Önizlemede işaret**: AI komut satırı uygulaması (Workspaces kuralı).
4. **Başka ekranda onay**: AI görevine devam, araştırma, Focus başlatma.

Ses ve Asistan yalnız bağlantı açar; hiçbir onay veremez.

## 4. Bilinçli sınırlar
- `apps::recheck` dosya boyutu ve zamanını kullanır; aynı boyut ve zamanla değiştirilen dosyayı ayırt etmez (Phase 05'ten gelen sınır).
- Pencere eşleştirmesi uygulama düzeyindedir: aynı uygulamanın hangi penceresinin hangi iş olduğu bilinemez; birden çoksa kullanıcı seçer.
- S kapanırken isteğe bağlı güncelleme yalnız S'nin kendi terminal ve servislerini yazar; tamamlanacağı garanti edilmez.
- Belge kimliği dizin yeniden kurulunca değişebilir; ad tutmazsa açılmaz.
