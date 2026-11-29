# ADR-0005 — Gizli bilgiler: Windows Credential Manager

- **Durum:** Kabul edildi (Phase 00)

## Karar
API anahtarları ve token'lar `keyring` crate'i aracılığıyla Windows Credential Manager'da (Generic Credential, hedef adı `S/<provider>/<account>`) saklanır. SQLite yalnızca referans tutar. Bellekte `secrecy::SecretString`. Frontend anahtarı yazabilir, okuyamaz.

## Sonuçlar
- ✅ Düz metin saklama yok; kullanıcı oturumuna bağlı DPAPI koruması.
- ⚠️ Aynı kullanıcı oturumunda çalışan başka süreçler de Credential Manager'ı okuyabilir — bu, Windows kullanıcı modelinin sınırıdır; belgelenmiştir.
- Yedek: Credential Manager erişilemezse DPAPI (`CryptProtectData`) ile şifreli dosya — yalnızca ayrı ADR ile.

## Alternatifler
Şifreli SQLite (SQLCipher): ana anahtarı yine bir yerde saklamak gerekir; karmaşıklık artar.
