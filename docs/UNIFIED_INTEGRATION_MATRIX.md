# Unified Integration Matrix — Phase 19

Denetim tarihi 2026-12-07. Kaynak: kod okuması (`apps/desktop/src`, `apps/desktop/src-tauri/src`, `crates/s-*`) ve Phase 19 testleri. Bir özellik tahminle "tamam" sayılmadı. Hücrelerin anlamı:
- **✔**: gerçek veriyle bağlı, otomatik testle doğrulandı.
- **◐**: bağlı ama yalnız kısmen; açıklama sütununa bakın.
- **—**: bu yüzey için anlamlı değil.
- **✖**: eksik; açık madde olarak kaydedildi.
- **M**: manuel doğrulama gerekiyor.

## 1. Modül × yüzey

| Modül | Home | S Command | Island | Dock (in-app / native) | Atlas | Assistant | Etkinlik | Onay | Gizlilik | Ayarlar | Not |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Projects | ✔ hero (tek kural) | ✔ | ✔ bağlam projesi | ✔ / ✔ | ✔ | ✔ | ✔ | — | ✔ | ✔ | Devam kartı Project Details › Overview (PI-09 kapandı) |
| Workspaces | ✔ | ✔ | ✔ | ✔ / ✔ | ✔ | ✔ plan | ✔ | ◐ satır içi | — | ✔ | Etkinleştirme onayı yalnız başlatıldığı pencerede (sıra yok, tasarım gereği) |
| AI Center / Task Studio | ✔ şerit | ✔ | ✔ | ✔ / ✔ | ✔ | ✔ | ✔ | ✔ (bekleyen + inceleme) | ✔ | ✔ | Office: zamanlayıcı yok; görev sayacı gizliyken durur |
| Focus | ✔ | ✔ | ✔ | ✔ / ✔ | ✔ | ✔ | ✔ | — | ✔ (Timeline) | ✔ | Tek zamanlayıcı (Rust motoru); ikinci sayaç yok |
| Knowledge | ✔ | ✔ arama | — | ✔ / ✔ (P19) | ✔ | ✔ | ✔ | — | ✔ | ✔ | Kaynak kaldırma → arama/Atlas/bağlam kesilir (Phase 08 + P19 testi) |
| Automation | ✔ + ses | ✔ | ✔ | ✔ / — | ✔ | ✔ plan | ✔ | ✔ | — | ✔ | Ses girişi P19 |
| Windows Control | ✔ | ✔ | ✔ hızlı kartlar | ✔ (P19) / ✔ (P19) | — | ✔ | ✔ (ayar açıksa) | ✔ güç | — | ✔ | Ses onay veremez (ADR-0026) |
| Timeline | — | ✔ | — | ✔ / — | ✔ | ✔ | ✔ (kaynak) | — | ✔ | ✔ | Etkinlik Merkezi Timeline'ı çoğaltmaz; türetir |
| Voice | ✔ giriş (P19) | ✔ | ✔ | — | — | ✔ | ✔ (ayar açıksa) | ✔ indirme satır içi | ✔ | ✔ | Gerçek mikrofon/Whisper/TTS **M** (VOI-01…) |
| Personal Intelligence | ✔ kartlar | ✔ (P19) | ✔ kişisel sekme (P19) | ✔ (P19) / ✔ (P19) | ✔ kişisel katman (P19) | ✔ | ✔ öneriler | — | ✔ | ✔ Island/Atlas anahtarları | PI-02/PI-04/PI-09 kapandı |
| System / Storage | ✔ | ✔ | ✔ | ✔ / ✔ | ✔ | ✔ | ✔ uyarılar | ✔ temizlik önizleme | — | ✔ | |
| Remote (Phase 17) | — | — | — | — | — | — | — | **kapalı** | **kilitli** | kilitli | REM-01…12 açık; dinleyici yok |
| Center (P19, yeni) | ✔ şerit | ✔ | ◐ Island → Onaylar bağlantısı | ✔ / ✔ | — | ✔ "merkezi aç" | ✔ | ✔ | ✔ | ✔ | Yalnız gösterir |

## 2. Ortak kurallar (tek kaynak)

| Konu | Önce (Phase 18) | Phase 19 | Kanıt |
|---|---|---|---|
| Aktif proje | 3 ayrı tanım (Home ön yüz, Island son etkileşim, Command oturumu) | Tek kural `s_intelligence::unified::active_project`: Focus → etkin çalışma alanı → son kullanılan; gerekçe (`basis`) gösterilir | `active_project_prefers_focus_then_workspace_then_recent` birim testi, qa-unified "context" |
| Bağlam yenileme | Her yüzey kendi aboneliği | `core/context.ts`: motor olaylarıyla debounce, yalnız abone varken ve görünürken; son abone listener'ları söker | qa-unified performans (RAM büyümesi) |
| Onaylar | Ekran başına | Jetonsuz dizin (`unified_list_approvals`); karar sahibi ekranda; toplu onay yok | qa-unified "Approval Center" |
| Etkinlik | Timeline + Island bildirimleri | Türetilmiş akış (tekilleştirme 60 sn, okunmadı işareti ileri yönlü) | `feed_dedups_orders_marks_unread_and_filters` birim testi, qa-unified |
| Gizlilik | Modül başına ayar | 11 kategori tek görünüm, gerçek durum + denetim rotası | qa-unified "Privacy Center" |
| Derin bağlantı | Serbest `#/…` | Rust `valid_href` + ön yüz `safeRoute`; Island → ana pencere kapalı `Route` enum'u | `deep_links_accept_only_s_routes`, `island_hand_off_is_a_typed_route_and_never_carries_markup_or_paths` |

## 3. Bulunan ve düzeltilen tutarsızlıklar

| Bulgu | Düzeltme |
|---|---|
| In-app Dock `MODULE_IDS` içinde control/intelligence yoktu | Eklendi + Merkez; mevcut kayıtlara bir kez göç eder |
| G-kısayollarında control/intelligence yoktu | `G C`, `G M`, `G E` (çakışma testi) |
| Native Dock yalnız 8 modül | +Control, Intelligence, Knowledge, Atlas, Center (isteğe bağlı) |
| Komut paletinde native demo kalıntıları (prototip dosyaları, demo Atlas düğümü, Island senaryo döngüsü) | Yalnız tarayıcı prototipinde |
| Varsayılan favoriler demo proje kimlikleri | Boş |
| Ayarlar'da native'de eski "Phase N" rozetleri, sabit demo klasörleri | Gerçek bağlantı veya "desteklenmiyor + neden" |
| Native başlıkta "prototip" etiketi | Yalnız tarayıcı prototipinde |
| `MemoryPatch` projeyi temizleyemiyordu (PI-05) | `null` = temizle, alan yok = değişmez |
| Island taslağı pencere yok edilince kayboluyordu; Island takip sorusu yeni sohbet açıyordu | Hub belleğinde oturum; takip aynı geçici sohbete gider; "S'de devam et" |
| AI görev ayrıntısı 1 sn sayacı gizliyken çalışıyordu | Gizliyken iş yapmaz |
| Kişisel Zekâ Island/Atlas ayarlarının etkisi yoktu | Island kişisel sekmesi, Atlas kişisel katmanı |

## 4. Bilinçli olarak yapılmayanlar

- Uzak onay, eşleştirme, dinleyici (Phase 17 doğrulanmadı).
- Yeni toplayıcı, yeni 3D sahne, yeni mikrofon yolu, otonom iş akışı motoru.
- Çalışma planları taslaktır; adımlar yalnız ilgili ekranı açar.
