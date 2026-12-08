# Personal Intelligence (Phase 18, ADR-0028)

S'nin kişisel zekâ katmanı: kullanıcının **açıkça söylediği** tercihler, proje kararları ve hedefler; S'nin kendi kayıtlarından türetilen devam kartları, günlük özet, dürüst analitik ve kanıtlı öneriler. Tamamen yereldir; LLM, embedding veya vektör veritabanı gerekmez.

## 1. İlkeler
1. **Hafıza = kullanıcının yazdığı veya onayladığı kayıt.** S, kişisel veriyi kendiliğinden toplamaz; disk, belge, pencere, tuş, ekran izlenmez.
2. **Öneriler opt-in.** "Hafıza önerileri" varsayılan kapalı. Açılırsa yalnız S'nin kendi kayıtlarından (Focus oturumları, AI görevleri, Workspace etkinleştirmeleri) ve tekrar eşiğiyle (ör. ≥ 3 görev, ≥ 2 gün, açık çoğunluk) öneri üretilir; onaylanana dek hiçbir yerde kullanılmaz. Reddedilen öneri tekrar sunulmaz.
3. **Hafıza talimat değildir, izin vermez.** Talimat benzeri metin işaretlenir ve bağlamdan çıkarılır. Mevcut istek saklı tercihten önce gelir.
4. **Dış gönderim yok.** Bağlam paketi `externalAllowed: false`. Kişisel Assistant komutları dış sağlayıcı seçili olsa bile Local Intelligence ile yanıtlanır; Phase 11 paylaşım politikası ve onayı aynen geçerlidir.
5. **Otomatik eylem yok.** Devam adımları, öneriler ve otomasyon önerileri yalnız ilgili ekrana bağlantıdır.
6. **Uydurma yok.** Veri yoksa boş durum veya "yetersiz veri" gösterilir; demo içerik yoktur.

## 2. Kayıt modeli
- **Kategoriler (11):** tercih, proje kararı, kural/standart, rutin, öğrenme hedefi, bilgi, Assistant tercihi, teknoloji, kilometre taşı, sonraki adım, not.
- **Alanlar:** içerik (≤ 1000 karakter), kategori, isteğe bağlı proje, kaynak referansı, sabitleme, etkin/devre dışı, "Assistant kullanabilir", saklama (süresiz / 30 / 90 / 365 gün), köken (kullanıcı / Assistant / öneri), kanıt, işaretler (`instructionLike`).
- **Durum:** `active` veya `suggested`. Devre dışı kayıt saklanır ama kullanılmaz.
- **Geçmiş:** yalnız eylem + zaman (oluşturuldu, düzenlendi, onaylandı, reddedildi, sabitlendi, kaldırıldı, süresi doldu…); metin tutulmaz.
- **Sınırlar:** en çok 1000 etkin kayıt, 100 hedef; satır başına boyut CHECK'leri (şema v12).
- **Bayatlık:** 180 günden eski kayıt "eski" işaretlenir; kaynağı (proje, workspace, otomasyon, AI görevi, Knowledge kaynağı/notu/belgesi) artık yoksa "kaynak yok" gösterilir.

## 3. Hassas veri
| Sınıf | Davranış |
|---|---|
| Kimlik bilgisi (şifre/parola/API key/token etiketi, `sk-`, `ghp_`, `xox`, `AKIA`, uzun opak dizgi, PEM) | **Her zaman reddedilir** |
| Finans (IBAN, kart no., banka hesabı), sağlık (teşhis, ilaç, reçete, tedavi, terapi…), kimlik no. (TCKN, pasaport), özel mesaj | Yalnız kullanıcı kendisi yazar **ve** açıkça onaylarsa; Assistant'tan gelen kayıtta reddedilir |

Profil alanları da aynı denetimden geçer.

## 4. Bağlam motoru
- Bütçe 1500 karakter, en çok 10 öğe; profil özeti + ilgili tercihler + proje kararları.
- Sıralama: sözcük alakası (Türkçe katlama), sabitleme, proje eşleşmesi, tazelik.
- Çıkarılanlar (`withheld`): talimat benzeri, "Assistant kullanabilir" kapalı, devre dışı, bütçeyi aşan.
- Gizlilik › Bağlam önizlemesi aynı paketi gösterir.

## 5. Türetilmiş görünümler
- **Devam (Continuity):** proje başına son etkinlik, git dalı/değişen dosya sayısı (önbellekli, vetted git), son Focus, onay bekleyen/çalışan AI görevleri, açık sonraki adımlar ve kararlar. Durum: çalışıyor / onay bekliyor / açık işler / boşta / veri yok.
- **Analitik:** gözlenen süre (uptime kapsaması), ölçülen Focus (proje başına), AI görev sayıları (insan süresi sayılmaz), otomasyon/workspace/uygulama sayıları. Kapsama < %2 → "yetersiz veri". Verimlilik puanı yok.
- **Günlük özet:** bugünün planı, Focus, AI görevleri, devam kartları, hedefler, kişisel hedefler, öneriler, sistem uyarıları — yerel kurallarla.
- **Öneriler:** kanıtlı (sayı, ilk/son tarih); kapat (7 gün) / sustur; asla çalıştırılmaz.
- **Otomasyon önerileri:** tekrarlanan Focus süresi, düzenli workspace etkinleştirmesi gibi; yalnız Automations ekranına bağlantı, etkinleştirilmez.
- **Hedefler:** haftalık Focus (ölçülen dakika), öğrenme, proje, görev; kilometre taşları; ilerleme yalnız gerçek veriden, ölçülemiyorsa "ölçülemez".

## 6. Arayüz
- **Personal Intelligence Center** (`#/intelligence/<görünüm>`, yalnız masaüstü): Genel bakış, Hafıza Stüdyosu, Günlük özet, Devam, Analitik, Öneriler, Hedefler, Profil & tercihler, Gizlilik.
- **Home kartları:** özet, devam, hedefler, öneriler, Focus, AI — gizlenebilir, sıralanabilir; motor kapalıyken veya veri yokken gösterilmez.
- **Assistant (TR/EN):** "hatırla: …", "bundan sonra … yapmanı istiyorum", "hakkımda ne biliyorsun", "proje hafızasını göster", "unut …" (birden çok eşleşmede seçenek), "hafızadaki … güncelle" (Hafıza Stüdyosu'na yönlendirir), "bugün ne yapmalıyım", "nerede kalmıştım", "bu hafta hangi projeye çalıştım".

## 7. Gizlilik denetimleri
Motoru kapat · kişiselleştirmeyi kapat · önerileri kapat · Assistant hafıza kullanımını kapat · önerileri kapat (Recommendations) · kayıt başına devre dışı/sil · kategoriye göre temizle · önerileri/geçmişi/profili temizle · tümünü temizle (plan → onay → yürütme) · JSON dışa aktar.

**Açık beyan:** veriler S'nin yerel SQLite veritabanında **şifresiz** durur; silme işlemi diskte fiziksel silmeyi garanti etmez (PI-03).

## 8. Kapsam dışı (Phase 18)
Island ve Atlas kişisel katmanları (PI-02, PI-04), Projects ekranında devam kartı ve komut paleti girişleri (PI-09), bulut eşitleme, otonom ajanlar, genel davranış gözetimi.
