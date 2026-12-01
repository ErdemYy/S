# ADR-0013 — Phase 03 System Engine yapısı: tek örnekleyici, Channel abonelikleri, salt okunur sağlayıcılar

**Durum:** Kabul edildi (kullanıcı onayı, 2026-12-01).

## Bağlam
- Phase 03 ilk gerçek sistem erişimidir; kullanıcı talimatı tüm sistem erişimini **salt okunur** tutar (süreç sonlandırma, servis/Docker/WSL kontrolü yok).
- MODULE_CATALOG `s-system` (donanım, örnekleme, Docker/WSL) ve `s-process` (süreç/servis/port + sonlandırma) crate'lerini aynı katmanda (3) ayrı tanımlar. Aynı katmandaki crate'ler birbirine bağımlı olamaz; örnekleyici ise süreç/port verisini de planlamak zorunda.
- Talimat: "Gereksiz crate ve katmanlar oluşturma"; "aynı metrik için birden fazla bağımsız collector oluşturma"; IPC işleyicileri bloklanmamalı.

## Karar
1. **İki yeni crate:** `s-security` (katman 2: SafeCommand allowlist, veri kaynağı politikası, sınırlı audit, redaksiyon) ve `s-system` (katman 3). Süreç, servis ve port **okuyucuları** `s-system::win::{procs,services,ports}` içindedir. `s-process` crate'i, ilk **yazma** işlemi (onaylı süreç sonlandırma, ADR-0006 akışı) geldiğinde ayrılacak; o zaman okuyucular oraya taşınır ve `s-system` örnekleyicisi bir trait üzerinden kullanır.
2. **Tek örnekleyici:** `s-system::sampler::Engine` her metrik ailesi için tek collector tutar. Talep = aktif abonelerin istediği en kısa aralık + geçmiş/uyarı için düşük frekanslı taban (pencere görünür/küçültülmüşken 5 sn; tepside yalnız kullanıcı "arka planda ölç" derse 10 sn). Talep yoksa iş parçacığı uyur; kullanılmayan PDH sorguları ve NVML 60 sn sonra serbest bırakılır.
3. **İki iş parçacığı:** `s-sampler` (hızlı: PDH, NtQuery, IP Helper, IOCTL) ve `s-sampler-slow` (SCM, Docker borusu, SafeCommand). Yavaş kaynak CPU/RAM'i geciktiremez. IPC komutları yalnız önbellek okur veya durum değiştirir; tek istek üzerine OS sorgusu (`system_get_process`) `spawn_blocking` ile çalışır.
4. **Akış:** IPC_CONTRACTS §1 gereği `tauri::ipc::Channel<Frame>`. Her çerçeve yalnız abonenin istediği ve son çerçeveden beri değişen konuları taşır. Gönderim hatası (WebView yok edildi) aboneliği kaldırır; pencere tepsiye gidince tüm UI abonelikleri düşer; 16 abonelik üst sınırı sızıntıyı sınırlar.
5. **Sözleşme:** `s-core::Metric { value, unit, at, source, status, intervalMs, quality, reason }`, 7 durum (AVAILABLE, WARMING_UP, STALE, UNSUPPORTED, PERMISSION_DENIED, UNAVAILABLE, ERROR). `value` yalnız AVAILABLE/STALE'de dolu olabilir (test edilir).
6. **React (ADR-0012):** yalnız System ekranı; kök, ekranın `mount/update/destroy` sözleşmesi içinde. Diğer yüzeyler (Home, Command, Atlas, Island) çerçevesiz TS ile aynı paylaşılan telemetri durumunu okur.

## Sonuçlar
- MODULE_CATALOG güncellendi: `s-system` bağımlılıkları core, persistence, security; `s-process` "ilk yazma işlemiyle ayrılır" notu.
- Yeni üçüncü taraf Rust kodu yok (`windows` 0.62.2 zaten Tauri bağımlılığıydı); ön yüzde React 19.3.1 + react-dom (MIT) yalnız System parçasında.

## Değerlendirilen alternatifler
- **`s-process`'i şimdi ayırmak:** örnekleyici iki crate'e bölünür ya da süreç planlaması kabuğa (iş mantığı yasak) taşınırdı. Reddedildi.
- **Çekme modeli (frontend her saniye `system_get_snapshot`):** basit, fakat IPC_CONTRACTS akışlar için Channel ister ve her ekran kendi zamanlayıcısını tutardı. Reddedildi.
- **Ekran başına ayrı collector:** aynı metriğe çift maliyet; talimat yasaklıyor. Reddedildi.
