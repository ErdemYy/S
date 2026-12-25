//! Phase 21 (ADR-0030): what S Backup reads from and writes to S's database. Everything is a closed list: a group
//! names its tables, columns come from S's own schema, rows pass fixed filters. No caller-supplied SQL or table name.
//!
//! - **Export** copies only the chosen groups out of one read transaction (a consistent WAL snapshot that never blocks
//!   S's writers) into a new database built by S's own migrations. Deleted rows, other tables and free pages of the
//!   live file are never part of the copy.
//! - **Import** treats the database in an archive as hostile: hardened read-only connection, full integrity check, the
//!   schema must be *identical* to the one S's migrations create for that version, and rows are copied into a fresh
//!   database (so every CHECK applies) which S then migrates itself. The foreign file is never migrated or attached to
//!   the live database.
//! - **Apply** changes the live database in ONE transaction: all chosen groups or nothing. A marker inside the same
//!   transaction tells a later start whether an interrupted restore was committed.
//!
//! Never exported, whatever the groups: remote access (settings, devices, audit), provider choice, sharing consent and
//! endpoints, voice settings, AI provider connections, the audit log, system metrics, storage scans, AI task results
//! and worktrees. API keys are in Windows Credential Manager, which this code never opens.
use crate::error::{PersistError, now_ms};
use crate::migrations::{self, LATEST_VERSION};
use rusqlite::config::DbConfig;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde_json::{Map, Value};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Group {
    Settings,
    Appearance,
    Dock,
    Island,
    Control,
    Projects,
    Workspaces,
    Automations,
    Focus,
    Timeline,
    AssistantPrefs,
    Chats,
    AiTasks,
    Profile,
    Memory,
    Goals,
    KnowledgeSources,
    Notes,
    Research,
    Sessions,
}

/// How a restore treats records that exist now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strategy {
    /// the group becomes what the backup holds
    Replace,
    /// records missing today come back; existing ones stay as they are
    AddMissing,
    /// the same record is overwritten, missing ones come back, others stay
    Merge,
}

impl Group {
    pub const ALL: [Group; 20] = [
        Group::Settings,
        Group::Appearance,
        Group::Dock,
        Group::Island,
        Group::Control,
        Group::Projects,
        Group::Workspaces,
        Group::Automations,
        Group::Focus,
        Group::Timeline,
        Group::AssistantPrefs,
        Group::Chats,
        Group::AiTasks,
        Group::Profile,
        Group::Memory,
        Group::Goals,
        Group::KnowledgeSources,
        Group::Notes,
        Group::Research,
        Group::Sessions,
    ];
    pub fn strategy(self) -> Strategy {
        match self {
            Group::Focus
            | Group::Timeline
            | Group::Chats
            | Group::AiTasks
            | Group::KnowledgeSources
            | Group::Research
            | Group::Sessions => Strategy::AddMissing,
            Group::Notes => Strategy::Merge,
            _ => Strategy::Replace,
        }
    }
}

struct Tab {
    name: &'static str,
    /// identity of a record across databases (columns)
    key: &'static [&'static str],
    /// fixed row filter (alias `s`; `{src}` = the schema read from)
    filter: &'static str,
    /// columns S sets itself instead of copying them when a restore writes the live database
    fix: &'static [(&'static str, &'static str)],
    /// counted in previews
    head: bool,
}
const fn t(name: &'static str, key: &'static [&'static str], head: bool) -> Tab {
    Tab {
        name,
        key,
        filter: "1",
        fix: &[],
        head,
    }
}

/// `app_meta` values a group owns whole.
fn metas(g: Group) -> &'static [&'static str] {
    match g {
        Group::Control => &["control.snippets", "control.profiles"],
        _ => &[],
    }
}

/// Parts of the two settings documents a group owns (JSON pointers): (preferences, desktop.settings).
/// Not listed on purpose: privacy consents and "start with Windows".
fn pointers(g: Group) -> (&'static [&'static str], &'static [&'static str]) {
    match g {
        Group::Settings => (
            &[
                "/lang",
                "/favorites",
                "/projectsView",
                "/prefs/startScreen",
                "/prefs/clock",
                "/prefs/dateFmt",
                "/prefs/notify",
                "/prefs/keys",
                "/prefs/focus",
                "/prefs/app",
                "/prefs/system",
            ],
            &["/shortcuts"],
        ),
        Group::Appearance => (
            &[
                "/theme",
                "/motion",
                "/prefs/accent",
                "/prefs/density",
                "/prefs/textScale",
                "/prefs/glass",
                "/prefs/perf",
            ],
            &[],
        ),
        Group::Dock => (
            &[
                "/dock",
                "/dockKnown",
                "/prefs/dockTips",
                "/prefs/dockAlwaysHide",
            ],
            &["/dock"],
        ),
        Group::Island => (
            &["/island", "/prefs/island"],
            &["/island", "/media", "/notify"],
        ),
        _ => (&[], &[]),
    }
}
const DESKTOP: &str = "desktop.settings";

fn tabs(g: Group) -> &'static [Tab] {
    const PROJECTS: &[Tab] = &[
        t("project_roots", &["path"], false),
        t("projects", &["id"], true),
    ];
    const WORKSPACES: &[Tab] = &[
        t("workspaces", &["id"], true),
        // an executable named by a backup is not trusted: unless this computer already confirmed exactly this file,
        // its fingerprint is cleared and S refuses to start the app until the user picks it again
        Tab {
            fix: &[
                (
                    "size",
                    "coalesce((SELECT k.size FROM temp.known_apps k WHERE k.path = s.path AND k.size = s.size AND k.mtime = s.mtime), 0)",
                ),
                (
                    "mtime",
                    "coalesce((SELECT k.mtime FROM temp.known_apps k WHERE k.path = s.path AND k.size = s.size AND k.mtime = s.mtime), 0)",
                ),
            ],
            ..t("custom_apps", &["id"], false)
        },
        t("workspace_snapshots", &["id"], false),
        t("workspace_activations", &["id"], false),
    ];
    const AUTOMATIONS: &[Tab] = &[
        // workflows come back switched off: the user turns each one on again
        Tab {
            fix: &[("enabled", "0")],
            ..t("automation_workflows", &["id"], true)
        },
        t("automation_revisions", &["workflow_id", "version"], false),
    ];
    const FOCUS: &[Tab] = &[
        Tab {
            fix: &[
                (
                    "state",
                    "CASE WHEN s.state IN ('running', 'paused', 'break') THEN 'interrupted' ELSE s.state END",
                ),
                ("ended_at", "coalesce(s.ended_at, s.last_seen)"),
            ],
            ..t("focus_sessions", &["id"], true)
        },
        t("focus_intervals", &["session_id", "seq"], false),
        t("focus_goals", &["day"], true),
        t("focus_plans", &["id"], true),
    ];
    const TIMELINE: &[Tab] = &[
        t("activity_events", &["dedup"], true),
        t("activity_uptime", &["start_at"], false),
        t("app_intervals", &["start_at", "app"], true),
        t("automation_runs", &["id"], true),
        t("automation_steps", &["run_id", "seq"], false),
        t("ai_sessions", &["id"], true),
        t("ai_events", &["session_id", "at", "kind"], false),
    ];
    const ASSISTANT: &[Tab] = &[Tab {
        // an allow-list: provider choice, sharing policy, consents and endpoints are set up again by the user
        filter: "(s.key IN ('save_history', 'retention_days', 'timeout_s', 'context_chars', 'response_tokens') OR s.key LIKE 'model.%')",
        ..t("assistant_settings", &["key"], true)
    }];
    const CHATS: &[Tab] = &[
        Tab {
            filter: "s.id IN (SELECT id FROM temp.sel_chats)",
            ..t("assistant_conversations", &["id"], true)
        },
        Tab {
            filter: "s.conversation_id IN (SELECT id FROM temp.sel_chats)",
            ..t("assistant_messages", &["conversation_id", "seq"], false)
        },
    ];
    const AI_TASKS: &[Tab] = &[
        t("orch_agents", &["id"], true),
        t("orch_teams", &["id"], true),
        t("orch_tasks", &["id"], true),
        t("orch_task_deps", &["task_id", "dep_id"], false),
    ];
    const PROFILE: &[Tab] = &[t("intel_settings", &["key"], true)];
    const MEMORY: &[Tab] = &[
        t("intel_memories", &["id"], true),
        t("intel_history", &["seq"], false),
        t("intel_dismissals", &["key"], false),
    ];
    const GOALS: &[Tab] = &[t("intel_goals", &["id"], true)];
    // ids are never carried over: the search index of this computer is keyed by them
    const SOURCES: &[Tab] = &[t("knowledge_sources", &["path", "scope"], true)];
    const NOTES: &[Tab] = &[
        Tab {
            filter: "s.id IN (SELECT id FROM temp.sel_notes)",
            ..t("knowledge_notes", &["created_at"], true)
        },
        Tab {
            filter: "s.id IN (SELECT tag_id FROM {src}.knowledge_note_tags WHERE note_id IN (SELECT id FROM temp.sel_notes))",
            ..t("knowledge_tags", &["name"], false)
        },
        Tab {
            filter: "s.note_id IN (SELECT id FROM temp.sel_notes)",
            ..t("knowledge_note_tags", &["note_id", "tag_id"], false)
        },
        Tab {
            filter: "s.note_id IN (SELECT id FROM temp.sel_notes) AND s.target_note IN (SELECT id FROM temp.sel_notes)",
            ..t("knowledge_links", &["note_id", "target_note"], false)
        },
        // Phase 27 (Note Studio): places, kept revisions, links, templates, files the user copied into S. A reference
        // to the user's own file stays a path; the file itself is never read for a backup.
        t("note_spaces", &["id"], false),
        t("note_folders", &["id"], false),
        Tab {
            filter: "s.note_id IN (SELECT id FROM temp.sel_notes)",
            ..t("note_revisions", &["id"], false)
        },
        Tab {
            filter: "s.note_id IN (SELECT id FROM temp.sel_notes) AND (s.target_id IS NULL OR s.target_id IN (SELECT id FROM temp.sel_notes))",
            ..t("note_links", &["note_id", "title_key"], false)
        },
        t("note_templates", &["id"], false),
        Tab {
            filter: "s.note_id IN (SELECT id FROM temp.sel_notes)",
            ..t("note_attachments", &["id"], false)
        },
        Tab {
            filter: "s.attachment_id IN (SELECT id FROM {src}.note_attachments WHERE note_id IN (SELECT id FROM temp.sel_notes))",
            ..t("note_files", &["attachment_id"], false)
        },
        Tab {
            filter: "s.key = 'settings'",
            ..t("note_settings", &["key"], false)
        },
    ];
    // research the user kept: plans, source metadata, quotes, reports, notes; never the kept page texts (a cache of
    // other people's pages) — a restored research shows its quotes and can open its sources again
    const RESEARCH: &[Tab] = &[
        t("research_collections", &["id"], true),
        t("research_sessions", &["id"], true),
        Tab {
            filter: "s.key = 'settings'",
            ..t("research_settings", &["key"], false)
        },
    ];
    // saved sessions are references only; every one is checked again when a restore is planned, so a session from
    // another computer cannot start anything by itself. The restore journal (what ran on this computer) stays out.
    const SESSIONS: &[Tab] = &[
        t("work_sessions", &["id"], true),
        t("work_session_revisions", &["session_id", "number"], false),
        Tab {
            filter: "s.key = 'settings'",
            ..t("work_session_settings", &["key"], false)
        },
    ];
    match g {
        Group::Sessions => SESSIONS,
        Group::Research => RESEARCH,
        Group::Projects => PROJECTS,
        Group::Workspaces => WORKSPACES,
        Group::Automations => AUTOMATIONS,
        Group::Focus => FOCUS,
        Group::Timeline => TIMELINE,
        Group::AssistantPrefs => ASSISTANT,
        Group::Chats => CHATS,
        Group::AiTasks => AI_TASKS,
        Group::Profile => PROFILE,
        Group::Memory => MEMORY,
        Group::Goals => GOALS,
        Group::KnowledgeSources => SOURCES,
        Group::Notes => NOTES,
        Group::Settings | Group::Appearance | Group::Dock | Group::Island | Group::Control => &[],
    }
}

/// What to copy. `None` = every record of that kind.
#[derive(Debug, Clone, Default)]
pub struct Selection {
    pub groups: Vec<Group>,
    pub chats: Option<Vec<String>>,
    pub notes: Option<Vec<i64>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupCount {
    pub group: Group,
    pub rows: u64,
    /// approximate content size in bytes
    pub bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupDiff {
    pub group: Group,
    pub current: u64,
    pub backup: u64,
    /// in the backup, not here
    pub add: u64,
    /// same record, different content (would be overwritten)
    pub change: u64,
    /// here, not in the backup (would be removed — only `Strategy::Replace`)
    pub remove: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum BackupDbError {
    #[error("cancelled")]
    Cancelled,
    #[error("the database in the backup is damaged")]
    Corrupt,
    #[error("the database in the backup does not have the schema S created")]
    Schema,
    #[error("schema {found} is newer than this build supports ({supported})")]
    Newer { found: i64, supported: i64 },
    #[error("the restored data would be inconsistent")]
    Inconsistent,
    #[error(transparent)]
    Db(#[from] PersistError),
}
impl From<rusqlite::Error> for BackupDbError {
    fn from(e: rusqlite::Error) -> Self {
        use rusqlite::ErrorCode as C;
        match e.sqlite_error_code() {
            Some(C::OperationInterrupted) => Self::Cancelled,
            Some(
                C::DatabaseCorrupt | C::NotADatabase | C::ConstraintViolation | C::TypeMismatch,
            ) => Self::Corrupt,
            _ => Self::Db(e.into()),
        }
    }
}
type Res<T> = Result<T, BackupDbError>;

// ── connections ──

/// `file:` URI for ATTACH (percent-encoded; read-only).
fn ro_uri(p: &Path) -> String {
    let mut s = String::from("file:");
    let raw = p.to_string_lossy().replace('\\', "/");
    let raw = raw.strip_prefix("//?/").unwrap_or(&raw);
    if !raw.starts_with('/') {
        s.push('/');
    }
    for b in raw.bytes() {
        if b.is_ascii_alphanumeric() || b"/:._-~".contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s + "?mode=ro"
}

/// sqlite.org/security.html: settings for a connection that reads a file somebody else may have written.
fn harden(c: &Connection) -> rusqlite::Result<()> {
    c.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
    c.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)?;
    c.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_TRIGGER, false)?;
    c.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_VIEW, false)?;
    c.pragma_update(None, "cell_size_check", true)?;
    c.pragma_update(None, "mmap_size", 0)
}

fn watch(c: &mut Connection, cancel: &Arc<AtomicBool>) -> rusqlite::Result<()> {
    let f = cancel.clone();
    c.progress_handler(20_000, Some(move || f.load(Ordering::SeqCst)))
}

/// A new database with S's own schema of `version` (staging files only: no WAL, no fsync per step).
fn fresh(path: &Path, version: i64, app: &str) -> Res<Connection> {
    let c = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_URI,
    )?;
    c.pragma_update(None, "journal_mode", "MEMORY")?;
    c.pragma_update(None, "synchronous", "OFF")?;
    c.pragma_update(None, "foreign_keys", "ON")?;
    migrations::create_at(&c, version, app)?;
    Ok(c)
}

fn open_ro(p: &Path) -> Res<Connection> {
    let c = Connection::open_with_flags(p, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    c.busy_timeout(std::time::Duration::from_secs(5))?;
    Ok(c)
}

fn columns(c: &Connection, schema: &str, table: &str) -> rusqlite::Result<Vec<String>> {
    let mut st = c.prepare("SELECT name FROM pragma_table_info(?1, ?2) ORDER BY cid")?;
    st.query_map(params![table, schema], |r| r.get(0))?
        .collect()
}

fn user_version(c: &Connection, schema: &str) -> rusqlite::Result<i64> {
    c.query_row(&format!("PRAGMA {schema}.user_version"), [], |r| r.get(0))
}

fn check(c: &Connection) -> Res<()> {
    let r: String = c.query_row("PRAGMA main.integrity_check(1)", [], |r| r.get(0))?;
    if r != "ok" {
        return Err(BackupDbError::Corrupt);
    }
    if broken_refs(c)? > 0 {
        return Err(BackupDbError::Inconsistent);
    }
    Ok(())
}

fn broken_refs(c: &Connection) -> rusqlite::Result<usize> {
    let mut st = c.prepare("PRAGMA main.foreign_key_check")?;
    let mut rows = st.query([])?;
    let mut n = 0;
    while rows.next()?.is_some() {
        n += 1;
    }
    Ok(n)
}

// ── settings documents ──

fn doc(c: &Connection, schema: &str, desktop: bool) -> rusqlite::Result<Option<Value>> {
    let sql = if desktop {
        format!("SELECT value FROM {schema}.app_meta WHERE key = '{DESKTOP}'")
    } else {
        format!("SELECT document FROM {schema}.preferences WHERE id = 1")
    };
    let text: Option<String> = c.query_row(&sql, [], |r| r.get(0)).optional()?;
    Ok(text
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .filter(Value::is_object))
}

fn set_pointer(target: &mut Value, ptr: &str, v: Value) {
    let mut cur = target;
    let parts: Vec<&str> = ptr.split('/').skip(1).collect();
    for (i, p) in parts.iter().enumerate() {
        if !cur.is_object() {
            *cur = Value::Object(Map::new());
        }
        let Value::Object(m) = cur else { return };
        if i + 1 == parts.len() {
            m.insert((*p).to_owned(), v);
            return;
        }
        cur = m.entry((*p).to_owned()).or_insert(Value::Null);
    }
}

/// Copy the listed parts of `from` into `into`; returns how many exist in `from` and how many differed.
fn merge_doc(from: &Value, into: &mut Value, ptrs: &[&str]) -> (u64, u64) {
    let (mut have, mut diff) = (0, 0);
    for p in ptrs {
        if let Some(v) = from.pointer(p) {
            have += 1;
            if into.pointer(p) != Some(v) {
                diff += 1;
                set_pointer(into, p, v.clone());
            }
        }
    }
    (have, diff)
}

fn put_doc(c: &Connection, desktop: bool, v: &Value) -> rusqlite::Result<()> {
    let text = v.to_string();
    if desktop {
        put_meta(c, DESKTOP, &text)
    } else {
        c.execute(
            "INSERT INTO main.preferences (id, schema_version, document, updated_at) VALUES (1, 2, ?1, ?2)
             ON CONFLICT(id) DO UPDATE SET document = excluded.document, updated_at = excluded.updated_at",
            params![text, now_ms()],
        )
        .map(|_| ())
    }
}

fn put_meta(c: &Connection, k: &str, v: &str) -> rusqlite::Result<()> {
    c.execute(
        "INSERT INTO main.app_meta (key, value, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![k, v, now_ms()],
    )
    .map(|_| ())
}

fn get_meta(c: &Connection, schema: &str, k: &str) -> rusqlite::Result<Option<String>> {
    c.query_row(
        &format!("SELECT value FROM {schema}.app_meta WHERE key = ?1"),
        params![k],
        |r| r.get(0),
    )
    .optional()
}

// ── copy into a fresh database (export and import share this) ──

fn fill_selection(c: &Connection, src: &str, sel: &Selection) -> rusqlite::Result<()> {
    c.execute_batch(
        "CREATE TEMP TABLE sel_chats (id TEXT PRIMARY KEY); CREATE TEMP TABLE sel_notes (id INTEGER PRIMARY KEY);",
    )?;
    if sel.groups.contains(&Group::Chats) && !columns(c, src, "assistant_conversations")?.is_empty()
    {
        match &sel.chats {
            None => c.execute_batch(&format!(
                "INSERT INTO temp.sel_chats SELECT id FROM {src}.assistant_conversations"
            ))?,
            Some(ids) => {
                for id in ids {
                    c.execute(
                        "INSERT OR IGNORE INTO temp.sel_chats VALUES (?1)",
                        params![id],
                    )?;
                }
            }
        }
    }
    if sel.groups.contains(&Group::Notes) && !columns(c, src, "knowledge_notes")?.is_empty() {
        match &sel.notes {
            None => c.execute_batch(&format!(
                "INSERT INTO temp.sel_notes SELECT id FROM {src}.knowledge_notes"
            ))?,
            Some(ids) => {
                for id in ids {
                    c.execute(
                        "INSERT OR IGNORE INTO temp.sel_notes VALUES (?1)",
                        params![id],
                    )?;
                }
            }
        }
    }
    Ok(())
}

/// `src` is an attached schema with the same tables as `main`. Runs inside the caller's transaction.
fn copy_groups(
    c: &Connection,
    src: &str,
    sel: &Selection,
    step: &mut dyn FnMut(usize, usize),
) -> Res<Vec<GroupCount>> {
    let mut out = Vec::new();
    let from = [doc(c, src, false)?, doc(c, src, true)?];
    let mut docs = [None::<Value>, None::<Value>];
    for (i, g) in sel.groups.iter().enumerate() {
        step(i, sel.groups.len());
        let mut rows = 0;
        let p = pointers(*g);
        for (k, ptrs) in [p.0, p.1].into_iter().enumerate() {
            if let Some(f) = &from[k]
                && !ptrs.is_empty()
            {
                let d = docs[k].get_or_insert_with(|| Value::Object(Map::new()));
                rows += merge_doc(f, d, ptrs).0;
            }
        }
        for key in metas(*g) {
            rows += c.execute(
                &format!(
                    "INSERT INTO main.app_meta (key, value, updated_at)
                     SELECT key, value, updated_at FROM {src}.app_meta WHERE key = ?1"
                ),
                params![key],
            )? as u64;
        }
        for t in tabs(*g) {
            let cols = columns(c, "main", t.name)?;
            if cols.is_empty() {
                continue; // the table is younger than this schema version
            }
            let pick: Vec<String> = cols.iter().map(|x| format!("s.{x}")).collect();
            let done = c.execute(
                &format!(
                    "INSERT INTO main.{0} ({1}) SELECT {2} FROM {src}.{0} s WHERE {3}",
                    t.name,
                    cols.join(", "),
                    pick.join(", "),
                    t.filter.replace("{src}", src)
                ),
                [],
            )?;
            if t.head {
                rows += done as u64;
            }
        }
        out.push(GroupCount {
            group: *g,
            rows,
            bytes: 0,
        });
    }
    for (k, d) in docs.iter().enumerate() {
        if let Some(d) = d {
            put_doc(c, k == 1, d)?;
        }
    }
    step(sel.groups.len(), sel.groups.len());
    Ok(out)
}

/// Copy the chosen groups of the database at `src` into a new database at `out` (must not exist). Returns the schema
/// version and the record counts.
pub fn export(
    src: &Path,
    out: &Path,
    sel: &Selection,
    app: &str,
    cancel: &Arc<AtomicBool>,
    step: &mut dyn FnMut(usize, usize),
) -> Res<(i64, Vec<GroupCount>)> {
    let version = user_version(&open_ro(src)?, "main")?;
    if !(1..=LATEST_VERSION).contains(&version) {
        return Err(BackupDbError::Newer {
            found: version,
            supported: LATEST_VERSION,
        });
    }
    let mut c = fresh(out, version, app)?;
    watch(&mut c, cancel)?;
    c.busy_timeout(std::time::Duration::from_secs(5))?;
    c.execute("ATTACH DATABASE ?1 AS src", params![ro_uri(src)])?;
    // the first read fixes the WAL snapshot for the whole copy
    c.execute_batch("BEGIN")?;
    fill_selection(&c, "src", sel)?;
    let counts = copy_groups(&c, "src", sel, step)?;
    c.execute_batch("COMMIT; DETACH DATABASE src")?;
    check(&c)?;
    Ok((version, counts))
}

type SchemaRow = (String, String, String, Option<String>);
fn schema(c: &Connection) -> rusqlite::Result<Vec<SchemaRow>> {
    c.prepare("SELECT type, name, tbl_name, sql FROM main.sqlite_master ORDER BY type, name")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect()
}

/// Rebuild an untrusted database at `src` as a clean one at `out` with the latest schema. `expect` = the version the
/// archive's manifest claims.
pub fn import(
    src: &Path,
    out: &Path,
    groups: &[Group],
    expect: Option<i64>,
    app: &str,
    cancel: &Arc<AtomicBool>,
) -> Res<Vec<GroupCount>> {
    let mut u = open_ro(src)?;
    harden(&u)?;
    watch(&mut u, cancel)?;
    check(&u)?;
    let version = user_version(&u, "main")?;
    if version > LATEST_VERSION {
        return Err(BackupDbError::Newer {
            found: version,
            supported: LATEST_VERSION,
        });
    }
    if version < 1 || expect.is_some_and(|e| e != version) {
        return Err(BackupDbError::Schema);
    }
    let mut c = fresh(out, version, app)?;
    if schema(&u)? != schema(&c)? {
        return Err(BackupDbError::Schema);
    }
    drop(u);
    harden(&c)?;
    watch(&mut c, cancel)?;
    c.execute("ATTACH DATABASE ?1 AS src", params![ro_uri(src)])?;
    let sel = Selection {
        groups: groups.to_vec(),
        ..Selection::default()
    };
    c.execute_batch("BEGIN")?;
    fill_selection(&c, "src", &sel)?;
    let counts = copy_groups(&c, "src", &sel, &mut |_, _| {})?;
    c.execute_batch("COMMIT; DETACH DATABASE src")?;
    migrations::create_at(&c, LATEST_VERSION, app)?;
    check(&c)?;
    Ok(counts)
}

// ── live database: previews (read-only, own connection) ──

/// The fixed row filter without the user's selection (that narrows the copy later).
fn row_filter(t: &Tab, alias: &str) -> String {
    if t.filter.contains("temp.") {
        "1".to_owned()
    } else {
        t.filter.replace("s.", &format!("{alias}."))
    }
}

/// Record counts and approximate sizes of every group.
pub fn estimate(live: &Path) -> Res<Vec<GroupCount>> {
    let c = open_ro(live)?;
    let docs = [doc(&c, "main", false)?, doc(&c, "main", true)?];
    let mut out = Vec::new();
    for g in Group::ALL {
        let (mut rows, mut bytes) = (0u64, 0u64);
        let p = pointers(g);
        for (k, ptrs) in [p.0, p.1].into_iter().enumerate() {
            for v in ptrs
                .iter()
                .filter_map(|p| docs[k].as_ref().and_then(|d| d.pointer(p)))
            {
                rows += 1;
                bytes += v.to_string().len() as u64;
            }
        }
        for k in metas(g) {
            if let Some(v) = get_meta(&c, "main", k)? {
                rows += 1;
                bytes += v.len() as u64;
            }
        }
        for t in tabs(g) {
            let size: Vec<String> = columns(&c, "main", t.name)?
                .iter()
                .map(|x| format!("coalesce(length(s.{x}), 0)"))
                .collect();
            if size.is_empty() {
                continue;
            }
            let (n, b): (i64, i64) = c.query_row(
                &format!(
                    "SELECT count(*), coalesce(sum({}), 0) FROM {} s WHERE {}",
                    size.join(" + "),
                    t.name,
                    row_filter(t, "s")
                ),
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            if t.head {
                rows += n as u64;
            }
            bytes += b as u64;
        }
        out.push(GroupCount {
            group: g,
            rows,
            bytes,
        });
    }
    Ok(out)
}

/// What a restore of `groups` from the clean database at `clean` would change in the live one.
pub fn diff(
    live: &Path,
    clean: &Path,
    groups: &[Group],
    cancel: &Arc<AtomicBool>,
) -> Res<Vec<GroupDiff>> {
    let mut c = Connection::open_with_flags(
        live,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )?;
    c.busy_timeout(std::time::Duration::from_secs(5))?;
    c.execute("ATTACH DATABASE ?1 AS bk", params![ro_uri(clean)])?;
    watch(&mut c, cancel)?;
    let now = [doc(&c, "main", false)?, doc(&c, "main", true)?];
    let old = [doc(&c, "bk", false)?, doc(&c, "bk", true)?];
    let one = |sql: String| -> rusqlite::Result<u64> {
        c.query_row(&sql, [], |r| r.get::<_, i64>(0))
            .map(|n| n as u64)
    };
    let mut out = Vec::new();
    for g in groups {
        let mut d = GroupDiff {
            group: *g,
            current: 0,
            backup: 0,
            add: 0,
            change: 0,
            remove: 0,
        };
        let mut part = |same: Option<bool>, a: bool, b: bool| {
            d.current += a as u64;
            d.backup += b as u64;
            d.add += (!a && b) as u64;
            d.change += (a && b && same == Some(false)) as u64;
        };
        let p = pointers(*g);
        for (k, ptrs) in [p.0, p.1].into_iter().enumerate() {
            for p in ptrs {
                let a = now[k].as_ref().and_then(|v| v.pointer(p));
                let b = old[k].as_ref().and_then(|v| v.pointer(p));
                part(Some(a == b), a.is_some(), b.is_some());
            }
        }
        for k in metas(*g) {
            let (a, b) = (get_meta(&c, "main", k)?, get_meta(&c, "bk", k)?);
            part(Some(a == b), a.is_some(), b.is_some());
        }
        for t in tabs(*g).iter().filter(|t| t.head) {
            let n = t.name;
            let same = t
                .key
                .iter()
                .map(|k| format!("a.{k} = b.{k}"))
                .collect::<Vec<_>>()
                .join(" AND ");
            let mine = row_filter(t, "a");
            let other = columns(&c, "main", n)?
                .iter()
                .filter(|x| {
                    !t.key.contains(&x.as_str())
                        && *x != "id"
                        && !t.fix.iter().any(|f| f.0 == x.as_str())
                })
                .map(|x| format!("a.{x} IS NOT b.{x}"))
                .collect::<Vec<_>>()
                .join(" OR ");
            d.current += one(format!("SELECT count(*) FROM main.{n} a WHERE {mine}"))?;
            d.backup += one(format!("SELECT count(*) FROM bk.{n}"))?;
            if *g == Group::Notes {
                map_notes(&c)?;
                d.add += one("SELECT count(*) FROM temp.note_map WHERE new IS NULL".into())?;
                d.change += one(format!(
                    "SELECT count(*) FROM temp.note_map m JOIN main.{n} a ON a.id = m.new
                       JOIN bk.{n} b ON b.id = m.old WHERE {other}"
                ))?;
                c.execute_batch("DROP TABLE temp.note_map")?;
                continue;
            }
            d.add += one(format!(
                "SELECT count(*) FROM bk.{n} b WHERE NOT EXISTS (SELECT 1 FROM main.{n} a WHERE {same})"
            ))?;
            if g.strategy() != Strategy::AddMissing && !other.is_empty() {
                d.change += one(format!(
                    "SELECT count(*) FROM bk.{n} b JOIN main.{n} a ON {same} WHERE {other}"
                ))?;
            }
            if g.strategy() == Strategy::Replace {
                d.remove += one(format!(
                    "SELECT count(*) FROM main.{n} a WHERE {mine} AND NOT EXISTS (SELECT 1 FROM bk.{n} b WHERE {same})"
                ))?;
            }
        }
        out.push(d);
    }
    Ok(out)
}

// ── live database: apply ──

pub const RESTORE_MARK: &str = "backup.last_restore";
/// Set when a restore wrote notes: the Knowledge engine rebuilds the note search index on its next use.
pub const NOTES_DIRTY: &str = "backup.notes_dirty";

/// Apply a restore to the database at `live` in one transaction. Call only while nothing else uses the database (S's
/// start-up, before any engine exists). On any error the database is exactly as before.
pub fn apply(live: &Path, clean: &Path, groups: &[Group], op: &str) -> Res<()> {
    let mut c = Connection::open_with_flags(
        live,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_URI,
    )?;
    c.pragma_update(None, "journal_mode", "WAL")?;
    c.pragma_update(None, "synchronous", "FULL")?;
    c.pragma_update(None, "foreign_keys", "ON")?;
    c.busy_timeout(std::time::Duration::from_secs(5))?;
    c.execute("ATTACH DATABASE ?1 AS bk", params![ro_uri(clean)])?;
    if user_version(&c, "main")? != LATEST_VERSION || user_version(&c, "bk")? != LATEST_VERSION {
        return Err(BackupDbError::Schema);
    }
    c.execute_batch(
        "CREATE TEMP TABLE known_apps AS SELECT path, size, mtime FROM main.custom_apps",
    )?;
    // dropped without commit (any `?` below) = rolled back
    let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    tx.execute_batch("PRAGMA defer_foreign_keys = ON")?;
    let before = broken_refs(&tx)?;
    for g in groups {
        apply_group(&tx, *g)?;
    }
    put_meta(&tx, RESTORE_MARK, op)?;
    if groups.contains(&Group::Notes) {
        put_meta(&tx, NOTES_DIRTY, "1")?;
    }
    if broken_refs(&tx)? > before {
        return Err(BackupDbError::Inconsistent);
    }
    let r: String = tx.query_row("PRAGMA main.quick_check(1)", [], |r| r.get(0))?;
    if r != "ok" {
        return Err(BackupDbError::Corrupt);
    }
    tx.commit()?;
    Ok(())
}

fn apply_group(c: &Connection, g: Group) -> Res<()> {
    let p = pointers(g);
    for (desktop, ptrs) in [(false, p.0), (true, p.1)] {
        if ptrs.is_empty() {
            continue;
        }
        if let Some(from) = doc(c, "bk", desktop)? {
            let mut cur = doc(c, "main", desktop)?.unwrap_or_else(|| Value::Object(Map::new()));
            if merge_doc(&from, &mut cur, ptrs).1 > 0 {
                put_doc(c, desktop, &cur)?;
            }
        }
    }
    for k in metas(g) {
        if let Some(v) = get_meta(c, "bk", k)? {
            put_meta(c, k, &v)?;
        }
    }
    if g == Group::Notes {
        return apply_notes(c);
    }
    let adding = g.strategy() == Strategy::AddMissing;
    if !adding {
        for t in tabs(g).iter().rev() {
            c.execute(
                &format!("DELETE FROM main.{} AS s WHERE {}", t.name, t.filter),
                [],
            )?;
        }
    }
    for t in tabs(g) {
        // an integer id of this computer is never taken from a backup when records are only added
        let own_id = adding
            && matches!(
                t.name,
                "activity_uptime" | "app_intervals" | "ai_events" | "knowledge_sources"
            );
        let cols: Vec<String> = columns(c, "main", t.name)?
            .into_iter()
            .filter(|x| !(own_id && x == "id"))
            .collect();
        let pick: Vec<String> = cols
            .iter()
            .map(|x| match t.fix.iter().find(|f| f.0 == x) {
                Some(f) => f.1.to_owned(),
                // never indexed on this computer
                None if t.name == "knowledge_sources"
                    && (x == "last_indexed" || x == "last_result") =>
                {
                    "NULL".to_owned()
                }
                None => format!("s.{x}"),
            })
            .collect();
        // `OR IGNORE` (additions only): a record that collides on another unique column is already here
        let (verb, only_new) = if adding {
            let same = t
                .key
                .iter()
                .map(|k| format!("a.{k} = s.{k}"))
                .collect::<Vec<_>>()
                .join(" AND ");
            (
                "INSERT OR IGNORE",
                format!(
                    "NOT EXISTS (SELECT 1 FROM main.{} a WHERE {same}){}",
                    t.name,
                    parent_guard(t.name)
                ),
            )
        } else {
            ("INSERT", "1".to_owned())
        };
        c.execute(
            &format!(
                "{verb} INTO main.{0} ({1}) SELECT {2} FROM bk.{0} s WHERE {only_new}",
                t.name,
                cols.join(", "),
                pick.join(", "),
            ),
            [],
        )?;
    }
    Ok(())
}

/// Child rows are added only for parents that exist: an ignored parent must not leave orphans.
fn parent_guard(table: &str) -> &'static str {
    match table {
        "focus_intervals" => {
            " AND EXISTS (SELECT 1 FROM main.focus_sessions p WHERE p.id = s.session_id)"
        }
        "automation_steps" => {
            " AND EXISTS (SELECT 1 FROM main.automation_runs p WHERE p.id = s.run_id)"
        }
        "ai_events" => " AND EXISTS (SELECT 1 FROM main.ai_sessions p WHERE p.id = s.session_id)",
        "assistant_messages" => {
            " AND EXISTS (SELECT 1 FROM main.assistant_conversations p WHERE p.id = s.conversation_id)"
        }
        "orch_task_deps" => " AND EXISTS (SELECT 1 FROM main.orch_tasks p WHERE p.id = s.task_id)",
        _ => "",
    }
}

/// `temp.note_map`: every note of the backup → the same note here (NULL = not here). Notes have no id that survives a
/// move, so the same note = the same creation time (ms) when that time is unique on both sides. Where several notes
/// share it, only an identical note matches: a different one is added, never written over another.
fn map_notes(c: &Connection) -> rusqlite::Result<()> {
    // times first: `created_at` lies behind the whole body in the record, reading it once per pair is quadratic
    c.execute_batch(
        "CREATE TEMP TABLE here AS SELECT id, created_at t FROM main.knowledge_notes;
         CREATE TEMP TABLE there AS SELECT id, created_at t FROM bk.knowledge_notes;
         CREATE INDEX temp.here_t ON here(t);
         CREATE INDEX temp.there_t ON there(t);
         CREATE TEMP TABLE note_map (old INTEGER PRIMARY KEY, new INTEGER);
         INSERT INTO temp.note_map SELECT b.id,
             CASE WHEN (SELECT count(*) FROM temp.here x WHERE x.t = b.t) = 1
                   AND (SELECT count(*) FROM temp.there x WHERE x.t = b.t) = 1
               THEN (SELECT x.id FROM temp.here x WHERE x.t = b.t)
               ELSE (SELECT min(n.id) FROM temp.here x JOIN main.knowledge_notes n ON n.id = x.id
                       JOIN bk.knowledge_notes o ON o.id = b.id
                      WHERE x.t = b.t AND n.title = o.title AND n.body = o.body)
             END
           FROM temp.there b;
         DROP TABLE temp.here;
         DROP TABLE temp.there;",
    )
}

/// Notes keep the ids of this computer: a note that is here too gets the backup's version, others are added, notes
/// that are only here stay.
fn apply_notes(c: &Connection) -> Res<()> {
    map_notes(c)?;
    c.execute_batch(
        "CREATE TEMP TABLE note_new AS SELECT old FROM temp.note_map WHERE new IS NULL;
         INSERT OR IGNORE INTO main.note_spaces SELECT * FROM bk.note_spaces;
         INSERT OR IGNORE INTO main.note_folders SELECT * FROM bk.note_folders WHERE space_id IN (SELECT id FROM main.note_spaces);
         INSERT OR IGNORE INTO main.note_templates SELECT * FROM bk.note_templates;
         INSERT OR IGNORE INTO main.note_settings SELECT * FROM bk.note_settings;",
    )?;
    let pairs: Vec<(i64, Option<i64>)> = c
        .prepare("SELECT old, new FROM temp.note_map ORDER BY old")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (old, new) in pairs {
        match new {
            Some(id) => {
                // what the restore replaces stays in the note's history
                c.execute(
                    "INSERT INTO main.note_revisions (note_id, revision, created_at, title, body, reason, label)
                     SELECT a.id, a.revision, ?3, a.title, a.body, 'restore', '' FROM main.knowledge_notes a, bk.knowledge_notes b
                      WHERE a.id = ?2 AND b.id = ?1 AND (a.body <> b.body OR a.title <> b.title)",
                    params![old, id, now_ms()],
                )?;
                // a daily note that is here under its day keeps it; one that left the trash may not take a day twice
                c.execute(
                    "UPDATE main.knowledge_notes SET daily = NULL WHERE id = ?1 AND trashed_at IS NOT NULL AND EXISTS
                       (SELECT 1 FROM main.knowledge_notes m WHERE m.id <> ?1 AND m.daily = main.knowledge_notes.daily AND m.trashed_at IS NULL)",
                    params![id],
                )?;
                c.execute(
                    "UPDATE main.knowledge_notes SET revision = revision + 1,
                       (title, body, project_id, favorite, updated_at, space_id, folder_id, pinned, archived, trashed_at, template_id, sources) =
                       (SELECT title, body, project_id, favorite, updated_at, space_id, folder_id, pinned, archived, trashed_at, template_id, sources
                          FROM bk.knowledge_notes WHERE id = ?1)
                     WHERE id = ?2",
                    params![old, id],
                )?;
            }
            None => {
                c.execute(
                    "INSERT INTO main.knowledge_notes (title, body, project_id, favorite, created_at, updated_at, space_id, folder_id, pinned, archived, trashed_at, revision, daily, template_id, sources)
                     SELECT title, body, project_id, favorite, created_at, updated_at, space_id, folder_id, pinned, archived, trashed_at, revision,
                            CASE WHEN EXISTS (SELECT 1 FROM main.knowledge_notes m WHERE m.daily = b.daily AND m.trashed_at IS NULL) THEN NULL ELSE daily END,
                            template_id, sources FROM bk.knowledge_notes b WHERE id = ?1",
                    params![old],
                )?;
                c.execute(
                    "UPDATE temp.note_map SET new = ?2 WHERE old = ?1",
                    params![old, c.last_insert_rowid()],
                )?;
            }
        }
    }
    c.execute_batch(
        "INSERT OR IGNORE INTO main.knowledge_tags (name) SELECT name FROM bk.knowledge_tags;
         DELETE FROM main.knowledge_note_tags WHERE note_id IN (SELECT new FROM temp.note_map);
         INSERT OR IGNORE INTO main.knowledge_note_tags (note_id, tag_id)
           SELECT m.new, g.id FROM bk.knowledge_note_tags t JOIN temp.note_map m ON m.old = t.note_id
             JOIN bk.knowledge_tags b ON b.id = t.tag_id JOIN main.knowledge_tags g ON g.name = b.name;
         INSERT OR IGNORE INTO main.knowledge_links (note_id, target_note, created_at)
           SELECT a.new, b.new, l.created_at FROM bk.knowledge_links l JOIN temp.note_map a ON a.old = l.note_id
             JOIN temp.note_map b ON b.old = l.target_note WHERE a.new <> b.new;
         INSERT INTO main.note_revisions (note_id, revision, created_at, title, body, reason, label)
           SELECT m.new, r.revision, r.created_at, r.title, r.body, r.reason, r.label FROM bk.note_revisions r
             JOIN temp.note_new x ON x.old = r.note_id JOIN temp.note_map m ON m.old = r.note_id ORDER BY r.id;
         DELETE FROM main.note_links WHERE note_id IN (SELECT new FROM temp.note_map);
         INSERT OR IGNORE INTO main.note_links (note_id, title_key, label, target_id, ambiguous)
           SELECT a.new, l.title_key, l.label, b.new, l.ambiguous FROM bk.note_links l JOIN temp.note_map a ON a.old = l.note_id
             LEFT JOIN temp.note_map b ON b.old = l.target_id;
         INSERT OR IGNORE INTO main.note_attachments (id, note_id, name, mime, size, sha256, kind, path, created_at)
           SELECT t.id, m.new, t.name, t.mime, t.size, t.sha256, t.kind, t.path, t.created_at FROM bk.note_attachments t
             JOIN temp.note_map m ON m.old = t.note_id;
         INSERT OR IGNORE INTO main.note_files SELECT f.attachment_id, f.data FROM bk.note_files f
          WHERE f.attachment_id IN (SELECT id FROM main.note_attachments);
         DROP TABLE temp.note_new;
         DROP TABLE temp.note_map;",
    )?;
    Ok(())
}

/// The id of the last restore committed into the database at `live` (`None` = none, or the file cannot be read).
pub fn last_restore(live: &Path) -> Option<String> {
    get_meta(&open_ro(live).ok()?, "main", RESTORE_MARK)
        .ok()
        .flatten()
}
