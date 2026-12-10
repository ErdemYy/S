# Açık Özellik Matrisi (Phase 19 sonu, 2026-12-07)

Her özellik tek bir durum taşır. Durumların anlamı:

- **Uygulandı ve doğrulandı**: otomatik testle, son release üzerinde.
- **Manuel QA gerekli**: kod var, gerçek donanım, hesap veya göz gerekiyor.
- **Kısmi**
- **Uygulanmadı**
- **Desteklenmiyor**: gerekçe arayüzde yazılı.
- **Güvenlik için kapalı**
- **Ertelenmiş revizyon**: Phase 20.

Ayrıntılı maddeler `docs/QA_OPEN_ITEMS.md` dosyasındadır; birleştirilmiş liste `docs/reviews/PRODUCT_REVISION_BACKLOG.md` dosyasındadır.

| Özellik | Durum | Madde / kanıt |
|---|---|---|
| Tek aktif proje kuralı (Home, Island, Command, Assistant) | Uygulandı ve doğrulandı | qa-unified "context" |
| Etkinlik Merkezi | Uygulandı ve doğrulandı | qa-unified; uzun dönem gerçek veri UNI-05 |
| Onay Merkezi (dizin, jetonsuz, toplu onay yok) | Uygulandı ve doğrulandı | qa-unified, unit/unified |
| Gizlilik Merkezi (11 kategori) | Uygulandı ve doğrulandı | qa-unified |
| Çalışma planları (5 taslak) | Kısmi (bilinçli: yalnız bağlantı) | UNI-07 |
| S Command: bütün modüller, Merkez, kişisel arama | Uygulandı ve doğrulandı | qa-unified |
| In-app Dock + G-kısayolları (Kontrol, Kişisel Zekâ, Merkez) | Uygulandı ve doğrulandı | unit/unified |
| Native S Dock'ta yeni 5 modül | Manuel QA gerekli | UNI-04 |
| Island Assistant oturumu (taslak, takip, "S'de devam et") | Uygulandı ve doğrulandı | qa-unified, qa-desktop-island |
| Island Kişisel sekmesi (yalnız sayılar) | Uygulandı ve doğrulandı | PI-02 kapandı |
| Atlas kişisel katmanı | Uygulandı ve doğrulandı | PI-04 kapandı |
| Project Details devam kartı | Uygulandı ve doğrulandı | PI-09 kapandı |
| `MemoryPatch` projeyi temizleme | Uygulandı ve doğrulandı | PI-05 kapandı |
| Home canlı şerit + sesli sor | Uygulandı ve doğrulandı (şerit) / Manuel QA gerekli (ses) | UNI-02 |
| AI Center ve Otomasyon sesli giriş | Manuel QA gerekli | UNI-02, VOI-01 |
| Ayarlar: native'de gerçek arka uç veya gerekçe | Uygulandı ve doğrulandı | qa-unified |
| "Performans › Azaltılmış" | Desteklenmiyor | UNI-03 |
| Native demo kalıntılarının temizlenmesi | Uygulandı ve doğrulandı | qa-unified, unit/unified |
| TR/EN (yeni metinler) | Uygulandı ve doğrulandı (anahtar eşitliği) | unit/unified |
| Ekran okuyucu | Manuel QA gerekli | UNI-08, A11Y-01 |
| Yeni ekranların görsel kabulü | Manuel QA gerekli | UNI-01 |
| Uzak erişim / mobil / uzak onay | Güvenlik için kapalı | REM-01…12 (Phase 17 doğrulanmadı) |
| Kişisel öneri eşiklerinin gerçek veriyle kalitesi | Manuel QA gerekli | PI-01 |
| Kişisel arama "tüm sözcükler" kipi | Uygulanmadı | PI-06 |
| Hafıza şifreleme / fiziksel silme | Ertelenmiş revizyon | PI-03, KN-06, KN-11 |
| Anlık transkript, ducking, bulut ses | Ertelenmiş revizyon | VOI-05, VOI-08, VOI-09 |
| Gerçek Claude/Codex orkestrasyonu | Manuel QA gerekli | ORC-*, AI-* |
| Codex otomatik görevi | Güvenlik için kapalı | ORC-03 |
| Atlas oda geçişi kalıcılığı | Ertelenmiş revizyon | ATL-07 |
| Installer, imzalama, otomatik güncelleme | Uygulanmadı (Phase 20G) | ROADMAP |

## Phase 21 (2026-12-08)
| Özellik | Durum | Madde / kanıt |
|---|---|---|
| Yedek oluşturma, kapsam seçimi, baştan sona doğrulama | Uygulandı ve doğrulandı (sentetik veri) | qa-backup; gerçek veri BKP-01 |
| Windows hesabı ve parola koruması | Uygulandı ve doğrulandı (aynı bilgisayar) | BKP-02, BKP-03 |
| Geri yükleme: farklar, güvenlik yedeği, yeniden başlatmada tek işlem | Uygulandı ve doğrulandı (sentetik veri) | qa-backup; BKP-01 |
| Yarıda kalan işlem: yinelenmez, karar kullanıcının | Uygulandı ve doğrulandı | qa-backup "interrupted restore" |
| Zamanlama ve saklama (varsayılan kapalı) | Uygulandı ve doğrulandı / uyku için Manuel QA gerekli | BKP-05 |
| USB bellek ve ikinci disk | Manuel QA gerekli | BKP-04 |
| Modül kaydı ve Ayarlar › Modüller | Uygulandı ve doğrulandı | qa-backup "modules" |
| Üçüncü taraf eklenti | Uygulanmadı (faz sınırı) | BKP-09 |
| Bulut yedeği | Uygulanmadı (faz sınırı) | `docs/FUTURE_BACKLOG.md` |
| Uzaktan erişim | Güvenlik için kapalı | REM-07…12, Phase 33 |

## Phase 22 (2026-12-08)
| Özellik | Durum | Madde / kanıt |
|---|---|---|
| Terminal: CMD, PowerShell, Git Bash | Uygulandı; gerçek kabukla test | qa-terminal |
| Terminal: PowerShell 7, WSL | Uygulandı; Manuel QA gerekli | TRM-01 |
| Claude Code / Codex terminali | Uygulandı; Manuel QA gerekli | TRM-02 |
| Terminal çıktısını dosyaya kaydetme, menüden yapıştırma | Uygulanmadı | TRM-04 |
| Araç envanteri, proje ortamı, bağımlılıklar | Uygulandı | qa-developer-hub; çevrimiçi uyarı yok (DEV-05) |
| Git Merkezi (okuma + beş onaylı yazma) | Uygulandı; yalnız sentetik depo | qa-developer-hub; DEV-04 |
| GitHub Merkezi (salt okuma) | Uygulandı; Manuel QA gerekli | DEV-02 |
| Çalıştırma profilleri, test ve derleme sonuçları | Uygulandı; sentetik proje | qa-developer-hub; DEV-01, DEV-03 |
| Yerel servisler ve portlar | Uygulandı | qa-developer-hub |
| Docker Merkezi | Uygulandı; sentetik Engine | DEV-02 |
| WSL Merkezi | Uygulandı; salt okuma | TRM-01 |
| Graphify özeti | Uygulandı; ücretli analiz yok | qa-developer-hub |
| Uzaktan terminal | Yok (güvenlik kararı) | `docs/TERMINAL_SECURITY_MODEL.md` |

## Phase 23 (2026-12-09)
| Özellik | Durum | Madde / kanıt |
|---|---|---|
| Ekran, pencere, dosya yakalama (tek kare) | Uygulandı; gerçek piksel yalnız S test penceresinde | qa-vision; VIS23-06 |
| Alan seçici | Uygulandı; Manuel QA gerekli | qa-vision (açılma, iptal); VIS23-02, VIS23-03 |
| Korumalı içerik reddi | Uygulandı; test penceresiyle | qa-vision; VIS23-10 |
| Yerel metin tanıma (Windows OCR) | Uygulandı; Türkçe gerçek ölçüm | qa-vision; VIS23-01, VIS23-05 |
| Düzenleme, gizleme, meta verisiz kopya | Uygulandı ve doğrulandı | qa-vision, s-vision birim testleri |
| Görüntülü model isteği ve onay | Uygulandı; yalnız sentetik sağlayıcı | qa-vision; VIS23-04 |
| Kod, Arayüz, Çeviri görünümleri | Uygulandı; sentetik sağlayıcı | qa-vision |
| Ses + Vision, Island Vision durumu | Uygulandı | unit/vision, s-island testleri |
| Geçmiş (varsayılan kapalı) | Uygulandı; şifresiz | qa-vision; VIS23-07 |
| Yerel görüntü modeli | Desteklenir, indirilmez; ölçülmedi | VIS23-11 |
| PDF girişi, serbest çizim | Uygulanmadı | VIS23-12 |
| Uzaktan görüntü / izleme | Yok (güvenlik kararı) | `docs/VISION_PRIVACY_MODEL.md` |

## Phase 24 — S Browser (2026-12-10)
| Özellik | Durum | Madde / kanıt |
|---|---|---|
| Bağımsız SBrowser.exe (S kapalıyken çalışır; S tarayıcı süreci başlatmaz) | Uygulandı ve doğrulandı | qa-browser `start.*`, `gateway.sGoneBrowserWorks` |
| Gezinme, adres çubuğu, yerel öneriler, arama motoru seçimi | Uygulandı ve doğrulandı | `nav.*` |
| Tehlikeli şemalar, arayüz kökeni, dış protokoller | Uygulandı ve doğrulandı | `nav.scheme.*`, `trust.*` |
| Web sayfasından yerel köprü yok | Uygulandı ve doğrulandı | `trust.noTauri`, `trust.noHostObjects`, `trust.postMessageInert`; BRW-06 |
| Sekmeler, gruplar, sabitleme, yeniden açma, sıralama | Uygulandı ve doğrulandı | `tabs.*` |
| Dikey/yatay sekmeler (yeniden yüklemeden) | Uygulandı ve doğrulandı | `tabs.vertical`, `tabs.layout.noReload` |
| Bölünmüş görünüm | Uygulandı ve doğrulandı | `split.*` |
| Yer imleri, geçmiş, geçmişi kapatma | Uygulandı ve doğrulandı | `bookmarks.*`, `history.*` |
| Yer imi HTML içe/dışa aktarma | Manuel QA gerekli | BRW-16 |
| İndirmeler (üzerine yazmama, yol geçişi, iptal, risk onayı) | Uygulandı ve doğrulandı | `download.*` |
| İndirme duraklat/sürdür, Farklı kaydet | Manuel QA gerekli | BRW-16 |
| Site izinleri (köken + profil) | Uygulandı ve doğrulandı | `perm.*`; gerçek aygıt BRW-17 |
| Açılır pencere politikası | Uygulandı ve doğrulandı | `popup.*` |
| Sertifika hatası (atlatma yok) | Uygulandı ve doğrulandı | `cert.*` |
| Memory Saver: gerçek uyku, atma, koruma, otomatik | Uygulandı ve doğrulandı | `saver.*` |
| Tembel oturum geri yükleme | Uygulandı ve doğrulandı | `session.*` |
| Profiller, gizli pencere | Uygulandı ve doğrulandı | `profile.*`, `private.*` |
| Görev yöneticisi | Uygulandı; görsel kabul bekliyor | BRW-04 |
| Project Spaces (S projesiyle isteğe bağlı eşleme) | Uygulandı | `gateway.projects` |
| Asistan paneli (onay sınırı) | Kısmi: onay sınırı doğrulandı, başarılı yanıt yolu denenmedi | `gateway.ai.*`; BRW-14 |
| Vision'a sayfa görüntüsü | Kısmi: kapalı yol doğrulandı | `gateway.vision.*`; BRW-15 |
| Knowledge'a not | Uygulandı ve doğrulandı | `gateway.saveNote` |
| Developer Hub kayıtlı portlar | Uygulandı ve doğrulandı (tarama yok) | `gateway.devLinks` |
| S Command girdileri | Uygulandı ve doğrulandı | `gateway.command` |
| Sesli tarayıcı komutları | Uygulanmadı | BRW-11 |
| Klavye kısayolları | Manuel QA gerekli | BRW-03 |
| Uzantılar | Desteklenmiyor | BRW-05 |
| Parola yöneticisi / otomatik doldurma | Desteklenmiyor | BRW-09 |
| Varsayılan tarayıcı kaydı | Uygulanmadı | BRW-07 |
| DRM / yayın servisleri | Manuel QA gerekli | BRW-08 |
