# ADR-0038 — Phase 26 S Session Studio: referans tabanlı oturum, onaylı ve günlüklü hazırlama

- **Durum:** Kabul edildi — teknik kapsam (Phase 26, kullanıcı kararı 2026-12-11)
- **İlgili:** ADR-0006 (onay jetonu), ADR-0015 (Workspaces), ADR-0025 (AI görevleri), ADR-0030/0031 (yedek, modül), ADR-0032/0033 (terminal, Geliştirici Merkezi), ADR-0036 (S Browser geçidi)
- **Belgeler:** `docs/SESSION_ARCHITECTURE.md`, `docs/SESSION_SECURITY_MODEL.md`

## Bağlam
Kullanıcı çalışma ortamını kaydedip sonra yeniden hazırlamak istiyor. Gereken yeteneklerin çoğu S'de var: pencere düzeni (Workspaces), kabuklar ve servisler (Geliştirici Merkezi), sekmeler (S Browser), AI görevleri, bilgi ve araştırma. Risk, "oturum geri yükleme"nin genel bir otomasyon aracına dönüşmesidir: kayıtlı bir dosyanın program başlatması, komut yinelemesi veya kota harcaması.

## Karar
1. **Oturum = referans listesi.** Yeni `s-session` crate'i (katman 5) yalnız kayıt, doğrulama, plan, yürütme sırası ve günlükten sorumludur. Her kaynağı sahibi olan motor açar; `s-session` bunlara `Host` trait'iyle ulaşır. Yol, komut, ortam değeri veya içerik için alan yoktur.
2. **Tam plan onayı.** Önizleme hiçbir şey başlatmaz; onay tek kullanımlıktır, gösterilenin SHA-256 özetine ve oturum revizyonuna bağlıdır. Yeni önizleme eskisini geçersiz kılar.
3. **Servisler ve AI terminalleri ayrı onay ister.** Bu kural motordadır: kabuk "hazır" dese bile servis adımı onay bekler. Compose oturumla başlatılamaz.
4. **AI, bilgi, araştırma, Focus yalnız sunulur.** Resmî devam (`claude --resume`) mevcut AI görevi akışında, ayrı onayla kalır.
5. **Günlük önce yazılır.** S beklenmedik kapanırsa hazırlama "yarıda kaldı" görünür; hiçbir adım yinelenmez.
6. **Uygulamalar Workspaces motorunun kayıtsız planıyla** (`plan_apps`) açılır; ikinci bir pencere motoru yazılmaz.
7. **S Browser'a iki tipli komut** eklenir (`TabList`, `RestoreTabs`); geri yükleme her zaman tembeldir.
8. **Şema v14**: dört yeni tablo; yedekte `sessions` kategorisi (günlük hariç).

## Değerlendirilen seçenekler
- *Süreç belleği / hazırda bekletme görüntüsü:* reddedildi; desteklenmez, sır sızdırır.
- *Workspaces'i genişletmek:* sekme, servis ve notları Workspaces kaydına eklemek onaylı ekranı ve modeli değiştirirdi. Bunun yerine oturum çalışma alanına bağlanabilir.
- *Plan onayıyla servisleri de başlatmak:* daha hızlı, ama tek tıklamayla birçok program başlatır. Reddedildi.
- *Sürekli otomatik yakalama:* izleme gerektirir. Yerine isteğe bağlı, yalnız S kapanırken ve yalnız S'nin kendi terminal/servisleri.

## Sonuçlar
- Olumlu: yeni yetki yüzeyi yok; modül kapatılabilir; boşta maliyet yok.
- Olumsuz: her servis için ayrı tıklama; pencere düzeni tarayıcı ve terminalden önce uygulanır; S Browser ve S Terminal pencereleri düzene dahil değil; uygulama içi durum (açık dosya) geri gelmez; kayıtlar şifresiz.
