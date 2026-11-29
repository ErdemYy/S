# ADR-0003 — Tipli IPC; genel amaçlı eklentiler frontend'e açılmaz

- **Durum:** Kabul edildi (Phase 00)

## Bağlam
Frontend (WebView) güvenilmez sınırdır. Tauri'nin `shell`, `fs`, `sql`, `http` eklentileri geniş yetki verir.

## Karar
- Frontend yalnızca S'nin tipli komutlarını çağırır (`specta` + `tauri-specta` ile üretilen TS bindings).
- `shell:allow-execute`, geniş `fs:*` kapsamları, `sql:*`, serbest `http` izinleri **hiçbir capability dosyasında yer almaz**. Gereken işlevler Rust'ta doğrulanan dar komutlarla sağlanır.
- Her pencere ayrı capability dosyasına sahiptir.
- Sözleşme kuralları: [IPC_CONTRACTS](../IPC_CONTRACTS.md).

## Sonuçlar
- ✅ Saldırı yüzeyi minimal; tüm yetki Rust'ta denetlenir; tip uyumsuzluğu derleme zamanında yakalanır.
- ⚠️ Daha fazla Rust kodu; `tauri-specta` uyumluluğu Phase 02 spike'ı (U-01). Uyumsuzsa yedek: `ts-rs` ile tip üretimi + elle ince sarmalayıcı.

## Doğrulama
Phase 00 smoke test'i bu kalıbı kullanır: eklenti yok, CSP tanımlı, `withGlobalTauri: false`, Rust tarafında girdi doğrulaması + birim testleri.
