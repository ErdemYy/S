# S — Ekran Envanteri

Her ekran için zorunlu durumlar: **E** boş · **L** yükleniyor · **X** hata · **P** izin gerekli · **U** erişilemez/desteklenmiyor. Faz, ekranın ilk işlevsel sürümünü belirtir.

## 1. Kabuk ve global yüzeyler

| ID | Ekran / yüzey | İçerik | Durumlar | Faz |
|---|---|---|---|---|
| SH-01 | Pencere kabuğu | Özel başlık çubuğu (sürükleme alanı, pencere kontrolleri), içerik alanı | X | 02 |
| SH-02 | Floating S Dock | Modül simgeleri, aktif oda göstergesi, S Command tetikleyici, Island anahtarı; klavye ile gezilebilir; konum (alt/sol/sağ) seçilebilir | — | 02 |
| SH-03 | İlk çalıştırma (Onboarding) | Dil, tema, gizlilik ilkeleri özeti, izin vermeden devam seçeneği, isteğe bağlı ilk kök klasör | — | 02 |
| SH-04 | Ayarlar | Genel, görünüm, dil, kısayollar, performans (pil/oyun modu), gelişmiş | X | 02 |
| SH-05 | İzin Merkezi | Kökler, özellik izinleri, AI gönderim izinleri, iptal | E | 02 |
| SH-06 | Audit Log | Filtrelenebilir işlem kaydı, dışa aktarım | E, L | 02 |
| SH-07 | Gizlilik paneli | Kategori bazında veri, dışa aktar, sil | E | 10 (temel 02) |
| SH-08 | Onay diyaloğu (ConfirmPlan) | Etkilenen öğeler, boyut, geri alınabilirlik, risk, onay | X | 02 (bileşen) |
| SH-09 | İş merkezi | Çalışan/biten uzun işler, ilerleme, iptal/duraklat | E | 02 |
| SH-10 | Tepsi menüsü | Aç, Island, odak başlat, duraklat (takip/indeks), çıkış | — | 02 |
| SH-11 | Bildirimler / toast | Kısa geri bildirim, eylem bağlantısı | — | 02 |

## 2. Modül ekranları

### Home
| ID | Ekran | İçerik | Durumlar | Faz |
|---|---|---|---|---|
| HO-01 | Living Workspace | Saat/tarih, bağlam satırı, son projeler, devam eden görevler, önemli uyarılar, hızlı workspace | E (yeni kullanıcı rehberli boş durum) | 02 iskelet → 04/05/10 ile dolar |
| HO-02 | Düzen düzenleme modu | Blok ekle/kaldır/sırala | — | 10 |

### Projects
| ID | Ekran | İçerik | Durumlar | Faz |
|---|---|---|---|---|
| PR-01 | Proje kütüphanesi | Kapaklı ızgara / tablo anahtarı, filtre (teknoloji, durum), arama | E, L, P | 04 |
| PR-02 | Proje detayı | Genel bakış, git, fazlar, görevler, notlar, depolama, servisler/portlar, eylemler (IDE/terminal/klasör) | L, X, U (git yok) | 04 |
| PR-03 | Keşif sihirbazı | Kök seçimi, derinlik, hariç tutmalar, önizleme | P | 04 |
| PR-04 | Proje kişiselleştirme | Kapak, renk, ikon | — | 04 |

### Workspaces
| ID | Ekran | İçerik | Durumlar | Faz |
|---|---|---|---|---|
| WS-01 | Workspace listesi | Şablonlar + kullanıcı workspace'leri, son açılış | E | 05 |
| WS-02 | Workspace editörü | Öğeler, sıra, gecikme, pencere düzeni yakala | — | 05 |
| WS-03 | Açma önizlemesi / ilerleme | Plan, adım adım ilerleme, hatalar | X | 05 |
| WS-04 | 3D workspace sahnesi (isteğe bağlı) | Uzamsal öğe yerleşimi | U (düşük donanım) | 12 |

### AI Center
| ID | Ekran | İçerik | Durumlar | Faz |
|---|---|---|---|---|
| AI-01 | Sağlayıcılar | Kurulu/yapılandırılmış sağlayıcılar, yetenek matrisi, kimlik bilgisi durumu | E, U | 07 |
| AI-02 | Oturumlar | Proje bazlı oturum listesi (izinli kaynaklardan) | E, P, U | 07 |
| AI-03 | Prompt kütüphanesi | Liste, editör, değişkenler, sürümler | E | 07 |
| AI-04 | Handoff belgeleri | Liste, editör, dışa aktar | E | 07 |
| AI-05 | Kullanım / maliyet | Yalnız resmi kaynaklı veriler, kaynak ve tarih | U (çoğu durumda) | 07 |
| AI-06 | AI ofisi (3D, isteğe bağlı) | Departmanlar, gerçek olaylarla aktivite | E (olay yok = uyku), U | 12 |

### System
| ID | Ekran | İçerik | Durumlar | Faz |
|---|---|---|---|---|
| SY-01 | Donanım laboratuvarı | İnteraktif donanım haritası (CPU, GPU, RAM, disk, ağ, batarya) | U (sensörler) | 03 |
| SY-02 | Metrik listesi + grafikler | Profesyonel görünüm, geçmiş aralığı | L, U | 03 |
| SY-03 | Süreçler | Sanal tablo, arama, sıralama, ayrıntı, sonlandırma (onaylı) | L, X | 03 |
| SY-04 | Servisler | Salt okunur liste | L | 03 |
| SY-05 | Portlar | Port → süreç → proje | E | 03 |
| SY-06 | Docker | Konteyner, imaj, volume, disk | U (Engine kapalı) | 03 |
| SY-07 | WSL | Dağıtımlar, durum | U | 03 |
| SY-08 | Öneriler | Açıklanabilir kural tabanlı öneriler | E | 14 |

### Storage
| ID | Ekran | İçerik | Durumlar | Faz |
|---|---|---|---|---|
| ST-01 | Depolama genel | Sürücüler, izinli kökler, son taramalar | E, P | 06 |
| ST-02 | Tarama ilerlemesi | İlerleme, duraklat/iptal | X | 06 |
| ST-03 | Harita | Treemap / sunburst / liste anahtarı, gezinme | L | 06 |
| ST-04 | Büyük dosyalar | Liste, filtre | E | 06 |
| ST-05 | Yinelenenler | Grup listesi, tutulacak kopya seçimi | E, L | 06 |
| ST-06 | Geliştirme önbellekleri | Kategori, yeniden üretilebilirlik, proje eşleşmesi | E | 06 |
| ST-07 | Temizlik planı | Etki analizi, ConfirmPlan, sonuç, geri al | X | 06 |

### Knowledge
| ID | Ekran | İçerik | Durumlar | Faz |
|---|---|---|---|---|
| KN-01 | Kaynaklar | İndekslenen klasörler, kurallar, durum, duraklat | E, P | 08 |
| KN-02 | Arama | Tam metin (+ isteğe bağlı anlamsal), önizleme, filtre | E, L | 08 |
| KN-03 | Bilgi evreni | İnteraktif grafik, filtre | E, U | 08 |

### Automations
| ID | Ekran | İçerik | Durumlar | Faz |
|---|---|---|---|---|
| AU-01 | Otomasyon listesi | Durum, son çalışma, risk | E | 09 |
| AU-02 | Node editörü | Tetikleyici/koşul/eylem paleti, doğrulama, risk görünümü | X | 09 |
| AU-03 | Dry-run sonucu | Ne olacağının simülasyonu | — | 09 |
| AU-04 | Çalıştırma geçmişi | Log, hata, geri alma | E | 09 |

### Timeline & Focus
| ID | Ekran | İçerik | Durumlar | Faz |
|---|---|---|---|---|
| TL-01 | Zaman şeridi | Gün görünümü: uygulama, proje, odak bantları | E, P | 10 |
| TL-02 | Raporlar | Gün/hafta/ay | E | 10 |
| TL-03 | Odak | Zamanlayıcı, hedefler, mola ayarları | — | 10 |

### Diğer
| ID | Ekran | İçerik | Durumlar | Faz |
|---|---|---|---|---|
| AS-01 | S Assistant | Sohbet, araç planı kartları, bağlam önizleme, onay | E, X, P | 11 |
| CM-01 | S Command palette | Arama, sonuç grupları, eylem paneli | E | 13 (temel 02) |
| CM-02 | Kısayol çakışma yönetimi | Tespit, yeniden atama | — | 13 |
| IS-01 | S Island (daraltılmış) | Kapsül: odak sayacı / uyarı göstergesi | — | 13 |
| IS-02 | S Island (genişletilmiş) | Görevler, otomasyon, AI görevleri, uyarılar | E | 13 |
| AT-01 | System Atlas 2D | İlişki haritası, filtre, seçim | E, L | 12 |
| AT-02 | System Atlas 3D | İsteğe bağlı | U | 12 |
| AT-03 | Atlas ağaç görünümü | Düşük donanım alternatifi | — | 12 |
