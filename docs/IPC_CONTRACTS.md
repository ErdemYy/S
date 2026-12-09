# S — IPC Sözleşmeleri

Frontend ile native çekirdek **yalnızca** bu belgedeki kurallara uyan tipli komutlar, kanallar ve olaylar üzerinden konuşur ([ADR-0003](adr/0003-typed-ipc-no-generic-plugins.md)).

## 1. Mekanizma

- **Komutlar**: `#[tauri::command]` + `specta` tip türetimi; `tauri-specta` ile `apps/desktop/src/ipc/bindings.ts` üretilir. Üretilmiş dosya elle düzenlenmez; CI üretimin güncel olduğunu doğrular.
- **Akışlar**: Yüksek frekanslı veriler (metrikler, iş ilerlemesi) `tauri::ipc::Channel<T>` ile. Global `emit` yalnızca düşük frekanslı uygulama olayları için.
- **Capability**: Her komut, yalnızca onu kullanan pencerenin capability dosyasında izinlidir.

## 2. Adlandırma

`<modül>_<eylem>[_<nesne>]`, snake_case. Örnekler: `system_get_snapshot`, `system_subscribe_metrics`, `storage_plan_cleanup`, `storage_execute_cleanup`, `projects_list`, `security_list_grants`.

Ön ekler anlam taşır:
| Ön ek | Risk | Anlam |
|---|---|---|
| `get_`, `list_`, `search_` | READ_ONLY | Okuma |
| `subscribe_` / `unsubscribe_` | READ_ONLY | Channel aboneliği |
| `start_` (iş) / `cancel_` / `pause_` / `resume_` | READ_ONLY veya LOW_RISK | Uzun iş yaşam döngüsü |
| `open_`, `set_`, `create_`, `update_` | LOW_RISK | Geri alınabilir yan etki |
| `plan_` | READ_ONLY | CONFIRMATION_REQUIRED işlem için plan + onay jetonu üretir |
| `execute_` | CONFIRMATION_REQUIRED | Yalnızca geçerli jetonla |

## 3. Zarf ve hata modeli

Her komut `Result<T, SError>` döner.

```ts
type SError = {
  code: ErrorCode;            // "INVALID_INPUT" | "OUT_OF_SCOPE" | "PERMISSION_REQUIRED" | "CONFIRMATION_INVALID"
                              // | "NOT_FOUND" | "UNAVAILABLE" | "CANCELLED" | "TIMEOUT" | "INTERNAL" | "FORBIDDEN"
  messageKey: string;         // i18n anahtarı, ör. "errors.storage.out_of_scope"
  details?: Record<string, string>; // redakte edilmiş
  retryable: boolean;
};
```

Değerler `Availability<T>` ile sarılır (bkz. [DATA_MODEL](DATA_MODEL.md) §2). "Değer yok" durumu hata değildir; `Unavailable` bir başarılı yanıttır.

## 4. Girdi doğrulama kuralları

1. Tüm string'lerde azami uzunluk; kontrol karakterleri reddedilir.
2. Yol parametreleri `string` olarak gelir, komut içinde **ilk iş** `s_security::scope::resolve(path, purpose) -> ScopedPath`.
3. Sayısal parametreler aralık kontrollü (ör. örnekleme aralığı 250 ms–60 s).
4. Enum'lar serde ile katı (`deny_unknown_fields`).
5. Listeler sayfalanır (`limit ≤ 1000`, `cursor`).
6. Frontend'den gelen kimlikler (ULID) sözdizimi doğrulanır.
7. Her komut girdisi için en az bir negatif test (geçersiz/kapsam dışı) zorunludur.

## 5. Planlanan komut kataloğu (fazlara göre)

Kesin imzalar ilgili fazda yazılır; bu katalog sınırları ve risk seviyelerini sabitler.

| Faz | Komut | Risk |
|---|---|---|
| 02 | `app_get_info`, `settings_get`, `settings_set` | RO / LOW |
| 02 | `security_list_grants`, `security_revoke_grant`, `security_add_root`, `security_remove_root`, `audit_list` | RO / LOW / LOW / LOW / RO |
| 03 | `system_get_snapshot`, `system_get_inventory`, `system_subscribe_metrics`, `system_get_history` | RO |
| 03 | `process_list`, `process_get`, `services_list`, `ports_list` | RO |
| 03 | `process_plan_terminate` → `process_execute_terminate` | RO → CONF |
| 03 | `docker_get_overview`, `wsl_list_distros` | RO |
| 04 | `projects_start_discovery`, `projects_list`, `projects_get`, `projects_get_git_status`, `projects_open_in` | RO / RO / RO / RO / LOW |
| 04 | `projects_update_meta`, `notes_*`, `tasks_*`, `phases_*` | LOW |
| 05 | `workspaces_list`, `workspaces_plan_open`, `workspaces_open`, `workspaces_plan_close` → `workspaces_execute_close`, `windows_capture_layout`, `windows_restore_layout` | RO / RO / LOW / RO→CONF / LOW / LOW |
| 06 | `storage_start_scan`, `storage_get_tree`, `storage_find_large`, `storage_find_duplicates`, `storage_list_dev_caches` | RO |
| 06 | `storage_plan_cleanup` → `storage_execute_cleanup`, `storage_undo_cleanup` | RO → CONF / CONF |
| 07 | `ai_list_providers`, `ai_get_capabilities`, `ai_set_credential`, `ai_list_sessions`, `prompts_*`, `handoffs_*`, `ai_get_usage` | RO / RO / LOW / RO / LOW / LOW / RO |
| 08 | `knowledge_add_source`, `knowledge_start_index`, `knowledge_pause`, `knowledge_search`, `knowledge_get_graph`, `knowledge_clear_index` | LOW / RO / RO / RO / RO / CONF |
| 09 | `automations_*` (CRUD), `automations_dry_run`, `automations_plan_enable` → `automations_execute_enable`, `automations_run_now`, `automations_cancel_run` | LOW / RO / RO→CONF / ⟨eylem riskine göre⟩ / LOW |
| 10 | `activity_set_tracking`, `activity_get_report`, `focus_start`, `focus_stop`, `goals_*`, `activity_plan_delete` → `activity_execute_delete` | LOW / RO / LOW / LOW / LOW / RO→CONF |
| 11 | `assistant_send`, `assistant_plan_tool`, `assistant_execute_tool`, `assistant_preview_context` | LOW / RO / ⟨araç riski⟩ / RO |
| 12 | `atlas_get_graph` | RO |
| 13 | `command_search`, `command_execute`, `shortcuts_check_conflicts`, `island_set_enabled` | RO / ⟨hedef riski⟩ / RO / LOW |

## 6. Olaylar (native → frontend)

| Olay | Taşıma | Yük |
|---|---|---|
| Metrik akışı | Channel | `MetricFrame { ts, values: Vec<(MetricId, Availability<f64>)> }` |
| İş ilerlemesi | Channel | `JobProgress { job_id, state, done, total?, message_key }` |
| `app://threshold-crossed` | emit | `{ metric_id, level, value }` |
| `app://job-finished` | emit | `{ job_id, kind, outcome }` |
| `app://permission-changed` | emit | `{ permission_id }` |
| `app://power-mode-changed` | emit | `{ on_battery, game_mode }` |

## 7. Sürümleme

- Uygulama ile frontend aynı pakette dağıtıldığından IPC sürüm uyumsuzluğu oluşmaz; yine de `app_get_info.ipc_version` tutulur.
- Kalıcı JSON yapıları (`graph_json`, `layout_json`) `schema_version` taşır ve migration fonksiyonlarıyla yükseltilir.

## 8. Test

- Rust: her komut için birim testi (geçerli, geçersiz, kapsam dışı).
- TS: `bindings.ts` için sahte (mock) IPC katmanı — Vitest ve Playwright (Vite modu) bunu kullanır. Sahte katman **gerçek veri iddiasında bulunmaz**; geliştirme modunda ekranda "MOCK DATA" rozeti zorunludur.

## 9. Phase 02 — uygulanan komutlar (gerçek durum)

Kaynak: `apps/desktop/src-tauri/src/commands.rs`; TS bağları `apps/desktop/src/ipc/bindings.ts` (tauri-specta 2.0.0-rc.29 üretimi, elle düzenlenmez; `cargo test -p s-desktop export_bindings`). Her komut `build.rs` app manifest'inde listelenir ve yalnız `capabilities/main.json` içinde `allow-<komut>` olarak `main` penceresine verilir; listede olmayan hiçbir komut (ör. `plugin:fs|*`, `plugin:shell|*`, `plugin:window|set_size`) çağrılamaz — native QA'da ACL reddi doğrulandı.

| Komut | Risk | Girdi doğrulaması | Not |
|---|---|---|---|
| `app_get_info` | RO | — | sürüm, `ipcVersion` (1), Tauri/WebView2 sürümü, build türü |
| `app_get_capabilities` | RO | — | kalıcılık `Availability<PersistenceInfo>`, 9 sağlayıcının modu (native / fixture / unavailable) |
| `app_take_pending_route` | RO | — | tepsi › Ayarlar gibi, pencere yeniden yaratılırken açılacak rota |
| `app_close_main` | LOW | `CloseChoice` katı enum (`tray`/`quit`/`handling`/`cancel`) | yalnız S'nin kendisini gizler/kapatır |
| `app_quit` | LOW | — | geometri kaydı + çıkış |
| `settings_get` | RO | — | `SettingsSnapshot { document, status, repaired, persisted }` |
| `settings_set` | LOW | ≤ 64 KB, nesne olmalı, Rust'ta alan bazında yeniden kurulur (`s_core::prefs`) | bilinmeyen alanlar atılır |
| `settings_reset` | LOW | — | UI onayından sonra |
| `state_get_all` | RO | — | |
| `state_set` / `state_remove` | LOW | anahtar allow-list'i (`keys.rs`), kapsam Rust'ta belirlenir (user/demo), değer ≤ 256 KB, kontrol karakteri yok | |
| `state_clear` | LOW | `ClearScope` katı enum | yalnız Ayarlar › Gizlilik › "yerel veriyi sil" onayından sonra |
| `window_get_state` | RO | — | |

**Adlandırma sapması (gerekçeli):** §5'teki `settings_get/set` korundu; `state_*` (yerel anahtar-değer), `app_*` (yaşam döngüsü) ve `window_get_state` Phase 02 kabuğu için eklendi. Önekler risk anlamını korur (`get` = RO; `set/remove/clear/close/quit` = LOW).

**Hata davranışı:** bu tauri-specta sürümünde üretilen fonksiyonlar `Promise<T>` döner ve hatada `SError` nesnesi fırlatır (Result sarmalayıcısı yok). Serde'nin reddettiği girdiler (bilinmeyen enum, eksik argüman) Tauri'nin metin hatasıyla döner.

**Olaylar (Rust → main pencere, `emit_to("main", …)`):** `app://close-requested` (`"ask"|"tray"|"quit"`), `app://quit-requested`, `app://navigate` (`#/…`; frontend biçimi ayrıca doğrular).

**Pencere izinleri (core, minimum):** `core:event:allow-listen/unlisten`, `core:window:allow-minimize/toggle-maximize/internal-toggle-maximize/is-maximized/is-minimized/close/start-dragging/set-title` — özel başlık çubuğu için gereken en küçük küme.

## 10. Phase 03 — sistem ve güvenlik komutları (gerçek durum, 2026-12-01)
Toplam **23** tipli komut (13 Phase 02 + 10 Phase 03). Yeni komutlar `system_` / `security_` ön eklidir; sistem üzerinde **hiçbiri yazma yapmaz**.

| Komut | Risk | Girdi doğrulama (Rust) | Negatif test |
|---|---|---|---|
| `system_subscribe(client, topics[], rate, channel)` | READ_ONLY | `Client`/`Topic`/`Rate` serde enum (bilinmeyen dize ret), konu listesi boş değil, ≤ 24, tekilleştirilir; abonelik ≤ 16 | birim (`topics_are_validated`) + native (bilinmeyen konu/oran/istemci, boş liste) |
| `system_unsubscribe(id)` | READ_ONLY | u32 (idempotent) | — |
| `system_refresh(topic)` | READ_ONLY | `Topic` enum | serde |
| `system_get_process(pid, start)` | READ_ONLY | pid 1…2³¹−1, `start` sonlu > 0; start listedeki oluşturma zamanıyla ±1 ms eşleşmezse **NOT_FOUND** (PID yeniden kullanımı) | birim + native (pid 0, negatif start, yanlış start) |
| `system_get_history(metric, range)` | READ_ONLY | metrik allowlist: `cpu`, `mem`, `disk.read/write`, `net.rx/tx`, `gpu0–3`, `gpu0–3.temp`; `HistoryRange` enum | birim + native (SQL biçimli dize ret) |
| `system_get_history_stats()` | READ_ONLY | — | — |
| `system_clear_history()` | LOW_RISK | yalnız S'nin `metric_history` tablosu; UI'da onay diyaloğu; audit'e yazılır | native |
| `system_get_status()` | READ_ONLY | — | — |
| `security_list_sources()` | READ_ONLY | — | — |
| `security_list_audit(limit)` | READ_ONLY | 1…200 | birim + native (5000 ret) |

**Akış:** `system_subscribe` bir `Channel<Frame>` alır. `Frame { seq, at, disabled, cpu?, memory?, gpu?, disk?, network?, processes?, services?, ports?, docker?, wsl?, inventory?, health? }` — yalnız istenen ve değişen konular doludur. Her ölçüm `s-core::Metric` ile taşınır; `value` yalnız `AVAILABLE` / `STALE` durumunda doludur.

**Hız → aralık (dengeli profil):** live: hızlı metrikler 1 sn, süreçler 2 sn, portlar 5 sn, Docker 15 sn · normal (Home): 3 sn / 5 sn · slow (Atlas): 10 sn. Servisler 30 sn, WSL 60 sn, envanter talep üzerine (10 dk önbellek). "Tasarruflu" ×2; "Ayrıntılı" süreçler 1 sn.

**ACL:** `capabilities/main.json` yalnız bu 23 komutu verir; `shell/fs/sql/http/opener/process` eklentisi yok (Rust testi). Native QA'da `plugin:shell|execute`, `plugin:fs|read_file`, `plugin:process|kill`, `system_kill_process`, `system_run_command`, `docker_exec` reddedildi.

## 11. Phase 04 — proje komutları (gerçek durum, 2026-12-02)
| Komut | Risk | Not |
|---|---|---|
| `projects_list`, `projects_get(id)`, `projects_list_roots`, `projects_get_scan_status` | READ_ONLY | S veritabanından |
| `projects_start_scan(rootId?)`, `projects_cancel_scan` | READ_ONLY | izinli köklerde arka plan meta veri okuması |
| `projects_get_git(id, force)`, `projects_get_runtime(id)`, `projects_list_running`, `projects_list_tools(id)` | READ_ONLY | Git önbelleği 20 sn; çalışma bilgisi örnekleyici önbelleğinden |
| `projects_pick_root(kind)` | LOW_RISK | Windows klasör seçici; ön yüz yol gönderemez |
| `projects_remove_root(id)`, `projects_remove(id)` | LOW_RISK | yalnız S kayıtları; audit |
| `projects_update(id, patch)`, `projects_set_opened(id)` | LOW_RISK | `deny_unknown_fields`; not ≤ 4000, kategori ≤ 40 karakter, kontrol karakteri yok |
| `projects_open(id, tool)` | LOW_RISK | kapalı `ToolId`; exe/argüman Rust'ta; audit |
| `projects_open_web(id, remote)` | LOW_RISK | URL projenin kendi Git remote'undan yeniden hesaplanır ve doğrulanır; audit |

Kimlik biçimi `p` + 16 küçük onaltılık (`check_id`). Olay: `projects://scan-done { rootId, report }`. Hiçbir komut dosya yolu, exe, URL veya komut satırı kabul etmez. `capabilities/main.json` 40 komut (23 + 17). Not: `pick`, `remove`, `set_opened` önekleri §2 tablosunda yoktu; LOW_RISK olarak etiketlendi.

## 12. Phase 05 — çalışma alanı komutları (gerçek durum, 2026-12-02)
| Komut | Risk | Not |
|---|---|---|
| `workspaces_list`, `workspaces_get(id)`, `workspaces_list_templates`, `workspaces_list_apps`, `workspaces_get_topology`, `workspaces_preset_slots(preset, monitor≤15)` | READ_ONLY | S kayıtları; kurulum durumu dosya varlığından; topoloji Win32 |
| `workspaces_list_windows` | READ_ONLY | yalnız oturumluk `h`+16 hex pencere jetonu, uygulama kimliği, exe adı, PID, çerçeve, monitör, durum; **başlık yok** |
| `workspaces_get_status`, `workspaces_list_snapshots(id)`, `workspaces_list_history(id?, limit 1..200)` | READ_ONLY | yalnız S'nin kendi etkinleştirmeleri |
| `workspaces_plan_activation(id)`, `workspaces_plan_restore(snapshotId, launchMissing)`, `workspaces_discard_plan(token)` | READ_ONLY | plan Rust'ta; 120 sn tek kullanımlık jeton; hiçbir şey başlatılmaz/taşınmaz |
| `workspaces_save(id?, input, revision?)`, `workspaces_set_flags`, `workspaces_duplicate`, `workspaces_create_from_template` | LOW_RISK | `deny_unknown_fields`; ad ≤ 80, açıklama ≤ 500, kontrol karakteri yok; ≤ 12 uygulama; düzen 0..1 içinde ve ≥ %5; revizyon çakışması reddedilir |
| `workspaces_delete(id)`, `workspaces_snapshot_save`, `workspaces_snapshot_delete`, `workspaces_remove_app(id)` | LOW_RISK | yalnız S kayıtları; pencere/uygulama kapanmaz; silme audit'li |
| `workspaces_pick_app`, `workspaces_cancel` | LOW_RISK | native .exe seçici → Rust denetimi → aday jetonu; iptal adımlar arasında |
| `workspaces_add_app(token)` | CONFIRMATION_REQUIRED | yalnız seçicinin verdiği tek kullanımlık aday jetonu (ön yüz yol gönderemez) |
| `workspaces_execute(confirmation)` | CONFIRMATION_REQUIRED | plan jetonu + planın kendi aday pencereleri + onaylanan AI adımları; revizyon/topoloji/aday değiştiyse `stale` |

Kimlikler: çalışma alanı `w`+16 hex, özel uygulama `c`+16 hex, pencere `h`+16 hex, jeton 32 hex. Olay: `workspaces://progress` (`ActivationStatus`: durum, adım sonuçları, hedef/gerçek çerçeve). Hiçbir komut exe yolu, HWND, komut satırı veya URL kabul etmez. `capabilities/main.json` 65 komut (40 + 25).

## 13. Phase 06 — depolama komutları (gerçek durum, 2026-12-02)
| Komut | Risk | Not |
|---|---|---|
| `storage_get_overview`, `storage_get_status` | READ_ONLY | sürücüler (OS okuyucusu), kökler + son tarama özeti, tarama durumu, temizlik yeteneği (`dryRun`), sınırlar; overview sürücü başına en sık 3 saatte bir doluluk örneği kaydeder |
| `storage_get_view(scanId>0, node, depth 1..3)`, `storage_list_files(scanId, FileQuery)`, `storage_list_extensions(scanId)` | READ_ONLY | bellekteki ağaçtan; `FileQuery` `deny_unknown_fields`, sayfa 1..200, arama ≤ 120 kontrol karakteri yok, uzantı `[a-z0-9]{1,10}` |
| `storage_list_candidates(scanId)`, `storage_list_projects`, `storage_get_history(rootId?)`, `storage_compare(rootId)`, `storage_volume_history("X:\\")` | READ_ONLY | risk + gerekçe anahtarları; yalnız S özetleri |
| `storage_start_scan(rootId)`, `storage_cancel` | READ_ONLY | yalnız kayıtlı kök; arka plan iş parçacığı; `storage://scan-done` olayı |
| `storage_plan_cleanup(scanId, nodes 1..200)`, `storage_discard_plan(token)` | READ_ONLY | sunucu tarafı doğrulanmış plan; doğrulanan öğe varsa 120 sn tek kullanımlık jeton; hiçbir şey değişmez |
| `storage_pick_root`, `storage_add_volume("X:\\")`, `storage_add_project(id)`, `storage_remove_root(id)`, `storage_clear_history`, `storage_reveal(scanId, node)` | LOW_RISK | yalnız S kayıtları; kök kaldırma dosyaya dokunmaz; reveal yalnız taramadan kurulan yol |
| `storage_execute_cleanup(token)` | CONFIRMATION_REQUIRED | jeton tek kullanım; öğeler yeniden doğrulanır; **dry-run** (`moved = 0`) |

Hiçbir komut dosya sistemi yolu almaz. Kimlikler: kök/tarama `u32 > 0`, düğüm indeksi, jeton 32 hex. Hata anahtarları `errors.storage.*`, `errors.input.*`.

## 14. Phase 07 — AI komutları (gerçek durum, 2026-12-02)
| Komut | Risk | Not |
|---|---|---|
| `ai_get_overview`, `ai_refresh` | READ_ONLY | Sağlayıcılar: kurulum, entegrasyon, yetenekler, bağlantı + neden anahtarı, hook durumu, süreç atfı, Ollama listeleri (yalnız bağlıysa). Ayrıca oturumlar, köprü durumu ve gizlilik sayıları. `refresh` dosya denetimlerini yeniler. |
| `ai_list_events(before?, limit 1..200, session?)` | READ_ONLY | Sayfalı; `before` tam sayı ms; `session` `ais-` + 16 hex |
| `ai_plan_hooks(provider claude\|codex, action install\|remove)`, `ai_discard_plan(token)` | READ_ONLY | Önizleme: dosya, olaylar, kullanıcı/S hook sayısı, komut, yedek, sağlayıcı güveni. 120 sn tek kullanımlık jeton; hiçbir şey yazılmaz. |
| `ai_set_observe(provider, bool)`, `ai_set_connect(ollama, bool)`, `ai_set_department(session, dept?)`, `ai_set_testing(session, bool)`, `ai_set_retention(1..90)`, `ai_clear_history(provider?)` | LOW_RISK | Yalnız S kayıtları; `connect` yalnız Ollama |
| `ai_execute_hooks(token)` | CONFIRMATION_REQUIRED | Jeton tek kullanımlık; dosya özeti planla aynı olmalı; yedek + atomik yazma; audit |

- Olay: `ai://changed` (yük yok; ≤ 4/sn birleştirilir).
- `system_subscribe` istemcisi `ai` (AI Center açıkken süreç örneği).
- Hiçbir komut yol, istem veya serbest metin almaz.
- Hata anahtarları: `errors.ai.*`, `errors.input.*`.

## 15. Phase 08 — bilgi komutları (gerçek durum, 2026-12-03)
| Komut | Risk | Not |
|---|---|---|
| `knowledge_get_overview`, `knowledge_get_status`, `knowledge_list_sources`, `knowledge_list_tags` | READ_ONLY | Yalnız S kayıtları; başlangıçta indeksleme yok |
| `knowledge_search(query)` | READ_ONLY | Metin ≤ 200, `scope all\|documents\|notes`, filtreler (proje, tür, etiket ≤ 40, kaynak, tarih), `limit 1..50`, `offset ≤ 500`; terimler tırnaklanır; kesit `Seg {text, hit}` |
| `knowledge_list_documents(query)`, `knowledge_get_document(id)` | READ_ONLY | `limit 1..200`; önizleme ≤ 40 000 karakter, metin olarak |
| `knowledge_list_notes(project?, favorite?, tag?)`, `knowledge_get_note(id)` | READ_ONLY | |
| `knowledge_get_graph(project?, maxNodes 20..600)`, `knowledge_get_project(projectId)` | READ_ONLY | Grafik kesilirse `truncated` + `totalNodes` |
| `knowledge_retrieve(question ≤ 200, project?, k 1..10)` | READ_ONLY | Assistant uyarlayıcısı: yerel pasajlar; LLM yok, dışarı gönderim yok |
| `knowledge_plan_project(projectId, all)`, `knowledge_discard_plan(token)` | READ_ONLY | Yalnız meta veri önizlemesi + 5 dk tek kullanımlık jeton; hiçbir şey indekslenmez |
| `knowledge_cancel` | READ_ONLY | |
| `knowledge_pick_folder`, `knowledge_pick_file` | LOW_RISK | Native seçici → plan (yol ön yüzden gelmez) |
| `knowledge_start_index(sourceId?)` | LOW_RISK | Tek iş; meşgulse `errors.knowledge.busy` |
| `knowledge_remove_source(id)`, `knowledge_clear_index` | LOW_RISK | Yalnız S'nin indeksi/izni; dış dosyaya dokunmaz |
| `knowledge_create_note`, `knowledge_update_note`, `knowledge_set_favorite`, `knowledge_delete_note`, `knowledge_set_doc_tags`, `knowledge_link`, `knowledge_unlink` | LOW_RISK | Başlık ≤ 200, gövde ≤ 200 000, ≤ 12 etiket, kontrol karakteri yok |
| `knowledge_open_document(id)`, `knowledge_reveal_document(id)` | LOW_RISK | Yalnız Document ID; arka uç kökü/yolu yeniden doğrular, uzantı listesi; test modunda başlatma atlanır |
| `knowledge_add_source(token)` | CONFIRMATION_REQUIRED | Jeton tek kullanımlık; kök yeniden doğrulanır; audit |

- Olay: `knowledge://index-done` (`{sourceId, result}`; sonuç `ok\|cancelled\|limit\|unavailable`). İş sürerken ön yüz durumu 700 ms'de bir sorar; boşta sorgu yok.
- Hiçbir komut yol veya ham FTS sözdizimi kabul etmez; bilinmeyen alanlar reddedilir (`deny_unknown_fields`).
- Hata anahtarları: `errors.knowledge.*`, `errors.input.*`.

## 16. Phase 09 — otomasyon komutları (gerçek durum, 2026-12-03)
| Komut | Risk | Not |
|---|---|---|
| `automation_get_overview`, `automation_list`, `automation_get(id)`, `automation_get_catalog`, `automation_list_templates` | READ_ONLY | Yalnız S kayıtları; `id` = `wf` + 16 hex |
| `automation_validate(graph, policy)`, `automation_dry_run(graph, policy)` | READ_ONLY | ≤ 48 düğüm / 96 kenar; bilinmeyen tür/alan reddedilir; kuru çalıştırma yalnız salt okunur sondaj (`Probe`), hiçbir şey açmaz |
| `automation_list_runs(workflowId?, limit 1..200)`, `automation_get_run(id)`, `automation_list_revisions(id)` | READ_ONLY | |
| `automation_save(draft)` | LOW_RISK | `baseVersion` ile iyimser kilit (`errors.automation.conflict`); geçersiz akış kapalı kaydedilir; bekleyen onaylar geçersizleşir |
| `automation_set_enabled`, `automation_duplicate`, `automation_delete`, `automation_create_from_template(template, lang)`, `automation_set_paused`, `automation_clear_history(workflowId?)` | LOW_RISK | Geçersiz/hasarlı akış etkinleştirilemez; şablonlar kapalı ve hedefsiz oluşur; silme yalnız S kaydı |
| `automation_run(id)`, `automation_cancel(runId)`, `automation_deny(token)` | LOW_RISK | Elle çalıştırma; `confirm` adımları yine ayrı onay bekler; iptal geri alma yapmaz |
| ~~`automation_focus_state`~~ | — | **Phase 10'da kaldırıldı**: Focus tetikleyicileri native Focus motorunun sinyallerinden gelir (§17) |
| `automation_approve(token)` | CONFIRMATION_REQUIRED | Jeton yalnız motorun ürettiği 32 hex; tek kullanımlık, çalıştırma + düğüm + sürüm + parametre bağlı, ≤ 5 dk; SQLite'a yazılmaz |

- Olaylar: `automation://changed` (150 ms birleştirilmiş, yüksüz), `automation://effect` (`notify`, `activity`, `navigate` kapalı rota) — yalnız S içi. Phase 10: Focus başlat/durdur adımları kabukta native uygulanır (UI etkisi yok).
- Test modunda başlatma eylemleri süreç başlatmaz (kanıt `test`); AI olayları sentetiktir ve akış başlatmaz.
- Hata anahtarları: `errors.automation.*`, `errors.input.*`.

## 17. Phase 10 — Timeline & Focus komutları (gerçek durum, 2026-12-04)
| Komut | Risk | Not |
|---|---|---|
| `focus_get_status`, `focus_list_sessions(query)`, `focus_get_session(id)`, `focus_list_plans(day)` | READ_ONLY | `id` = `fs` + 16 hex; `day` = `YYYY-MM-DD` (2020–2100, takvim doğrulamalı); `limit` sınırlı |
| `activity_get_timeline(query)` | READ_ONLY | Aralık ≤ 62 gün, `limit` 1..5000, arama ≤ 80 karakter ve kontrol karakteri içermez; NaN/aralık dışı damga reddedilir. Sonuç `coverage` (S'nin çalıştığı aralıklar) ve `truncated` içerir |
| `activity_get_summary(query)` | READ_ONLY | ≤ 62 artan sıralı kova, kova ≤ 32 gün, toplam ≤ 120 gün; her kova `coverage: observed\|notObserved\|future` |
| `activity_get_settings`, `activity_plan_app_tracking`, `activity_plan_clear(input)` | READ_ONLY | Plan yanıtı tek kullanımlık jeton içerir (32 hex, süreli); önizleme tam satır sayılarını gösterir |
| `focus_start_session(input)`, `focus_pause_session`, `focus_resume_session`, `focus_cancel_session`, `focus_complete_session`, `focus_extend_session(minutes 1..120)`, `focus_start_break`, `focus_skip_break` | LOW_RISK | Yalnız S'nin kendi durumu. Mod `pomodoro\|deep\|extended\|custom\|open`; çalışma 5–240 dk, mola 0–60 dk; geçersiz geçiş `errors.focus.state`, süren blok `errors.focus.busy` |
| `focus_set_note(sessionId, note ≤ 500)`, `focus_set_goal(day, minutes 0..960 \| null)`, `focus_save_plan(input)`, `focus_set_plan_state`, `focus_delete_plan` | LOW_RISK | Not/başlık kontrol karakteri içermez; gün başına ≤ 24 plan |
| `activity_set_settings(patch)` | LOW_RISK | Saklama 7–365 gün, varsayılan hedef 0–960 dk; `appTracking: true` **reddedilir** (yalnız onayla açılır), `false` tek adımda kapatır |
| `activity_execute_app_tracking(token)`, `activity_execute_clear(token)` | CONFIRMATION_REQUIRED | Yalnız S'nin verdiği tek kullanımlık jeton; audit kaydında yalnız sonuç |

- Olaylar: `focus://changed`, `activity://changed` — yüksüz. Ön yüz durumu yeniden sorar.
- Hata anahtarları: `errors.activity.*`, `errors.focus.*`.

## 18. Phase 11 — S Assistant komutları (gerçek durum, 2026-12-04)
| Komut | Risk | Not |
|---|---|---|
| `assistant_get_settings`, `assistant_list_tools`, `assistant_list_conversations`, `assistant_get_conversation(id)`, `assistant_get_status` | READ_ONLY | `id` = `cv` + 16 hex. Ayarlar yalnız `keyStored` döndürür, anahtarı asla döndürmez. Araç listesi şema, risk ve izin bilgisini içerir |
| `assistant_set_settings(patch)` | LOW_RISK | `deny_unknown_fields`. Sınırlar: saklama 1–365 gün, zaman aşımı 10–300 sn, bağlam 2 000–48 000 karakter, yanıt 256–8 192 token. Model adı karakter kümesiyle sınırlıdır. Uç nokta: yalnız `https`, genel IP, kullanıcı bilgisi/sorgu yok |
| `assistant_set_key(provider, key)`, `assistant_delete_key(provider)` | LOW_RISK | Anahtar 8–512 yazdırılabilir ASCII, boşluk içermez. Yalnız Windows Credential Manager'a yazılır. Yanıt ayarlardır; anahtar dönmez. Audit kaydında yalnız sağlayıcı ve sonuç bulunur |
| `assistant_check_provider(provider)` | LOW_RISK | Yalnız model listesi alır (sohbet isteği yok). Ollama yalnız 127.0.0.1 |
| `assistant_send(input)` | LOW_RISK | Metin ≤ 4 000 karakter, kontrol karakteri yok. Belge ≤ 5. Yerel sağlayıcı / yerel modelde tur başlar (`started`). Dış sağlayıcıda `needsConsent` döner: önizleme + tek kullanımlık jeton; hiçbir şey gönderilmez |
| `assistant_stop(conversationId)`, `assistant_retry(conversationId, lang)`, `assistant_reject(token)`, `assistant_delete_conversation(id)`, `assistant_plan_clear` | LOW_RISK | Retry yalnız model isteğini yeniler; eylem yeniden çalışmaz, dış sağlayıcıda onay yeniden istenir. `plan_clear` önizleme sayıları + jeton döndürür |
| `assistant_confirm_send(token)` | CONFIRMATION_REQUIRED | Sağlayıcı ve modele bağlı, tek kullanımlık, 5 dk. Sağlayıcı/model değiştiyse `asl.err.changed` |
| `assistant_approve(token)` | CONFIRMATION_REQUIRED | Kart jetonu tek kullanımlık, 10 dk; plan, parametre ve konuşmaya bağlı. Plan canlı durumla yeniden çözülür; farklıysa reddedilir. Yürütme sahip engine'in yolundan geçer |
| `assistant_execute_clear(token)` | CONFIRMATION_REQUIRED | Tüm Asistan geçmişini siler |

- Olay: `assistant://event` — `turn{conversationId, turnId, state, error}`, `delta{…, text}`, `message{conversationId, message}`, `changed`. Anahtar, jeton (kart görünümü dışında) veya ham sağlayıcı hatası taşımaz.
- Hata anahtarları: `asl.err.*` (ör. `asl.err.approval`, `asl.err.changed`, `asl.err.privateEndpoint`, `asl.err.notCallable`).
- TS tip adları `Asst*` ön ekiyle üretilir (s-ai `ProviderId` ile ad çakışmasını önler; JSON biçimi değişmez).

## 19. Phase 12 — Unified System Atlas komutları (gerçek durum, 2026-12-04)
| Komut | Risk | Not |
|---|---|---|
| `atlas_get_graph(query)` | READ_ONLY | `AtlasQuery`, `deny_unknown_fields`. Alanlar: `layers` (8 katmandan alt küme), `search` (≤ 80 karakter, kontrol karakteri yok), `focus` (kanonik kimlik), `depth` 1–3, `projectId` (güvenli karakter, ≤ 64), `includeIdle`, `limit` 20–600 (varsayılan 400). Yanıt `AtlasView`: düğümler + kenarlar + katman durumları + toplamlar + `hidden`/`truncated` + `buildMs`/`queryMs` |
| `atlas_get_node(id)` | READ_ONLY | Kimlik `önek:parça` (önek 1–6 küçük harf, parça ≤ 140 güvenli karakter) veya `pc`/`asst`. Yanıt: düğüm + en fazla 200 ilişki + komşular. Bilinmeyen/izni geri alınmış düğüm → `errors.atlas.notFound` |

- Hata anahtarları: `errors.atlas.invalid` (alan adıyla), `errors.atlas.notFound`.
- Kenar `basis` bir i18n anahtarıdır (`atl.b.*`); `facts[].k` de öyle (`atl.f.*`). Değerler düz metindir, yol içermez.
- TS tip adları `Atlas*` ön ekiyle üretilir (`AtlasNode`, `AtlasEdge`, `AtlasQuery`, …).
- Settings → About veri kaynakları (`app_get_capabilities.providers`): masaüstü uygulamasında 11 kaynak da `native` (Phase 12 gerçeklik denetimi). `fixture` modu kaldırıldı; demo verisi yalnız tarayıcı prototipindedir.


## 20. Phase 13 — Masaüstü entegrasyonu komutları (gerçek durum, 2026-12-05)
Her komut önce çağıran pencerenin etiketini denetler (`only()`), ayrıca capability dosyaları pencereye bağlıdır (`main.json`, `island.json`, `dock.json`). Yanlış pencereden çağrı → `errors.desk.window`.

| Komut | Risk | Pencere | Not |
|---|---|---|---|
| `desktop_get_status()` | READ_ONLY | main | `DeskStatus`: ayarlar, kalıcılık, kısayol durumları, monitörler, Island monitörü + geri dönüş, başlangıç kaydı (`null` = okunamadı), yüzey, `nativeToasts: false`, medya/ses kullanılabilirliği, pil varlığı, görselleştirici durumu |
| `desktop_get_view()` | READ_ONLY | island, main | `DeskView` anlık görüntüsü (aynı içerik `desktop://island` olayıyla da gelir) |
| `desktop_get_dock()` | READ_ONLY | dock | `DeskDock`: yalnız ayarlardaki modüller + kayıt defterinde kurulu favoriler + kayıtlı projeler |
| `desktop_media_art(token)` | READ_ONLY | island | Oturumun yerel küçük resmi `data:` URL olarak; bilinmeyen token → `null`. Ağdan görsel indirilmez; gizlilik modunda verilmez |
| `desktop_set_settings(settings)` | LOW_RISK | main | `deny_unknown_fields`; Rust `normalized()` ile sınırlar (ör. üst boşluk ≤ 48, daralma 2–30 sn, bildirim 2–15 sn, dakika başı 1–10), tekilleştirme, istisnalarda yalnız çıplak `.exe` adı, Dock favorilerinde yalnız geçerli kimlik biçimi; geçersiz kısayol saklanmaz (kapalı). Kısayollar ve başlangıç kaydı eşzamanlı uygulanır, yanıt gerçek durumu taşır |
| `desktop_reset_settings()` | LOW_RISK | main | Varsayılanlara döner; başlangıç değeri varsa silinir |
| `desktop_island_input(input)` | LOW_RISK | island, main | `show/hide/toggle/expand/preview/collapse/leave`. `fullscreenOn/Off` her pencereden reddedilir (yalnız OS gözlemcisi). Island kendini `show` edemez. Island kapalıyken `hide` dışındaki her girdi → `errors.desk.islandOff` |
| `desktop_island_pin(kind \| null)` | LOW_RISK | island | Yalnız canlı etkinlik sabitlenebilir; etkinlik bitince sabitleme düşer |
| `desktop_notice_dismiss(id)` | LOW_RISK | island | Bellek içi bildirim kuyruğu |
| `desktop_open(route)` | LOW_RISK | island, dock | Kapalı `DeskRoute` kümesi → sabit `#/…` hash. Async (WebView2 kilitlenmesi, ADR-0023) |
| `desktop_media_control(token, action)` | LOW_RISK | island | Yalnız oturumun bildirdiği yetenek; bilinmeyen/bayat token → `desk.err.stale`, desteklenmeyen → `desk.err.unsupported`, reddedilen → `desk.err.refused` |
| `desktop_media_select(token \| null)` | LOW_RISK | island | Gösterilen oturumu seçer |
| `desktop_set_volume(percent)` | LOW_RISK | island | 0–100, dışı reddedilir; S'nin kendi değişikliği ses göstergesini tetiklemez |
| `desktop_set_mute(muted)` | LOW_RISK | island | Varsayılan çıkış aygıtı |
| `desktop_focus(action)` | LOW_RISK | island | `pause/resume/break/skipBreak/complete` → Phase 10 Focus motoru (aynı doğrulama) |
| `desktop_automation_cancel(runId)` | LOW_RISK | island | Mevcut otomasyon iptal yolu; bilinmeyen çalıştırma → `errors.desk.notRunning` |
| `desktop_dock_launch(id)` | LOW_RISK | dock | Yalnız ayarlardaki kimlikler: `m:<modül>` (S ekranı), `k:`/`c…` (kayıt defteri, `launcher` parmak izi yeniden doğrulaması), `p:<proje>`; denetim kaydı |

- Olaylar: `desktop://island` (`DeskView`), `desktop://viz` (`VizFrame`: 32 bant, tepe, dalga, seviye, `silent`; yalnız Island görünür ve görselleştirici açıkken), `desktop://dock`.
- Ana pencere navigasyonu: mevcut `app://navigate`; `#/command` bir ekran değildir, S Command paletini açar.
- Asistan: üç yeni tipli araç `launch_application` (Confirm), `control_media` (Low), `set_system_volume` (Low). Yalnız onay kartıyla uygulanır. Denetim konuları `launchApp:<kimlik>`, `media`, `volume`. Toplam araç sayısı 30.
- Hata anahtarları: `errors.desk.window`, `errors.desk.islandOff`, `errors.desk.save`, `errors.desk.startup`, `errors.desk.notRunning`, `desk.err.unavailable`, `desk.err.stale`, `desk.err.unsupported`, `desk.err.refused`, `desk.err.invalid` (Island bunları kendi `nisl.err.*` metinlerine eşler), `launch.r.*` (6).

## 21. Phase 14 — Windows Control Engine komutları (gerçek durum, 2026-12-06)
Risk her zaman Rust'ta belirlenir (`Action::risk`); ön yüzün gönderdiği risk alanı tanınmaz (`deny_unknown_fields`). Her komut pencere etiketini denetler (`only()`); izinler pencereye bağlıdır.

| Komut | Risk | Pencere | Not |
|---|---|---|---|
| `control_get_capabilities()` | READ_ONLY | main | 35 yetenek: kullanılabilirlik, işlemler, risk, onay, son doğrulama, neden, Ayarlar yönlendirmesi, `redirectOnly` |
| `control_get_audio()` | READ_ONLY | main, island | Ana ses durumu + uygulama oturumları (kimlik `as`+16 hex) + giriş aygıtı adları (yakalama yok) |
| `control_get_displays()` | READ_ONLY | main, island | Monitörler (`\\.\DISPLAYn`), kip, DPI, yön, parlaklık (WMI/DDC), desteklenen kipler, bekleyen geri alma |
| `control_get_network()` | READ_ONLY | main, island | Bağlantı, bağdaştırıcılar, Wi-Fi (konum izni yoksa `permissionRequired`), radyolar |
| `control_get_devices()` | READ_ONLY | main | Eşleştirilmiş Bluetooth + klavye/fare; kimlikler özetlenmiş, pil yalnız Windows verirse |
| `control_get_status()` | READ_ONLY | main, island | Güç (planlar, bekleyen işlem + mekanizma), bekleyen ekran değişikliği; test modunda sentetik kayıt |
| `control_list_windows()` | READ_ONLY | main | Yönetilebilir pencereler: kimlik metni `hwnd-pid-start` (hex), yalnız exe adı (başlık yok) |
| `control_list_roots()` / `control_list_items(folder)` / `control_search_files(query, ext)` | READ_ONLY | main | İzinli kökler (kayıtlı proje klasörleri); opak öğe kimlikleri `it`+16 hex; sınırlı derinlik/ziyaret/sonuç; reparse izlenmez |
| `control_clipboard_read()` | READ_ONLY | main | Yalnız açık kullanıcı isteği; içerik saklanmaz, loglanmaz |
| `control_direct(action)` | LOW_RISK | main, island | Yalnız `direct` sınıfı (ses, parlaklık, sessize alma, Ayarlar sayfası, pano yazma, ekran görüntüsü, pencere düzenleme, açma/gösterme, koru/geri al/iptal). Riskli eylem → `ctl.err.needsApproval` |
| `control_plan(action)` | LOW_RISK | main, island | Hedef parmak izi + önizleme satırları + uyarılar + tek kullanımlık jeton (confirm 120 sn, highRisk 60 sn) |
| `control_execute(token)` | CONFIRM / HIGH | main, island | Jeton bir kez; hedef yeniden doğrulanır (`ctl.err.stale`); süresi dolmuş/bilinmeyen jeton reddedilir |
| `control_reject(token)` | LOW_RISK | main, island | Plan (eylem veya profil) düşürülür |
| `control_get_prefs` / `control_set_prefs(prefs)` | LOW_RISK | main (+ island okuma) | Hızlı kart sırası, geçmiş tut, Timeline'a ekle (varsayılan kapalı) |
| `control_get_history` / `control_clear_history` | READ_ONLY / LOW_RISK | main | En fazla 200 satır: zaman, tür, kaynak, sonuç anahtarı |
| `control_list_snippets` / `control_save_snippet` / `control_remove_snippet` / `control_copy_snippet` | LOW_RISK | main | Kullanıcının açıkça kaydettiği metinler (≤ 100, ≤ 4000 karakter) |
| `control_list_profiles` / `control_save_profile` / `control_remove_profile` | LOW_RISK | main | ≤ 24 profil; yalnız desteklenen alanlar; bilinmeyen alan reddedilir |
| `control_plan_profile(id)` / `control_apply_profile(token)` | LOW_RISK / CONFIRM | main | Adım adım destek önizlemesi; tek kullanımlık; her adımın gerçek sonucu |

- `CtlAction` (34 tür) yol, komut satırı, URI, kayıt defteri yolu veya betik alanı içermez. Ayarlar sayfaları kapalı `CtlSettingsPage` kümesidir; ham `ms-settings:` dizesi reddedilir.
- Olay: `control://event` (`CtlEvent`: done / refused / displayPending / displayReverted / powerPending / powerCancelled) → main ve island.
- Asistan araçları (+10): `get_windows_status`, `find_authorized_file` (okuma); `set_brightness`, `set_app_volume`, `arrange_window`, `power_action`, `set_radio`, `open_windows_settings`, `copy_to_clipboard`, `take_screenshot` (onay kartı → `s-control` jetonu). Toplam araç 40.
- Otomasyon düğümleri (+5): `desktopEvent` tetikleyicisi; `setVolume`, `pauseMedia`, `setBrightness`, `lockComputer` (dördü de Confirm, her çalıştırmada onay — ADR-0019).
- Hata anahtarları: `ctl.err.*` (invalid, stale, notAllowed, needsApproval, token, expired, notFound), `ctl.r.*` (nedenler ve sonuçlar), `errors.ctl.invalid`, `errors.ctl.save`.

## 22. Phase 15 — AI Task Orchestration komutları (gerçek durum, 2026-12-06)
Risk etiketi `commands.rs` `COMMAND_RISK` içinde tutulur. Girdiler Rust'ta doğrulanır: `deny_unknown_fields`, kimlik `tk|ag|tm` + 16 hex, model adı bayrak olamaz, sınırlar uygulanır. Hatalar `orch.e.*` / `orch.err.*` / `orch.dag.*` anahtarlarıyla döner.

| Komut | Risk | Pencere | Not |
|---|---|---|---|
| `orch_get_overview` / `orch_get_task(id)` / `orch_get_review` / `orch_get_diff(id)` / `orch_list_registry` | READ_ONLY | main | Görevler, sağlayıcı yetenekleri, departman durumları, ayarlar; diff sınırlı ve yalnız S worktree'sinde |
| `orch_get_briefs` | READ_ONLY | main, island | En fazla 8 kısa durum (başlık, istem ve sonuç yok) |
| `orch_set_draft(draft)` / `orch_delete_task(id)` / `orch_create_copy(id)` | LOW_RISK | main | Taslak; düzenleme onayı geçersiz kılar |
| `orch_set_agent` / `orch_delete_agent` / `orch_set_team` / `orch_delete_team` / `orch_create_team_drafts` | LOW_RISK | main | Profiller izinleri hiçbir zaman genişletmez |
| `orch_set_review(id, review)` / `orch_start_gated(id)` / `orch_resume_provider(provider)` | LOW_RISK | main | Kabul ≠ merge; manuel kapı; duraklatılan sağlayıcıyı kullanıcı açar |
| `orch_set_settings(settings, timeline)` | LOW_RISK | main | Limitler, gizlilik, Timeline (varsayılan kapalı) |
| `orch_cancel_task(id)` | LOW_RISK | main, island | Kuyruktaki görev hiç başlamaz; çalışan göreve Ctrl+C gönderilir |
| `orch_open_file(id, index)` | LOW_RISK | main | Git'ten okunan değişen dosya dizini; worktree kapsamında gösterilir |
| `orch_plan_tasks(ids)` / `orch_execute_tasks(token)` | LOW_RISK / CONFIRM | main | Tam istem + argv + erişim önizlemesi; tek kullanımlık jeton (10 dk) |
| `orch_plan_workspace(id)` / `orch_execute_workspace(token)` | LOW_RISK / CONFIRM | main | `s-task/*` worktree'si (5 dk) |
| `orch_plan_stop(id)` / `orch_execute_stop(token)` | LOW_RISK / CONFIRM | main | Yalnız iptal isteği ve bekleme süresinden sonra (60 sn) |
| `orch_plan_clear` / `orch_execute_clear(token)` | LOW_RISK / CONFIRM | main | Yalnız bitmiş kayıtlar silinir |
| `orch_reject_plan(token)` | LOW_RISK | main | Plan veya Durdur planı düşürülür |

- Olay: `orch://event` (main + island): tür, görev, başlık, sağlayıcı, departman, proje, durum, kaynak.
- Phase 20A: `voice_plan_cloud()` READ_ONLY → `voice_execute_cloud(token)` CONFIRMATION_REQUIRED (yalnız ana pencere; tek kullanımlık, 120 sn). Asistan aracı (+1): `draft_automation(template, language?)` — onay kartı, kapalı otomasyon.
- Asistan araçları (+3): `get_ai_tasks` (okuma), `draft_ai_task` (onay kartı → yalnız salt okunur taslak), `cancel_ai_task` (model çağıramaz).
- Otomasyon: `aiTaskEvent` tetikleyicisi (created, started, completed, failed, awaitingApproval, cancelled). AI olayıyla tetiklenen akış Confirm riskli eyleme ulaşamaz.

## 23. Phase 16 — S Voice komutları (gerçek durum, 2026-12-07)
Risk etiketi `commands.rs` `COMMAND_RISK` içinde. Her komut çağıran pencereyi Rust'ta denetler (`desktop_cmd::only`). Girdiler Rust'ta doğrulanır: ayar aralıkları, katalogdaki kimlik, oturum kimliği (eski oturum reddedilir), dil `tr|en`, metin sınırı. Hatalar `voi.e.*` anahtarlarıyla döner. Olaylar: `voice://status` (main, island), `voice://level` (main, island; yalnız açık mikrofonun gerçek düzeyi), `voice://transcript` (main; yalnız oturum kimliği — metin `voice_take_transcript` ile bir kez alınır), `voice://install` (main).

| Komut | Risk | Pencere | Not |
|---|---|---|---|
| `voice_get_status` / `voice_list_devices` / `voice_list_voices` / `voice_list_models` | READ_ONLY | main | Durum + ayarlar + kısayol; mikrofonlar yalnız listelenir (açılmaz) ve Windows izni; Windows sesleri dil etiketiyle; katalog + kurulu boyut |
| `voice_take_transcript` | READ_ONLY | main | Geçerli oturumun transkripti, bir kez; iptal edilmiş/eski oturumunki `null` |
| `voice_set_settings(settings)` | LOW_RISK | main | Doğrulanır; ducking `true` reddedilir; kapatmak oturumu ve yardımcıyı bitirir |
| `voice_start(from: button\|micTest)` | LOW_RISK | main, island | Ses kapalı / model yok / meşgul / izin yok → ret; `micTest` yalnız düzey gösterir, 5 sn'de biter |
| `voice_stop(session)` / `voice_cancel` | LOW_RISK | main, island | Bitir (tanı) / iptal (sonuç atılır) |
| `voice_submitted(session)` / `voice_progress(session, thinking\|awaitingApproval\|completed)` | LOW_RISK | main | İncelenen metin gönderildi / Assistant ilerlemesi; onay **vermez** |
| `voice_speak(session, text, lang)` / `voice_test_voice(lang)` / `voice_stop_speaking` / `voice_replay` | LOW_RISK | main (`voice_stop_speaking` island da) | Düz metin, 8000 karakter; dilin gerçek Windows sesi yoksa ret |
| `voice_plan_install(id)` / `voice_execute_install(token)` | READ_ONLY / CONFIRM | main | Plan: boyut, lisans, ana makineler, çalışma zamanı gereksinimi; jeton 5 dk, tek kullanımlık; SHA-256 doğrulaması |
| `voice_cancel_install` | LOW_RISK | main | Süren indirmeyi durdurur; yarım dosya kalmaz |
| `voice_plan_remove(id)` / `voice_execute_remove(token)` | READ_ONLY / CONFIRM | main | Kurulu değilse ret; önce yardımcı kapatılır; jeton 2 dk |

## 24. Phase 18 — Personal Intelligence komutları (gerçek durum, 2026-12-07)
Risk etiketi `commands.rs` `COMMAND_RISK` içinde; hepsi yalnız `main` pencere (`desktop_cmd::only`), Island/Remote'ta yok. Girdiler Rust'ta doğrulanır: içerik ≤ 1000 karakter, kontrol karakteri reddedilir (satır sonu/sekme hariç), kapalı kategori/saklama/hedef türü, kimlik biçimi (`mm`/`gl` + 16 hex), proje kimliği biçimi, bilinmeyen alan reddi (`deny_unknown_fields`), Home kartı kapalı listesi. Hatalar `int.err.*` / `errors.input.*` anahtarlarıyla. Olay yok (yoklama yok; ekran açılış/sekme/eylemde okur).

| Komut | Risk | Not |
|---|---|---|
| `intel_get_overview` / `intel_get_privacy` / `intel_export` | READ_ONLY | Sayılar, ayarlar, profil; gizlilik raporu (`encrypted: false`, `secureErase: false`); JSON dışa aktarma |
| `intel_list_memories(filter)` / `intel_list_history(limit)` | READ_ONLY | Arama, kategori, proje, durum; geçmiş yalnız eylem + zaman |
| `intel_get_briefing` / `intel_list_continuity(limit)` / `intel_get_continuity(projectId)` | READ_ONLY | Motor kapalıyken boş; devam adımları yalnız bağlantı |
| `intel_get_analytics(range)` / `intel_list_recommendations` / `intel_list_proposals` / `intel_list_goals` | READ_ONLY | Yetersiz veri açıkça; puan yok; öneriler kanıtlı |
| `intel_preview_context(query, projectId)` | READ_ONLY | Assistant'ın göreceği yerel bağlam; talimat benzeri/Assistant'a kapalı kayıt `withheld`; `externalAllowed` hep `false` |
| `intel_set_settings` / `intel_set_profile` | LOW_RISK | Doğrulanır; profil metinlerinde hassas veri reddi |
| `intel_create_memory(input, sensitiveAck)` / `intel_update_memory(id, patch, sensitiveAck)` | LOW_RISK | Kimlik bilgisi her zaman ret; diğer hassas sınıflar yalnız kullanıcı + açık onay; yineleme ret; sınır 1000 |
| `intel_approve_memory(id, content)` / `intel_reject_memory(id)` / `intel_remove_memory(id)` | LOW_RISK | Öneri onay/ret (ret parmak izi hatırlanır); kayıt silme |
| `intel_refresh_suggestions` / `intel_dismiss(key, days)` | LOW_RISK | Öneriler kapalıyken ret; kapat (gün) / sustur |
| `intel_create_goal` / `intel_update_goal` / `intel_delete_goal` | LOW_RISK | Hedef ≤ 100; ilerleme yalnız ölçülen Focus veya işaretli adımlar |
| `intel_plan_clear(input)` / `intel_execute_clear(token)` | CONFIRMATION_REQUIRED | Kapsam `all|category|suggested|history|profile`; plan sayıları gösterir, hiçbir şey değiştirmez; jeton 32 hex, 2 dk, tek kullanımlık |

Assistant (Phase 11 kaydı, `model_callable: false`, yalnız Local Intelligence): `get_personal_briefing`, `get_project_continuity`, `recall_memories`, `get_personal_analytics` (READ); `remember_memory`, `forget_memory` (LOW, onay kartı). Uzak konuşma kapsamında değiller.

## 25. Phase 19 — Unified Experience komutları (gerçek durum, 2026-12-07, ADR-0029)
Risk etiketi `commands.rs` `COMMAND_RISK` içinde. Pencere kısıtı `desktop_cmd::only` ile uygulanır ve capability dosyalarında karşılığı vardır; Remote'ta bu komutların hiçbiri yoktur. Bütün girdiler Rust'ta doğrulanır (negatif test: `unified_cmd::untrusted_inputs_are_refused`).

| Komut | Pencere | Risk | Not |
|---|---|---|---|
| `unified_get_context` | main | READ_ONLY | Tek aktif proje + gerekçe (`focus`/`workspace`/`recent`), bekleyen onay/AI/okunmamış/uyarı sayıları |
| `unified_list_activity(category, days, limit)` | main | READ_ONLY | Kategori kapalı listeden; gün 1…30, limit 1…200; türetilmiş akış, uygulama başlığı/ses/mesaj içeriği yok |
| `unified_mark_activity_seen(until)` | main | LOW_RISK | Sonlu, > 0, ≤ şimdi + 60 sn; yalnız ileri gider |
| `unified_list_approvals` | main | READ_ONLY | Jetonsuz dizin; amaç, hedef, kapsam, risk, süre, yan etki, tipli `href`; toplu onay yok |
| `unified_get_privacy` | main | READ_ONLY | 11 kategori; gerçek durum + denetim rotası |
| `unified_search_personal(query, limit)` | main | READ_ONLY | 2…200 karakter, kontrol karakteri yok, limit 1…10; motor kapalıysa boş; yalnız `#/intelligence/...` rotaları |
| `unified_island_personal` | island | READ_ONLY | Yalnız sayılar + devam projesi; ayar kapalıysa `enabled: false` |
| `desktop_island_session_get` / `desktop_island_session_set(session)` | island | READ_ONLY / LOW_RISK | Taslak ≤ 4000 karakter, sohbet kimliği biçim denetimli; yalnız bellekte |

`desktop_open("assistantSession")` kapalı `Route` enum'u ile çalışır. Taslak yüzde-kodlanır ve gönderilmez. Testler: `island_hand_off_is_a_typed_route_and_never_carries_markup_or_paths`, `deep_links_accept_only_s_routes`.

## 26. Phase 21 — S Backup ve modül komutları (gerçek durum, 2026-12-08, ADR-0030, ADR-0031)
Hepsi yalnız ana pencereden çağrılabilir. Kimlikler ve jetonlar biçim denetiminden geçer; bilinmeyen alan reddedilir.

| Komut | Risk | Not |
|---|---|---|
| `backup_get_status`, `backup_list`, `backup_get_history`, `backup_estimate`, `backup_plan_remove` | READ_ONLY | |
| `backup_pick_target`, `backup_add_file` | LOW_RISK | Yol native dialogdan gelir |
| `backup_set_settings`, `backup_create`, `backup_cancel`, `backup_verify`, `backup_reveal` | LOW_RISK | Parola yalnız `create` / `verify` / `prepare_restore` çağrısında |
| `backup_prepare_restore`, `backup_discard_restore` | LOW_RISK | Canlı veriyi değiştirmez |
| `backup_execute_remove`, `backup_execute_restore`, `backup_execute_restart` | CONFIRMATION_REQUIRED | Tek kullanımlık jeton veya onaylanmış bekleyen geri yükleme |
| `modules_list` | READ_ONLY | |
| `modules_set_enabled` | LOW_RISK | Yalnız isteğe bağlı modüller |

Olaylar (verisiz): `backup://changed` (200 ms'de en çok bir), `modules://changed`. Kapalı modülün her komutu `errors.module.off` döndürür.

## 27. Phase 22 — Geliştirici Merkezi ve terminal komutları (gerçek durum, 2026-12-08, ADR-0032, ADR-0033)
**`developer_*`: yalnız ana pencere.** Hiçbiri komut satırı, program yolu veya klasör yolu almaz; proje kimliği, profil kimliği ve kapalı enum alır.

| Komut | Risk | Not |
|---|---|---|
| `developer_list_tools`, `get_environment`, `list_dependencies`, `get_graph`, `get_prefs`, `git_overview`, `git_diff`, `git_commit`, `github_state`, `list_runs`, `run_output`, `list_ports`, `get_docker`, `docker_stats`, `docker_logs`, `get_wsl` | READ_ONLY | `git_commit` bir commit'in ayrıntısını okur |
| `developer_github_account`, `github_overview`, `github_run` | READ_ONLY, ağ | Yalnız GitHub izni açıkken ve kullanıcı isteyince |
| `developer_set_prefs`, `save_profile`, `delete_profile`, `stop_run`, `check_port`, `open_port`, `open_site`, `open_github` | LOW_RISK | `check_port` yalnız kayıtlı loopback portu |
| `developer_plan_git`, `plan_run`, `plan_docker` | READ_ONLY | Tek kullanımlık jeton üretir |
| `developer_execute_git`, `execute_run`, `execute_docker`, `execute_kill` | CONFIRMATION_REQUIRED | Jeton, planın gösterdiği duruma bağlı |

**`terminal_*`**

| Komut | Pencere | Risk |
|---|---|---|
| `terminal_attach`, `detach`, `read`, `write`, `resize`, `boot`, `close_window`, `share` | Yalnız `terminal` | Kullanıcı girişi; oturum kirası ister |
| `terminal_list_shells`, `list`, `open`, `rename`, `close`, `get_settings`, `set_settings` | `main`, `terminal` | LOW_RISK; `open` komut taşımaz |
| `terminal_execute_kill` | `main`, `terminal` | CONFIRMATION_REQUIRED |
| `terminal_show`, `take_share` | Yalnız `main` | LOW_RISK |

Olaylar: `developer://changed`, `terminal://changed` (verisiz); `terminal://data` yalnız oturum kimliği taşır, çıktı `terminal_read` ile alınır.

## 28. Phase 23 — S Vision komutları (2026-12-09, ADR-0034, ADR-0035)
**`vision_*`: yalnız ana pencere**, iki istisna dışında: `vision_select_region` ve `vision_cancel` Island'dan da çağrılabilir. Hiçbiri dosya yolu almaz; dosya ve kayıt konumu Windows iletişim kutusundan gelir. Kapalıyken her komut `errors.vision.off`, modül kapalıyken `errors.module.off` döndürür.

| Komut | Risk | Not |
|---|---|---|
| `vision_get_status`, `list_sources`, `get_view`, `get_payload`, `get_support`, `list_records`, `get_record_image` | READ_ONLY | Pencereler yalnız program adıyla; kayıt kimliği 32 onaltılık karakter |
| `vision_plan_analysis`, `plan_clear` | READ_ONLY | Hiçbir şey göndermez; tek kullanımlık jeton |
| `vision_set_settings`, `visit`, `capture`, `select_region`, `open_file`, `edit`, `undo`, `redo`, `export`, `discard`, `read_text`, `cancel`, `check_model`, `delete_record`, `link_record` | LOW_RISK | `capture` kapalı enum (`display`/`window` + anahtar); alan yalnız görünür seçiciyle; `check_model` yalnız model adını yerel Ollama'ya sorar |
| `vision_execute_analysis`, `execute_clear` | CONFIRMATION_REQUIRED | Jeton sağlayıcı, model, uç nokta, istem ve görüntü SHA-256'sına bağlı |

Olaylar: `vision://changed` (verisiz), `vision://error` (yalnız i18n anahtarı). Uzak geçitte Vision yolu yoktur.
