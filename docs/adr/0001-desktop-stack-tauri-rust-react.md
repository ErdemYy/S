# ADR-0001 — Masaüstü yığını: Tauri 2 + Rust + React/TypeScript

- **Durum:** Kabul edildi (Phase 00)
- **Tarih:** 2026-11-29

## Bağlam
S, Windows 11'de sistem kaynaklarına derin erişen, düşük kaynak tüketmesi gereken, görsel kalitesi yüksek bir masaüstü uygulamasıdır.

## Karar
Tauri 2 (Rust çekirdek + WebView2) ve React 19 + TypeScript (strict) + Vite kullanılır.

## Sonuçlar
- ✅ Electron'a kıyasla küçük kurulum ve düşük bellek (Chromium paketlenmez; WebView2 sistemle gelir).
- ✅ Rust ile güvenli, tam Win32 erişimi (`windows` crate).
- ✅ Capability tabanlı izin modeli, güvenlik modelimizle örtüşür.
- ⚠️ WebView2 bellek tabanı yine de kayda değerdir (R-02); arka plan modunda WebView yok edilmelidir.
- ⚠️ Playwright WebView2'yi doğrudan sürmez; E2E için tauri-driver gerekir (R-13).
- ⚠️ Smart App Control açık makinelerde yerel Rust derlemesi engellenir (R-01) — geliştirme ortamı gereksinimi olarak belgelendi.

## Alternatifler
- **Electron:** Olgun ama bellek/disk maliyeti performans hedefleriyle çelişir.
- **WinUI 3 / .NET (C#):** Native görünüm iyi; fakat özgün "spatial" tasarım dili, 3D (R3F) ve node editörü ekosistemi web yığınında çok daha güçlü.
- **Flutter Desktop:** Özel UI güçlü; Windows sistem API erişimi ve web ekosistemi (React Flow, Three.js) zayıf.
- **Saf Rust UI (egui/iced/Slint):** Hafif ama tasarım hedefleri ve ekosistem için yetersiz.
