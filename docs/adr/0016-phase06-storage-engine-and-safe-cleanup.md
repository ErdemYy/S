# ADR-0016 — Phase 06: Storage engine, metadata-only scanning ve doğrulanmış (dry-run) temizlik

**Durum:** Kabul edildi (kullanıcı onayı, 2026-12-02). Temizlik yürütmesi preview-only kalır.

## Bağlam
Phase 06 gerçek depolama analizi getirir: izinli köklerde tarama, boyut ağacı (treemap/sunburst), dosya listesi, geliştirme artığı sınıflandırması, temizlik adayları ve geçmiş. Riskler: kullanıcının tüm diskini izinsiz okumak, junction/sembolik bağ ile kökten çıkmak, bulut yer tutucularını indirmek (hydration), sabit bağlı dosyaları iki kez saymak, sınırsız bellek/SQLite büyümesi, ön yüzden gelen yollar ve — en önemlisi — kalıcı silme.

## Karar
1. **Crate:** `s-storage` (katman 4; core, persistence, security, `windows`). `s-projects`'e bağımlı değildir (aynı katman); proje kayıtlarını `s-persistence` üzerinden okur, çalışan proje kümesini kabuk verir.
2. **Kökler:** yalnız (a) native klasör seçicide seçilen klasör, (b) açıkça seçilen yerel sabit/çıkarılabilir sürücü (`X:\`), (c) kayıtlı proje (kendi kökü içinde doğrulanır). Ağ, optik, sanal (RAM) sürücüler ve UNC yolları reddedilir. Ön yüz hiçbir zaman yol göndermez; düğümler S'nin verdiği tarama kimliği + düğüm indeksi ile adreslenir.
3. **Tarama:** kullanıcı tetiklemeli, tek seferde bir tane, iptal edilebilir, 15 dk süre sınırı; başlangıçta tarama yok. Kapsam diyaloğu taramadan önce gösterilir. Okuma `GetFileInformationByHandleEx(FileIdBothDirectoryInfo)` ile yalnız meta veri: ad, uzunluk, ayrılan boyut, tarih, öznitelik, dosya kimliği. Dosya açılmaz, içerik okunmaz.
4. **Sınırlar:** dizinler `FILE_FLAG_OPEN_REPARSE_POINT` ile açılır; reparse noktaları (junction, symlink, mount point, bulut kök) sayılır, izlenmez. Bulut yer tutucuları (`OFFLINE`/`RECALL_ON_*`) ayrı sayılır, indirilmez. Yönetici yetkisi yok; erişilemeyen klasör "kısmi" olarak işaretlenir.
5. **Boyut yöntemi:** mantıksal boyut (dosya uzunluğu) her adı sayar; diskte boyut dizin girdisindeki `AllocationSize` toplamıdır ve NTFS'te aynı dosya kimliği tarama içinde bir kez sayılır (sabit bağ). Sürücü taramasında görünmeyen kullanılan alan "taranmamış alan" düğümüdür; böylece sürücü toplamı OS değeriyle uyuşur.
6. **Bellek:** en çok 300k klasör + 120k dosya düğümü; sınır aşılınca derin klasörler en yakın üst düğüme katılır (toplamlar kesin kalır). Her klasörde yalnız en büyük 12 dosya ayrı düğümdür, kalanı "diğer dosyalar". Bellekte en çok 3 ağaç. SQLite'a yalnız özet yazılır (toplamlar, en büyük klasör adları, proje özetleri); dosya başına indeks yok.
7. **Sınıflandırma:** yalnız kanıtla (yanındaki `package.json`, `Cargo.toml` + `CACHEDIR.TAG`, `pyvenv.cfg`, `Assets`+`ProjectSettings`, `.uproject`…). Her aday kategori, ekosistem, risk, yeniden oluşturma maliyeti ve gerekçe anahtarları taşır. Kaynak, kullanıcı verisi, `.git`, Unity/Unreal kaynak klasörleri ve Windows sistem klasörleri korunur; aday olmaz.
8. **Temizlik:** `storage_plan_cleanup` sunucu tarafında planlar ve her öğeyi yeniden doğrular. Yol kanonik ve kök içinde olmalı, reparse olmamalı. Kimlik (birim seri no. + dosya indeksi) ve içerik parmak izi (dosya/klasör sayısı, boyut, en yeni mtime, ad özeti, bağ ve sabit bağ sayısı) taramayla aynı olmalı. Yalnız Low/Caution riskli adaylar planlanabilir; çalışan proje riski High'a çıkarır. 120 sn tek kullanımlık jeton verilir; `storage_execute_cleanup` aynı doğrulamayı jetondan sonra yeniden yapar.
9. **Kalıcı silme yok; Phase 06 yürütmesi dry-run'dır.** `IFileOperation`/`SHFileOperation`, Geri Dönüşüm Kutusu sığmadığında, ağda veya bazı birimlerde öğeyi sessizce kalıcı silebilir. "Yalnız Geri Dönüşüm Kutusu, değilse başarısız ol" garanti edilemez. Bir klasörü kutuya taşımak, doğrulamadan sonra içine yazılan dosyaları da dışarıda bırakamaz. Bu nedenle yürütme her öğeyi doğrular ve raporlar; hiçbir dosyayı taşımaz, silmez, değiştirmez. Gerçek taşıma ayrı bir ADR ile, Geri Dönüşüm Kutusu garantisi kanıtlandığında eklenir. Kalıcı silme fallback'i hiçbir zaman eklenmez; Geri Dönüşüm Kutusu otomatik boşaltılmaz.
10. **Geçmiş:** kök başına 30, toplam 400 tarama özeti; sürücü doluluk örneği en sık 3 saatte bir, 180 gün, en çok 20 000 satır. Kullanıcı Ayarlar'dan veya Depolama'dan temizleyebilir. Audit yalnız sayı ve kimlik tutar, yol tutmaz.

## Sonuçlar
- Diskte boyut, dizin dizinindeki değerdir; yazılmakta olan dosyalarda NTFS dizin girdisi gecikebilir (Explorer da aynı değeri gösterir).
- Sabit bağ ayıklaması tarama içiyle sınırlıdır (2M dosya kimliği); aşılırsa "kısmen" olarak raporlanır. Plan aşamasında sabit bağ sayısı en çok 20k dosyada denetlenir.
- Temizlik bu fazda gerçek alan açmaz; arayüz, Ayarlar ve rapor bunu açıkça söyler.
- Katman kuralı korunur (döngü yok); `bindings.ts` yeni tiplerle yeniden üretildi.
