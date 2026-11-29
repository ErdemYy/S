# ADR-0006 — Risk seviyeli işlemler, onay jetonu ve audit log

- **Durum:** Kabul edildi (Phase 00)

## Karar
- Tüm engine işlemleri `READ_ONLY`, `LOW_RISK`, `CONFIRMATION_REQUIRED`, `PRIVILEGED` seviyelerinden biriyle derleme zamanında etiketlenir; `FORBIDDEN` işlemler için kod yolu yazılmaz.
- `CONFIRMATION_REQUIRED`: `plan_*` → plan + plana hash'le bağlı, tek kullanımlık, kısa ömürlü onay jetonu → `execute_*`. Jetonlar yalnızca Rust'ta üretilir/doğrulanır.
- `PRIVILEGED`: ana süreç asla yükseltilmez; gerekirse ayrı, tek amaçlı, UAC ile başlatılan yardımcı (Phase 14 kararı). Otomasyon ve asistanda varsayılan yasak.
- Tüm LOW_RISK ve üzeri işlemler ekle-yalnız, hash zincirli `audit_log`'a yazılır.

Ayrıntılar: [SECURITY_MODEL](../SECURITY_MODEL.md) §3, §9.

## Sonuçlar
- ✅ Otomasyonlar, asistan ve UI aynı yetki modelini paylaşır; risk birleştirilebilir (bir akışın riski = eylemlerinin en yüksek riski).
- ⚠️ Her yıkıcı akış iki adımlıdır; UX'te ConfirmPlan kalıbı bunu hızlı tutmalıdır.
