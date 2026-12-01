# Sistem veri kaynakları (Phase 03 araştırması ve kararları)

Kapsam: Windows 11 (26H2, derleme 26300; Türkçe), standart kullanıcı (`asInvoker`), WebView2 + Tauri 2. Her kaynak **salt okunur** kullanılır. Ölçüm maliyetleri bu makinede (Ryzen 7 7735HS, 16 mantıksal işlemci) `system_get_status.lastCostMs` ile ölçüldü; değerler tek örnekleme turunun süresidir.

## 1. Seçilen kaynaklar

| Veri | Kaynak | İzin | Doğruluk | Maliyet (ölçülen) | Uyumluluk | Hata davranışı | Lisans / dağıtım |
|---|---|---|---|---|---|---|---|
| CPU toplam / çekirdek / frekans | PDH `\Processor Information(*)\% Processor Utility`, `% Processor Time`, `% Processor Performance`, `Processor Frequency` (`PdhAddEnglishCounterW`) | yok | Görev Yöneticisi ile aynı sayaç; oranlı sayaç ilk örnekte değer vermez (WARMING_UP) | ~0,5 ms | Win 8+; İngilizce yol yerelleştirmeden etkilenmez | sayaç yok → UNSUPPORTED; toplama hatası → ERROR | Windows API |
| CPU modeli, çekirdek | Kayıt `HARDWARE\DESCRIPTION\System\CentralProcessor\0` (okuma), `GetLogicalProcessorInformationEx`, `GetActiveProcessorCount` | yok | kesin | < 1 ms, bir kez | tüm sürümler | eksik alan → null | Windows API |
| CPU sıcaklığı | — | — | — | — | — | **UNSUPPORTED** (aşağıda §2) | — |
| Bellek | `GlobalMemoryStatusEx`, `GetPerformanceInfo`, PDH `\Memory\Standby Cache*`, `Modified Page List Bytes`, `Free & Zero Page List Bytes` | yok | Kullanılan = toplam − kullanılabilir (Görev Yöneticisi "Kullanımda" tanımı); süreç toplamı değildir | ~0,2 ms | tüm sürümler | ERROR / UNSUPPORTED | Windows API |
| Bellek modülleri, anakart, BIOS | SMBIOS `GetSystemFirmwareTable('RSMB')` tip 0/1/2/16/17 | yok | ürün yazılımının bildirdiği kadar | < 1 ms, bir kez | UEFI/BIOS'a bağlı | modül yok → UNSUPPORTED | Windows API |
| GPU listesi, bellek kapasitesi | DXGI `CreateDXGIFactory1` → `EnumAdapters1` (yazılım bağdaştırıcısı hariç) | yok | kesin | ~10 ms, bir kez | her üretici | GPU yok → UNSUPPORTED | Windows API |
| GPU kullanımı, VRAM kullanımı | PDH `\GPU Engine(*)\Utilization Percentage`, `\GPU Adapter Memory(*)\Dedicated/Shared Usage` | yok | Görev Yöneticisi ile aynı kaynak; **en yoğun motor**, motorlar toplanmaz | ~8 ms (çok sayıda örnek) | WDDM 2.x | sayaç yok → UNSUPPORTED | Windows API |
| GPU sıcaklık, güç, saat, yavaşlama eşiği | NVML (`System32\nvml.dll`, `LOAD_LIBRARY_SEARCH_SYSTEM32`) — yalnız okuma fonksiyonları | yok | sürücünün bildirdiği | < 1 ms | NVIDIA sürücüsü; diğer üreticiler → UNSUPPORTED | DLL/fonksiyon yok → UNAVAILABLE/UNSUPPORTED | sürücüyle gelir; S paketlemez, indirmez |
| Birimler (kapasite) | `GetLogicalDriveStringsW`, `GetDriveTypeW`, `GetVolumeInformationW`, `GetDiskFreeSpaceExW` | yok | kesin | < 1 ms (10 sn'de bir) | tüm sürümler | ağ sürücüsü sorgulanmaz (bloklanabilir) → UNAVAILABLE | Windows API |
| Fiziksel disk kimliği, SSD/HDD, boyut | `CreateFileW(\\.\PhysicalDriveN, 0 erişim)` + `IOCTL_STORAGE_QUERY_PROPERTY` (device, seek penalty), `IOCTL_DISK_GET_DRIVE_GEOMETRY_EX` | yok (erişim hakkı 0) | kesin | < 5 ms (60 sn'de bir) | tüm sürümler | ERROR_ACCESS_DENIED → PERMISSION_DENIED | Windows API |
| Disk sıcaklığı, NVMe aşınma/yedek | `StorageDeviceTemperatureProperty`, `StorageDeviceProtocolSpecificProperty` (NVMe log 0x02) | yok (bu makinede çalıştı) | sürücünün bildirdiği | < 5 ms | NVMe; SATA → UNSUPPORTED | ret → PERMISSION_DENIED / UNSUPPORTED | Windows API |
| Disk etkinliği | PDH `\PhysicalDisk(*)\Disk Read/Write Bytes/sec`, `% Idle Time`, `Avg. Disk sec/Transfer` | yok | Görev Yöneticisi "Etkin süre" = 100 − boşta | ~0,2 ms | tüm sürümler | ilk örnek WARMING_UP | Windows API |
| Ağ | IP Helper `GetIfTable2` (64 bit bayt sayaçları, tür, bağlantı hızı) | yok | sayaç farkından; geri giden sayaç = sıfırlama → WARMING_UP | ~2,5 ms | Vista+ | — | Windows API |
| Süreçler | `NtQuerySystemInformation(SystemProcessInformation)` (tek çağrı: zamanlar, bellek, iş parçacıkları) | yok | CPU zaman tabanlı, tüm mantıksal işlemcilere normalize | ~3–6 ms kararlı durumda; ilk geçişte sürüm bilgisi okuma (bütçe 12/geçiş) | tüm sürümler | ERROR | ntdll (belgelenmiş Wdk imzası) |
| Süreç yolu / yayıncı / hesap | `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)`, `QueryFullProcessImageNameW`, sürüm kaynağı, `OpenProcessToken(TOKEN_QUERY)` | yok (korumalı süreçlerde ret) | kesin | yalnız istek üzerine | tüm sürümler | ret → "ayrıntılar sınırlı" | Windows API |
| Servisler | SCM `OpenSCManagerW(SC_MANAGER_ENUMERATE_SERVICE)` + `EnumServicesStatusExW`; başlangıç türü/konum kayıttan (okuma) | yok | kesin | ~9 ms (30 sn'de bir, yavaş iş parçacığı) | tüm sürümler | ERROR | Windows API |
| Portlar | `GetExtendedTcpTable` / `GetExtendedUdpTable` (`*_OWNER_PID`) | yok | kesin; uzak adres toplanmaz | ~2,7 ms | tüm sürümler | ERROR | Windows API |
| Docker | Docker Engine API, yerel `\\.\pipe\docker_engine`, yalnız 4 sabit GET yolu | docker-users grubu | Engine'in bildirdiği | ~210 ms (yavaş iş parçacığı, 15 sn'de bir) | Docker Desktop | boru yok → notRunning / notInstalled; ret → permissionDenied; zaman aşımı 4 sn | S Docker'ı paketlemez |
| WSL | Kayıt `HKCU\...\Lxss` (okuma) + SafeCommand `wsl.exe --list --running --quiet` (yalnız WSL görünümü açıkken) | yok | kesin | ~77 ms (süreç başlatma, 60 sn'de bir) | WSL 2 | zaman aşımı 6 sn → çalışma durumu "Bilinmiyor" | Windows bileşeni |

## 2. Değerlendirilip seçilmeyenler

| Yöntem | Neden seçilmedi |
|---|---|
| WMI / CIM (`Win32_*`, `MSAcpi_ThermalZoneTemperature`) | COM + WmiPrvSE süreci: her sorguda ayrı süreçte yük, gecikme 50–500 ms; biçimlendirilmiş sayaçlar ilk sorguda bayat. ACPI termal bölgesi çoğu dizüstüde yok ya da yönetici ister. QA'da yalnız **karşılaştırma referansı** olarak kullanıldı. |
| PowerShell / `Get-Counter` / `typeperf` | Sürekli süreç başlatma yasak; sayaç adları yerelleştirilmiş (Türkçe Windows'ta İngilizce adla çalışmaz). |
| ETW (kernel logger) | Kernel oturumu yönetici yetkisi ister; Phase 03 ihtiyaçları PDH/NtQuery ile karşılanıyor. |
| `sysinfo` crate | Tek çatı altında kolay, fakat GPU/NVML, PDH İngilizce sayaçları, SMBIOS, IOCTL sağlık ve durum (Availability) ayrıntısını vermiyor; kendi örnekleme döngüsü var. `windows` crate zaten Tauri bağımlılığı (0.62.2) — yeni üçüncü taraf kod eklenmedi. |
| `nvml-wrapper` crate | Yükleme yolu kontrolü bizde olmalı (yalnız System32); 6 okuma fonksiyonu için ek bağımlılık gereksiz. |
| CPU sıcaklığı için LibreHardwareMonitor / WinRing0 / üretici SDK'ları | Çekirdek sürücüsü (WinRing0 bilinen açıklı sürücü) ve/veya yönetici yetkisi gerektirir → güvenlik modeli dışında. **CPU sıcaklığı UNSUPPORTED.** |
| Fan hızı, PSU telemetrisi | Aynı neden (EC/SMBus erişimi sürücü ister) → UNSUPPORTED. |
| `docker` CLI | Süreç başlatma + kullanıcının bağlam ayarlarını izler (uzak bağlama bağlanabilir). Yerel boru + sabit GET daha dar. `~/.docker/config.json` kimlik bilgisi içerebildiği için okunmaz. |
| Docker kapsayıcı istatistikleri (`/containers/{id}/stats`) | Her kapsayıcı için ~1–2 sn süren ayrı istek; bu fazda okunmuyor (UI'da açıkça belirtiliyor). |
| `wsl.exe --list --verbose` her örnekte | Süreç başlatma; çalışma durumu yalnız görünüm açıkken, 60 sn'de bir. |

## 3. Görev Yöneticisi ile tanım farkları (UI'da açıklanır)
- **CPU toplamı:** Görev Yöneticisi ile aynı "% Processor Utility" (frekansa duyarlı, %100'de kesilir). İşlem CPU'su zaman tabanlıdır; karşılaştırma için "zaman tabanlı kullanım" ayrıca gösterilir.
- **İşlem belleği:** "Bellek" sütunu özel çalışma kümesi (Görev Yöneticisi ile aynı); ayrıntıda çalışma kümesi ve commit ayrı.
- **GPU:** en yoğun motor; ayrık + tümleşik GPU ayrı ayrı.
- **Disk:** kapasite (birim) ve etkinlik (fiziksel disk) ayrı metrikler.
- **Çalışma süresi:** `GetTickCount64` (hızlı başlatma sonrası açılışlar dahil son tam önyüklemeden beri).
