# Phase 10 — Timeline & Focus Intelligence · Rapor

- **Durum:** **ACCEPTED / CLOSED** (kullanıcı onayı, 2026-12-04). Kapanış ve yayın: §10.
- **ADR:** ADR-0020 **Kabul edildi**.
- **Tarih:** 2026-12-04

## 1. Phase 08 / 09 kapanışları (tamamlandı)
- **Phase 08:**
  - `f85f0e0` main'e normal push ile gönderildi. Zaman aşımı düzeltmesi: süre ölçümü spawn'dan önce başlar ve geç gelen sonuç `Timeout` sayılır.
  - CI ✅ ve CodeQL ✅ geçtikten sonra `v0.5.0-alpha.1` yalnız kaynak kod olarak yayınlandı.
- **Phase 09:**
  - Kapanış commit'i `a9dbdfd`.
  - İlk CI kırmızıydı. Neden, Phase 05'ten kalan bir s-workspaces yarış koşuluydu; `0553517` ile düzeltildi.
  - Ardından CI ✅ ve CodeQL ✅ (açık uyarı yok) geçti ve `v0.6.0-alpha.1` yalnız kaynak kod olarak yayınlandı.
  - ADR-0019 kabul edildi. README, CHANGELOG ve sürüm bilgileri güncellendi.
- Eski sürümlere ve etiketlere dokunulmadı.

## 2. Kapsam ve etkilenen bileşenler
| Bileşen | Değişiklik |
|---|---|
| `s-persistence` | Migration **v9**: 8 tablo, `activity.rs` (sınırlı sorgular, diğer engine tablolarını yerinde okuyan görünümler) |
| `s-activity` (yeni, katman 4) | Focus motoru, Hub, Timeline, özetler, planlar/hedefler, isteğe bağlı uygulama gözlemcisi, saklama/temizleme |
| `s-automation` | `Host::focus_start/focus_stop`; Focus tetikleyicileri native sinyallerden gelir |
| IPC kabuğu | 25 komut (`activity_cmd.rs`); `automation_focus_state` kaldırıldı; `projects_open` ve bilgi dizini bitişi olay olarak alınır |
| Ön yüz | `core/focus.ts` aynı API ile native istemciye bağlandı. Live Timeline (React), Focus Studio, Gizlilik ayarları, Proje Ayrıntıları ve Atlas Focus satırları, salt okunur Asistan adaptörü eklendi. i18n tr ve en |
| Testler | `qa-timeline-focus.mjs` (yeni). qa-native, qa-ai ve qa-automation beklentileri güncellendi; qa-security canlı ekranlara taşındı |

## 3. Teslim edilenler
- **Activity Engine:**
  - Merkezî alım: kapalı tür, sabit kaynak/kanıt/güven, güvenli konu metni.
  - İdempotent: bellekte 512 kayıtlık pencere, ayrıca DB'de `UNIQUE dedup`.
  - Sınırlı kuyruk (256): dolunca kayıt düşer, çağıran engellenmez.
- **Zaman:**
  - Damgalar UTC, süreler monoton saatten.
  - 30 sn'yi aşan boşluk (uyku) gözlenmemiş sayılır; çalışma `suspend` nedeniyle duraklar.
  - Duvar saati sıçramaları süreleri değiştirmez.
  - Çökme ve çıkışta oturum `interrupted` olur; süre üretilmez.
  - Toplamlar aralık birleşimidir. DST günleri yerel takvimden 23/25 saat gelir.
- **Kapsama:**
  - Çalışma süresi satırları 60 sn'lik nabızla tutulur; sorgudan önce satır ana kadar uzatılır.
  - "Gözlenmedi" sıfır olarak gösterilmez: taralı bant, `notObserved` kovası ve ayın taralı hücresi.
- **Focus:**
  - Modlar: Pomodoro 25/5, Deep 50/10, Extended 90/15, Custom, Open.
  - Eylemler: başlat, duraklat, devam, bitir (cancelled), tamamla, uzat, mola, molayı atla. Plan bağlantılıdır.
  - Ön yüz eylemleri sıraya alınır: hızlı duraklat→devam eski durumla işlenmez (qa-native bu yarışı yakaladı ve düzeltildi).
- **Timeline:**
  - Gün, hafta ve ay görünümleri; tür filtreleri, proje filtresi, Türkçe katlamalı arama, ayrıntı paneli (kaynak, kanıt, güven).
  - Boş ve gözlenmedi durumları ayrı gösterilir; liste kesilirse uyarı verir.
- **İçgörüler:**
  - Focus, mola, blok sayıları, AI (ayrı), otomasyon (ayrı), çalışma alanı, proje açılışları ve S'nin çalıştığı süre.
  - Önceki dönemle karşılaştırma ve saatlere göre ısı haritası.
  - Puan veya tahmin yok.
- **Günlük planlama:** gün başına hedef ve en çok 24 plan. Plandan başlatılan blok tamamlanınca plan otomatik "bitti" olur.
- **Gizlilik:**
  - Uygulama gözlemi varsayılan kapalıdır. Açmak için önizleme ve tek kullanımlık jeton gerekir; kapatma tek adımdır ve gözlem hemen durur.
  - Saklama süresi 7–365 gün. Temizleme iki adımlıdır ve önizlemede tam sayılar gösterilir.
- **Entegrasyonlar:**
  - Home, Island ve Command aynı `core/focus.ts` API'sini kullanır ve artık native çalışır.
  - Proje Ayrıntıları: son 7 günün Focus süresi ve projeye bağlı başlatma.
  - Atlas canlı katmanı: bugünkü Focus → proje (belirtilmiş ilişki).
  - Automation: Focus tetikleyicileri ve adımları native.
  - Asistan: salt okunur özet; native uygulamada Focus başlatmaz.

## 4. Güvenlik ve gizlilik
- Hiçbir zaman toplanmaz: tuş vuruşu, fare geçmişi, ekran görüntüsü veya kaydı, pencere başlığı, belge içeriği, URL, pano, AI konuşma içeriği. `app_intervals` sütunları QA ile denetlenir.
- CSP ve capability genişletilmedi; yeni dış bağlantı ve telemetri yok. Yeni IPC komutlarının tümü risk etiketli ve Rust'ta doğrulanır; her biri için negatif test var.
- Yeni bağımlılık eklenmedi: yalnız `windows` crate'ine `Win32_UI_Input_KeyboardAndMouse` özelliği eklendi (`GetLastInputInfo`, yalnız boşta/değil). `cargo deny check`: advisories, bans, licenses ve sources ok.
- Gizlilik taraması (değişen ve yeni 64 dosya): sır, kişisel e-posta veya mutlak kullanıcı yolu yok. Ekran görüntüleri `tests/out/` altında ve git dışında; içlerinde yalnız sentetik test verisi var.

## 5. Doğrulama (son kod üzerinde)
| Kontrol | Sonuç |
|---|---|
| `cargo fmt --all -- --check` | ✅ |
| `cargo clippy --workspace --all-targets -D warnings` | ✅ |
| `cargo test --workspace` | ✅ 268 geçti, 0 başarısız, 4 ignored. s-activity 21 (+1 kapsama testi), s-desktop 40, s-persistence 22, s-automation 18 |
| `pnpm build` + `pnpm test:unit` | ✅ build, birim testleri 21/21 |
| `node scripts/check-version.mjs` | ✅ 0.6.0-alpha.1 tutarlı (sürüm artırılmadı) |
| **qa-timeline-focus** (yeni) | ✅ **85/85** |

Not: qa-timeline-focus'un ilk koşusunda 3 hata çıktı: şu anki çalışmanın kapsaması son nabızda kesiliyordu. Düzeltildi ve birim testi eklendi.

### Eski native paketler — kapsam matrisi
| Paket | Durum | Neden |
|---|---|---|
| qa-native | ÇALIŞTI ✅ 107/107 (+3 MANUAL) | IPC kabuğu, capability ve şema değişti; Focus artık native. Beklenti güncellendi: Focus oturumu `focus_sessions`'ta, UI durumunda değil. İlk koşuda 2 hata çıktı (eylem yarışı); düzeltildi |
| qa-automation | ÇALIŞTI ✅ 71/71 | Focus tetikleyicileri native sinyallere taşındı; kaldırılan komutun reddi ayrıca test edildi |
| qa-projects | ÇALIŞTI ✅ 65/65 | `projects_open` olay olarak alınıyor |
| qa-knowledge | ÇALIŞTI ✅ 92/92 | Dizin bitişi olay olarak alınıyor |
| qa-security | ÇALIŞTI ✅ 33/33 | Native Timeline canlı ekrana geçti. Ayrıca Phase 09'dan kalma eski beklentiler vardı (native Otomasyon Studio'su artık prototip deposunu göstermiyor; paket Phase 09'da atlanmıştı). Düşmanca veri artık motorun kendi IPC'si üzerinden girer: ad ve parametre düz metin olarak görünür, güvensiz düğüm ve kenar kimlikleri motor tarafından reddedilir, Focus planı başlığı düz metin olarak görünür. Assertion zayıflatılmadı |
| qa-ai | ATLANDI | Yalnız şema sürümü beklentisi tek satırda güncellendi (politika gereği yeniden koşulmaz); s-ai değişmedi |
| qa-workspaces, qa-storage, qa-system | ATLANDI | Bu bileşenlerin kodu değişmedi; tabloları yalnız okunuyor (s-activity birim fikstürleri kapsıyor) |
| visual, perf-* | ATLANDI | Native Timeline ve Focus kasıtlı olarak değişti; görsel onay MANUAL (TF-05, TF-06). Performans S süreç ağacında ölçüldü (§6) |

## 6. Performans (yalnız S süreç ağacı)
- Focus ekranı açık ve blok çalışırken: RAM yaklaşık 169–171 MB, CPU %0,01–0,07 (16 mantıksal işlemci, 10 sn).
- Studio açık ve 3 etkin akışla (qa-automation): RAM 167,5 MB, boştayken CPU %0,01.
- Ticker blok sayarken 1 sn, diğer durumlarda 5 sn aralıkla çalışır. Ön yüz görüntüyü yalnız görünür ve sayarken saniyede bir günceller.
- Başlangıçta tarama yok. Live Timeline ve Focus Studio lazy yüklenir.

## 7. Graphify
- Yalnız `graphify update .` (AST) iki kez çalıştırıldı. Semantik çıkarım çalıştırılmadı; token maliyeti 0.

## 8. Açık maddeler
TF-01…TF-08 (`docs/QA_OPEN_ITEMS.md`):
- Gerçek uyku/uyanma ve gerçek DST geçişi: MANUAL.
- Gerçek masaüstünde uygulama gözlemi: MANUAL. QA sırasında sentetik kaynak 3,5 sn'de satır yazmadı (INFO).
- Uzun süreli kullanım: NOT_RUN.
- Focus ve Timeline görsel onayı: MANUAL.
- Island ve Asistan: KISMİ.

## 9. Kapanış planı (kullanıcı onayından sonra)
1. Kullanıcı ACCEPTED derse:
   - ADR-0020 "Kabul edildi" yapılır; CLAUDE.md'de Phase 10 kapandı olarak işaretlenir.
   - Kapanış commit'i atılır, main'e entegre edilir ve `git push origin main` ile gönderilir.
   - CI ve CodeQL sonucu doğrulanır.
2. `v0.7.0-alpha.1` yalnız ayrıca istenirse yayınlanır.

## 10. Kapanış (2026-12-04)
- **Pozitif gözlem testi eklendi** (kapalıyken yazmaması tek başına yeterli değildi):
  - Birim: `app_observer_records_when_enabled_and_stops_on_revoke` — onay → gerçek gözlemci iş parçacığı (sentetik kaynak) → `test` uygulamasına ait ≥4 sn'lik tek aralık; geri almadan sonra 5,5 sn boyunca yeni satır yok.
  - Native: qa-timeline-focus'ta "observer ON records an interval" ve "recorded app time reaches the summary" (`appMs` 5009, `topApps=[test]`).
  - Bulunan yarış düzeltildi: geri alma yalnız bayrak kuruyordu; iş parçacığı son aralığı geri alma döndükten sonra yazabiliyordu. `Observer::stop` artık iş parçacığını bekler (≤250 ms).
- Son kod üzerinde: `cargo test -p s-activity` 22/22, **qa-timeline-focus 87/87** (release build).
- Sürüm `0.7.0-alpha.1`; README (en/tr), CHANGELOG güncellendi. Commit, CI, CodeQL ve yayın sonuçları: `PHASE_11_REPORT.md` §1.
