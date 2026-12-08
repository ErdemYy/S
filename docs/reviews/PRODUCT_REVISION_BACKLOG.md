# Ürün Revizyon Birikim Listesi (Phase 19 → Phase 20)

Kaynak: `docs/QA_OPEN_ITEMS.md`. Bu dosya Phase 19 sonunda otomatik olarak birleştirildi. Önceki fazların bütün açık, manuel, ölçülmemiş ve bilinçli sınırlama maddeleri burada toplanır: REM, PI, VOI, ORC, WC, ISL, AS, ATL, KN, AI, STO, PRJ, WS, AU, TF, A11Y, PERF, SEC, UX ve VIS.

**Hiçbir madde kanıtsız kapatılmadı.** Phase 19'da kapanan maddeler ayrı tabloda kanıtıyla listelenir.

**"Hedef"** sütunu, maddenin Phase 20'nin hangi alt fazında ele alınmasının önerildiğini gösterir (bkz. `docs/ROADMAP.md`):

- 20B: görsel ve erişilebilirlik
- 20C: işlevsel
- 20D: performans
- 20E: güvenlik
- 20F: kullanıcı kabulü ve manuel maddeler

## 1. Phase 19'da kapanan maddeler

| # | Madde | Kanıt |
|---|---|---|
| PI-02 | Island kişisel katmanı | `unified_island_personal` + Island "Kişisel" sekmesi; qa-unified "Island personal layer"; unit/unified (yalnız sayılar, kompakt kapsül temiz) |
| PI-04 | Atlas kişisel katmanı | `atlas_cmd::personal` + `Layer::Personal`; rs `personal_layer_is_separate_hideable_and_keeps_no_dangling_evidence`; qa-unified (canlı, gizlenebilir, kapatılınca anında düşer) |
| PI-05 | `MemoryPatch` projeyi temizleyemiyordu | `present_or_null`; rs `memory_patch_null_project_clears_it_absent_keeps_it` |
| PI-09 | Projects devam kartı, komut paleti girişleri, G-kısayolu | `ProjectResume.tsx`; `centerCmds()`; `G M`; qa-unified "screens" + unit/unified |

Not: Bu dört madde, qa-unified son release derlemesinde geçtiği için kapatıldı (bkz. `docs/reports/PHASE_19_REPORT.md`). O paket başarısız olsaydı bu tablo boş kalırdı.

## 2. Açık maddeler

| # | Faz | Madde | Alan | Durum | Hedef |
|---|---|---|---|---|---|
| A11Y-01 | Phase 00–01B | Ekran okuyucu testi (NVDA ve Windows Narrator) | Home, Projects, Project Details, Workspaces, Dock, Command, Island | NOT_RUN | 20B |
| A11Y-02 | Phase 00–01B | Renk körlüğü simülasyonu (protanopi, döteranopi, tritanopi, akromatopsi) | Signal Orange ile ifade edilen seçim, durum noktaları, 3D seçim halkası ve faz çizgisi | NOT_RUN | 20B |
| A11Y-03 | Phase 00–01B | Windows Yüksek Karşıtlık / Forced Colors | Bütün ekranlar | NOT_RUN | 20B |
| A11Y-04 | Phase 00–01B | 3D sahnenin sözel alternatifi | Workspaces / Development | KISMİ | 20B |
| A11Y-05 | Phase 00–01B | %200 tarayıcı yakınlaştırması ve 1100 px altı genişlik | Bütün ekranlar | NOT_RUN | 20B |
| PERF-01 | Phase 00–01B | Gerçek GPU'da kare süresi ve bellek ölçümü | Development 3D sahnesi | NOT_RUN | 20D |
| PERF-02 | Phase 00–01B | Gerçek sekme arka plana alındığında render'ın durması | Development 3D sahnesi | KISMİ | 20D |
| A11Y-06 | Phase 01B.2 — Intelligence Experience | Ekran okuyucuyla grafik ve 3D alternatifleri | Knowledge, Atlas, System donanım, AI ofis | NOT_RUN | 20B |
| A11Y-07 | Phase 01B.2 — Intelligence Experience | Renk körlüğü: depolama kategorileri ve AI görev durumları | Storage, AI Center | KISMİ | 20B |
| PERF-03 | Phase 01B.2 — Intelligence Experience | Gerçek GPU: donanım ve ofis sahneleri | System, AI Center | NOT_RUN | 20D |
| PERF-04 | Phase 01B.2 — Intelligence Experience | Ofis çizim çağrısı sayısı | AI Center | AÇIK RİSK | 20D |
| PERF-05 | Phase 01B.2 — Intelligence Experience | 3D ekrandan çıkış gecikmesi | AI Center ofis → diğer ekranlar | AÇIK İNCELEME | 20D |
| UX-01 | Phase 01B.2 — Intelligence Experience | Pano erişimi | Prompt kütüphanesi, Devir | KISMİ | 20B |
| UX-02 | Phase 01B.2 — Intelligence Experience | Atlas yoğun sektör etiketleri | System Atlas | KISMİ | 20B |
| A11Y-08 | Phase 01B.3 — Productivity Experience | Ekran okuyucuyla otomasyon tuvali ve zaman çizelgesi | Automations, Timeline | NOT_RUN | 20B |
| A11Y-09 | Phase 01B.3 — Productivity Experience | Timeline tür ayrımı renk körlüğünde | Timeline | KISMİ | 20B |
| PERF-06 | Phase 01B.3 — Productivity Experience | Focus zamanlayıcısının gerçek pencere küçültmede doğruluğu | Focus, Island | KISMİ | 20D |
| PERF-07 | Phase 01B.3 — Productivity Experience | Otomasyon tuvali büyük akışlarda | Automations | AÇIK RİSK | 20D |
| PERF-08 | Phase 01B.3 — Productivity Experience | Settings › Performans tercihlerinin gerçek GPU etkisi | System, AI Center 3D | NOT_RUN | 20D |
| UX-03 | Phase 01B.3 — Productivity Experience | Asistanın kapsamı | Assistant | BİLİNÇLİ SINIR | 20B |
| UX-04 | Phase 01B.3 — Productivity Experience | Native tercihler | Settings | BİLİNÇLİ SINIR | 20B |
| SEC-03 | Phase 03S — Security Hardening & CodeQL Triage | `unsafe` blokların tam denetimi | `crates/s-system/src/win/*` (≈ 100 blok) | AÇIK | 20E |
| SEC-04 | Phase 03S — Security Hardening & CodeQL Triage | Gitleaks / kural tabanlı sır taraması | Tüm geçmiş | BLOCKED | 20E |
| SEC-05 | Phase 03S — Security Hardening & CodeQL Triage | `freezePrototype` | Tauri yapılandırması | AÇIK (öneri) | 20E |
| SEC-06 | Phase 03S — Security Hardening & CodeQL Triage | `window.__sqa` / `__s3d` tanı kancaları üretimde | Ön yüz | AÇIK (önceki istisna) | 20E |
| PRJ-01 | Phase 04 — Projects Engine | Gerçek araç başlatma (Explorer, terminal, VS Code, Visual Studio, Unity, JetBrains, Claude/Codex CLI) | Project Details araç satırı, S Command | MANUAL | 20F |
| PRJ-02 | Phase 04 — Projects Engine | Native klasör seçici | Projeler › Proje/Klasör ekle | MANUAL | 20F |
| PRJ-03 | Phase 04 — Projects Engine | Büyük gerçek kök performansı | Keşif | KISMİ | 20C |
| PRJ-06 | Phase 04 — Projects Engine | Süreç çalışma klasörü | Çalışma korelasyonu | BİLİNÇLİ SINIR | 20C |
| PRJ-07 | Phase 04 — Projects Engine | Storage ve AI Center proje adaptörü | Storage, AI Center | SINIR HAZIR | 20C |
| WS-01 | Phase 05 — Workspaces Engine | Gerçek çok monitör / karışık DPI / monitör çıkarma-takma | Yerleştirme, düzen kaydı, yedek monitör | MANUAL | 20F |
| WS-02 | Phase 05 — Workspaces Engine | Gerçek uygulamaların başlatılıp yerleştirilmesi (VS Code, Chrome/Edge, Unity Hub, Discord, Steam…) | Etkinleştirme | MANUAL | 20F |
| WS-03 | Phase 05 — Workspaces Engine | Native .exe seçici | Düzenleyici › Program seç | MANUAL | 20F |
| WS-04 | Phase 05 — Workspaces Engine | Konsol araçları (Terminal, Claude/Codex CLI) düzeni | Etkinleştirme | BİLİNÇLİ SINIR | 20C |
| WS-05 | Phase 05 — Workspaces Engine | Büyütülmüş düzen kaydı geri yükleme odak davranışı | Düzen kaydı | BİLİNEN SINIR | 20C |
| WS-06 | Phase 05 — Workspaces Engine | Yükseltilmiş (yönetici) pencereler | Yerleştirme | BİLİNÇLİ SINIR | 20C |
| STO-01 | Phase 06 — Storage Intelligence | Gerçek Geri Dönüşüm Kutusu'na taşıma | Temizlik yürütme | BİLİNÇLİ SINIR | 20C |
| STO-02 | Phase 06 — Storage Intelligence | Tam sürücü taraması (C:, yüz binlerce klasör) | Tarama süresi, bellek sınırı, "taranmamış alan" | MANUAL | 20F |
| STO-03 | Phase 06 — Storage Intelligence | OneDrive/bulut yer tutucuları, sıkıştırılmış/seyrek dosyalar | Bulut sayımı, diskte boyut | MANUAL | 20F |
| STO-04 | Phase 06 — Storage Intelligence | Explorer'da göster | Gezgin açılır, dosya seçili | MANUAL | 20F |
| STO-05 | Phase 06 — Storage Intelligence | Açık tema + EN dil görsel kontrolü | Depolama ekranı | MANUAL | 20F |
| STO-06 | Phase 06 — Storage Intelligence | Çok büyük klasörlerde düğüm sınırı (`collapsed`) | Ağaç derinliği | KISMİ | 20C |
| STO-07 | Phase 06 — Storage Intelligence | `app_get_capabilities` sağlayıcı modları | project/workspace/storage hâlâ "fixture" | BİLİNEN | 20C |
| STO-08 | Phase 06 — Storage Intelligence | Tarama sırasında tepe RAM | Büyük kök | NOT_MEASURED | 20D |
| STO-09 | Phase 06 — Storage Intelligence | Graphify `fsx.rs → fsx.rs` döngü kaydı | Graphify | BİLİNEN (yanlış pozitif) | 20C |
| AI-01 | Phase 07 — AI Center & Intelligence Office | Gerçek Claude Code oturumunda hook'lar | Kurulum → gerçek olaylar → ofis durumu | MANUAL | 20F |
| AI-02 | Phase 07 — AI Center & Intelligence Office | Codex hook'ları (Store uygulaması, `/hooks` güveni) | Codex | MANUAL / DOĞRULANMADI | 20F |
| AI-03 | Phase 07 — AI Center & Intelligence Office | Antigravity süreç tespiti | Süreç atfı | MANUAL | 20F |
| AI-04 | Phase 07 — AI Center & Intelligence Office | Aynı anda birden çok gerçek oturum ve departman yerleşimi | Ofis | MANUAL | 20F |
| AI-05 | Phase 07 — AI Center & Intelligence Office | Ollama gerçek sunucu | Loopback okuma | NOT_RUN | 20C |
| AI-06 | Phase 07 — AI Center & Intelligence Office | Gemini CLI | Entegrasyon | BİLİNÇLİ SINIR | 20C |
| AI-07 | Phase 07 — AI Center & Intelligence Office | Kullanım/kota verisi | Sağlayıcılar | BİLİNÇLİ SINIR | 20C |
| AI-08 | Phase 07 — AI Center & Intelligence Office | Açık tema + EN dil görsel kontrolü | AI Center | MANUAL | 20F |
| AI-09 | Phase 07 — AI Center & Intelligence Office | S Island | Gerçek ada | BİLİNÇLİ SINIR | 20C |
| AI-10 | Phase 07 — AI Center & Intelligence Office | Graphify `s-ai` `engine.rs ↔ lib.rs` döngü kayıtları (7) | Graphify | BİLİNEN (yanlış pozitif) | 20C |
| AI-11 | Phase 07 — AI Center & Intelligence Office | AI Center bellek kullanımı | Performans | OPTİMİZASYON ADAYI | 20D |
| AI-12 | Phase 07 — AI Center & Intelligence Office | Kanal kimliği: aynı kullanıcı kötü amaçlı kodu | Köprü | BİLİNÇLİ SINIR | 20C |
| KN-01 | Phase 08 — Knowledge Engine & Local Knowledge Graph | Gerçek Word/PowerPoint/Excel ve çeşitli PDF üreticileriyle oluşturulmuş belgeler | Ayrıştırıcı | MANUAL | 20F |
| KN-02 | Phase 08 — Knowledge Engine & Local Knowledge Graph | Taranmış (görüntü) PDF | OCR | BİLİNÇLİ SINIR | 20C |
| KN-03 | Phase 08 — Knowledge Engine & Local Knowledge Graph | `.doc/.xls/.ppt` (eski ikili Office), RTF, ODT, HTML, EPUB | Biçimler | BİLİNÇLİ SINIR | 20C |
| KN-04 | Phase 08 — Knowledge Engine & Local Knowledge Graph | Büyük gerçek kökler (≥ 20 000 belge, çok sayıda PDF/Office) | Performans | NOT_MEASURED | 20D |
| KN-05 | Phase 08 — Knowledge Engine & Local Knowledge Graph | Gerçek OneDrive "Files On-Demand" yer tutucuları | Bulut | MANUAL | 20F |
| KN-06 | Phase 08 — Knowledge Engine & Local Knowledge Graph | Fiziksel güvenli silme | Silme | BİLİNÇLİ SINIR | 20C |
| KN-07 | Phase 08 — Knowledge Engine & Local Knowledge Graph | İmzasız derlemede yardımcının aynı kullanıcı tarafından değiştirilmesi | Ayrıştırıcı | BİLİNÇLİ SINIR | 20C |
| KN-08 | Phase 08 — Knowledge Engine & Local Knowledge Graph | Açık tema + EN dil görsel kontrolü; dar pencere | Knowledge ekranı | MANUAL | 20F |
| KN-09 | Phase 08 — Knowledge Engine & Local Knowledge Graph | Graphify `s-knowledge` `engine.rs ↔ lib.rs` döngü kayıtları (7) | Graphify | BİLİNEN (yanlış pozitif) | 20C |
| KN-10 | Phase 08 — Knowledge Engine & Local Knowledge Graph | İndeksleme verimi | Performans | OPTİMİZASYON ADAYI | 20D |
| KN-11 | Phase 08 — Knowledge Engine & Local Knowledge Graph | İndeks dosyası şifrelenmez | Depolama | BİLİNÇLİ SINIR | 20C |
| KN-12 | Phase 08 — Knowledge Engine & Local Knowledge Graph | `app_get_capabilities` bilgi sağlayıcısı hâlâ "fixture" | Yetenekler | BİLİNEN | 20C |
| KN-13 | Phase 08 — Knowledge Engine & Local Knowledge Graph | Asistan (Phase 11) geri getirme kullanımı | Gizlilik | GELECEK | 20C |
| AU-01 | Phase 09 — Automation Engine & Visual Workflow Studio | Gerçek Claude Code/Codex hook olayıyla AI tetikleyicisi | Tetikleyici | MANUAL | 20F |
| AU-02 | Phase 09 — Automation Engine & Visual Workflow Studio | Gerçek başlatma (Explorer, IDE, kayıtlı uygulama, belge, çalışma alanı uygulama) | Eylem | MANUAL | 20F |
| AU-04 | Phase 09 — Automation Engine & Visual Workflow Studio | Sistem eşiği tetikleyicileri (CPU/bellek/disk/uyarı) gerçek yükle | Tetikleyici | MANUAL | 20F |
| AU-06 | Phase 09 — Automation Engine & Visual Workflow Studio | Assistant uyarlayıcısı | Entegrasyon | AÇIK | 20C |
| AU-07 | Phase 09 — Automation Engine & Visual Workflow Studio | Timeline kalıcı geçmişi | Entegrasyon | KISMİ | 20C |
| AU-08 | Phase 09 — Automation Engine & Visual Workflow Studio | Görsel QA (iki tema × iki dil, dar pencere) | Ön yüz | MANUAL | 20F |
| TF-03 | Phase 10 — Timeline & Focus Intelligence | İsteğe bağlı uygulama gözlemi gerçek masaüstünde (`Desktop` kaynağı) | Gizlilik | MANUAL | 20F |
| TF-04 | Phase 10 — Timeline & Focus Intelligence | Çok günlük / aylarca gerçek kullanım (budama, 20k satır sınırları) | Saklama | NOT_RUN | 20C |
| TF-05 | Phase 10 — Timeline & Focus Intelligence | Focus ekranı tasarım değişiklikleri (90/15, Tamamla, +dk, Focus Studio bölümü, proje/çalışma alanı seçimi) | Görsel QA | MANUAL | 20F |
| TF-06 | Phase 10 — Timeline & Focus Intelligence | Live Timeline görsel QA (iki tema × iki dil) | Görsel QA | MANUAL | 20F |
| TF-07 | Phase 10 — Timeline & Focus Intelligence | Island / Home / Command'ın native Focus ile birlikte davranışı | Entegrasyon | KISMİ | 20C |
| AS-01 | Phase 11 — S Assistant & Personal Intelligence | Gerçek OpenAI / Anthropic / Gemini hesabıyla sohbet, akış, araç çağrısı, kullanım | Sağlayıcı | MANUAL | 20F |
| AS-02 | Phase 11 — S Assistant & Personal Intelligence | Gerçek Ollama modeliyle uçtan uca (araç çağrısını destekleyen bir modelle) | Sağlayıcı | MANUAL | 20F |
| AS-03 | Phase 11 — S Assistant & Personal Intelligence | OpenAI uyumlu uç noktalarda araç çağrısı ve kullanım bilgisi | Sağlayıcı | UNVERIFIED | 20C |
| AS-04 | Phase 11 — S Assistant & Personal Intelligence | Gerçek TLS uç noktası (sertifika doğrulama, HTTP/1.1 üzerinden SSE) | Ağ | MANUAL | 20F |
| AS-05 | Phase 11 — S Assistant & Personal Intelligence | Asistan ekranı görsel QA (iki tema × iki dil, sağlayıcı paneli, onay kartı, onay diyaloğu) | Görsel QA | MANUAL | 20F |
| AS-06 | Phase 11 — S Assistant & Personal Intelligence | Uygulama içi Island onay rozeti, Projects ve Knowledge "Asistana sor" bağlantıları | Görsel QA / Entegrasyon | MANUAL | 20F |
| AS-07 | Phase 11 — S Assistant & Personal Intelligence | Storage / Automation / Timeline ekranlarından doğrudan "Asistana sor" | Entegrasyon | KISMİ | 20C |
| AS-08 | Phase 11 — S Assistant & Personal Intelligence | GPU / VRAM bilgisi (Ollama donanım notu) | Bilgi | UNSUPPORTED | 20C |
| AS-09 | Phase 11 — S Assistant & Personal Intelligence | Fiziksel güvenli silme | Gizlilik | UNSUPPORTED | 20C |
| AS-10 | Phase 11 — S Assistant & Personal Intelligence | Yapılandırılmış çıktı (JSON schema yanıt biçimi) | Sağlayıcı | NOT_USED | 20C |
| ATL-01 | Phase 12 — Unified System Atlas & Spatial Experiences | Atlas, Görev Atlası ve odaların açık tema + EN dil + dar pencere görsel denetimi | Görsel | MANUAL | 20F |
| ATL-02 | Phase 12 — Unified System Atlas & Spatial Experiences | Fare ile sürükleme, döndürme, yakınlaştırma (harita ve 3D odalar) | Etkileşim | MANUAL | 20F |
| ATL-03 | Phase 12 — Unified System Atlas & Spatial Experiences | Uygulama → süreç ilişkisi yalnız S'nin doğruladığı açık pencerelerden | Kapsam | LIMITATION | 20C |
| ATL-04 | Phase 12 — Unified System Atlas & Spatial Experiences | Docker kaynak tüketimi | Kapsam | UNSUPPORTED | 20C |
| ATL-05 | Phase 12 — Unified System Atlas & Spatial Experiences | Knowledge grafiğinin 600 düğüm sınırı Atlas'a yansır | Kapsam | LIMITATION | 20C |
| ATL-06 | Phase 12 — Unified System Atlas & Spatial Experiences | Hardware Lab GPU parçasından Atlas'a doğrudan bağlantı | UI | LIMITATION | 20C |
| ATL-07 | Phase 12 — Unified System Atlas & Spatial Experiences | 12 oda geçişinden sonra özel bellek 170 → ~300 MB, sonra ~200 MB'a iniyor | Performans | MEASURED | 20D |
| ATL-08 | Phase 12 — Unified System Atlas & Spatial Experiences | Gerçek kullanıcı verisiyle (çok proje, çok belge) Atlas | Veri | MANUAL | 20F |
| ISL-02 | Phase 13 — Native S Island & Desktop Integration | Tam ekran bastırması — genel davranış (borderless/exclusive oyunlar, video oynatıcılar, sunum) | Masaüstü | KISMİ / MANUAL | 20F |
| ISL-05 | Phase 13 — Native S Island & Desktop Integration | Çoklu monitör: çıkarma/takma (hot-plug), farklı DPI'lar, negatif koordinatlar | Masaüstü | KISMİ / MANUAL | 20F |
| ISL-07 | Phase 13 — Native S Island & Desktop Integration | Windows bildirim merkezi (toast) | Bildirim | DESTEKLENMİYOR | 20C |
| ISL-08 | Phase 13 — Native S Island & Desktop Integration | Windows ile başlatma — gerçek HKCU Run anahtarı ve yeniden başlatma | Başlangıç | MANUAL | 20F |
| ISL-09 | Phase 13 — Native S Island & Desktop Integration | Asistandan gerçek uygulama başlatma, medya ve ses değişikliği | Asistan | KISMİ | 20C |
| ISL-10 | Phase 13 — Native S Island & Desktop Integration | Tepsideyken Island açıksa WebView2 tarayıcısı yaşar (≈ 147 MB, 7 süreç) | Performans | MEASURED | 20D |
| ISL-11 | Phase 13 — Native S Island & Desktop Integration | Antigravity bilinen uygulama değil | Asistan | BİLİNÇLİ SINIR | 20C |
| ISL-12 | Phase 13 — Native S Island & Desktop Integration | Gerçek AI oturumu (Claude/Codex) sırasında Island AI durumu | AI | MANUAL | 20F |
| ISL-13 | Phase 13 — Native S Island & Desktop Integration | Çalışan bir otomasyon akışıyla Island Automation durumu (native uçtan uca) | Otomasyon | NOT_RUN | 20C |
| WC-01 | Phase 14 — Windows Control Engine | Gerçek parlaklık değişikliği (dahili WMI / harici DDC/CI) | Ekran | MANUAL | 20F |
| WC-02 | Phase 14 — Windows Control Engine | Gerçek çözünürlük / yön / çoklu ekran değişikliği ve 15 sn geri alma | Ekran | MANUAL | 20F |
| WC-03 | Phase 14 — Windows Control Engine | Gerçek Wi-Fi / Bluetooth radyosu aç-kapat, bilinen ağa bağlanma, bağlantı kesme | Ağ | MANUAL | 20F |
| WC-04 | Phase 14 — Windows Control Engine | Gerçek kilitleme, uyku, hazırda bekletme, zamanlanmış kapatma / yeniden başlatma ve iptal | Güç | MANUAL | 20F |
| WC-05 | Phase 14 — Windows Control Engine | Gerçek ana ses / uygulama sesi değişikliği | Ses | MANUAL | 20F |
| WC-06 | Phase 14 — Windows Control Engine | Gerçek ekran görüntüsü (ekran / pencere) panoya ve dosyaya; kaydetme iletişim kutusu | Yakalama | KISMİ | 20C |
| WC-07 | Phase 14 — Windows Control Engine | Bluetooth aygıtlarının bağlantı durumu ve pil seviyesi | Aygıt | BİLİNÇLİ SINIR | 20C |
| WC-08 | Phase 14 — Windows Control Engine | Varsayılan ses aygıtını değiştirme, gece ışığı, HDR, Bluetooth eşleştirme/bağlantı kesme, bölge yakalama | Çeşitli | DESTEKLENMİYOR (yönlendirme) | 20C |
| WC-09 | Phase 14 — Windows Control Engine | Ağ değişikliği otomasyon tetikleyicisi | Otomasyon | NOT_RUN / kapsam dışı | 20C |
| WC-10 | Phase 14 — Windows Control Engine | Knowledge kaynaklarının dosya işlemleri kökü olması | Dosya | KISMİ | 20C |
| WC-11 | Phase 14 — Windows Control Engine | Island paketi kontrol sözlüğü verisini içeriyor | Performans | MEASURED | 20D |
| WC-12 | Phase 14 — Windows Control Engine | Asistan uygulama/pencere ad eşleştirmesi | Asistan | BİLİNÇLİ SINIR | 20C |
| WC-13 | Phase 14 — Windows Control Engine | Kontrol Merkezi görsel denetimi (açık tema, EN, dar pencere) | Görsel | MANUAL | 20F |
| ORC-01 | Phase 15 — AI Task Orchestration | Gerçek Claude Code headless görevi (salt okunur + worktree yazma) | Sağlayıcı | MANUAL | 20F |
| ORC-04 | Phase 15 — AI Task Orchestration | Codex `-c mcp_servers={}` ile MCP sunucularının kapanması | Güvenlik | GEÇERSİZ | 20C |
| ORC-05 | Phase 15 — AI Task Orchestration | Claude `--permission-prompts none` / `--restricted` davranışı gerçek CLI sürümünde | Güvenlik | MANUAL | 20F |
| ORC-06 | Phase 15 — AI Task Orchestration | Antigravity / Gemini görev gönderimi | Sağlayıcı | DESTEKLENMİYOR | 20C |
| ORC-07 | Phase 15 — AI Task Orchestration | Abonelik kotası / kalan limit | Kullanım | BİLİNÇLİ SINIR | 20C |
| ORC-08 | Phase 15 — AI Task Orchestration | Task Studio görsel denetimi (açık tema, EN, dar pencere) | Görsel | MANUAL | 20F |
| ORC-09 | Phase 15 — AI Task Orchestration | Worktree'nin kullanıcı tarafından entegrasyonu (merge/cherry-pick) | Git | BİLİNÇLİ SINIR | 20C |
| VOI-01 | Phase 16 — S Voice Intelligence | Gerçek mikrofonla bas-konuş (WASAPI yakalama, cihaz değişimi, izin geri alma) | Ses girişi | MANUAL | 20F |
| VOI-02 | Phase 16 — S Voice Intelligence | Gerçek Whisper (TR/EN) doğruluğu, gecikme ve RAM; sherpa-onnx çalışma zamanının gerçek yüklenmesi | STT | MANUAL | 20F |
| VOI-03 | Phase 16 — S Voice Intelligence | Silero VAD ile konuşma sonu tespiti (gerçek model) | VAD | MANUAL | 20F |
| VOI-04 | Phase 16 — S Voice Intelligence | "Hey S" / "Hey Es" anahtar sözcük belirteçleri (açgözlü BPE) gerçek `tokens.txt` ile | Wake word | UNVERIFIED | 20C |
| VOI-05 | Phase 16 — S Voice Intelligence | Kısmi (partial) transkript | STT | AÇIK | 20C |
| VOI-06 | Phase 16 — S Voice Intelligence | Belirsiz proje/uygulama adlarının sorulması | Güvenlik | KISMEN | 20C |
| VOI-07 | Phase 16 — S Voice Intelligence | Gerçek ses çıkışı (yanıtın hoparlörden okunması, cümle akışı, tekrar) | TTS | MANUAL | 20F |
| VOI-08 | Phase 16 — S Voice Intelligence | Ducking (diğer uygulamaların sesini kısma) | Ses | UYGULANMADI | 20C |
| VOI-09 | Phase 16 — S Voice Intelligence | Bulut STT/TTS (Phase 11 Credential Manager, ayrı ses gönderim izni) | Sağlayıcı | UYGULANMADI | 20C |
| VOI-10 | Phase 16 — S Voice Intelligence | Home ses durumu, Automation ve AI Center ses tetikleyicileri | Entegrasyon | AÇIK | 20C |
| VOI-11 | Phase 16 — S Voice Intelligence | Genel bas-konuş kısayolu gerçek tuşla (basılı tut / aç-kapa, AltGr) | Kısayol | MANUAL | 20F |
| VOI-12 | Phase 16 — S Voice Intelligence | Island bastırıldığında (tam ekran) mikrofon göstergesi | Gizlilik | KISMEN | 20C |
| VOI-13 | Phase 16 — S Voice Intelligence | Gerçek model ile bellek/CPU bütçesi (Whisper base/small/turbo, 2+ iş parçacığı) | Performans | MANUAL | 20F |
| REM-01 | Phase 17 — Remote Command Center | `qa-remote.mjs` paketinin tamamlanması | QA | NOT_RUN | 20E + 20F (Phase 17 doğrulaması) |
| REM-02 | Phase 17 — Remote Command Center | Remote native QA (gerçek S.exe, izole DB) | QA | NOT_RUN | 20E + 20F (Phase 17 doğrulaması) |
| REM-03 | Phase 17 — Remote Command Center | Kimlik doğrulama / yetki, Host/Origin/CSRF denetimleri | Güvenlik | NOT_RUN | 20E + 20F (Phase 17 doğrulaması) |
| REM-04 | Phase 17 — Remote Command Center | Oturum ve cihaz iptali | Güvenlik | NOT_RUN | 20E + 20F (Phase 17 doğrulaması) |
| REM-05 | Phase 17 — Remote Command Center | İdempotency ve yeniden oynatma (replay) koruması | Güvenlik | NOT_RUN | 20E + 20F (Phase 17 doğrulaması) |
| REM-06 | Phase 17 — Remote Command Center | Gerçek iPhone ve Android | Cihaz | MANUAL | 20E + 20F (Phase 17 doğrulaması) |
| REM-07 | Phase 17 — Remote Command Center | Assistant, Island ve native regresyonları (Phase 17 değişiklikleri) | QA | NOT_RUN | 20E + 20F (Phase 17 doğrulaması) |
| REM-08 | Phase 17 — Remote Command Center | Son fmt/clippy/test (Phase 17 kapanışı için) | QA | KISMEN | 20E + 20F (Phase 17 doğrulaması) |
| REM-09 | Phase 17 — Remote Command Center | Güncel release derlemesi ile Remote doğrulaması | QA | NOT_RUN | 20E + 20F (Phase 17 doğrulaması) |
| REM-10 | Phase 17 — Remote Command Center | iPhone kurulum rehberi | Belge | NOT_RUN | 20E + 20F (Phase 17 doğrulaması) |
| REM-11 | Phase 17 — Remote Command Center | `PHASE_17_REPORT.md` | Belge | NOT_RUN | 20E + 20F (Phase 17 doğrulaması) |
| REM-12 | Phase 17 — Remote Command Center | Phase 17 GitHub kapanışı (commit, CI, etiket) | Süreç | NOT_RUN | 20E + 20F (Phase 17 doğrulaması) |
| PI-01 | Phase 18 — Personal Intelligence Pro | Gerçek kullanıcı verisiyle öneri eşikleri ve devam planı kalitesi (uzun dönem) | Doğruluk | MANUAL | 20F |
| PI-03 | Phase 18 — Personal Intelligence Pro | Hafıza tabloları şifresiz SQLite'ta; silme fiziksel silmeyi garanti etmez | Gizlilik | AÇIK (bilinçli) | 20C |
| PI-06 | Phase 18 — Personal Intelligence Pro | Arama sözcüklerden herhangi biriyle eşleşir (sıralı); "tüm sözcükler" kipi yok | Arama | AÇIK | 20C |
| PI-07 | Phase 18 — Personal Intelligence Pro | Görsel QA: TR/EN × açık/koyu × dar ekran tam matrisi | Görsel | KISMEN | 20C |
| PI-08 | Phase 18 — Personal Intelligence Pro | Ses (Voice) ile kişisel komutlar | Entegrasyon | KISMEN | 20C |
| UNI-01 | Phase 19 — Unified Experience & Cross-module Integration | Yeni/değişen ekranların görsel kabulü (Merkez ×4, Home şeridi, Devam kartı, Island Kişisel sekmesi, Atlas kişisel katmanı) | Görsel | MANUAL | 20B |
| UNI-02 | Phase 19 — Unified Experience & Cross-module Integration | Home / AI Center / Otomasyon "Sesle sor" gerçek mikrofonla | Ses | MANUAL | 20F |
| UNI-03 | Phase 19 — Unified Experience & Cross-module Integration | "Performans › Azaltılmış" ayarı native'de gerçek arka uca bağlı değil | Ayarlar | DESTEKLENMİYOR (gerekçeli) | 20D |
| UNI-04 | Phase 19 — Unified Experience & Cross-module Integration | Native Dock'ta yeni 5 modülün (Kontrol, Kişisel Zekâ, Knowledge, Atlas, Merkez) ikon/görsel kontrolü | Görsel | MANUAL | 20B |
| UNI-05 | Phase 19 — Unified Experience & Cross-module Integration | Etkinlik Merkezi uzun dönem gerçek veriyle (tekilleştirme, okunmadı sayacı) | Doğruluk | MANUAL | 20F |
| UNI-06 | Phase 19 — Unified Experience & Cross-module Integration | Onay Merkezi'nde çalışma alanı ve model indirme onayları sırada değil (satır içi) | Kapsam | BİLİNÇLİ | 20C |
| UNI-07 | Phase 19 — Unified Experience & Cross-module Integration | Çalışma planları yalnız taslak (adımlar bağlantı) | Kapsam | BİLİNÇLİ | 20C |
| UNI-08 | Phase 19 — Unified Experience & Cross-module Integration | Ekran okuyucuyla Merkez ve Island Kişisel sekmesi | Erişilebilirlik | NOT_RUN | 20B |
| UNI-09 | Phase 19 | Bellek: PB-05 resmî yöntemle yeniden ölçülmedi | Performans | NOT_MEASURED | 20D |

Toplam açık madde: **167** (Phase 19 UNI-01…09 dahil). Kaynak her zaman `docs/QA_OPEN_ITEMS.md`; bu tablo türetilmiştir.
