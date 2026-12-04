# ADR-0020 — Phase 10 Activity & Focus engine (`s-activity`)

- **Durum:** Kabul edildi (kullanıcı onayı, 2026-12-04)
- **Tarih:** 2026-12-04
- **İlgili:** ADR-0003 (frontend güvenilmez), ADR-0005 (sırlar), ADR-0006 (iki adımlı işlemler), ADR-0007 (uydurma veri yok), ADR-0012 (React göçü), ADR-0019 (Automation)

## Bağlam
Phase 01B.3 Focus zamanlayıcısı ön yüzde yaşıyordu (localStorage, duvar saati). Timeline demo verisiydi. Phase 10 için gereken:
- gerçek, kalıcı bir Focus motoru,
- S'nin kendi kayıtlarından oluşan bir Timeline,
- açıklanabilir özetler,
- gizlilik denetimleri.
Bunlar yapılırken tuş vuruşu, ekran, pencere başlığı, içerik veya URL toplanmaz.

## Karar
1. **Yeni katman-4 crate `s-activity`.** Bağımlılıkları yalnız `s-core`, `s-persistence` ve `s-security`. Diğer engine'lerin geçmişi (`ai_sessions`, `workspace_activations`, `storage_scans`, `automation_runs`) **yerinde okunur, kopyalanmaz**. Automation, Focus'a kendi `Host` trait'i üzerinden erişir; bağımlılık tersine çevrilir, döngü yoktur.
2. **Zaman.**
   - Zaman damgaları UTC ms olarak saklanır; süreler monoton saatten ölçülür (`Clock` trait'i; testlerde `TestClock`).
   - 30 sn'den büyük bir tik boşluğu (uyku, askıya alma) **gözlenmemiş** sayılır: `gap` aralığı yazılır ve çalışma `suspend` nedeniyle duraklar; mola biter.
   - Duvar saati sıçramaları süreleri değiştirmez.
   - Canlı oturum 15 sn'de bir kalıcı yazılır. Çökmeden sonraki açılışta oturum son kalıcı yazılan andan itibaren `interrupted` olur; düzgün çıkışta da `interrupted` olur. S kapalıyken süre **üretilmez**.
3. **Toplamlar** daima aralık birleşimidir (union); çakışan kaynaklar iki kez sayılmaz. Gün/hafta/ay kovaları UI'nin yerel takviminden gelir (23/25 saatlik DST günleri).
   - Kapsama `activity_uptime` satırlarından gelir: 60 sn nabız; 3 dk'yı aşan boşluk yeni satır açar; sorgudan önce satır ana kadar uzatılır.
   - "Gözlenmedi" sıfırdan ayrıdır (`Coverage::NotObserved`).
4. **İnsan Focus süresi, AI süresi (hook bildirimi) ve otomasyon süresi** ayrı rakamlardır; hiçbiri diğerine eklenmez. Puan veya tahmin yoktur.
5. **Merkezî alım (`Hub`).**
   - Doğrulama: kapalı tür, sabit kaynak/kanıt/güven, güvenli konu metni.
   - Yinelenenler önce bellekte 512 kayıtlık pencerede, sonra DB'deki `UNIQUE dedup` ile bastırılır (idempotent).
   - Kuyruk sınırlıdır (256): dolunca kayıt düşer, çağıran engellenmez.
6. **İsteğe bağlı uygulama gözlemi varsayılan KAPALI.**
   - Açmak iki adımlıdır: `plan` (ne kaydedilir / ne asla kaydedilmez listesi + tek kullanımlık jeton), ardından `execute`. Kapatmak tek adımdır ve gözlem hemen durur.
   - Yalnız ön plandaki sürecin exe adı **kapalı bir uygulama kimliğine** eşlenir; eşleşmeyen uygulama kaydedilmez. Boşta olma yalnız evet/hayır olarak `GetLastInputInfo` ile okunur.
   - Pencere başlığı, belge, URL ve içerik okunmaz. Test modunda kaynak sentetiktir.
7. **Geçmişi temizleme iki adımlıdır:** önizlemede tam satır sayıları ve jeton gösterilir. Süren oturum ve geçerli çalışma aralığı korunur. Saklama süresi 7–365 gün (varsayılan 180), budama S açıkken yapılır.
8. **IPC:**
   - 25 komut: 9 READ_ONLY, 14 LOW_RISK (yalnız S'nin kendi durumu), 2 CONFIRMATION_REQUIRED.
   - `automation_focus_state` kaldırıldı; Focus tetikleyicileri native sinyallerden gelir.
   - Olaylar `focus://changed` ve `activity://changed`; yüksüzdür.

## Sonuçlar
- Focus artık pencere kapalıyken, tepside ve yeniden başlatmalarda doğru sayar. Ön yüz yalnız görüntüleme ara değeri hesaplar.
- Timeline gerçek veri gösterir; tarayıcı prototipi etiketli demo geçmişini korur.
- Açık konular `QA_OPEN_ITEMS.md` TF-01…TF-08 altında: gerçek uyku/uyanma, gerçek DST geçişi, gerçek ön plan gözlemi, uzun süreli kullanım.
