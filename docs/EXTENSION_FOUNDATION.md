# S — Modül ve Genişletme Temeli (Phase 21, ADR-0031)

Phase 22–32 modüllerinin kullanacağı ortak sözleşme. Üçüncü taraf eklenti, DLL, JavaScript veya indirme desteği **yoktur**.

## 1. Parçalar
- `crates/s-modules`: manifest, doğrulama, bağımlılık çözümü, yaşam döngüsü, izin sözleşmesi (saf kod).
- `apps/desktop/src-tauri/src/modules_cmd.rs`: yerleşik modüllerin kayıtları (`BUILT_IN`), yetenek kataloğu (`CATALOG`), IPC kapısı.
- `apps/desktop/src/core/modules.ts`: kapalı modülleri Dock, S Command ve ekranda gizler. Güvenlik sınırı değildir; sınır Rust'tadır.
- Ayarlar › Modüller.

## 2. Manifest
| Alan | Kural |
|---|---|
| `id` | küçük harf kimlik; yol veya boşluk olamaz |
| `name` | i18n anahtarı |
| `version`, `requiresS` | semver; daha yeni S isteyen modül kaydedilmez |
| `dependencies` | kimlik, en düşük sürüm, isteğe bağlı mı |
| `provides` | yalnız kendi ön ekiyle başlayan yetenekler |
| `permissions` | yetenek, risk, kapsam, onay; katalogdakinden düşük gösterilemez |
| `routes`, `settings` | yalnız `#/…` rotaları; iki modül aynı rotayı alamaz |
| `events` | kapalı olay listesi |
| `resources` | bilinen yardımcı bileşen adı; yol olamaz |
| `policy` | `core`, `optional`, `locked` |
| `budget` | bildirilen bellek ve süreç sayısı (zorla uygulanmaz) |
| `platforms` | bugün yalnız Windows |

Bilinmeyen alan içeren manifest reddedilir.

## 3. Yaşam döngüsü
```text
registered → available → initializing → ready ⇄ active ⇄ suspended
                 ↕            ↓            ↓
              disabled      failed       failed        (her durum → disposed, son)
```
- Tanımlı olmayan geçiş reddedilir.
- Kapatma ve açma yalnız kullanıcı anahtarından geçer.
- Gerekli bağımlılığı kapalı, eksik, eski veya döngüsel olan modül kapalı kalır.
- Başka açık bir modülün gerek duyduğu modül kapatılamaz.

## 4. İzin sözleşmesi
Her izin şunları taşır: modül kimliği, yetenek kimliği, risk (`read`, `low`, `confirm`), kapsam (S kayıtları, izin verilen klasörler, projeler, Windows, mikrofon, ağ), onay (`none`, `optIn`, `eachTime`). Modüller birbirinin iznini devralmaz. Manifest işletim sistemi yetkisi vermez: komutların kendi doğrulaması, `SafeCommand`, `ScopedPath` ve onay jetonları aynen geçerlidir.

## 5. Kapatmanın etkisi
| Modül | Kapatılınca |
|---|---|
| Depolama | `storage_*` reddedilir, süren tarama iptal edilir |
| System Atlas | `atlas_*` reddedilir, önbellek bırakılır |
| Ses | `voice_*` reddedilir, mikrofon ve kısayol yanıt vermez |
| Kişisel Zekâ | `intel_*` reddedilir; Assistant, Merkez, Island ve Atlas kişisel veri alamaz |

Veriler silinmez. Uzaktan erişim kilitlidir: anahtarı yoktur, dinleyicinin ayrı kilidi sürer (`remote_cmd::may_unlock`).

## 6. Yeni modül eklemek
1. Motoru `crates/s-<ad>` olarak ekle; alt katman kuralına uy (`MODULE_CATALOG.md`).
2. Yeteneklerini `CATALOG`'a, kaydını `BUILT_IN`'e ekle. Komut ön eki yalnız orada tanımlanır.
3. Rota, ayar bölümü ve `mod.n.<id>` metnini (tr + en) ekle.
4. İsteğe bağlıysa `modules_cmd::apply` içinde gerçek durdurma adımını yaz. Etkisi olmayan anahtar eklenmez.
5. Global performans kurallarına uy (`PERFORMANCE_BUDGET.md` §9): açılışta iş parçacığı, WebView, model veya zamanlayıcı başlatılmaz.
