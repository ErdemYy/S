# Phase 12 — Unified System Atlas & Spatial Experiences — Rapor

- **Tarih:** 2026-12-05
- **Dal:** `feature/phase-12-atlas` → `main`
- **Durum:** ACCEPTED / CLOSED (kullanıcı onayı, 2026-12-05)
- **ADR:** 0022 (kabul edildi)

## 1. Phase 11 kapanışı (tamamlandı)
- `943d470` main'e push edildi. CI ve CodeQL yeşil.
- `v0.8.0-alpha.1` yalnız kaynak olarak yayımlandı. Mevcut etiketler korunuyor.

## 2. Kapsam ve etkilenen bileşenler
| Bileşen | Değişiklik |
|---|---|
| `crates/s-atlas` (yeni, katman 5) | Saf grafik çekirdeği: kimlik, tekilleştirme, kanıt/güven/dayanak, bayatlık, sınırlı sorgu. Bağımlılık: yalnız `serde`, `specta`. Yeni üçüncü taraf crate yok. |
| `s-system`, `s-projects` | Yalnız salt okunur erişimciler: `cached_frames()`, `runtime_all()`. Motor davranışı değişmedi. |
| IPC kabuğu | `atlas_cmd.rs` (`ShellAtlasSource` + 2 komut), `AppState.atlas`, izinler. Knowledge kaynağı / proje kökü kaldırılınca Atlas önbelleği geçersiz kılınır. Settings → About kaynakları: hepsi `native` (`fixture` kaldırıldı). |
| Ön yüz | Atlas ekranı, Proje Görev Atlası, Workspaces odaları (`roomObjects.tsx`), Home, AI Office, Hardware Lab, Assistant derin bağlantısı, Storage/Timeline/Automations bağlantıları, brandline sınıflandırması. Ortak: `components/forceLayout.ts`, `three/runtime.ts` (kamera sınırı). |
| Şema / CSP / capability | Şema değişmedi. CSP gevşetilmedi. Yalnız 2 yeni `allow-*` izni. |

## 3. Teslim edilenler

### 3.1 Birleşik Sistem Atlası
- **Kaynaklar** (yalnız mevcut engine okuyucuları):
  - System Engine önbelleği: donanım, birimler, ağ adaptörleri, port sahibi süreçler, servis süreçleri, Docker portları, WSL.
  - Projects: kayıt ve runtime kanıtı.
  - Workspaces: kayıtlar ve doğrulanmış pencereler.
  - Storage: taramalar.
  - AI: hook oturumları ve departmanlar.
  - Knowledge: izinli belgeler ve Markdown referansları.
  - Automation: akış, tetikleyici, eylem ve çalıştırma.
  - Focus: son 7 gün.
  - Assistant: yalnız sağlayıcı adı ve bekleyen onay sayısı.
- **İlişki dayanakları:**
  - Her kenar `evidence` (kayıtlı / gözlenen / çıkarım) ve `confidence` (kesin / olası / bilinmiyor) taşır.
  - Her kenarın bir `basis` dayanağı vardır (ör. "Çalışma alanı kaydı", "Markdown bağlantısı", "Port sahibi PID").
  - Dayanağı olmayan ilişki çizilmez. Projects motorunun "olası" kanıtı kesikli çizgiyle gösterilir.
- **Katman durumları:** canlı / boş / örneklenmedi / erişilemez. 0 uydurulmaz.
- **Ekran:**
  - Katman çipleri (sayı ve durum), arama (TR katlama), pasifleri gizleme, harita/liste.
  - Yakınlaştırma, kaydırma, sıfırlama ve seçilene odaklanma.
  - Komşuluk (1–3 adım) ve komşu vurgusu.
  - İlişki ve kanıt paneli, son güncelleme.
  - Düğümden gerçek S ekranına gitme. Klavye: oklar, Enter, F, Esc, + − 0.
- **Sınır:**
  - Yanıt 20–600 düğüm (varsayılan 400). Fazlası türe göre sayılı grup düğümüne katlanır; gruplar sınıra dahildir.
  - Etiketler en fazla 150 düğümde çizilir. Animasyon döngüsü yok.

### 3.2 Proje Görev Atlası
- Proje Ayrıntıları'nda, projenin doğrulanmış bağları türe göre gösterilir: çalışma alanı, süreç, port, AI oturumu, belge, birim, otomasyon, Focus.
- Her öğe kendi modül ekranına gider. "Olası" bağlar işaretlenir. "Atlas'ta aç" ile `#/atlas/project/<id>` açılır.

### 3.3 Mekânsal Workspaces
- Altı oda tek paylaşımlı runtime + kit ile gerçek three.js sahnesidir. Yeni model, doku veya indirme yok.
- Lazy yüklenir, render yalnız değişimde olur. Gizliyken ve boştayken 0 kare çizilir. Oda değişiminde ve ekrandan çıkışta tüm kaynaklar serbest bırakılır.
- Nesneler ve bağlı oldukları yetenekler:
  - **Game Development:** motor, editör, modelleme, proje klasörü, etkinleştirme.
  - **Study:** kitaplık (Knowledge), notlar, günlük plan, Focus.
  - **Creative:** tasarım araçları, ilişkiler (Atlas), referans belgeleri, yerleşim.
  - **Gaming:** kayıtlı uygulamalar, çalışma alanı, salt okunur CPU/RAM/GPU. Hız aşırtma, otomatik optimizasyon veya süreç sonlandırma yok.
  - **Personal:** uygulamalar, notlar, Focus, çalışma alanı.
- Gerçek işlevi olmayan nesneler "dekor" etiketlidir.
- Onay sınırları:
  - Seçim hiçbir şey başlatmaz.
  - Çalışma alanı yalnız mevcut plan → onay → etkinleştirme akışıyla başlar.
  - AI CLI açmak onay ister.
- 2D liste aynı nesne tablosunu kullanır.

### 3.4 Hardware Lab ve AI Office
- **Hardware Lab:** CPU, bellek, disk ve genel bakış → "Atlas'ta aç". Mevcut dürüst gösterim korundu: şematik etiketi, fan/PSU değeri yok. System engine yeniden yazılmadı.
- **AI Office:** yanıt bekleyen oturum sayısı gösteriliyor (yalnız gerçek `waitingForUser` hook durumu). Oturum → Atlas bağlantısı eklendi. Sahte animasyon yok; QA `animating === false` doğruladı.
- **Bellek (Phase 07, AI-12 "234 MB"):** hedefli ölçüm, S süreç ağacının özel çalışma kümesi.

  | Ölçüm | MB |
  |---|---|
  | Home (önce) | 297 |
  | AI Office 3D | 212 |
  | AI Office 2D | 211 |
  | Home (sonra) | 203 |

  - 3D sahnenin payı ≈ 0–1 MB.
  - 234 MB rakamı WebView2 ağacının taban maliyeti ve GC gecikmesidir; ofis sahnesinden kaynaklanmıyor.
  - Güvenli bir optimizasyon gerekmedi, kod değiştirilmedi.

### 3.5 Yaşayan Ana Sayfa ve Asistan bağlantıları
- **Ana sayfa (native):**
  - Son proje (yoksa "Projelerini ekle").
  - Bugünkü Focus planı.
  - Etkin çalışma alanı, Storage, AI, Knowledge ve Automations durumu.
  - Sistem satırı ve "Asistana sor".
  - Demo metni ve demo proje kaldırıldı.
- **Asistan bağlantıları:** Storage, Automations ve Timeline'dan `#/assistant/about/<tür>` açılır. Yalnız ilgili bağlam türü seçilir ve soru ön-doldurulur. Otomatik gönderim yok; QA konuşma sayısının değişmediğini doğruladı.

### 3.6 Demo etiketleri ve gerçeklik denetimi
| Ekran (masaüstü) | Sınıf | Not |
|---|---|---|
| Home, Projects, Project Details, Workspaces (6 oda), System/Hardware Lab, Storage, AI Center/Office, Knowledge, Atlas, Automations, Timeline, Focus, Assistant, Settings | Live | Brandline `data-data="live"`, "Demo verisi" çipi gizli (13 rota QA'da). Erişilemeyen değerler kendi ekranında Unavailable / NotSampled. |
| Tarayıcı prototipi (`pnpm dev`, IPC yok) | Demo | "MOCK DATA" / "Demo verisi" çipi yalnız orada (ADR-0007). |

- Settings → About: 11 veri kaynağının 11'i `native`. Eski "7 kaynak demo" etiketi yanlıştı ve kaldırıldı.
- Settings → Sağlayıcılar: statik liste yerine gerçek AI Center ve Asistan durumuna yönlendirme.
- Sessiz demo geri dönüşü yok: native modda veri gelmezse boş veya hata durumu gösterilir.

## 4. Güvenlik (doğrulandı)
- **Girdi doğrulama:** Rust'ta `deny_unknown_fields`.
  - Reddedilen girdiler: sınır dışı limit / derinlik, yol biçimli odak, kontrol karakterli veya 80 karakterden uzun arama, `../` proje kimliği, bilinmeyen katman, bilinmeyen alan (`sql`), yol / işaretleme / 200 karakter düğüm kimliği.
  - Bilinmeyen geçerli kimlik `notFound` döner. QA'da 13 negatif.
- **Gizlilik:** QA grafikte şunların olmadığını doğruladı:
  - fikstür mutlak yolu ve `C:\Users\` yolları;
  - belge gövde işaretleri;
  - Asistan düğümünde sohbet içeriği.
- **İzin geri alma:**
  - Knowledge kaynağı kaldırılınca belgeler beklemeden kaybolur ve `notFound` döner.
  - Silinen çalışma alanı düğüm ve ilişkileriyle gider.
  - Biten Focus oturumu `idle` olur.
- **Kaçış:** React metni ve `safeHref`. Sahte `#/atlas/node/..%2F..` rotası istek üretmez.
- **3D eylem sınırı:** altı odada tüm nesneler seçildi; çalışma alanı durumu değişmedi. Gaming göstergeleri salt okunur (ayar denetimi yok).
- **Genişletilmeyenler:** CSP, genel fs/shell/SQL/HTTP izni, yönetici yetkisi.

## 5. Doğrulama (son kod üzerinde)
| Kontrol | Sonuç |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo test --workspace` | PASS (35 test ikilisi, 306 test; s-atlas 12/12; bağlamalar yeniden üretildi) |
| `pnpm build` (tsc + vite) | PASS |
| `pnpm test:unit` | 30/30 PASS |
| `node scripts/check-version.mjs` | PASS (0.8.0-alpha.1 tutarlı) |
| **qa-atlas-spatial** (yeni, release S.exe) | **96/96 PASS** |
| qa-workspaces | 68/68 PASS (ilk koşu 67/68: boşta CPU %3,79 → düzeltildi, %0,04) |
| qa-native | 107/107 PASS + 3 MANUAL |
| Kullanıcı verisi | Her native pakette `s.db*` SHA-256 değişmedi |

- Rust ve `cargo test` son Rust kodu üzerinde koşuldu.
- `three/runtime.ts` ve `forceLayout.ts` sonradan değişti; bunlardan sonra tsc, birim testleri, release derlemesi, qa-atlas-spatial ve qa-workspaces son kodla yeniden koşuldu.
- qa-native bu iki ön yüz düzeltmesinden önce koştu. İkisi de qa-native kapsamında değil (3D sahne ve Atlas yerleşimi).

### Kapsam matrisi (eski paketler)
| Paket | Durum | Neden |
|---|---|---|
| qa-native | Çalıştı | Home, brandline ve Settings → About kaynak beklentisi değişti. |
| qa-workspaces | Çalıştı | Workspaces ekranı ve oda sahneleri değişti. |
| qa-system | Atlandı | System engine'e yalnız salt okunur `cached_frames()` eklendi. Hardware Lab'e tek bağlantı eklendi. Paylaşımlı runtime kamera düzeltmesi görüntüyü değiştirmez (OrbitControls zaten aynı uzaklığa kenetliyordu). |
| qa-projects | Atlandı | `runtime_all()` salt okunur erişimci. `projects_remove_root`'a yalnız önbellek geçersiz kılma eklendi. Görev Atlası qa-atlas-spatial'da. |
| qa-knowledge | Atlandı | Graph.tsx yerleşimi paylaşımlı modüle taşındı. `fit`/`fixed` varsayılanları eski davranışı korur; birim testi bunu kapsıyor. `knowledge_remove_source`'a yalnız geçersiz kılma eklendi; Atlas üzerinden test edildi. |
| qa-ai | Atlandı | AI Office'e salt görüntü eklendi. Bellek ölçümü qa-atlas-spatial'da. Hook / köprü değişmedi. |
| qa-assistant | Atlandı | Yalnız derin bağlantı ön-doldurma. Gönderim yolu değişmedi; "gönderim yok" qa-atlas-spatial'da. |
| qa-storage, qa-automation, qa-timeline-focus | Atlandı | Ekranlara yalnız "Asistana sor" bağlantısı eklendi; motorlar değişmedi. |
| qa-security | Atlandı | Ortak güvenlik altyapısı değişmedi. Yeni komutların negatifleri qa-atlas-spatial ve Rust testlerinde. |

## 6. Performans (yalnız yeni şeyler; S süreç ağacı)
| Ölçüm | Değer |
|---|---|
| Atlas hazırlık (bu makinenin gerçek grafiği, 112–119 düğüm) | build 11–19 ms · query 0,2–0,4 ms · layout 44–103 ms |
| Büyük sentetik grafik (15 201 düğüm, release) | build 41 ms · genel sorgu 41 ms · odak sorgu 13 ms; yanıt ≤ 400 düğüm |
| Seçim → ayrıntı | 19–46 ms |
| Oda geçişi (hash → ilk kare, 12 geçiş) | medyan 380–625 ms · en fazla 2,0–2,3 s (ilk lazy yükleme) |
| Boştayken | 6 odanın hepsi 0 kare. Workspaces CPU %0,04, Development 3D %0,11. |
| Gizliyken | Ekrandan çıkınca renderer yok (`__s3d` kaldırıldı). 2D'ye geçişte sahne yok edildi. |
| 12 oda geçişi sonrası bellek | 170 → ~300 MB, ardından ~200 MB'a iniyor (GC). Büyüme eşik (150 MB) altında (ATL-07). |
| AI Office 3D payı | ≈ 0–1 MB (§3.4) |

## 7. Graphify
- `graphify update .` çalıştı (yalnız AST, LLM yok). Token maliyeti **0**.
- `graphify cycles`: 20 crate içi modül döngüsü (Phase 11 ile aynı). Hiçbiri `s-atlas` içinde değil, hiçbiri crate arası değil.
- Semantik analiz çalıştırılmadı. Kullanıcı verisi Graphify kapsamında değil.

## 8. Ekran görüntüleri (yalnız yeni/değişen ekranlar)
`apps/desktop/tests/out/phase12/` (gitignore'lu; makine adları ve yerel yollar içerebilir, commit edilmez):
- `atlas-map.png`: harita, PC seçili, komşu vurgusu, ilişki paneli.
- `atlas-list.png`: 2D liste.
- `project-mission-atlas.png`: Görev Atlası.
- `room-<oda>.png` (6): oda sahneleri ve nesne denetçisi.
- `home-living.png`: Yaşayan Ana Sayfa.

Hepsi koyu tema, TR, 1440×900.

## 9. Açık maddeler
- **ATL-01** (görsel: açık tema / EN / dar pencere) ve **ATL-02** (gerçek fare): MANUAL.
- **ATL-03…06:** kapsam sınırları (pencere doğrulaması, Docker, Knowledge 600, GPU bağlantısı).
- **ATL-07:** oda geçişi bellek eğrisi (ölçüldü).
- **ATL-08:** gerçek kullanıcı verisiyle Atlas, MANUAL.

Ayrıntı: `docs/QA_OPEN_ITEMS.md`.

## 10. Git durumu
- Dal `feature/phase-12-atlas`; tüm değişiklikler commit'siz.
- Push yok, etiket yok. Mevcut sürüm etiketleri korunuyor.
- Yeni üçüncü taraf bağımlılık yok (`Cargo.lock` yalnız yeni workspace üyesi `s-atlas`). Bu yüzden `cargo deny` / `pnpm audit` / notices yeniden üretimi gerekmedi; commit öncesi kontrol listesinde yine çalıştırılabilir.

## 11. Kapanış planı (kullanıcı ACCEPTED derse)
1. Commit öncesi gizlilik taraması (staged).
2. Mantıksal commit'ler, ardından `S: Phase 12 Unified System Atlas & Spatial Experiences — accepted and closed`.
3. CLAUDE.md, ADR-0022 → "Kabul edildi".
4. Sürüm yok: `v0.9.0-beta.1` yalnız Phase 12 + 13 birlikte kabul edilince.
5. Phase 13'e kullanıcı onayı olmadan başlanmaz.

**S — PHASE 12 SYSTEM ATLAS & SPATIAL EXPERIENCES READY FOR REVIEW**
