# ADR-0031 — Phase 21 modül ve genişletme temeli

- **Durum:** Kabul edildi (teknik kapsam, kullanıcı kararı, 2026-12-08). Nihai ürün kabulü değildir; üçüncü taraf eklenti yok (BKP-09)
- **Tarih:** 2026-12-08
- **İlgili:** ADR-0002 (modüler monolit), ADR-0003 (ön yüz güvenilmez), ADR-0006 (risk seviyeleri), ADR-0030
- **Belge:** `docs/EXTENSION_FOUNDATION.md`

## Bağlam
Phase 22–32 çok sayıda modül ekleyecek. Bugün bir modülün kimliği, bağımlılığı, izni ve kaynağı kodun farklı yerlerinde dağınık. Üçüncü taraf eklenti sistemi (Phase 30) ayrı bir güvenlik kararıdır ve burada yapılmaz.

## Karar
1. **Saf `s-modules` crate'i.** Manifest, doğrulama, bağımlılık çözümü, yaşam döngüsü ve izin sözleşmesi. Dosya okumaz, süreç başlatmaz, kod yüklemez.
2. **Manifest yetki vermez.** Bildirimdir. Yetenekler kabuktaki kapalı katalogdan gelir; bilinmeyen yetenek, olduğundan düşük gösterilen risk veya onay ve bilinmeyen alan reddedilir. Hangi IPC komutunun hangi modüle ait olduğu manifestte değil, kabuktadır.
3. **İzin devralınmaz.** `may(modül, yetenek, kapsam)` yalnız modülün kendi bildirdiği izne bakar.
4. **Kapatmanın gerçek etkisi vardır.** Kapalı modülün komutları IPC girişinde tek noktada reddedilir (`errors.module.off`). Çalışan işi durur (tarama iptali, ses askısı, Atlas önbelleği). Assistant ve diğer yüzeyler de kapalı modülün verisini alamaz. Verisi silinmez.
5. **Dört isteğe bağlı modül:** Depolama, System Atlas, Ses, Kişisel Zekâ. Diğerleri çekirdektir ve sahte bir kapatma anahtarı gösterilmez. Uzaktan erişim **kilitlidir** ve buradan açılamaz.
6. **Kapalı seçimi `app_meta` `modules.off` anahtarında tutulur.** Bilinmeyen veya çekirdek kimlik yok sayılır.

## Değerlendirilen seçenekler
- **Dinamik DLL / WASM / JS yükleme:** şimdi gereksiz, saldırı yüzeyi büyük. Phase 30'un kararı.
- **Her modül için anahtar:** Projeler veya Timeline kapanınca diğer modüller anlamsızlaşır; dürüst olmayan bir anahtar olurdu.

## Sonuçlar
- Yeni fazlar tek kayıt ekleyerek bağımlılık, izin ve yaşam döngüsü denetimini alır.
- Manifestteki bellek bütçesi bir bildirimdir; S bunu çalışırken zorla uygulamaz.
- Kapatmak derlenmiş kodu bellekten çıkarmaz; yalnız işini ve erişimini durdurur.
