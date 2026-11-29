# S — Etkileşim Modeli

## 1. Navigasyon

- **Floating S Dock** birincil gezinmedir (geniş sidebar yok). Dock bir L2 yüzeydir; varsayılan konumu alt-orta, kullanıcı sol/sağ seçebilir; içerik alanını kaplamaz (içerik Dock alanını hesaba katar).
- Odalar arasında geçiş: Home merkez kabul edilir; modüle girerken içerik hafifçe "yaklaşır" (ölçek 0,98→1, opaklık), Home'a dönüşte tersi. Geçiş ≤ 250 ms, kesilebilir.
- Her odanın kalıcı bir URL benzeri durumu vardır (seçili sekme, filtre); geri/ileri (`Alt+←/→`, fare yan tuşları) desteklenir.

## 2. Klavye modeli

| Kısayol | Eylem | Not |
|---|---|---|
| Global: **`Alt+Space`** (başlangıç adayı, kullanıcı kararı) | S Command | Çakışma kontrolü zorunlu; kullanıcı değiştirebilir (§2.1) |
| `Ctrl+K` | Uygulama içi S Command | — |
| `Ctrl+1…9` | Dock'taki odaya git | Sıra kullanıcıya göre |
| `Ctrl+,` | Ayarlar | — |
| `Ctrl+F` / `/` | Oda içi arama | — |
| `Esc` | Katman kapat (L3 → L2 → L1) | Katman hiyerarşisini izler |
| `?` | Kısayol yardımı | — |
| `Ctrl+Shift+F` | Odak oturumu başlat/durdur | — |
| `F6` | Bölgeler arası odak (Dock ↔ içerik ↔ inspector) | Erişilebilirlik |

### 2.1 Global kısayol politikası

- **Başlangıç adayı:** `Alt+Space` (kullanıcı kararı, 2026-11-29).
- **Kullanıcı değiştirebilir:** Ayarlar → Kısayollar; değişiklik anında yeniden kaydedilir.
- **Çakışma kontrolü** (Phase 13, her başlangıçta ve atamada):
  1. `RegisterHotKey` sonucu kontrol edilir. `ERROR_HOTKEY_ALREADY_REGISTERED (1409)` alınırsa kullanıcıya hangi kısayolun meşgul olduğu gösterilir ve alternatif önerilir. S sessizce başka bir kısayola geçmez.
  2. Bilinen çakışma kaynakları listesi: Windows pencere sistem menüsü (`Alt+Space` kaydedilince bu menü klavyeden açılamaz; ilk kurulumda kullanıcıya bildirilir), PowerToys Run / Command Palette, ChatGPT masaüstü uygulaması, Raycast, Flow Launcher, IME geçişleri, oyun overlay'leri.
  3. `RegisterHotKey` düşük seviyeli klavye kancalarıyla (`WH_KEYBOARD_LL`) çalışan uygulamaları **göremez**. Bu yüzden ilk kurulumda "kısayolu deneyin" adımıyla gerçek tetiklenme doğrulanır.
- **Phase 00A yoklaması** (bu makine, `RegisterHotKey` kaydedip hemen bırakarak): `Alt+Space` boş · `Alt+Shift+Space` boş · `Win+Alt+S` boş · `Ctrl+Alt+Space` **meşgul** (1409). Çalışan ChatGPT masaüstü uygulaması tespit edildi; kanca tabanlı bir çakışma olup olmadığı bilinmiyor (UNKNOWN).

Tablo/listelerde: ok tuşları, `Enter` (aç), `Space` (seç), `Ctrl+A`, `Delete` → her zaman ConfirmPlan akışı (doğrudan silme yok).

## 3. S Command akışı

1. Kısayol → palette ≤ 100 ms içinde, giriş odaklı.
2. Yazarken gruplar: **Eylemler**, **Projeler**, **Workspace'ler**, **Uygulamalar**, **Dosyalar** (yalnız indekslenmiş), **Ayarlar**.
3. `Enter` varsayılan eylem; `Tab`/`→` eylem paneli (ikincil eylemler); `Ctrl+Enter` alternatif.
4. Riskli eylem seçilirse palette içinde ConfirmPlan açılır; onaysız yürütme yoktur.
5. Doğal dil (Phase 11+): `>` öneki veya algılanan soru kalıbı → S Assistant'a devredilir; asistanın planı aynı onay kuralları ile gösterilir.

## 4. Onay ve önizleme kalıbı (ConfirmPlan)

Her `CONFIRMATION_REQUIRED` işlem aynı görsel ve etkileşim kalıbını kullanır:

```
┌ Başlık: ne yapılacak (fiil + nesne)          [RiskBadge]
│ Etki: N öğe · X GB · geri alınabilir mi?
│ Öğe listesi (sanal, genişletilebilir; hariç tutma onay kutuları)
│ Uyarılar (ör. "2 dosya son 24 saatte değiştirildi")
└ [İptal (varsayılan odak)]   [Onayla — fiil]   (yıkıcıysa basılı tutarak onay)
```

- Varsayılan odak **İptal**'dedir. Kalıcı silme gibi yüksek etkili eylemler "basılı tut" (600 ms) veya onay metni ister.
- Plan değiştiyse (dosya değişti) yürütme reddedilir ve yeni plan sunulur.

## 5. Durum iletişimi

- **AvailabilityValue** bileşeni: `Available` normal; `Stale` soluk + yaş; `Unknown` "—" + ipucu; `Unavailable` desenli + kısa neden ("Yönetici izni gerekir"); `PermissionRequired` → izin ver bağlantısı.
- Uzun işler: dock üzerinde ince ilerleme halkası + İş Merkezi; iptal her zaman bir tık/tuş uzakta.
- Hata mesajları: ne oldu + kullanıcı ne yapabilir; teknik ayrıntı katlanmış.

## 6. Mikro etkileşimler

- Hover: yüzey 1 adım aydınlanır (renk), hareket yok.
- Basma: ölçek 0,98 (snappy yay), bırakınca geri.
- Seçim: `signal` rengi kenar veya nokta; dolgu değil.
- Sürükle-bırak (Dock sırası, workspace öğeleri, node editörü): yerçekimli yay, bırakma hedefi önizlemesi; klavye alternatifi (`Ctrl+↑/↓`).

## 7. Çok pencere ve masaüstü davranışı

- Ana pencere kapatılınca: ilk seferde "tepside çalışmaya devam et / tamamen çık" sorusu, seçim hatırlanır.
- Island: tam ekran uygulamada gizlenir; sürüklenebilir; konum monitör bazında hatırlanır; tıklama ile genişler, `Esc`/dış tık ile daralır.
- Command palette: odak kaybedince kapanır; çoklu monitörde imlecin bulunduğu monitörde açılır.

## 8. Erişilebilirlik

- Tüm etkileşimli öğeler etiketli (ARIA), odak sırası mantıklı, odak halkası 2 px `signal` + offset.
- Hedef boyutu ≥ 32×32 px (Dock ≥ 40).
- Ekran okuyucu: canlı metrikler `aria-live="off"`; yalnız eşik uyarıları `polite`.
- Renk tek başına anlam taşımaz.

## 9. Dil

- Türkçe ve İngilizce eşit; tüm metinler i18n anahtarları ile (ICU MessageFormat, çoğullar).
- Türkçe büyük harf dönüşümü `toLocaleUpperCase('tr-TR')`; arama normalizasyonu `İ/i/ı/I` eşdeğerliğini ele alır.
- Tarih/saat/sayı `Intl` ile; 24 saat varsayılan (tr), kullanıcı değiştirebilir.
