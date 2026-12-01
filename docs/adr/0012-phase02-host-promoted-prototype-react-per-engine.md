# ADR-0012 — Phase 02 üretim frontend'i: onaylı prototip "terfi ettirilir", React'e geçiş motor fazlarında ekran ekran

**Durum:** Kabul edildi (kullanıcı onayı, 2026-12-01; önerilme Phase 02, 2026-11-30). ADR-0001'i iptal etmez; uygulama zamanlamasını netleştirir.

## Bağlam
- ADR-0001 hedef yığını Tauri 2 + Rust + React/TS olarak belirledi. `NATIVE_HANDOFF.md` §2–3 taşımanın "yeniden barındırma" olacağını ve **her ekranın kendi motor fazında** (03…12) React'e geçeceğini önerdi.
- Onaylı ürün tasarımı (14 ekran, Dock, Command, Island prototipi, 3D sahneler) framework'süz TypeScript ile yazıldı ve 557 otomatik kontrolle (142 + 173 + 201 + 41) doğrulandı.
- Phase 02'nin hedefi native kabuk, kalıcılık, IPC, tepsi ve yaşam döngüsüdür; canlı veri akışı (React'in asıl kazancı olan kısmi güncelleme) Phase 03'te başlar.

## Karar
1. `apps/desktop/src`, `design/experience/src`'in **terfi ettirilmiş kopyasıdır** (tek seferlik fork). Ekranlar, CSS, 3D çekirdeği ve saf mantık değişmeden taşınır; üretime özgü katmanlar eklenir: `platform/` (native kalıcılık adaptörü, başlık çubuğu, yaşam döngüsü, görünürlük), `ipc/bindings.ts` (tauri-specta üretimi), `providers/` (dokuz sağlayıcı sınırı).
2. `design/experience/` dondurulmuş **görsel referans ve regresyon kaynağı** olarak kalır; silinmez, ürün koduna import edilmez.
3. React, ilk canlı veri ekranında (System, Phase 03) **o ekranla** devreye girer: React kökü yalnız o ekranın `mount(view, route) → { update, destroy }` sözleşmesinin içinde yaşar. Router, Dock, Command ve diğer ekranlar o güne kadar değişmez. Her ekran kendi motor fazında taşınır ve prototip ekran görüntüsüne karşı görsel regresyondan geçer.

## Gerekçe
- Phase 02'de 14 ekranı React'e yeniden yazmak, onaylı ve test edilmiş görünümü kullanıcıya hiçbir yeni işlev sunmadan yeniden üretmek demektir (tahmini 3–5 hafta, `NATIVE_HANDOFF.md` §2) ve görsel regresyon riski taşır.
- Yalnız Home + Settings'i şimdi React'e almak iki UI modelini kabuk düzeyinde karıştırır (router/Dock/Command vanilla, iki ekran React) ve kazanç sağlamaz; React + ReactDOM ~45 kB gzip ve bellek ekler (PB-05 riskli bütçe).
- `mount/update/destroy` sözleşmesi ekran bazında React köküne doğal bir sınırdır; bu yüzden kademeli geçiş mimari borç biriktirmez.

## Sonuçlar
- ADR-0001'deki React kararı geçerli; uygulama Phase 03'ten itibaren ekran bazında.
- Ekosistem kararları (React Flow Phase 09, Vitest) ilgili ekran taşındığında devreye girer.
- Prototip saf modülleri (`core/focus.ts`, `core/store.ts` doğrulaması, `data/automations.ts` …) şu an `apps/desktop/src` içinde yaşar; React'e geçişte değişmeden kullanılır.

## Değerlendirilen alternatifler
- **Tüm ekranları Phase 02'de React'e yeniden yazmak:** reddedildi (yukarıdaki maliyet/risk; prompt "bütün prototipi tek seferde baştan yazma" der).
- **Prototipi doğrudan import etmek (kopyasız):** reddedildi; referans prototipin dondurulması ve üretime özgü değişikliklerin (native kalıcılık, başlık çubuğu, demo etiketleri) prototipi kirletmemesi gerekir.
