# S — Entegrasyon Yetenekleri

Bu belge, S'nin **gerçekte** hangi veriye nasıl erişebildiğini tanımlar. Buradaki matris dışında bir veri arayüzde gösterilemez. "Doğrulama" sütunu, iddianın nasıl doğrulandığını belirtir:

- **P00-probe**: Phase 00'da bu makinede yönetici olmadan salt okunur yoklama ile doğrulandı.
- **Doc**: Resmi belgeye dayanır; ilgili fazda doğrulanacak.
- **TBD**: Belirsiz; ilgili fazda spike gerekir.

## 1. Sistem metrikleri

| Metrik | Birincil kaynak | Yedek kaynak | İzin | Donanım bağımlılığı | Erişilemezse | Doğrulama |
|---|---|---|---|---|---|---|
| CPU toplam / çekirdek % | `GetSystemTimes` / PDH `\Processor Information(*)\% Processor Utility` | `sysinfo` | Kullanıcı | Yok | `Unknown(TIMEOUT)` | Doc |
| CPU frekansı | PDH `\Processor Information(*)\% Processor Performance` × taban frekans | WMI `Win32_Processor.CurrentClockSpeed` (düşük doğruluk) | Kullanıcı | Yok | Yalnız taban frekans, `Derived` | Doc |
| RAM kullanımı / commit | `GlobalMemoryStatusEx`, `GetPerformanceInfo` | `sysinfo` | Kullanıcı | Yok | — | Doc |
| Disk kullanımı (alan) | `GetDiskFreeSpaceExW` | `sysinfo` | Kullanıcı | Yok | — | Doc |
| Disk I/O hız / etkinlik | PDH `\PhysicalDisk(*)\Disk Read Bytes/sec` vb. | — | Kullanıcı | Yok | `Unknown` | Doc |
| Ağ hızı (arayüz) | `GetIfTable2` delta | PDH `\Network Interface(*)\Bytes Total/sec` | Kullanıcı | Yok | `Unknown` | Doc |
| GPU kullanım % (motor bazlı) | PDH `\GPU Engine(*)\Utilization Percentage` (WDDM, tüm üreticiler) | NVML (NVIDIA) | Kullanıcı | WDDM 2.4+ | `Unavailable(DRIVER_MISSING)` | **P00-probe: sayaç seti mevcut** |
| GPU bellek | PDH `\GPU Adapter Memory(*)\Dedicated Usage` | NVML | Kullanıcı | WDDM | `Unavailable` | **P00-probe: sayaç seti mevcut** |
| NVIDIA GPU sıcaklık / güç / saat | NVML (`nvml.dll`, sürücüyle gelir) | — | Kullanıcı | NVIDIA sürücüsü | `Unavailable(DRIVER_MISSING)` | **P00-probe: nvidia-smi mevcut** (NVML çağrısı Phase 03'te) |
| AMD GPU sıcaklık | ADLX SDK | — | Kullanıcı | AMD Adrenalin | `Unavailable` (ilk sürümde kapsam dışı) | TBD |
| CPU sıcaklığı | ACPI Thermal Zone (WMI `MSAcpi_ThermalZoneTemperature`) | PDH Thermal Zone | **Yönetici** gerekir | Firmware'e bağlı, dizüstülerde çoğu zaman anlamsız | `Unavailable(REQUIRES_ADMIN)` | **P00-probe: WMI "Access denied", PDH çağrısı başarısız** |
| Fan hızları / anakart sensörleri | Kernel sürücüsü (LibreHardwareMonitor sınıfı) | — | Yönetici + sürücü | Yüksek | **Kapsam dışı** — `Unavailable(REQUIRES_ADMIN)`; sürücü yükleme güvenlik riski | Doc |
| Batarya | `GetSystemPowerStatus`, WMI `Win32_Battery` | — | Kullanıcı | Dizüstü | Masaüstünde gizlenir | **P00-probe: batarya mevcut** |
| Güç modu / pil | `PowerRegisterSuspendResumeNotification`, `GetSystemPowerStatus` | — | Kullanıcı | — | — | Doc |
| Tam ekran / oyun durumu | `SHQueryUserNotificationState` (QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN) | Ön plan penceresi monitör kaplama kontrolü | Kullanıcı | — | `Unknown` | Doc |
| Donanım envanteri | WMI (`Win32_Processor`, `Win32_VideoController`, `Win32_DiskDrive`, `MSFT_PhysicalDisk`) | — | Kullanıcı | — | Kısmi | **P00-probe: CPU/GPU adları okundu** |

**ETW**: Gerçek zamanlı süreç başlatma/bitiş ve süreç bazlı ağ için kernel sağlayıcıları **yönetici** gerektirir → ilk sürümde kullanılmaz; süreç değişimi sistem örnekleme farkı ile tespit edilir. Kullanıcı modu ETW sağlayıcıları (ör. kendi performans izlerimiz) Phase 20'de ölçüm için değerlendirilir.

## 2. Süreçler, servisler, portlar

| Veri | Kaynak | İzin | Not |
|---|---|---|---|
| Süreç listesi, CPU, RAM | `sysinfo` / `NtQuerySystemInformation` | Kullanıcı | Diğer kullanıcı/sistem süreçlerinde bazı alanlar `Unavailable(REQUIRES_ADMIN)`. |
| Komut satırı | PEB okuma (`sysinfo`) | Kullanıcı (yalnız aynı kullanıcı süreçleri) | Token içerebilir → gizlilik anahtarı, varsayılan maskeli. |
| Servisler | SCM `EnumServicesStatusExW` | Kullanıcı (salt okunur) | Başlat/durdur PRIVILEGED. |
| TCP/UDP portlar + PID | `GetExtendedTcpTable` / `GetExtendedUdpTable` | Kullanıcı | — |
| Süreç sonlandırma | `TerminateProcess` / WM_CLOSE | Kullanıcı (kendi süreçleri) | Korumalı liste, onay. |

## 3. Geliştirme ortamları

| Entegrasyon | Kaynak | Durum (bu makine, P00) | Erişilemezse |
|---|---|---|---|
| Git | `.git` dosya okuma + Git for Windows `git.exe` (kayıt defterinden konum, sabit argüman, `vet_repo` kapısı; ADR-0014 rev. 2) | git 2.56.1 kurulu | git yoksa veya depo Restricted ise değişiklik sayıları `Unavailable` + neden; dal/HEAD/uzak depolar yine dosyadan |
| Docker | Docker Engine API, named pipe `\\.\pipe\docker_engine` (`bollard`) | Docker Desktop 29.9.3 kurulu; **P00-probe: pipe yok (Engine çalışmıyor)** | `Unavailable(SERVICE_NOT_RUNNING)`; S Docker'ı kendisi başlatmaz (kullanıcı eylemi) |
| WSL | `wsl.exe --list --verbose` (`SafeCommand`, UTF-16LE çıktı) | wsl.exe mevcut | `Unavailable(NOT_INSTALLED)` |
| Node/pnpm/Python/uv/Rust önbellekleri | Bilinen yollar + ortam değişkenleri (`npm config get cache` vb. yerine dosya sistemi + varsayılanlar) | Kurulu | Kategori gizlenir |
| Unity | Proje içi `Library/`, `Temp/`, `%LOCALAPPDATA%\Unity\cache` | TBD | Kategori gizlenir |
| IDE açma | Allowlist: VS Code (`code.cmd`), Cursor, JetBrains Toolbox komutları, Visual Studio (`devenv.exe`) | TBD (Phase 04 keşfi) | Seçenek gösterilmez |
| Terminal | Windows Terminal (`wt.exe -d <path>`) | TBD | `explorer` yedek |
| GitHub | GitHub REST/GraphQL, kullanıcı PAT veya `gh auth token` (izinle) | gh 2.105.0 kurulu | Bölüm devre dışı |

## 4. Yapay zekâ sağlayıcıları

| Sağlayıcı | Okunabilen | Okunamayan → gösterim | Yöntem | Doğrulama |
|---|---|---|---|---|
| **Claude CLI (Claude Code)** | Kurulu sürüm; kullanıcı izniyle yerel oturum transcript'leri (`%USERPROFILE%\.claude\projects\**\*.jsonl`): oturum zamanları, proje dizini, mesaj/araç sayıları | Abonelik limiti, kalan kota, sunucu tarafı ajan durumu → `UNAVAILABLE` | Dosya okuma (salt okunur, izinli) + `claude --version` | Sürüm P00'da okundu (2.1.332); transcript biçimi **resmi kararlı API değildir** → sürüm değişikliğine karşı toleranslı ayrıştırıcı, Phase 07 spike |
| **OpenAI Codex CLI** | Kurulu ise sürüm; yerel oturum kayıtları (ör. `~/.codex/sessions`) | Limitler → `UNAVAILABLE` | Aynı | TBD (P00'da kurulu değil) |
| **ChatGPT (tüketici uygulaması)** | — | Sohbet geçmişi, kullanım, limit → `UNAVAILABLE` (resmi API yok) | Yalnızca kısayol/başlatıcı | Doc |
| **OpenAI API** | Kullanıcı anahtarıyla istek; kullanım/maliyet yalnız **admin anahtarı** ile Usage/Costs API | Normal anahtarla maliyet → `UNAVAILABLE` | HTTPS | Doc |
| **Anthropic API** | Kullanıcı anahtarıyla istek; yanıt başına token sayısı; organizasyon kullanım/maliyet yalnız **Admin API anahtarı** ile | Aksi halde `UNAVAILABLE` | HTTPS | Doc |
| **Gemini API** | Kullanıcı anahtarıyla istek; yanıt token sayısı | Faturalama → `UNAVAILABLE` (Cloud Billing ayrı entegrasyon) | HTTPS | Doc |
| **DeepSeek API** | İstek; hesap bakiyesi uç noktası (belgelenmiş) | — | HTTPS | Doc, Phase 07'de doğrulanacak |
| **Yerel modeller** | Ollama (`http://localhost:11434/api/*`), LM Studio (OpenAI uyumlu `localhost`) | Servis çalışmıyorsa `Unavailable(SERVICE_NOT_RUNNING)` | HTTP localhost | TBD |

> **Kural:** S'nin kendi başlattığı API istekleri için token sayıları **ölçülmüş** (`Measured`) kabul edilir; maliyet, yalnızca kullanıcının girdiği veya sağlayıcının yayımladığı fiyat tablosundan **türetilmiş** (`Derived`) olarak, kaynağı ve tarihiyle gösterilir.

## 5. Masaüstü entegrasyonu

| Yetenek | Kaynak | İzin | Not |
|---|---|---|---|
| Global kısayol | `tauri-plugin-global-shortcut` (`RegisterHotKey`) | Kullanıcı | Kayıt başarısızsa çakışma bildirilir. |
| Pencere numaralandırma / konum | `EnumWindows`, `GetWindowPlacement`, `SetWindowPlacement`, `MonitorFromWindow` | Kullanıcı | Yükseltilmiş (admin) süreçlerin pencereleri UIPI nedeniyle taşınamaz → `Unavailable(REQUIRES_ADMIN)`. |
| Ön plan uygulaması (Timeline) | `GetForegroundWindow` + `GetWindowThreadProcessId` (örnekleme, ör. 5 sn) veya `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` | Kullanıcı + opt-in | Tuş/fare girdisi okunmaz. Boşta süresi: `GetLastInputInfo` (yalnız zaman damgası). |
| Sistem tepsisi | Tauri tray | Kullanıcı | — |
| Başlangıçta çalıştırma | `tauri-plugin-autostart` (HKCU Run) | Kullanıcı, opt-in | — |
| Bildirimler | `tauri-plugin-notification` | Kullanıcı | Odak modunda bastırılabilir. |
| Geri Dönüşüm Kutusu | `IFileOperation` (`FOFX_RECYCLEONDELETE`) | Kullanıcı | Ağ sürücülerinde geri dönüşüm yoktur → kalıcı silme uyarısı. |
| Takvim | ICS dosyası içe aktarımı | Kullanıcı | Çevrimiçi takvimler Phase 10'da ayrı karar. |
