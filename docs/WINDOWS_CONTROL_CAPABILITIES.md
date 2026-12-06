# Windows Control Capabilities (Phase 14 araştırması)

- **Tarih:** 2026-12-05
- **Kapsam:** Windows 10 22H2 / Windows 11 (23H2–24H2), x64, paketlenmemiş (unpackaged) Win32 uygulaması, normal kullanıcı yetkisi (`asInvoker`).
- **Kaynak:** Microsoft Learn (Win32 / WinRT) belgeleri. Belgelenmemiş COM arayüzü, kayıt defteri hilesi, DLL enjeksiyonu ve güvenlik mekanizması atlatma **kullanılmaz**.
- **Kural:** Resmî API'si olmayan veya yalnız yönetici yetkisiyle çalışan kontrol için S yalnız ilgili Windows Ayarları sayfasını açar. Bunu "gerçek kontrol" olarak göstermez.

Gösterim: **K** = S doğrudan kontrol eder · **O** = yalnız okur · **Y** = Windows Ayarları'na yönlendirir · **—** = bu fazda yok.

## 1. Ses
| Kontrol | API | Yetki / sınır | Algılama ve yedek | S |
|---|---|---|---|---|
| Ana ses, sessize alma | Core Audio `IAudioEndpointVolume` (Phase 13 `s-desk`) | Normal kullanıcı | Varsayılan çıkış aygıtı yoksa `unavailable` | K |
| Uygulama ses oturumları, uygulama sesi ve sessize alma | `IAudioSessionManager2` → `IAudioSessionEnumerator` → `IAudioSessionControl2` + `ISimpleAudioVolume` | Normal kullanıcı. Oturum kimliği (`GetSessionInstanceIdentifier`) + PID her işlemde yeniden doğrulanır | Oturum kapanmış veya PID değişmişse `stale` hatası | K |
| Çıkış ve giriş aygıtı envanteri, durum | `IMMDeviceEnumerator::EnumAudioEndpoints` (render + capture), `IMMNotificationClient` | Normal kullanıcı. Giriş aygıtı yalnız adı ve durumuyla listelenir; **mikrofon açılmaz** | — | O |
| Varsayılan çıkış/giriş aygıtını değiştirme | **Resmî API yok** (bilinen yol belgelenmemiş `IPolicyConfig`) | — | `ms-settings:sound` | Y |

## 2. Ekran
| Kontrol | API | Yetki / sınır | Algılama ve yedek | S |
|---|---|---|---|---|
| Monitör envanteri: ad, çözünürlük, yenileme hızı, DPI, birincil, yön | `QueryDisplayConfig` + `DisplayConfigGetDeviceInfo` (hedef dostu adı, iç/dış bağlantı), `EnumDisplaySettingsExW`, `GetDpiForMonitor` | Normal kullanıcı | Dahili panel: `outputTechnology` = INTERNAL / DISPLAYPORT_EMBEDDED / UDI_EMBEDDED | O |
| Dahili panel parlaklığı | WMI `root\wmi` `WmiMonitorBrightness` (okuma) / `WmiMonitorBrightnessMethods.WmiSetBrightness` | Normal kullanıcı; sürücü desteği gerekir | Sınıf yoksa `unsupported` | K |
| Harici monitör parlaklığı | Monitor Configuration API (DDC/CI): `GetPhysicalMonitorsFromHMONITOR`, `GetMonitorCapabilities` (`MC_CAPS_BRIGHTNESS`), `Get/SetMonitorBrightness` | Normal kullanıcı. Birçok monitör MCCS'yi eksik uygular; I²C çağrısı yavaş (yüzlerce ms) | Yetenek yoksa veya çağrı başarısızsa `unsupported` + neden | K |
| Çözünürlük, yenileme hızı, yön | `EnumDisplaySettingsExW` (desteklenen kipler) + `ChangeDisplaySettingsExW` (`CDS_TEST` ile önce sınanır) | Normal kullanıcı. Siyah ekran riski | Önce `CDS_TEST`; uygula → **15 sn içinde onaylanmazsa önceki kipe dön**; S kapanırsa geri dönüş çalışmaz (bu yüzden kalıcı kayıt yok: `CDS_UPDATEREGISTRY` kullanılmaz, kip yeniden başlatmada sıfırlanır) | K (onaylı) |
| Çoğalt / genişlet | `SetDisplayConfig(SDC_TOPOLOGY_CLONE / EXTEND | SDC_APPLY)` | Normal kullanıcı | Tek monitörde `unsupported`. Yanlış topoloji kullanıcıyı ekransız bırakabilir; aynı 15 sn geri dönüş (`SDC_TOPOLOGY_SUPPLIED` ile önceki yol/kip) | K (onaylı) |
| Gece ışığı, HDR | Resmî API yok | — | `ms-settings:nightlight`, `ms-settings:display-hdr` | Y |

## 3. Ağ
| Kontrol | API | Yetki / sınır | Algılama ve yedek | S |
|---|---|---|---|---|
| Bağdaştırıcılar, tür (Wi-Fi/Ethernet), durum, yerel IP, trafik özeti | `GetAdaptersAddresses`, `GetIfTable2` (System Engine'in mevcut ağ verisi yeniden kullanılır) | Normal kullanıcı | — | O |
| Bağlantı durumu (internet var mı) | `INetworkListManager::GetConnectivity` | Normal kullanıcı | — | O |
| Bağlı Wi-Fi adı (SSID), sinyal, kullanılabilir ağlar | Native Wifi `WlanQueryInterface(wlan_intf_opcode_current_connection)`, `WlanGetAvailableNetworkList` | **Windows 11 24H2+: kesin konum izni gerekir.** İzin yoksa `ERROR_ACCESS_DENIED`; S izni kendisi açmaz | `permissionRequired` + `ms-settings:privacy-location` | O |
| Bilinen ağa bağlanma | `WlanConnect` (yalnız **kayıtlı profil**, `wlan_connection_mode_profile`) | Normal kullanıcı; parola okunmaz/sorulmaz | Profil yoksa `ms-settings:network-wifi` | K (onaylı) |
| Wi-Fi bağlantısını kesme | `WlanDisconnect` | Normal kullanıcı | Yüksek risk: aktif uzak bağlantılar uyarısı | K (yüksek risk onaylı) |
| Wi-Fi radyosu aç/kapat | WinRT `Windows.Devices.Radios` (`Radio.RequestAccessAsync`, `SetStateAsync`) | Paketlenmemiş uygulamada erişim çalışma zamanında sorulur; donanım anahtarı/politika reddedebilir | `RequestAccessAsync` ≠ `Allowed` → `unsupported` + `ms-settings:network-wifi`; sonuç `State` yeniden okunarak doğrulanır | K (onaylı) |
| VPN | Yalnız bağlantı durumu (bağdaştırıcı türü) | — | `ms-settings:network-vpn` | O / Y |
| Parola okuma, paket yakalama, güvenlik duvarı kapatma | **Yasak** | — | — | — |

## 4. Bluetooth ve aygıtlar
| Kontrol | API | Yetki / sınır | Algılama ve yedek | S |
|---|---|---|---|---|
| Bluetooth radyosu durumu, aç/kapat | `Windows.Devices.Radios` (`RadioKind::Bluetooth`) | Yukarıdakiyle aynı | Radyo yoksa `unavailable` | K (onaylı) |
| Eşleştirilmiş/bağlı aygıtlar, tür | `Windows.Devices.Enumeration.DeviceInformation` (`BluetoothDevice::GetDeviceSelectorFromPairingState(true)`, `System.Devices.Aep.IsConnected`) | Normal kullanıcı | — | O |
| USB ve diğer aygıtlar (klavye, fare, ses) | `DeviceInformation` (`DeviceClass` / arayüz sınıfları); **dosya sistemi taranmaz** | Normal kullanıcı | — | O |
| Aygıt pili | Resmî genel API yalnız BLE GATT Battery Service (bağlantı açmayı gerektirir) | Klasik Bluetooth için belgelenmiş özellik yok | Bilinmiyorsa **gösterilmez** (tahmin yok) | — |
| Eşleştirme | `DeviceInformationPairing.PairAsync` (Windows'un kendi onay arayüzü) | — | Bu fazda `ms-settings:bluetooth` | Y |
| Bağlantıyı kesme | Klasik ses/HID aygıtları için resmî kullanıcı modu API yok | — | `ms-settings:bluetooth` | Y |

## 5. Güç
| Kontrol | API | Yetki / sınır | Algılama ve yedek | S |
|---|---|---|---|---|
| Pil, şarj, AC, kalan süre | `GetSystemPowerStatus` (Phase 13) | Normal kullanıcı | Pil yoksa gösterilmez | O |
| Güç planı listesi, etkin plan | `PowerEnumerate(ACCESS_SCHEME)`, `PowerGetActiveScheme`, `PowerReadFriendlyName` | Normal kullanıcı | — | O |
| Güç planı seçimi | `PowerSetActiveScheme` | Normal kullanıcı (yönetici politikası reddedebilir) | Hata → `ms-settings:powersleep` | K (onaylı) |
| Güç modu (Windows 11 "En iyi verim") | `PowerGetEffectiveOverlayScheme` (okuma); yazma API'si kısıtlı | — | `ms-settings:powersleep` | O / Y |
| Kilitle | `LockWorkStation` | Normal kullanıcı | — | K (onaylı) |
| Uyku / hazırda beklet | `SetSuspendState(hibernate, force=FALSE, …)`, `IsPwrHibernateAllowed` / `IsPwrSuspendAllowed` | `SE_SHUTDOWN_NAME` (normal kullanıcıda var, süreç kendi belirtecinde etkinleştirir — yetki yükseltme değildir) | Desteklenmiyorsa `unsupported` | K (yüksek risk) |
| Kapat / yeniden başlat (hemen veya zamanlanmış) | `InitiateShutdownW` (zorlama bayrağı **yok**: `SHUTDOWN_FORCE_OTHERS/SELF` kullanılmaz; uygulamalar kaydedilmemiş iş için engelleyebilir) | `SE_SHUTDOWN_NAME`. Zamanlanmış işlem **Windows'un kendi sayacıdır**: S kapansa da çalışır; Windows kendi uyarısını gösterir | İptal: `AbortSystemShutdownW` (sayaç süresince) | K (yüksek risk) |
| Kaydedilmemiş iş tespiti | Resmî genel API yok | — | Dürüstçe "tespit edilemez" denir; zorla kapatma yok | — |

## 6. Uygulamalar ve pencereler
| Kontrol | API | Yetki / sınır | S |
|---|---|---|---|
| Kayıtlı / kurulu uygulamalar, başlatma | Phase 05 kayıt defteri + Phase 13 `launcher` (parmak izi yeniden doğrulama, serbest argüman yok) | Normal kullanıcı | K (onaylı) |
| Çalışan uygulamalar ve pencereleri | `s-window::enumerate` (başlık okunmaz, kalıcı kayıt yok) | Normal kullanıcı | O |
| Öne getir | `SetForegroundWindow` — Windows'un ön plan kuralları uygulanır; yalnız kullanıcı eylemiyle | Normal kullanıcı | K |
| Küçült / büyüt / geri yükle / yarım ekran / ortala / diğer monitöre taşı | `ShowWindow`, `SetWindowPlacement` (Phase 05 `place`, HWND + PID + başlangıç zamanı yeniden doğrulaması) | Yükseltilmiş (yönetici) pencerelere UIPI nedeniyle erişilemez → `unsupported` | K |
| Pencereyi kapat | `PostMessage(WM_CLOSE)` — uygulamanın kendi kaydetme sorusu atlanmaz; **süreç sonlandırma yok** | Normal kullanıcı | K (onaylı) |
| Üstte sabitle | `SetWindowPos(HWND_TOPMOST)` başka uygulamanın penceresinde davranışını değiştirir | — | — (bu fazda yok) |
| UAC, güvenli masaüstü, sistem pencereleri | **Dokunulmaz** (`s-window` yönetilemez sınıfları + korunan süreç listesi) | — | — |

## 7. Dosya, pano, ekran görüntüsü, ayarlar
| Kontrol | API | Sınır | S |
|---|---|---|---|
| Dosya/klasör aç, Explorer'da göster | `ShellExecuteExW("open")` / `SHOpenFolderAndSelectItems` — yalnız izinli kökler (Projects / Knowledge / Storage izinleri, `ScopedPath`) | Yürütülebilir dosyalar `open` ile açılmaz | K |
| Kopyala / taşı / yeniden adlandır / klasör oluştur | `CopyFileExW` (`COPY_FILE_FAIL_IF_EXISTS`), `MoveFileExW` (üzerine yazma bayrağı yok), `CreateDirectoryW` | İzinli kök, reparse noktası reddi, dosya kimliği (`GetFileInformationByHandle`) yeniden doğrulama, çakışma tespiti, onay; **silme yok** | K (onaylı) |
| Pano okuma / yazma | `OpenClipboard`, `GetClipboardData(CF_UNICODETEXT)`, `SetClipboardData` | Yalnız açık kullanıcı isteğiyle; sürekli izleme, geçmiş, audit'e içerik yok | K |
| Ekran görüntüsü (ekran / pencere) | GDI `BitBlt` (monitör), `PrintWindow(PW_RENDERFULLCONTENT)` (pencere); PNG kodlama WIC | Yalnız kullanıcı tetikler; korumalı içerik (`SetWindowDisplayAffinity`) siyah kalır — atlatılmaz; kullanıcının seçtiği konuma veya panoya | K |
| Bölge seçimi | Windows Ekran Alıntısı Aracı (`ms-screenclip:`) | S kendi seçim katmanını bu fazda yapmaz | Y |
| Windows Ayarları sayfaları | `ms-settings:` URI'leri, **sunucu tarafı allowlist** (ör. `display`, `sound`, `bluetooth`, `network-wifi`, `network-status`, `batterysaver`, `powersleep`, `storagesense`, `notifications`, `appsfeatures`, `defaultapps`, `windowsupdate`, `easeofaccess`, `personalization`, `privacy`, `windowsdefender`) | Serbest URI yok | Y |

## 8. Ortak güvenlik kararları
- Her kontrolün risk sınıfı **arka uçta** belirlenir: `readOnly` · `direct` (kullanıcının doğrudan kaydırıcı/düğme eylemi, geri alınabilir) · `confirm` · `highRisk`.
- `confirm` ve `highRisk` işlemleri plan → tek kullanımlık, süreli, plana ve parametrelere bağlı onay jetonu → yürütme sırasında hedefin yeniden doğrulanması akışından geçer. Asistan, Otomasyon ve model kendi onayını üretemez.
- Yönetici yetkisi, hizmet, sürücü, kayıt defteri düzenleme, Defender/güvenlik duvarı değişikliği, kimlik bilgisi okuma, klavye kaydı, gizli kayıt: **yok**.
- Otomatik testler gerçek bilgisayarı kapatmaz, yeniden başlatmaz, uyutmaz, kilitlemez, ağı kesmez, ekran kipini değiştirmez ve kullanıcının ekranını yakalamaz. Bunlar sentetik adaptörle doğrulanır.

## Kaynaklar
- [Changes to API behavior for Wi-Fi access and location](https://learn.microsoft.com/en-us/windows/win32/nativewifi/wi-fi-access-location-changes)
- [Radio.RequestAccessAsync](https://learn.microsoft.com/en-us/uwp/api/windows.devices.radios.radio.requestaccessasync) · [Radio.SetStateAsync](https://learn.microsoft.com/en-us/uwp/api/windows.devices.radios.radio.setstateasync)
- [SetMonitorBrightness (DDC/CI)](https://learn.microsoft.com/en-us/windows/win32/api/highlevelmonitorconfigurationapi/nf-highlevelmonitorconfigurationapi-setmonitorbrightness) · [WmiSetBrightness](https://learn.microsoft.com/en-us/windows/win32/wmicoreprov/wmisetbrightness-method-in-class-wmimonitorbrightnessmethods)
- [InitiateShutdownW](https://learn.microsoft.com/en-us/windows/win32/api/winreg/nf-winreg-initiateshutdownw) · [AbortSystemShutdownW](https://learn.microsoft.com/en-us/windows/win32/api/winreg/nf-winreg-abortsystemshutdownw)
- Core Audio: IAudioSessionManager2, ISimpleAudioVolume, IMMDeviceEnumerator (Microsoft Learn, Core Audio APIs)
- Display: QueryDisplayConfig, SetDisplayConfig, ChangeDisplaySettingsExW (Microsoft Learn, Connecting and Configuring Displays)
