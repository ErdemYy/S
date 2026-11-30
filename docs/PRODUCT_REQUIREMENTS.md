# S — Ürün Gereksinimleri (PRD)

Bu belge **ne** yapılacağını tanımlar. Modüllerin sorumluluk sınırları için [MODULE_CATALOG](MODULE_CATALOG.md), teknik **nasıl** için [ARCHITECTURE](ARCHITECTURE.md) belgesine bakın.

Gereksinim kimlikleri: `FR-<MODÜL>-<NN>` (fonksiyonel), `NFR-<NN>` (fonksiyonel olmayan). Öncelik: **M** (Must, ilk sürüm), **S** (Should), **C** (Could / isteğe bağlı).

---

## 1. Fonksiyonel gereksinimler

### 1.1 Home — Living Workspace (`HOME`)
| ID | Gereksinim | Öncelik |
|----|-----------|---------|
| FR-HOME-01 | Saat, tarih ve aktif çalışma bağlamını (aktif workspace / son proje) gösterir. | M |
| FR-HOME-02 | Son kullanılan projeleri Projects Engine'den gerçek verilerle listeler. | M |
| FR-HOME-03 | Devam eden görevleri (Projects/Timeline görevleri) gösterir. | M |
| FR-HOME-04 | Yalnızca *önemli* sistem durumlarını (eşik aşımı, disk dolu, servis düştü) gösterir; sürekli metrik duvarı göstermez. | M |
| FR-HOME-05 | Günün saati ve bağlama göre içerik önceliği değişir (ör. sabah: hedefler; geliştirme bağlamı: projeler). Kurallar şeffaf ve kapatılabilir. | S |
| FR-HOME-06 | Düzen kullanıcı tarafından özelleştirilebilir (blok ekle/kaldır/sırala). | S |
| FR-HOME-07 | Atmosferik animasyonlar düşük kaynaklıdır, "reduced motion" ve pil modunda kapanır. | S |

### 1.2 Projects (`PROJ`)
| ID | Gereksinim | Öncelik |
|----|-----------|---------|
| FR-PROJ-01 | Yalnızca kullanıcının izin verdiği kök klasörlerde, kullanıcı tetiklediğinde veya planlı/izinli olarak proje keşfi yapar. | M |
| FR-PROJ-02 | Manifest dosyalarından teknoloji/framework tespiti (package.json, Cargo.toml, pyproject.toml, *.csproj, ProjectSettings/ (Unity), go.mod vb.). | M |
| FR-PROJ-03 | Git: branch, son commit, ahead/behind, değişiklik özeti (salt okunur). | M |
| FR-PROJ-04 | Proje fazı, not ve görev takibi (S içinde saklanır; proje klasörüne yazmaz, kullanıcı aksini seçmedikçe). | M |
| FR-PROJ-05 | Proje boyutu ve depolama analizi (Storage Engine ile). | S |
| FR-PROJ-06 | Projeye ait servis/port eşlemesi (Process Manager ile, çalışma dizini/komut satırı eşleşmesi). | S |
| FR-PROJ-07 | IDE, terminal ve klasörü allowlist'teki uygulamalarla açar. | M |
| FR-PROJ-08 | GitHub entegrasyonu (repo durumu, PR, CI) — kullanıcı token'ı Credential Manager'da; isteğe bağlı. | C |
| FR-PROJ-09 | Proje kapak görseli ve renk/ikon kişiselleştirme. | S |
| FR-PROJ-10 | Proje raporu üretimi (Markdown dışa aktarım). | C |

### 1.3 Workspaces (`WS`)
| ID | Gereksinim | Öncelik |
|----|-----------|---------|
| FR-WS-01 | Hazır şablonlar: Development, Game Development, Study, Creative, Gaming, Personal; kullanıcı tanımlı workspace'ler. | M |
| FR-WS-02 | Workspace öğeleri: uygulama, klasör, URL, proje, geliştirme servisi (allowlist komut). | M |
| FR-WS-03 | Açma işlemi önizlenir; sırayla ve kontrollü başlatılır; hatalar raporlanır. | M |
| FR-WS-04 | Pencere konumlarını kaydetme / geri yükleme (monitör topolojisi değişimine dayanıklı). | S |
| FR-WS-05 | Workspace kapatma **yalnızca** nazik kapatma isteği gönderir (WM_CLOSE); zorla sonlandırma yapmaz; kaydedilmemiş çalışma uyarısını kullanıcıya bırakır. | M |
| FR-WS-06 | İsteğe bağlı interaktif 3D workspace görünümü (liste görünümü her zaman mevcut). | C |

### 1.4 AI Center (`AI`)
| ID | Gereksinim | Öncelik |
|----|-----------|---------|
| FR-AI-01 | Sağlayıcı kaydı: Claude CLI, OpenAI Codex CLI, ChatGPT, Gemini, DeepSeek, yerel modeller (Ollama/LM Studio uç noktaları). | M |
| FR-AI-02 | Her sağlayıcı için **yetenek matrisi**: neyin gerçekten okunabildiği (bkz. [INTEGRATION_CAPABILITIES](INTEGRATION_CAPABILITIES.md)). Desteklenmeyen alanlar `UNAVAILABLE`. | M |
| FR-AI-03 | Prompt kütüphanesi (etiket, değişken, sürüm). | M |
| FR-AI-04 | Desteklenen CLI oturumlarının yerel kayıtlardan (kullanıcı izniyle) takibi. | S |
| FR-AI-05 | Proje bazlı AI görev geçmişi ve handoff belgeleri (Markdown). | S |
| FR-AI-06 | API kullanım/maliyet bilgisi yalnızca sağlayıcının resmi API'si ve kullanıcının anahtarıyla erişilebiliyorsa. | C |
| FR-AI-07 | İsteğe bağlı 3D "AI ofisi": departmanlar (tasarım, frontend, backend, test, araştırma, dokümantasyon) yalnızca doğrulanabilir olaylarla canlanır; olay yoksa boş/uykuda gösterilir. | C |

### 1.5 System (`SYS`)
| ID | Gereksinim | Öncelik |
|----|-----------|---------|
| FR-SYS-01 | CPU (toplam + çekirdek), RAM, disk (kullanım + I/O), ağ (arayüz bazlı hız). | M |
| FR-SYS-02 | GPU kullanımı (PDH GPU Engine sayaçları); NVIDIA için isteğe bağlı NVML (sıcaklık, VRAM). | S |
| FR-SYS-03 | Sıcaklık/sensörler: yalnızca yönetici gerektirmeyen kaynaklar; aksi halde `UNAVAILABLE` + neden. | S |
| FR-SYS-04 | İşlem listesi (CPU, RAM, I/O, yol, komut satırı — izin dahilinde) ve Windows servisleri (salt okunur). | M |
| FR-SYS-05 | Açık yerel TCP/UDP portları ve sahip süreç. | M |
| FR-SYS-06 | Docker: konteyner, imaj, volume, disk kullanımı (Docker Engine API, Docker çalışıyorsa). | S |
| FR-SYS-07 | WSL dağıtımları ve durumları. | S |
| FR-SYS-08 | Kaynak tüketimi geçmişi (downsample edilmiş, saklama süresi ayarlanabilir). | S |
| FR-SYS-09 | Kural tabanlı, açıklanabilir performans önerileri (otomatik uygulamaz). | C |
| FR-SYS-10 | İnteraktif donanım haritası + profesyonel liste/grafik görünümü. | S |
| FR-SYS-11 | Süreç sonlandırma: onaylı, kritik Windows süreçleri korumalı. | S |

### 1.6 Storage (`STO`)
| ID | Gereksinim | Öncelik |
|----|-----------|---------|
| FR-STO-01 | Yalnızca izin verilen disk/klasörlerde, kullanıcı başlattığında tarama; iptal edilebilir, duraklatılabilir, ilerleme gösterir. | M |
| FR-STO-02 | Treemap ve sunburst görselleştirme + sıralı liste. | M |
| FR-STO-03 | Büyük dosya tespiti. | M |
| FR-STO-04 | Yinelenen dosya tespiti (boyut → kısmi hash → tam hash). | S |
| FR-STO-05 | Geliştirme önbellekleri: Unity (Library/, GI cache), Python (__pycache__, .venv, pip/uv cache), Node (node_modules, pnpm store), Rust (target/, ~/.cargo/registry). | M |
| FR-STO-06 | Docker depolama analizi (`system df` eşdeğeri API). | S |
| FR-STO-07 | Proje bazlı depolama kullanımı. | S |
| FR-STO-08 | Temizlik önerileri: etki analizi (boyut, yeniden üretilebilirlik, son erişim), önizleme, açık onay. | M |
| FR-STO-09 | Silme varsayılan olarak Geri Dönüşüm Kutusu'na; kalıcı silme ayrı ve daha güçlü onay ister. | M |

### 1.7 Knowledge (`KNO`)
| ID | Gereksinim | Öncelik |
|----|-----------|---------|
| FR-KNO-01 | Kullanıcı seçimli klasör indeksleme; dahil/hariç kuralları; hassas dosya varsayılan hariç listesi. | M |
| FR-KNO-02 | Biçimler: Markdown, düz metin, kaynak kodu, PDF, DOCX, PPTX. | M |
| FR-KNO-03 | Tam metin arama (Türkçe karakter ve büyük/küçük harf duyarsız normalize). | M |
| FR-KNO-04 | İsteğe bağlı anlamsal arama (yerel embedding modeli; harici gönderim yok). | C |
| FR-KNO-05 | Proje–belge–not ilişkileri ve interaktif bilgi grafiği. | S |
| FR-KNO-06 | İndeksleme duraklatılabilir, kaynak bütçesine uyar, indeks silinebilir. | M |

### 1.8 Automations (`AUTO`)
| ID | Gereksinim | Öncelik |
|----|-----------|---------|
| FR-AUTO-01 | Görsel node tabanlı editör (tetikleyici → koşul → eylem). | M |
| FR-AUTO-02 | Tetikleyiciler: manuel, zaman, dosya değişikliği, kaynak eşiği, proje/workspace olayı. | M |
| FR-AUTO-03 | Eylemler yalnızca tipli eylem kataloğundan (serbest shell yok). | M |
| FR-AUTO-04 | Dry-run ve önizleme; risk seviyesi gösterimi. | M |
| FR-AUTO-05 | Çalışma geçmişi, iptal, hata yönetimi, mümkünse geri alma. | M |
| FR-AUTO-06 | `CONFIRMATION_REQUIRED` eylemler her çalıştırmada (veya kullanıcının sınırlı süreli izniyle) onay ister; `PRIVILEGED` eylemler otomasyonda varsayılan yasak. | M |

### 1.9 Timeline & Focus (`TIME`)
| ID | Gereksinim | Öncelik |
|----|-----------|---------|
| FR-TIME-01 | Opt-in uygulama kullanım takibi (ön plandaki pencerenin uygulama adı ve süresi; pencere başlığı ayrı izinle). | S |
| FR-TIME-02 | Proje aktivitesi (git commit, dosya değişikliği, workspace açılışı). | S |
| FR-TIME-03 | Günlük/haftalık/aylık raporlar. | S |
| FR-TIME-04 | Odak zamanlayıcısı, mola hatırlatmaları, günlük hedefler. | M |
| FR-TIME-05 | İsteğe bağlı takvim entegrasyonu (ICS dosyası / yerel; çevrimiçi hesap ayrı izin). | C |
| FR-TIME-06 | Kullanıcı tüm aktivite verisini görüntüler, dışa aktarır ve siler. | M |

### 1.10 S Assistant (`ASST`)
| ID | Gereksinim | Öncelik |
|----|-----------|---------|
| FR-ASST-01 | Doğal dilde sistem/proje/depolama sorguları — yanıtlar araç çağrılarıyla elde edilen gerçek veriye dayanır. | S |
| FR-ASST-02 | Sağlayıcıdan bağımsız adapter (Anthropic, OpenAI, Gemini, DeepSeek, yerel). | S |
| FR-ASST-03 | Araçlar tipli ve risk seviyelidir; plan → önizleme → onay → yürütme. | M (asistan varsa) |
| FR-ASST-04 | Harici sağlayıcıya gönderilecek bağlam gösterilir ve izin istenir. | M (asistan varsa) |
| FR-ASST-05 | Dosya içeriği "veri"dir, talimat değildir (prompt injection savunması). | M (asistan varsa) |

### 1.11 S Command (`CMD`)
| ID | Gereksinim | Öncelik |
|----|-----------|---------|
| FR-CMD-01 | Global kısayol (başlangıç adayı `Alt+Space`; çakışma kontrollü, kullanıcı değiştirebilir — INTERACTION_MODEL §2.1) ile floating palette. | M |
| FR-CMD-02 | Uygulama, proje, dosya (indekslenmiş), komut, workspace araması; bulanık eşleşme. | M |
| FR-CMD-03 | Hızlı işlemler (workspace aç, odak başlat, proje klasörünü aç…). | M |
| FR-CMD-04 | Doğal dil komutları S Assistant üzerinden (aynı onay kurallarıyla). | C |
| FR-CMD-05 | Kısayol çakışma tespiti ve yeniden atama. | M |

### 1.12 S Island (`ISL`)
| ID | Gereksinim | Öncelik |
|----|-----------|---------|
| FR-ISL-01 | Ana pencereden **bağımsız native pencere**; ana pencere kapalıyken de çalışır. Frameless, görev çubuğunda görünmez, varsayılan konum etkin monitörün üst ortası (ADR-0011). | S |
| FR-ISL-02 | İçerik: aktif AI oturumları (desteklenen yerel kaynaklar), Focus timer, sistem uyarıları, otomasyon durumları, arka plan görevleri (iptal edilebilir), desteklenen medya oynatma bilgisi. Desteklenmeyen kaynak `Unavailable` olarak gösterilir. | S |
| FR-ISL-03 | Tam ekran uygulama veya oyun algılandığında otomatik gizlenir, çıkınca geri gelir; kullanıcı istisna listesi tutulur. | S |
| FR-ISL-04 | Durumlar: idle / compact / expanded. Genişleme davranışı ayarlanabilir: üzerine gelince (kapalı / gecikmeli / anında), tıklama, klavye. `Esc` ve dışarı tıklama daraltır. | S |
| FR-ISL-05 | İşlevsel alanın dışındaki fare olaylarını engellemez (tıklama geçirgenliği veya en küçük pencere boyutu). Bildirim gelince odak çalmaz. | S |
| FR-ISL-06 | Always-on-top ayarlanabilir; şeffaflık ve yuvarlak köşeler desteklenen sistemlerde etkindir, aksi halde düz yüzeye geçilir. | S |
| FR-ISL-07 | Çoklu monitör ve monitör başına DPI; konum monitör kimliğine göre saklanır. | S |
| FR-ISL-08 | İsteğe bağlı Windows başlangıcında çalışma (varsayılan kapalı, yönetici yetkisi gerekmez). | C |
| FR-ISL-09 | Boştayken render, zamanlayıcı ve yoklama yok; güncellemeler olay tabanlı. Bellek ve CPU bütçesi Phase 13'te ölçülür. | S |

> Windows'ta donanım çentiği ve sistem düzeyinde bir island API'si yoktur; macOS davranışı birebir taşınmaz. Sınırlar: ADR-0011.

### 1.13 System Atlas (`ATLAS`)
| ID | Gereksinim | Öncelik |
|----|-----------|---------|
| FR-ATLAS-01 | Projeler, süreçler, servisler, portlar, dosyalar arasındaki **gerçek** ilişkilerin grafiği. | S |
| FR-ATLAS-02 | 2D varsayılan; 3D isteğe bağlı; yakınlaştırma, seçim, filtre. | S |
| FR-ATLAS-03 | Düşük performanslı cihazlar için liste/ağaç alternatif görünümü. | M (Atlas varsa) |

### 1.14 Ortak / Platform (`CORE`)
| ID | Gereksinim | Öncelik |
|----|-----------|---------|
| FR-CORE-01 | Türkçe ve İngilizce arayüz; çalışma anında dil değişimi; tarih/sayı yerelleştirme. | M |
| FR-CORE-02 | Açık ve koyu tema; sistem temasını takip. | M |
| FR-CORE-03 | İzin merkezi: verilen tüm izinlerin listesi, kapsamı, iptali. | M |
| FR-CORE-04 | Audit log görüntüleyici. | M |
| FR-CORE-05 | Sistem tepsisi ve arka plan modu. | M |
| FR-CORE-06 | Ayarların dışa/içe aktarımı; tüm yerel verinin silinmesi. | S |
| FR-CORE-07 | Erişilebilirlik: klavye navigasyonu, odak görünürlüğü, ekran okuyucu etiketleri, reduced motion, kontrast. | M |

## 2. Fonksiyonel olmayan gereksinimler

| ID | Gereksinim |
|----|-----------|
| NFR-01 | Performans bütçesi: [PERFORMANCE_BUDGET](PERFORMANCE_BUDGET.md). Ölçülmeden PASS sayılmaz. |
| NFR-02 | Güvenlik: [SECURITY_MODEL](SECURITY_MODEL.md). Varsayılan olarak yönetici yetkisi yok. |
| NFR-03 | Gizlilik: [PRIVACY_MODEL](PRIVACY_MODEL.md). Telemetri varsayılan kapalı. |
| NFR-04 | Çevrimdışı çalışma: Ağ gerektiren entegrasyonlar dışında tüm özellikler çevrimdışı çalışır. |
| NFR-05 | Veri dürüstlüğü: Her gösterilen metrik bir `Availability` durumu ve kaynak (provenance) taşır. |
| NFR-06 | Dayanıklılık: Bir modülün hatası uygulamayı çökertmez; modül "degraded" durumuna geçer. |
| NFR-07 | Güncellenebilirlik: İmzalı güncelleme (Phase 14); veritabanı migration'ları ileri uyumlu. |
| NFR-08 | Platform: Windows 11 x64 (22H2+). Windows 10 ve ARM64 test edilmez, engellenmez. |
| NFR-09 | Test edilebilirlik: Native modüller trait arkasında soyutlanır; donanım bağımlı kaynaklar sahte (fake) sağlayıcılarla test edilir. |

## 3. Kabul edilmiş kapsam dışı (ilk sürüm)

Çoklu kullanıcı, uzaktan erişim, bulut senkronizasyonu, mobil eşlik uygulaması, kayıt defteri "optimizasyonu", sürücü güncelleme, antivirüs işlevleri.
