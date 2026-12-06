<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="design/brand/final/s-logo-on-dark.svg">
    <img src="design/brand/final/s-logo-on-light.svg" alt="S logosu" width="96" height="96">
  </picture>
</p>

<h1 align="center">S — Personal Command Center</h1>

<p align="center"><strong>Bütün dijital çalışma alanınız, tek ve sakin bir yerde.</strong></p>

<p align="center">
  Windows için local-first, mekânsal bir kişisel komuta merkezi. Projelerinizi, donanımınızı, çalışma alanlarınızı,
  yapay zekâ araçlarınızı ve dijital iş akışlarınızı tek bir masaüstü deneyiminden yönetin.
</p>

<p align="center">
  <a href="LICENSE"><img alt="Lisans: Apache 2.0" src="https://img.shields.io/badge/license-Apache_2.0-blue"></a>
  <img alt="Platform: Windows 11" src="https://img.shields.io/badge/platform-Windows_11-0078D4">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024_edition-B7410E">
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-24C8DB">
  <img alt="TypeScript" src="https://img.shields.io/badge/TypeScript-6-3178C6">
  <img alt="React 19" src="https://img.shields.io/badge/React-19-61DAFB">
  <img alt="Durum: alpha" src="https://img.shields.io/badge/status-alpha-orange">
  <a href="https://github.com/ErdemYy/S/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/ErdemYy/S/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/ErdemYy/S/releases"><img alt="Son ön sürüm" src="https://img.shields.io/github/v/release/ErdemYy/S?include_prereleases&label=pre-release"></a>
</p>

<p align="center"><a href="README.md">English</a> · <a href="README.tr.md">Türkçe</a></p>

<p align="center"><img src="docs/assets/screenshots/system-hardware.webp" alt="Çalıştığı bilgisayarın canlı CPU verisini gösteren S Donanım Laboratuvarı" width="900"></p>

> [!WARNING]
> **S beta aşamasındadır (`v0.9.0-beta.2`).** Native kabuk, System Engine, Projeler, Çalışma alanları, Depolama, AI Center, Knowledge, Otomasyon motoru, Timeline & Focus, S Assistant, Sistem Atlası, native S Island ve Windows Kontrol Merkezi gerçektir; diğer ekranların çoğu
> **açıkça "Demo verisi" etiketli etkileşimli prototiplerdir**. Uyumsuz değişiklikler olacaktır. Üretim kullanımına hazır değildir.

## S nedir?

S; projeler, geliştirme ortamları, sistem sağlığı, depolama, bilgi, otomasyonlar ve yapay zekâ araçlarını klavyeyle
hızlı kullanılan, sakin ve mekânsal bir masaüstü uygulamasında birleştirir: yüzen bir Dock, komut paleti ve dilerseniz
düz 2D liste olarak da kullanabileceğiniz 3D "odalar".

İlkeler: **gerçek veri ya da dürüst bir "kullanılamıyor" (asla uydurma sayı yok)** · local-first · erişimden önce izin
· yazmadan önce salt okuma · makineyi yormayan · özgün tasarım.

## Özellikler

### Bugün çalışanlar (native, gerçek veri)

| Alan | Çalışan |
|---|---|
| Native Windows uygulaması | Tauri 2 + Rust; özel başlık çubuğu, pencere konumu geri yükleme (çoklu monitör güvenli), tek örnek, sistem tepsisi, "tepside çalış / çık" seçimi |
| System Engine (salt okunur) | Canlı **CPU** (Görev Yöneticisi sayacı, mantıksal işlemci başına, frekans), **RAM** (kullanılan, kullanılabilir, commit, önbellek, modüller), **GPU** (DXGI/PDH ile her üretici; sürücünün NVML'i ile NVIDIA sıcaklık/güç/saat), **diskler** (birim kapasitesi, fiziksel disk etkinliği, NVMe sağlığı), **ağ** (bağdaştırıcılar, bağlantı hızı, trafik) |
| İşlemler · Servisler · Portlar | Salt okunur süreç listesi (arama, sıralama, gruplama, istek üzerine ayrıntı), Windows servisleri, sahibi olan işlemle yerel dinleyen TCP/UDP uç noktaları |
| Docker · WSL | Docker Engine durumu, kapsayıcılar, imajlar, birimler (yalnız yerel motor, yalnız GET); WSL dağıtımları ve çalışma durumu |
| Geçmiş ve uyarılar | Bellekte 15 dk ve 24 sa geçmiş, isteğe bağlı diskte 5 dk ortalamalar (varsayılan 7 gün); süre, histerezis ve bekleme süresiyle kural tabanlı uyarılar |
| İzin Merkezi | Her sistem veri kaynağı: ne, neden, hangi Windows mekanizması; her biri kapatılabilir; sınırlı güvenlik günlüğü |
| Projects Engine | İzin verdiğiniz klasörlerde proje keşfi, teknoloji tespiti, git durumu (dosya okuma + doğrulanmış sabit argümanlı `git.exe`), süreç → proje ilişkisi, tipli başlatıcılarla denetlenen açma/başlatma |
| Çalışma alanları | Kayıtlı uygulama setleri, monitörler arası gerçek pencere düzeni (DPI duyarlı), düzen kayıtları, Layout Studio; başlatma/yerleştirme yalnız tek kullanımlık onaydan sonra; pencere başlığı ve içeriği okunmaz |
| Günlük kabuk | SQLite'ta ayarlar, Focus zamanlayıcısı, yüzen **S Dock**, uygulama içi **S Command** (Ctrl+K), açık/koyu tema, Türkçe/İngilizce |

S'nin güvenle okuyamadığı değerler **Desteklenmiyor / Kullanılamıyor / İzin gerekli** olarak gösterilir — örneğin
Windows'un çekirdek sürücüsü veya yönetici yetkisi olmadan sunmadığı CPU sıcaklığı ve fan hızı.

### Önizleme, prototip ve planlananlar

14 ekranın hepsi mevcut ve etkileşimlidir, ancak **bir ekranın bulunması onun native bir motora bağlı olduğu anlamına
gelmez**. Motoru olmayan ekranlarda "Demo verisi" etiketi görünür.

| Özellik | Durum |
|---|---|
| Depolama analizi ve temizlik | **Gerçek** — izinli kökler, yalnız meta veri taraması, geliştirici artefaktları; temizlik doğrulanmış önizlemedir (hiçbir şey silinmez) |
| AI araç oturumları ve entegrasyonları | **Gerçek, sınırlı** — Claude Code resmî hook'larla (isteğe bağlı, önizlemeli); Codex hook'ları hazır ama **doğrulanmadı**; Antigravity yalnız süreç; Gemini CLI desteklenmiyor; Ollama yalnız siz yerel sunucuya bağlanırsanız. Yalnız meta veri — istem, transcript veya kullanım kotası yok |
| Bilgi indeksleme | **Gerçek** — yalnız izin verdiğiniz klasör, dosya veya projeler (meta veri önizlemesi + onay); Türkçe katlamalı yerel FTS5 arama, notlar, belirtilmiş bağlantı grafiği; PDF/Office yalıtılmış yardımcıda ayrıştırılır. OCR yok, embedding yok, hiçbir şey bilgisayardan çıkmaz |
| Otomasyon motoru | **Gerçek** — kapalı tipli tetikleyici, koşul ve eylem seti (shell, yol, URL veya silme yok), kuru çalıştırma, bir şey açan her çalıştırma için tek kullanımlık onay, iptal, çalıştırma geçmişi |
| Timeline ve Focus | **Gerçek** — native Focus oturumları (monoton süre; uyku ve saat değişiklikleri sayılmaz), S'nin kendi kayıtlarından gün/hafta/ay zaman çizelgesi, puansız açıklanabilir özetler; "gözlenmedi" asla sıfır gösterilmez. İsteğe bağlı ön plan uygulama gözlemcisi varsayılan kapalı (önizlemeli onay; yalnız uygulama adı — başlık, tuş, ekran, URL veya içerik asla) |
| S Assistant | **Gerçek** — Yerel Zekâ (S'nin kendi verisi üzerinde deterministik TR/EN niyetler, model gerekmez); isteğe bağlı Ollama (yalnız loopback) veya kendi anahtarınla OpenAI / Anthropic / Gemini / OpenAI uyumlu (anahtar yalnız Windows Credential Manager'da). Her dış gönderim önizlenir ve onaylanır; varsayılan olarak hiçbir şey paylaşılmaz. Eylemler yalnız tek kullanımlık onay kartlarıyla. Gerçek bulut sağlayıcıları henüz uçtan uca doğrulanmadı (manuel) |
| Bağımsız native S Island | Pencere içi prototip · planlandı (Phase 13) |

<details>
<summary><strong>Diğer ekran görüntüleri</strong></summary>

| | |
|---|---|
| <img src="docs/assets/screenshots/home.webp" alt="Canlı sistem satırıyla Home"> Home — sistem satırı canlı; projeler ve görevler demo verisi | <img src="docs/assets/screenshots/command.webp" alt="S Command paleti"> S Command (Ctrl+K) |
| <img src="docs/assets/screenshots/projects.webp" alt="Projeler (demo)"> Projeler (prototip, demo verisi) | <img src="docs/assets/screenshots/workspaces.webp" alt="Çalışma alanı 3D oda (demo)"> Çalışma alanları (prototip) |
| <img src="docs/assets/screenshots/ai-center.webp" alt="AI Center ofis (demo senaryo)"> AI Center (prototip, demo senaryo) | <img src="docs/assets/screenshots/storage.webp" alt="Depolama haritası (demo ağacı)"> Depolama (prototip, demo ağacı) |
| <img src="docs/assets/screenshots/automations.webp" alt="Otomasyon stüdyosu (prototip)"> Otomasyonlar (prototip editör) | |

Bütün görüntüler gerçek uygulamadan alındı (release derleme, İngilizce, koyu tema, 1920×1080, izole test profili).
</details>

## Kurulum ve çalıştırma

Henüz **imzalı kurulum paketi veya hazır EXE yok**; `v0.9.0-beta.2` bir kaynak kodu sürümüdür. Kendiniz derleyin:

**Gereksinimler:** Windows 10/11 x64 · [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)
(Windows 11'de kurulu gelir) · MSVC araç zinciriyle Rust stable · Visual Studio 2022 Build Tools (C++ iş yükü, Windows
SDK) · Node.js 22+ · pnpm (`apps/desktop/package.json` içindeki `packageManager` ile sabitlenmiştir; `corepack enable` kurar).

```powershell
git clone https://github.com/ErdemYy/S.git
cd S\apps\desktop
pnpm install
pnpm tauri build --no-bundle      # release derleme → ..\..\target\release\S.exe
..\..\target\release\S.exe
```

Anında yenilemeli geliştirme: `pnpm app:dev`. Ayrıntı: [CONTRIBUTING.md](CONTRIBUTING.md), [docs/ENVIRONMENT.md](docs/ENVIRONMENT.md).

S verilerini `%APPDATA%\app.s.desktop\s.db` (SQLite) içinde tutar ve hiçbir zaman yönetici yetkisi istemez.

## Mimari

```
apps/desktop/            Tauri 2 uygulaması: tipli IPC kabuğu (Rust) + ön yüz (TypeScript; canlı System ekranında React)
crates/s-core            ortak tipler: hatalar, Metric/Availability, tercih şeması (I/O yok)
crates/s-persistence     SQLite (gömülü), sürümlü migration'lar, geçmiş ve audit tabloları
crates/s-security        SafeCommand izin listesi, veri kaynağı politikası, audit, redaksiyon
crates/s-system          salt okunur telemetri: tek adaptif örnekleyici, Windows collector'ları, geçmiş, sağlık kuralları
crates/s-projects        proje keşfi, teknoloji tespiti, git durumu, tipli başlatıcılar
crates/s-window          monitör topolojisi, başlıksız pencere envanteri, kimlik doğrulamalı yerleştirme
crates/s-workspaces      çalışma alanı kayıtları, plan → onay → başlat/yerleştir, düzen kayıtları
crates/s-storage         izinli metadata taraması, boyut ağacı, geliştirici artefaktları, doğrulanmış temizlik önizlemesi
crates/s-ai              AI araç tespiti, onaylı hook kurulumu, kullanıcıya özel yerel olay kanalı, gözlemlenen oturum meta verisi
design/                  tasarım token'ları, marka varlıkları, fontlar (OFL), onaylı etkileşimli prototip
docs/                    mimari, güvenlik, IPC sözleşmeleri, ADR'ler, faz raporları
```

Ayrıntı: [Belge dizini](docs/INDEX.tr.md) · [Mimari](docs/ARCHITECTURE.md) · [IPC](docs/IPC_CONTRACTS.md) · [Veri kaynakları](docs/SYSTEM_DATA_SOURCES.md) · [ADR'ler](docs/adr/README.md).

## Güvenlik ve gizlilik

- **Local-first.** Hesap yok, bulut yok, hiçbir yere telemetri gönderilmez.
- **En az yetki.** Normal kullanıcı olarak çalışır (`asInvoker`); yönetici yetkisi istemez, Windows güvenlik ayarlarını değiştirmez.
- **En az ve onaylı eylem.** Sistem verisi salt okunur. S işlem sonlandırmaz, servis değiştirmez, Docker veya WSL
  başlatmaz; kendi veri klasörü dışında hiçbir yere yazmaz. Projeleri yalnız tipli başlatıcılarla açar, çalışma alanı
  uygulamalarını yalnız tek kullanımlık açık onaydan sonra başlatır/yerleştirir; pencerelerinizi kapatmaz/küçültmez.
- **Toplanmayanlar:** komut satırları, ortam değişkenleri, işlem belleği, pencere başlıkları, paket içerikleri, uzak IP
  adresleri, Docker birim içerikleri.
- **Ön yüz güvenilmezdir.** Her IPC girdisi Rust'ta doğrulanır; ön yüz yol, program, komut satırı veya pencere tanıtıcısı
  göndermez. Dış programlar yalnız tipli argümanlı izin listesinden başlar (`cmd /c` ve PowerShell yok); kullanıcının
  seçtiği programlar doğrulama kapısından ve açık onaydan geçmelidir.

Ayrıntı: [Güvenlik modeli](docs/SECURITY_MODEL.md) · güvenlik açığı bildirimi: [SECURITY.md](SECURITY.md).

## Performans

Geliştirme makinesinde (Ryzen 7 7735HS, RTX 4050 Laptop GPU, 16 GB, Windows 11) release derlemeyle ölçüldü:

| Senaryo | CPU (tüm süreç ağacı) | Bellek (özel çalışma kümesi) |
|---|---|---|
| Home, canlı sistem satırı | ~%0,08 | ~114 MB |
| System Donanım (3D + 1 sn telemetri) | ~%0,2 | ~159 MB |
| Küçültülmüş | ~%0,08, 0 kare | — |
| Tepside (WebView yok edilmiş) | %0 | ~26 MB commit |

Sıcak açılışta ilk ekran ≈ 0,85 sn. Yöntem ve bütçeler: [PERFORMANCE_BUDGET](docs/PERFORMANCE_BUDGET.md). Sizdeki değerler farklı olacaktır.

## Yol haritası

Phase 00–11 (temel, marka, onaylı prototip, native kabuk, System Engine, Projects Engine, Çalışma alanları, Storage
Intelligence, AI Center, Knowledge Engine, Automation Engine, Timeline & Focus, S Assistant) tamamlandı. Sıradaki: **Phase 12 — Unified System Atlas & Spatial Experiences**. Tam plan: [ROADMAP](ROADMAP.md) · ayrıntılı faz planı: [docs/ROADMAP.md](docs/ROADMAP.md).

## Katkı

Issue ve pull request'ler memnuniyetle karşılanır — önce [CONTRIBUTING.md](CONTRIBUTING.md) ve [Davranış Kuralları](CODE_OF_CONDUCT.md)'nı okuyun.

## Lisans

[Apache License 2.0](LICENSE) ile lisanslanmıştır. Üçüncü taraf bileşenler için [NOTICE](NOTICE) ve
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) dosyalarına bakın (fontlar SIL Open Font License 1.1 altındadır).

Apache Lisansı, **S adı ve logosu** üzerinde marka hakkı vermez. S bağımsız bir projedir; Apache Software Foundation,
Microsoft, NVIDIA, Docker veya Tauri ile bağlantılı değildir ve onlar tarafından onaylanmamıştır.
