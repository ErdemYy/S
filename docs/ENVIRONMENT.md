# S — Geliştirme Ortamı

Son doğrulama: 2026-11-29 (Phase 00). Sürümler komut çıktılarından alınmıştır.

## 1. Sistem

| Öğe | Değer |
|---|---|
| OS | Windows 11 Home Single Language, 10.0.26300 (build 26300), 64-bit |
| Mimari | AMD64 (x86_64) |
| CPU | AMD Ryzen 7 7735HS with Radeon Graphics |
| RAM | 15,2 GB görünür |
| GPU | AMD Radeon(TM) Graphics · NVIDIA GeForce RTX 4050 Laptop GPU |
| Güç | Bataryalı dizüstü (A32-K55) |
| Yetki | Geliştirme kabuğu yönetici **değil** (doğrulandı) |
| Smart App Control | Phase 00'da **açıktı** ve derlemeyi engelliyordu. Phase 00A'da **kapalı** (kullanıcı değiştirdi; salt okunur doğrulandı). Bkz. §4 |
| MSVC | 14.44.35207 (`cl.exe` Hostx64/x64) |
| Dev Drive | Destekleniyor (etkin, antivirüs filtreli) |

## 2. Araçlar

| Araç | Sürüm | Konum / kaynak | Phase 00 işlemi |
|---|---|---|---|
| Git | 2.56.1.windows.1 | `C:\Program Files\Git` | Mevcut |
| Node.js | v26.13.1 | `C:\Program Files\nodejs` | Mevcut |
| npm | 11.20.0 | Node ile | Mevcut |
| pnpm | 12.23.0 | npm global | Mevcut |
| Python | 3.14.10 | `%LOCALAPPDATA%\Programs\Python\Python314` | Mevcut |
| uv | 0.13.9 | winget (astral-sh.uv) | Mevcut |
| rustup | 1.29.3 | winget `Rustlang.Rustup` (resmi, hash doğrulandı) | **Kuruldu** |
| rustc / cargo | 1.100.1 / 1.100.1 | `%USERPROFILE%\.cargo\bin` | **Kuruldu** (stable-x86_64-pc-windows-msvc) |
| VS 2022 Build Tools | 17.14.37906.3 | `C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools` — winget `Microsoft.VisualStudio.2022.BuildTools` (hash doğrulandı) | **Kuruldu** (VCTools, VC.Tools.x86.x64) |
| Windows SDK | 10.0.26100.0 | `C:\Program Files (x86)\Windows Kits\10` | **Kuruldu** (Build Tools bileşeni) |
| WebView2 Runtime | 158.0.4370.45 | Evergreen (sistem) | Mevcut |
| Tauri CLI (smoke) | @tauri-apps/cli 2.12.6 | spike devDependency | Spike'a yerel |
| @tauri-apps/api (smoke) | 2.13.0 | spike dependency | Spike'a yerel |
| Vite / TypeScript (smoke) | 8.4.0 / 6.0.3 | spike devDependency | Spike'a yerel |
| Graphify | graphifyy 0.9.123 (`graphify`, `graphify-mcp`) | `uv tool` (PyPI `graphifyy`) | Mevcut |
| Claude Code | 2.1.332 | `%USERPROFILE%\.local\bin` | Mevcut |
| GitHub CLI | 2.105.0 | `C:\Program Files\GitHub CLI` | Mevcut |
| Docker | 29.9.3 (Desktop) | `%LOCALAPPDATA%\Programs\DockerDesktop` | Mevcut (Engine Phase 00'da çalışmıyordu) |
| WSL | `wsl.exe` mevcut | System32 | Mevcut |
| NVIDIA SMI / NVML | `nvidia-smi.exe` mevcut | System32 | Mevcut |
| winget | v1.29.380 | — | Mevcut |

Yeni bir kabukta `cargo`/`rustc` PATH'te değilse kabuğu yeniden açın (rustup kullanıcı PATH'ine `%USERPROFILE%\.cargo\bin` ekler).

## 3. Doğrulama komutları

```powershell
pnpm --dir spikes/tauri-smoke tauri info      # Tauri ön koşulları
rustup show                                   # aktif toolchain
graphify --version
```

## 4. Smart App Control (SAC)

> **Durum (Phase 00A, 2026-11-29):** `VerifiedAndReputablePolicyState = 0` (Kapalı). Kullanıcı tarafından kapatıldı. Sonrasındaki Cargo derlemelerinde Code Integrity 3118 olayı oluşmadı; Rust testleri ve release derlemesi başarılı. Aşağıdaki bölüm, başka bir makinede aynı sorun çıkarsa diye referans olarak tutuluyor.

Windows 11 Smart App Control, itibarı bilinmeyen imzasız ikilileri çalıştırmaz. Cargo her derlemede `target\...\build_script_build.exe` gibi yeni ikililer üretip çalıştırır; SAC bunları engeller:

```
error: failed to run custom build command for `quote v1.0.47`
  Uygulama Denetimi ilkesi bu dosyayı engelledi. (os error 4551)
```

Code Integrity günlüğü (`Microsoft-Windows-CodeIntegrity/Operational`, olay 3077/3118) engellemeyi doğrular. Tespit: `HKLM\SYSTEM\CurrentControlSet\Control\CI\Policy\VerifiedAndReputablePolicyState = 1`.

**Çözüm (kullanıcı kararı):** Windows Güvenliği → Uygulama ve tarayıcı denetimi → Smart App Control ayarları → **Kapalı**. Not: Windows sürümüne bağlı olarak SAC kapatıldıktan sonra yeniden açmak Windows'un sıfırlanmasını gerektirebilir; Microsoft Defender Antivirus koruması etkin kalır. Bu güvenlik ödünleşimi kullanıcıya aittir; S geliştirme süreci bu ayarı otomatik değiştirmez.

Değerlendirilip **çözüm olmadığı** görülenler: Dev Drive (SAC'ı muaf tutmaz), build script'leri imzalamak (her derlemede yeniden üretilir), WSL'de derleme (Windows MSVC/WebView2 hedefi ve sonuç ikilisinin çalıştırılması yine SAC'a takılır).

## 5. UTF-8 BOM tuzağı

PowerShell 5.1'de `Set-Content -Encoding utf8` BOM ekler. Dosya başka bir araçla yeniden yazıldığında bile BOM korunabilir. Tauri yapılandırması `serde_json` ile okunduğu için BOM'lu `tauri.conf.json` dosyası derlemeyi `unable to parse JSON Tauri config file ... expected value at line 1 column 1` hatasıyla kırar. Kontrol için ilk 3 baytın `EF BB BF` olup olmadığına bakın. Kaldırmak için `[IO.File]::WriteAllBytes` ile ilk 3 baytı atın.
