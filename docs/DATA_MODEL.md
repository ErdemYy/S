# S — Veri Modeli

Tek yerel SQLite veritabanı (`%APPDATA%\S\s.db`, WAL modu). Şema migration'larla yönetilir (`s-persistence`). Bu belge **mantıksal** modeldir; sütun ayrıntıları ilgili fazın migration'ında kesinleşir.

## 1. Genel kurallar

- Kimlikler: ULID (`TEXT`, sıralanabilir). Dış kaynak kimlikleri (PID, container id) ayrı sütunda.
- Zaman: UTC Unix milisaniye (`INTEGER`). Arayüzde yerel saate çevrilir.
- Yollar: kanonik, `\\?\` öneki olmadan, orijinal büyük/küçük harf korunur; karşılaştırma için `path_key` (küçük harf, normalize).
- Silme: kullanıcı verisinde yumuşak silme yok — gizlilik gereği kullanıcı sildiğinde fiziksel silinir. İş geçmişi (audit) istisna, kendi saklama politikası var.
- Her tablo bir modüle aittir; başka modül yazamaz (okuma, sahip modülün API'si üzerinden).
- JSON sütunları yalnızca şeması sürümlenen yapılar için (`*_json`, `schema_version` alanı ile).

## 2. Ortak tipler (`s-core`)

```rust
enum Availability<T> {
    Available(T),
    Stale { value: T, age_ms: u64 },
    Unknown { reason: ReasonCode },            // kaynak var ama şu an değer üretemedi
    Unavailable { reason: ReasonCode },        // bu sistemde/kurulumda desteklenmiyor
    PermissionRequired { permission: PermissionId },
}

struct Provenance {
    source: SourceId,        // ör. "pdh:\\GPU Engine(*)\\Utilization Percentage", "nvml", "sysinfo"
    method: SampleMethod,    // Measured | Derived | UserProvided | Imported
    sampled_at: Timestamp,
}

enum RiskLevel { ReadOnly, LowRisk, ConfirmationRequired, Privileged }  // FORBIDDEN tip olarak yoktur
```

`ReasonCode` örnekleri: `REQUIRES_ADMIN`, `NO_SENSOR`, `DRIVER_MISSING`, `SERVICE_NOT_RUNNING`, `NOT_INSTALLED`, `UNSUPPORTED_BY_PROVIDER`, `RATE_LIMITED`, `TIMEOUT`.

## 3. Tablolar (modüle göre)

### Platform (`s-persistence`, `s-security`)
| Tablo | Amaç | Ana alanlar |
|---|---|---|
| `schema_migrations` | Migration sürümü | version, applied_at, checksum |
| `settings` | Anahtar/değer ayarlar | key, value_json, updated_at |
| `allowed_roots` | İzinli klasör kökleri | id, path, path_key, purposes (projects/storage/knowledge), recursive, created_at |
| `permission_grants` | Özellik izinleri | id, permission_id, scope_json, granted_at, expires_at, revoked_at |
| `audit_log` | Ekle-yalnız işlem kaydı | id, ts, actor, action, risk, target_summary, outcome, token_id, prev_hash, hash |
| `jobs` | Uzun iş geçmişi | id, kind, state, progress, started_at, finished_at, error_code |

### System (`s-system`)
| Tablo | Amaç | Ana alanlar |
|---|---|---|
| `metric_samples_1m` | 1 dk toplulaştırma | ts_bucket, metric_id, min, avg, max, availability |
| `metric_samples_1h` | 1 saat toplulaştırma | aynı |
| `hardware_inventory` | Donanım envanteri anlık görüntüsü | captured_at, inventory_json |

Ham 1 sn örnekler yalnızca bellekte halka tamponda tutulur (ör. son 10 dk).

### Projects (`s-projects`)
| Tablo | Amaç | Ana alanlar |
|---|---|---|
| `projects` | Keşfedilen/eklenen projeler | id, root_id, path, name, kind, technologies_json, cover_ref, color, pinned, last_opened_at |
| `project_snapshots` | Git/boyut anlık görüntüsü | project_id, captured_at, branch, head_sha, ahead, behind, dirty_count, size_bytes |
| `project_phases` | Faz takibi | id, project_id, name, status, order, started_at, completed_at |
| `notes` | Notlar (proje veya genel) | id, project_id?, title, body_md, updated_at |
| `tasks` | Görevler | id, project_id?, phase_id?, title, status, due_at, completed_at |

### Workspaces (`s-workspace`, `s-window`)
| Tablo | Amaç | Ana alanlar |
|---|---|---|
| `workspaces` | Tanımlar | id, name, template, icon, created_at |
| `workspace_items` | Öğeler | id, workspace_id, kind (app/folder/url/project/service), target_json, order, delay_ms |
| `window_layouts` | Pencere düzenleri | id, workspace_id, monitor_topology_hash, layout_json |

### Storage (`s-storage`)
| Tablo | Amaç | Ana alanlar |
|---|---|---|
| `storage_scans` | Tarama oturumları | id, root_id, started_at, finished_at, state, total_bytes, file_count |
| `storage_entries` | Toplulaştırılmış ağaç (dosya başına değil, klasör + büyük dosyalar) | scan_id, path, parent_path, size_bytes, file_count, is_reparse, category |
| `cleanup_operations` | Temizlik işlemleri | id, plan_hash, created_at, executed_at, items_json, bytes, outcome, undo_kind |

### Knowledge (`s-knowledge`)
| Tablo | Amaç | Ana alanlar |
|---|---|---|
| `kn_documents` | İndekslenen belgeler | id, path, mime, size, mtime, content_hash, indexed_at, status |
| `kn_chunks` | Metin parçaları | id, document_id, ordinal, text, heading_path |
| `kn_chunks_fts` | FTS5 sanal tablo | text (unicode61 remove_diacritics 2) |
| `kn_embeddings` | İsteğe bağlı vektörler | chunk_id, model_id, vector BLOB |
| `kn_links` | İlişkiler | src_kind, src_id, dst_kind, dst_id, relation, confidence, origin (extracted/inferred) |

### Automations (`s-automation`)
| Tablo | Amaç | Ana alanlar |
|---|---|---|
| `automations` | Akış tanımları | id, name, enabled, graph_json, schema_version, risk_max, updated_at |
| `automation_runs` | Çalıştırma geçmişi | id, automation_id, trigger, dry_run, started_at, finished_at, outcome, log_json |

### AI (`s-ai`)
| Tablo | Amaç | Ana alanlar |
|---|---|---|
| `ai_providers` | Yapılandırılmış sağlayıcılar | id, kind, display_name, endpoint, credential_ref, capabilities_json |
| `ai_sessions` | Gözlemlenen/başlatılan oturumlar | id, provider_id, project_id?, source (cli_log/api/manual), started_at, ended_at, summary |
| `ai_usage` | Resmi API'den alınan kullanım | provider_id, period, input_tokens, output_tokens, cost_minor, currency, provenance |
| `prompts` | Prompt kütüphanesi | id, title, body, variables_json, tags, version, updated_at |
| `handoffs` | Handoff belgeleri | id, project_id, title, body_md, created_at |

### Activity (`s-activity`)
| Tablo | Amaç | Ana alanlar |
|---|---|---|
| `activity_spans` | Ön plan uygulama aralıkları | id, app_id, window_title? (izinli), start_at, end_at, project_id? |
| `apps` | Uygulama kimlikleri | id, exe_name, display_name, icon_ref |
| `focus_sessions` | Odak oturumları | id, started_at, planned_ms, actual_ms, outcome, project_id? |
| `goals` | Günlük hedefler | id, date, title, done |

## 4. Saklama ve temizlik

Her tabloya ait saklama politikası `settings` içinde; arka plan bakım işi günde bir kez (boşta ve şarjda) eski kayıtları siler. Varsayılan süreler [PRIVACY_MODEL](PRIVACY_MODEL.md) §2'dedir.

## 5. Yedekleme

Migration öncesi otomatik yedek (`s.db.bak-<version>`), son 3 tutulur. Kullanıcı elle dışa aktarım yapabilir.
