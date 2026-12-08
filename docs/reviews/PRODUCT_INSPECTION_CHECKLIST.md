# Ürün İnceleme Kontrol Listesi (Phase 19)

Bu liste, kullanıcının S'yi elle incelemesi içindir. Her satır bir ekranı veya özelliği kapsar.

**"Gerçek durum"** sütununun anlamları:
- **Doğrulandı**: otomatik testlerle kanıtlandı.
- **Manuel gerekli**: gerçek donanım, hesap veya göz gerekir.
- **Kısmen**: kapsamın bir parçası eksik.
- **Desteklenmiyor**
- **Güvenlik için kapalı**

**"Kanıt"** sütunu çalışan testi gösterir. Kısaltmalar:
- `qa-X`: `apps/desktop/tests/qa-X.mjs`
- `unit`: `apps/desktop/tests/unit/`
- `rs`: `cargo test`

**"Görsel kabul"** ve **"Yorum"** sütunları kullanıcı içindir.

| # | Ekran / özellik | Nasıl açılır | Beklenen | Gerçek durum | Kanıt | Manuel ihtiyaç | Görsel kabul | Yorum |
|---|---|---|---|---|---|---|---|---|
| 1 | Home | `G H`, Dock | Gerçek saat/sistem/proje; tek aktif proje + gerekçesi; durum şeridi (onay, AI, okunmamış, uyarı); sesli sor | Doğrulandı | qa-native, qa-unified "screens" | Görsel | ☐ | |
| 2 | Home kişisel kartlar | Home (Kişisel Zekâ açık) | Özet, devam, hedefler, öneriler; gizle/sırala kalıcı | Doğrulandı | qa-personal-intelligence | Görsel | ☐ | |
| 3 | Projects / Project Details | `G P` | Gerçek projeler; Overview'da **Devam et** kartı (karar, sonraki adım, AI görevi, son Focus) | Doğrulandı | qa-unified, qa-native | Görsel | ☐ | |
| 4 | Workspaces | `G W` | Plan → onay → etkinleştirme | Doğrulandı (Phase 05) | qa-workspaces | WS-01…06 | ☐ | |
| 5 | AI Center / Task Studio / Office | `G A` | Gerçek görev durumları; Office tıklanınca gerçek görev; sesli sor | Doğrulandı | qa-orchestration, qa-ai | Gerçek Claude/Codex (ORC-*, AI-*) | ☐ | |
| 6 | Knowledge | `G K` | İzinli kaynaklar, arama | Doğrulandı | qa-knowledge | Office/PDF (KN-*) | ☐ | |
| 7 | Atlas + kişisel katman | `G T` | "Kişisel" katman çipi; profil/karar/hedef/aşama; etiketlerde metin yok; gizlenebilir | Doğrulandı | qa-unified, rs s-atlas | Görsel | ☐ | |
| 8 | Automation | `G O` | Gerçek iş akışları; sesli sor | Doğrulandı | qa-automation | AU-* | ☐ | |
| 9 | Timeline / Focus | `G L`, `G F` | Tek Focus zamanlayıcısı | Doğrulandı | qa-timeline-focus | TF-* | ☐ | |
| 10 | Assistant | `G I` | Yerel yanıtlar; "onay merkezini aç" → bağlantı; `#/assistant/c/<id>` sohbeti açar | Doğrulandı | qa-assistant, qa-unified | Gerçek bulut sağlayıcı (AS-*) | ☐ | |
| 11 | Control Center | `G C` | Windows kontrolleri, onaylı güç | Doğrulandı | qa-windows-control | WC-* | ☐ | |
| 12 | Personal Intelligence | `G M` | 9 görünüm; Island/Atlas anahtarları çalışır; `#/intelligence/goals/<id>` vurgular | Doğrulandı | qa-personal-intelligence, qa-unified | PI-01 | ☐ | |
| 13 | **Merkez › Etkinlik** | `G E` | Türetilmiş akış; kategori filtresi; okundu işareti; kaydedilmeyenler yazılı | Doğrulandı | qa-unified | Görsel | ☐ | |
| 14 | **Merkez › Onaylar** | `G E` → Onaylar | Amaç, hedef, kapsam, risk, süre, yan etki; "Karar ver" sahibi ekrana gider; toplu onay yok | Doğrulandı | qa-unified | Görsel | ☐ | |
| 15 | **Merkez › Gizlilik** | Ayarlar › Gizlilik › Gizlilik Merkezi | 11 kategori; gerçek durum; denetim bağlantısı; Remote kilitli | Doğrulandı | qa-unified | Görsel | ☐ | |
| 16 | **Merkez › Çalışma planları** | `G E` → Planlar | 5 taslak; adımlar yalnız bağlantı | Doğrulandı | qa-unified | Kullanışlılık | ☐ | |
| 17 | S Command | `Ctrl K` | Bütün modüller; Merkez, kişisel kısayollar, hafıza/hedef araması; native'de demo yok | Doğrulandı | qa-unified, qa-native | Görsel | ☐ | |
| 18 | In-app Dock | Alt kenar | Kontrol, Kişisel Zekâ, Merkez dahil; favori sabitleme | Doğrulandı | unit/unified | Görsel | ☐ | |
| 19 | Native S Dock | Ayarlar › Island › Dock | +Kontrol, Kişisel Zekâ, Knowledge, Atlas, Merkez (isteğe bağlı) | Kısmen (yeni modüller birimde) | rs s-island, qa-desktop-island | Görsel: native sprite'ta bu 5 modülün ikonu yakın karşılık | ☐ | |
| 20 | S Island | Üst orta | Müzik/görselleştirici/öncelik değişmedi; Assistant taslağı kapanıp açılınca kalır; takip sorusu aynı sohbet; "S'de devam et" | Doğrulandı | qa-desktop-island, qa-unified | Gerçek medya/tam ekran (ISL-*) | ☐ | |
| 21 | Island kişisel sekmesi | Kişisel Zekâ › Island açık | Yalnız sayılar + devam projesi; kompakt kapsülde kişisel veri yok | Doğrulandı | qa-unified, unit/unified | Görsel | ☐ | |
| 22 | Sesli giriş (Home, AI Center, Otomasyon) | "Sesle sor" | Assistant açılır, dinleme başlar; ses kapalıysa Ses ayarları | Kısmen | kod + qa-voice motoru | **Gerçek mikrofon MANUAL** (VOI-*) | ☐ | |
| 23 | Ayarlar | `G ,` | Native'de "Phase N" rozeti yok; desteklenmeyen seçenek gerekçeli | Doğrulandı | qa-unified | Görsel | ☐ | |
| 24 | Remote | Ayarlar › Uzak | Kilitli; dinleyici yok | Güvenlik için kapalı | qa-unified, qa-personal-intelligence | REM-01…12 | ☐ | |
| 25 | TR/EN | Ayarlar › Genel | Bütün yeni metinler iki dilde | Doğrulandı (anahtar eşitliği) | unit/unified | Göz kontrolü | ☐ | |
| 26 | Erişilebilirlik | Klavye | Odak halkaları; sekmeler bağlantı; aria-live | Kısmen | — | A11Y-01 (okuyucu) | ☐ | |
