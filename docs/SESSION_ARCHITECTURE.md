# S Session Studio — Mimari (Phase 26, ADR-0038)

## 1. Ne yapar
Bir **oturum**, S'nin zaten bildiği şeylere referanslar listesidir: uygulamalar ve pencere yerleri, seçilmiş S Browser sekmeleri, terminal türleri, çalıştırma profilleri, AI görevleri, notlar, belgeler, araştırmalar, Focus tercihi ve çalışma notları. Kullanıcı kaydeder; sonra ne açılacağını görüp onaylayarak yeniden hazırlar.

Yapmadıkları: süreç belleği kopyası, Windows hazırda bekletme yerine geçme, komut veya AI görevi yineleme, sürekli izleme.

## 2. Parçalar
| Parça | Yer | Görev |
|---|---|---|
| Çekirdek | `crates/s-session` (katman 5) | belge doğrulama, revizyon, karşılaştırma, plan/onay, yürütme, günlük |
| Kalıcılık | `s-persistence::sessions`, şema v14 | `work_sessions`, `work_session_revisions`, `work_session_restores`, `work_session_settings` |
| IPC kabuğu | `apps/desktop/src-tauri/src/session_cmd.rs` | 25 komut + `Host` uygulaması |
| Arayüz | `apps/desktop/src/screens/session/` | tembel yüklenen Session Studio |
| Modül | `sessions` (isteğe bağlı) | komut ön eki `session_`, rota `#/sessions` |

`s-session` yalnız `s-persistence`, `s-security` ve `s-browser`'a (adres kuralları) bağlıdır. Diğer motorlara `Host` trait'i üzerinden, kabukta ulaşır.

## 3. Veri modeli
- **Belge (`Doc`)**: tek, sürümlü JSON; bilinmeyen alan reddedilir. Sınırlar: 12 uygulama, 40 sekme, 8 terminal, 12 servis, tür başına 30 referans. Okunamayan kayıt "bozuk" görünür, hazırlanamaz.
- **Referans + son bilinen ad**: kaynak silinirse kullanıcı neyin eksik olduğunu görür.
- **Çalışma alanı bağı** canlı okunur, kopyalanmaz. Pencere yerleri Workspaces'in normalize yuvasıdır (`monitör anahtarı + sıra + birincil`, 0–1 oran).
- **Revizyon**: belgenin numaralı kopyası; oturum başına 1–50 (varsayılan 20). Proje klasörü veya tarayıcı profili kopyalanmaz.
- **Günlük**: son 50 hazırlama; yalnız adım durumları.

Beş tür (proje, araştırma, genel, Focus, özel) aynı motoru kullanır; tür yalnız etikettir. Şablon = `template` işaretli oturum; yerleşik altı şablon Workspaces odalarının önerilerini kullanır.

## 4. Hazırlama akışı
```text
önizleme (session_prepare_restore) → onay (token + SHA-256 özet) → yürütme → ayrı onaylı adımlar → sonuç
```
1. **Önizleme** her kaynağı sahibi olan motora sorar. Yeni önizleme öncekinin jetonunu geçersiz kılar.
2. **Onay** tek kullanımlıktır, 2 dakika geçerlidir; oturum revizyonu ve özet eşleşmezse reddedilir.
3. **Yürütme** tek iş parçacığında, sırayla: uygulamalar ve pencere düzeni → S Browser → terminaller → (servisler "onay bekliyor") → AI, bilgi, araştırma, Focus bağlantıları. Her adımdan önce S Browser ve terminal için bellek denetlenir (%95'te en çok 8 sn beklenir, sonra adım başlatılmaz).
4. **Ayrı onay**: servis ve AI komut satırı terminali yalnız kendi ayrıntı kartından başlar.
5. **Sonuç**: `completed`, `partial`, `failed`, `cancelled`. Eksik kaynak varsa asla `completed` olmaz.

İstenen sıradan sapma: pencere düzeni, uygulamalarla birlikte **tarayıcı ve terminalden önce** uygulanır; çünkü ikisi Workspaces motorunun tek onaylı planıdır. S Browser ve S Terminal pencereleri oturum düzenine dahil değildir.

## 5. Mevcut motorların kullanımı
| Kategori | Motor | Ek kod |
|---|---|---|
| Uygulama + düzen | `s-workspaces` | `plan_apps` (kayıtsız plan), `capture_apps`; aynı kimlik, monitör ve pencere denetimleri |
| S Browser | `s-browser::gateway` | `TabList` / `RestoreTabs` komutları ve tipli yanıt |
| Terminal | `s-developer::shell_spec` + `s-terminal` | yok |
| Servis | `s-developer` çalıştırma planı | yok |
| AI görevi | `s-orchestrator` | yok (yalnız okuma) |
| Bilgi / araştırma | `s-knowledge` / `s-research` | yok (yalnız okuma) |

### S Browser
Sekmeler yalnız adres olarak oluşturulur; motor görünümü yalnız etkin sekme (bölünmüşte iki) için yaratılır — tarayıcının kendi "tembel geri yükleme" ayarından bağımsız. Açık olan adres yeniden açılmaz. Gizli pencerenin komut borusu yoktur: okunamaz ve yazılamaz.

### AI devamı
Resmî mekanizmalar (2026-12-11'de okundu): Claude Code `claude --resume <id>` / `-c` / `--fork-session`; Codex `codex resume`, `codex exec resume`. S, Claude için bunu Phase 15'ten beri AI görevi taslağı olarak destekler (`recreate(resume)` → onay). Oturum bunu **çağırmaz**; yalnız görevin ekranına bağlantı verir ve devam desteği olup olmadığını söyler. Codex otomatik görevi S'de kapalıdır (ORC-03). Gerçek hesapla doğrulanmadı.

## 6. Windows sınırları
- **Yerleşim**: `WINDOWPLACEMENT` koordinatları çalışma alanı koordinatıdır ve `SetWindowPos` ile karıştırılamaz (Microsoft belgeleri); S, Phase 05'teki normalize çalışma alanı yuvasını kullanır.
- **Kimlik**: PID saklanmaz; pencere, uygulamanın kayıtlı dosya kimliğiyle eşlenir. Dosya değişmişse başlatılmaz.
- **Monitör yoksa** sıraya göre yedek monitör seçilir ve görünür alana sığdırılır; önizleme bunu söyler.
- **Sanal masaüstü**: `IVirtualDesktopManager` yalnız sorgulama ve taşıma sunar; masaüstü listeleme veya oluşturma yok ve uygulamaların masaüstü değiştirmemesi istenir. **Desteklenmez.**
- **Job Object**: bir süreç işten çıkarılamaz ve `KILL_ON_JOB_CLOSE` süreci S ile kapatır. Bu yüzden kullanıcı uygulamaları işe alınmaz; yalnız S'nin terminal ve servisleri kendi işlerindedir.
- **Yönetici pencereleri** yönetilmez (Phase 05).

## 7. Olaylar ve gelecek sözleşmeleri (`s_session::contracts`)
`SessionEvent` (Phase 29), `Environment` (Phase 32: yalnız sayılar ve bağlar), `Notes` (Phase 27). Bu fazda hiçbiri bir şey başlatmaz.

## 8. Performans
Açılışta bir ayar satırı ve günlük okunur; iş parçacığı, zamanlayıcı, pencere veya süreç taraması yoktur. Açık pencereler yalnız kaydetme ekranı açılınca bir kez okunur. Ölçümler: `docs/reports/PHASE_26_REPORT.md`.
