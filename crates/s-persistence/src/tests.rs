use super::*;
use crate::migrations::run;
use std::fs;

fn tmp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "s-persist-test-{name}-{}-{}",
        std::process::id(),
        now_ms()
    ));
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn fresh_db_is_created_at_latest_version() {
    let dir = tmp_dir("fresh");
    let (db, rep) = Db::open(&dir.join("s.db"), "0.2.0").unwrap();
    assert!(rep.created);
    assert_eq!(rep.to_version, LATEST_VERSION);
    assert_eq!(db.schema_version().unwrap(), LATEST_VERSION);
    drop(db);
    // reopening is a no-op migration
    let (db, rep) = Db::open(&dir.join("s.db"), "0.2.0").unwrap();
    assert!(!rep.created);
    assert_eq!(rep.from_version, LATEST_VERSION);
    assert!(rep.backup.is_none());
    drop(db);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn prefs_window_and_state_round_trip() {
    let db = Db::open_in_memory("t").unwrap();
    assert!(db.prefs_get().unwrap().is_none());
    db.prefs_put(2, r#"{"theme":"dark"}"#).unwrap();
    db.prefs_put(2, r#"{"theme":"light"}"#).unwrap();
    assert_eq!(
        db.prefs_get().unwrap().unwrap(),
        (2, r#"{"theme":"light"}"#.to_owned())
    );
    let g = WindowGeom {
        x: -1900,
        y: 40,
        width: 1440,
        height: 900,
        maximized: true,
        monitor: Some("\\\\.\\DISPLAY2".into()),
        scale: 1.5,
    };
    db.window_put("main", &g).unwrap();
    assert_eq!(db.window_get("main").unwrap().unwrap(), g);
    db.state_set("s-focus-run-v1", Scope::User, "{}").unwrap();
    db.state_set("s-automations-v1", Scope::Demo, "[]").unwrap();
    assert_eq!(db.state_all().unwrap().len(), 2);
    assert_eq!(db.state_clear(Some(Scope::Demo)).unwrap(), 1);
    assert_eq!(db.state_all().unwrap()[0].0, "s-focus-run-v1");
    db.meta_set("launches", "3").unwrap();
    assert_eq!(db.meta_get("launches").unwrap().as_deref(), Some("3"));
}

#[test]
fn invalid_json_document_is_rejected_by_schema() {
    let db = Db::open_in_memory("t").unwrap();
    assert!(db.prefs_put(2, "{not json").is_err());
    assert!(db.prefs_get().unwrap().is_none());
}

#[test]
fn injection_shaped_keys_are_plain_data() {
    let db = Db::open_in_memory("t").unwrap();
    let k = "x'); DROP TABLE local_state; --";
    db.state_set(k, Scope::Demo, "v").unwrap();
    assert_eq!(db.state_all().unwrap()[0].0, k);
}

#[test]
fn failed_migration_rolls_back_and_keeps_data() {
    let dir = tmp_dir("rollback");
    let path = dir.join("s.db");
    let (db, _) = Db::open(&path, "0.2.0").unwrap();
    db.prefs_put(2, r#"{"theme":"dark"}"#).unwrap();
    drop(db);
    let conn = Connection::open(&path).unwrap();
    let steps: Vec<(i64, &str)> = vec![
        (1, "SELECT 1"),
        (2, "SELECT 1"),
        (3, "SELECT 1"),
        (4, "SELECT 1"),
        (5, "SELECT 1"),
        (6, "SELECT 1"),
        (7, "SELECT 1"),
        (8, "SELECT 1"),
        (9, "SELECT 1"),
        (10, "SELECT 1"),
        (11, "SELECT 1"),
        (12, "SELECT 1"),
        (13, "SELECT 1"),
        (14, "SELECT 1"),
        (15, "SELECT 1"),
        (
            16,
            "CREATE TABLE extra (a INTEGER); INSERT INTO no_such_table VALUES (1);",
        ),
    ];
    let err = run(&conn, &path, true, "0.3.0", &steps).unwrap_err();
    assert!(
        matches!(err, PersistError::Migration { version: 16, .. }),
        "{err:?}"
    );
    let v: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(v, LATEST_VERSION, "version unchanged after failed step");
    let extra: i64 = conn
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name = 'extra'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(extra, 0, "partial DDL rolled back");
    let doc: String = conn
        .query_row("SELECT document FROM preferences", [], |r| r.get(0))
        .unwrap();
    assert_eq!(doc, r#"{"theme":"dark"}"#);
    // a backup was taken before attempting the upgrade
    assert!(
        path.with_extension(format!("v{LATEST_VERSION}.bak"))
            .exists()
    );
    drop(conn);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn newer_schema_is_refused_and_untouched() {
    let dir = tmp_dir("newer");
    let path = dir.join("s.db");
    {
        let c = Connection::open(&path).unwrap();
        c.execute_batch("CREATE TABLE future (x); PRAGMA user_version = 99;")
            .unwrap();
    }
    let err = Db::open(&path, "0.2.0").err().unwrap();
    assert!(matches!(err, PersistError::NewerSchema { found: 99, .. }));
    let c = Connection::open(&path).unwrap();
    let v: i64 = c
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(v, 99);
    drop(c);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn garbage_file_is_not_a_database_and_is_left_alone() {
    let dir = tmp_dir("garbage");
    let path = dir.join("s.db");
    let junk = b"this is not a sqlite database, just bytes......................................................";
    fs::write(&path, junk).unwrap();
    assert!(Db::open(&path, "0.2.0").is_err());
    assert_eq!(
        fs::read(&path).unwrap(),
        junk.to_vec(),
        "no automatic reset"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn history_buckets_merge_prune_and_clear() {
    let db = Db::open_in_memory("test").unwrap();
    let row = |b: i64, avg: f64| HistoryRow {
        metric: "cpu".into(),
        res_s: 300,
        bucket: b,
        avg,
        min: avg,
        max: avg,
        n: 1,
    };
    db.history_put(&[row(600, 10.0), row(900, 20.0)]).unwrap();
    db.history_put(&[row(900, 40.0)]).unwrap(); // flushed twice: merged, not duplicated
    let got = db.history_get("cpu", 300, 0, 100).unwrap();
    assert_eq!(got.len(), 2);
    assert_eq!(got[1].n, 2);
    assert!((got[1].avg - 30.0).abs() < 1e-9);
    assert_eq!((got[1].min, got[1].max), (20.0, 40.0));
    // retention by age
    assert_eq!(db.history_prune(700, 1000).unwrap(), 1);
    // size cap keeps the newest rows only
    db.history_put(&[row(1200, 1.0), row(1500, 1.0), row(1800, 1.0)])
        .unwrap();
    db.history_prune(0, 2).unwrap();
    let left: Vec<i64> = db
        .history_get("cpu", 300, 0, 100)
        .unwrap()
        .iter()
        .map(|r| r.bucket)
        .collect();
    assert_eq!(left, vec![1500, 1800]);
    assert_eq!(db.history_stats().unwrap(), (2, Some(1500)));
    assert_eq!(db.history_clear().unwrap(), 2);
    assert_eq!(db.history_stats().unwrap(), (0, None));
}

#[test]
fn audit_log_is_bounded() {
    let db = Db::open_in_memory("test").unwrap();
    for i in 0..15 {
        db.audit_append("permission", "docker", &format!("{i}"), 10)
            .unwrap();
    }
    let rows = db.audit_list(100).unwrap();
    assert_eq!(rows.len(), 10);
    assert_eq!(rows[0].detail, "14");
}

#[test]
fn v1_database_upgrades_to_latest_with_backup_and_keeps_data() {
    let dir = tmp_dir("v1to2");
    let path = dir.join("s.db");
    {
        let conn = Connection::open(&path).unwrap();
        run(
            &conn,
            &path,
            false,
            "0.2.0",
            &crate::migrations::MIGRATIONS_FOR_TEST[..1],
        )
        .unwrap();
        conn.execute("INSERT INTO preferences (id, schema_version, document, updated_at) VALUES (1, 2, '{\"a\":1}', 0)", []).unwrap();
    }
    let (db, rep) = Db::open(&path, "0.3.0").unwrap();
    assert_eq!((rep.from_version, rep.to_version), (1, LATEST_VERSION));
    assert!(rep.backup.is_some() && path.with_extension("v1.bak").exists());
    assert_eq!(db.prefs_get().unwrap().unwrap().1, r#"{"a":1}"#);
    assert_eq!(db.history_stats().unwrap().0, 0);
    assert!(
        db.roots_list().unwrap().is_empty() && db.projects_list().unwrap().is_empty(),
        "v3 tables created empty"
    );
    drop(db);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn v2_database_upgrades_to_v3_keeps_history_audit_and_prefs() {
    let dir = tmp_dir("v2to3");
    let path = dir.join("s.db");
    {
        let conn = Connection::open(&path).unwrap();
        run(
            &conn,
            &path,
            false,
            "0.1.0-alpha.2",
            &crate::migrations::MIGRATIONS_FOR_TEST[..2],
        )
        .unwrap();
        conn.execute("INSERT INTO preferences (id, schema_version, document, updated_at) VALUES (1, 2, '{\"b\":2}', 0)", []).unwrap();
        conn.execute(
            "INSERT INTO audit_log (at, kind, subject) VALUES (1, 'k', 's')",
            [],
        )
        .unwrap();
    }
    let (db, rep) = Db::open(&path, "0.1.0-alpha.3").unwrap();
    assert_eq!((rep.from_version, rep.to_version), (2, LATEST_VERSION));
    assert!(
        path.with_extension("v2.bak").exists(),
        "backup before the first v3 upgrade"
    );
    assert_eq!(db.prefs_get().unwrap().unwrap().1, r#"{"b":2}"#);
    assert_eq!(db.audit_list(10).unwrap().len(), 1);
    assert!(db.roots_list().unwrap().is_empty());
    drop(db);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn v3_database_upgrades_to_v5_keeps_projects_roots_and_prefs() {
    let dir = tmp_dir("v3to4");
    let path = dir.join("s.db");
    {
        let conn = Connection::open(&path).unwrap();
        run(
            &conn,
            &path,
            false,
            "0.1.0-alpha.2",
            &crate::migrations::MIGRATIONS_FOR_TEST[..3],
        )
        .unwrap();
        conn.execute("INSERT INTO preferences (id, schema_version, document, updated_at) VALUES (1, 2, '{\"c\":3}', 0)", []).unwrap();
        conn.execute(
            "INSERT INTO project_roots (path, kind, added_at) VALUES ('C:/r', 'parent', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO projects (id, root_id, path, name, scan, status, favorite, notes, first_seen, last_scan) VALUES ('p0000000000000001', 1, 'C:/r/a', 'a', '{}', 'available', 1, 'not', 1, 1)",
            [],
        )
        .unwrap();
    }
    let (db, rep) = Db::open(&path, "0.2.0-alpha.1").unwrap();
    assert_eq!((rep.from_version, rep.to_version), (3, LATEST_VERSION));
    assert!(
        path.with_extension("v3.bak").exists(),
        "backup before the v4 upgrade"
    );
    assert_eq!(db.prefs_get().unwrap().unwrap().1, r#"{"c":3}"#);
    let p = db.project_get("p0000000000000001").unwrap().unwrap();
    assert!(p.favorite && p.notes == "not", "user project fields kept");
    assert_eq!(db.roots_list().unwrap().len(), 1);
    assert!(
        db.workspaces_list().unwrap().is_empty() && db.custom_apps_list().unwrap().is_empty(),
        "v4 tables empty"
    );
    drop(db);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn workspace_records_snapshots_history_and_cascade() {
    use crate::workspaces::{ACTIVATIONS_KEPT, ActivationRow, WorkspaceRow};
    let db = Db::open_in_memory("t").unwrap();
    let mut w = WorkspaceRow {
        id: "w0000000000000001".into(),
        name: "Dev".into(),
        description: String::new(),
        category: "development".into(),
        project_id: Some("p0000000000000001".into()),
        favorite: false,
        archived: false,
        spec: "{\"v\":1}".into(),
        revision: 0,
        created_at: 0,
        updated_at: 0,
        last_activated: None,
        last_result: None,
    };
    db.workspace_insert(&w).unwrap();
    assert_eq!(db.workspace_get(&w.id).unwrap().unwrap().revision, 1);
    w.name = "Dev 2".into();
    assert!(db.workspace_update(&w).unwrap());
    let got = db.workspace_get(&w.id).unwrap().unwrap();
    assert_eq!(
        (got.name.as_str(), got.revision),
        ("Dev 2", 2),
        "revision bumps on change"
    );
    assert!(
        db.workspace_insert(&WorkspaceRow {
            spec: "not json".into(),
            id: "w2".into(),
            ..w.clone()
        })
        .is_err(),
        "invalid JSON refused"
    );
    let sid = db.snapshot_insert(&w.id, "s", "[]").unwrap();
    assert_eq!(db.snapshots_list(&w.id).unwrap().len(), 1);
    for i in 0..(ACTIVATIONS_KEPT + 5) {
        db.activation_insert(&ActivationRow {
            id: 0,
            workspace_id: w.id.clone(),
            kind: "activate".into(),
            started_at: i,
            finished_at: i,
            result: "active".into(),
            steps: "[]".into(),
        })
        .unwrap();
    }
    let h = db.activations_list(Some(&w.id), 500).unwrap();
    assert_eq!(h.len() as i64, ACTIVATIONS_KEPT, "history bounded");
    assert_eq!(h[0].started_at, ACTIVATIONS_KEPT + 4, "newest first");
    let id = db
        .custom_app_upsert("c1", "Tool", "C:/x/Tool.exe", 2, 3)
        .unwrap();
    assert_eq!(
        db.custom_app_upsert("c2", "Tool", "c:/X/tool.exe", 5, 6)
            .unwrap(),
        id,
        "same path (any case) keeps the id"
    );
    assert_eq!(
        db.custom_apps_list().unwrap()[0].size,
        5,
        "re-confirmed fingerprint stored"
    );
    assert!(db.workspace_delete(&w.id).unwrap());
    assert!(
        db.snapshot_get(sid).unwrap().is_none()
            && db.activations_list(None, 10).unwrap().is_empty(),
        "cascade"
    );
    assert_eq!(
        db.custom_apps_list().unwrap().len(),
        1,
        "apps are not owned by a workspace"
    );
}

#[test]
fn v4_database_upgrades_to_v5_keeps_projects_and_workspaces() {
    let dir = tmp_dir("v4to5");
    let path = dir.join("s.db");
    {
        let conn = Connection::open(&path).unwrap();
        run(
            &conn,
            &path,
            false,
            "0.2.0-alpha.1",
            &crate::migrations::MIGRATIONS_FOR_TEST[..4],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO project_roots (path, kind, added_at) VALUES ('C:/r', 'parent', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO projects (id, root_id, path, name, scan, status, first_seen, last_scan) VALUES ('p0000000000000001', 1, 'C:/r/a', 'a', '{}', 'available', 1, 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO workspaces (id, name, category, spec, created_at, updated_at) VALUES ('w0000000000000001', 'Dev', 'development', '{}', 1, 1)",
            [],
        )
        .unwrap();
    }
    let (db, rep) = Db::open(&path, "0.2.0-alpha.1").unwrap();
    assert_eq!((rep.from_version, rep.to_version), (4, LATEST_VERSION));
    assert!(
        path.with_extension("v4.bak").exists(),
        "backup before the v5 upgrade"
    );
    assert!(db.project_get("p0000000000000001").unwrap().is_some());
    assert_eq!(db.workspaces_list().unwrap().len(), 1);
    assert!(
        db.storage_roots_list().unwrap().is_empty(),
        "v5 tables empty"
    );
    drop(db);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn storage_roots_scans_retention_and_history() {
    use crate::storage::{SCANS_PER_ROOT, StorageScanRow, VOLUME_MIN_GAP_MS};
    let db = Db::open_in_memory("t").unwrap();
    let a = db.storage_root_add(r"C:\data", "folder", None).unwrap();
    assert_eq!(
        db.storage_root_add(r"c:\DATA", "folder", None).unwrap(),
        a,
        "same path (case-insensitive) → same root"
    );
    let b = db
        .storage_root_add(r"C:\r\a", "project", Some("p0000000000000001"))
        .unwrap();
    assert!(
        db.storage_root_add(r"C:\x", "everything", None).is_err(),
        "kind is a closed set"
    );
    let row = |root: i64, at: i64| StorageScanRow {
        id: 0,
        root_id: root,
        started_at: at,
        finished_at: at + 1,
        state: "available".into(),
        logical: 10,
        allocated: Some(12),
        files: 1,
        dirs: 1,
        summary: "{}".into(),
    };
    for i in 0..(SCANS_PER_ROOT + 5) {
        db.storage_scan_insert(&row(a, i)).unwrap();
    }
    db.storage_scan_insert(&row(b, 1)).unwrap();
    assert_eq!(
        db.storage_scans_list(Some(a), 1000).unwrap().len() as i64,
        SCANS_PER_ROOT
    );
    assert_eq!(
        db.storage_scans_list(Some(a), 1).unwrap()[0].started_at,
        SCANS_PER_ROOT + 4,
        "newest first"
    );
    assert!(
        db.storage_scan_insert(&StorageScanRow {
            summary: "not json".into(),
            ..row(a, 99)
        })
        .is_err()
    );
    // volume samples are rate-limited
    assert!(db.storage_volume_sample("C:", 1_000, 100, 50).unwrap());
    assert!(!db.storage_volume_sample("C:", 2_000, 100, 49).unwrap());
    assert!(
        db.storage_volume_sample("C:", 1_000 + VOLUME_MIN_GAP_MS, 100, 40)
            .unwrap()
    );
    assert_eq!(db.storage_volume_history("C:", 0).unwrap().len(), 2);
    // removing a root removes only its summaries
    assert_eq!(db.storage_root_remove(b).unwrap(), 1);
    assert_eq!(
        db.storage_scans_list(None, 1000).unwrap().len() as i64,
        SCANS_PER_ROOT
    );
    assert_eq!(
        db.storage_history_stats().unwrap(),
        (SCANS_PER_ROOT as u64, 2)
    );
    assert_eq!(
        db.storage_history_clear().unwrap() as i64,
        SCANS_PER_ROOT + 2
    );
    assert_eq!(
        db.storage_roots_list().unwrap().len(),
        1,
        "roots stay after a history clear"
    );
}

#[test]
fn v5_database_upgrades_to_v6_keeps_storage_and_prefs() {
    let dir = tmp_dir("v5to6");
    let path = dir.join("s.db");
    {
        let conn = Connection::open(&path).unwrap();
        run(
            &conn,
            &path,
            false,
            "0.3.0-alpha.1",
            &crate::migrations::MIGRATIONS_FOR_TEST[..5],
        )
        .unwrap();
        conn.execute("INSERT INTO preferences (id, schema_version, document, updated_at) VALUES (1, 2, '{\"c\":3}', 0)", []).unwrap();
        conn.execute(
            "INSERT INTO storage_roots (path, kind, added_at) VALUES ('C:/d', 'folder', 1)",
            [],
        )
        .unwrap();
    }
    let (db, rep) = Db::open(&path, "0.3.0-alpha.1").unwrap();
    assert_eq!((rep.from_version, rep.to_version), (5, LATEST_VERSION));
    assert!(
        path.with_extension("v5.bak").exists(),
        "backup before the v6 upgrade"
    );
    assert_eq!(db.storage_roots_list().unwrap().len(), 1);
    assert!(db.prefs_get().unwrap().is_some());
    assert!(
        db.ai_sessions(10).unwrap().is_empty() && db.ai_prefs().unwrap().is_empty(),
        "v6 tables empty"
    );
    drop(db);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ai_sessions_events_retention_and_clear() {
    use crate::ai::AiSessionRow;
    let db = Db::open_in_memory("t").unwrap();
    db.ai_pref_set("claude", true, false).unwrap();
    db.ai_pref_set("claude", false, false).unwrap();
    assert_eq!(db.ai_prefs().unwrap().len(), 1);
    assert!(!db.ai_prefs().unwrap()[0].observe);
    let now = now_ms();
    let mk = |id: &str, p: &str, ps: &str| AiSessionRow {
        id: id.into(),
        provider: p.into(),
        provider_session: Some(ps.into()),
        project_id: None,
        dept: None,
        state: "working".into(),
        user_state: None,
        evidence: "hook".into(),
        first_seen: now,
        started_at: None,
        last_event: now,
        ended_at: None,
        events: 1,
    };
    db.ai_session_put(&mk("ais-1", "claude", "abc")).unwrap();
    db.ai_session_put(&mk("ais-2", "codex", "abc")).unwrap();
    assert!(
        db.ai_session_put(&mk("ais-3", "claude", "abc")).is_err(),
        "one record per provider session"
    );
    let mut s = mk("ais-1", "claude", "abc");
    s.dept = Some("qa".into());
    db.ai_session_put(&s).unwrap();
    assert_eq!(
        db.ai_session_get("ais-1").unwrap().unwrap().dept.as_deref(),
        Some("qa")
    );
    for i in 0..60 {
        db.ai_event_add("ais-1", now + i, "tool", Some("Bash"))
            .unwrap();
    }
    assert!(
        db.ai_event_add("ais-1", now, &"x".repeat(41), None)
            .is_err(),
        "kind length bounded"
    );
    assert!(
        db.ai_event_add("ais-1", now, "tool", Some(&"y".repeat(65)))
            .is_err(),
        "detail length bounded"
    );
    assert!(
        db.ai_event_add("nope", now, "tool", None).is_err(),
        "events belong to a session"
    );
    let page = db.ai_events(None, 25, None).unwrap();
    assert_eq!(page.len(), 25);
    let next = db
        .ai_events(Some(page.last().unwrap().id), 200, Some("ais-1"))
        .unwrap();
    assert_eq!(next.len(), 35);
    assert_eq!(db.ai_clear(Some("claude")).unwrap(), 1);
    assert!(
        db.ai_events(None, 200, None).unwrap().is_empty(),
        "events cascade with their session"
    );
    assert_eq!(db.ai_sessions(10).unwrap().len(), 1);
    db.ai_setting_set("retention_days", "14").unwrap();
    assert_eq!(
        db.ai_setting_get("retention_days").unwrap().as_deref(),
        Some("14")
    );
    assert!(db.ai_setting_set("k", &"z".repeat(65)).is_err());
}

#[test]
fn v6_database_upgrades_to_v7_keeps_ai_and_storage() {
    let dir = tmp_dir("v6to7");
    let path = dir.join("s.db");
    {
        let conn = Connection::open(&path).unwrap();
        run(
            &conn,
            &path,
            false,
            "0.4.0-alpha.1",
            &crate::migrations::MIGRATIONS_FOR_TEST[..6],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO storage_roots (path, kind, added_at) VALUES ('C:/d', 'folder', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO ai_settings (key, value) VALUES ('retention', '14')",
            [],
        )
        .unwrap();
    }
    let (db, rep) = Db::open(&path, "0.4.0-alpha.1").unwrap();
    assert_eq!((rep.from_version, rep.to_version), (6, LATEST_VERSION));
    assert!(path.with_extension("v6.bak").exists(), "backup before v7");
    assert_eq!(db.storage_roots_list().unwrap().len(), 1);
    assert!(db.k_sources().unwrap().is_empty() && db.k_note_count().unwrap() == 0);
    drop(db);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn knowledge_index_is_a_separate_derived_file() {
    use crate::knowledge::*;
    let dir = tmp_dir("kx");
    let (db, _) = Db::open(&dir.join("s.db"), "t").unwrap();
    let kx = dir.join("knowledge-index.db");
    assert!(db.kx_attach(&kx).unwrap(), "fresh index");
    assert!(!db.kx_attach(&kx).unwrap(), "attaching twice is a no-op");
    let src = db.k_source_add("folder", r"C:\k", None, "folder").unwrap();
    assert_eq!(
        db.k_source_add("folder", r"c:\K", None, "folder").unwrap(),
        src
    );
    assert!(
        db.k_source_add("disk", r"C:\", None, "folder").is_err(),
        "kind CHECK"
    );
    let meta = KDocMeta {
        source_id: src,
        rel_path: "a/b.md",
        name: "b.md",
        ext: "md",
        kind: "markdown",
        category: "document",
        size: 10,
        mtime: 5,
    };
    let (id, changed) = db.kx_doc_upsert(&meta).unwrap();
    assert!(changed);
    assert_eq!(
        db.kx_doc_upsert(&meta).unwrap(),
        (id, false),
        "same size/mtime → unchanged"
    );
    db.kx_doc_set_content(
        id,
        &KDocContent {
            state: "indexed",
            hash: Some("h"),
            text: Some("Işık ölçümü GİZLİ-İÇERİK"),
            fold: Some(("b.md", "isik olcumu gizli-icerik")),
            truncated: false,
            title: None,
            meta: None,
        },
    )
    .unwrap();
    let f = KFilter::default();
    assert_eq!(db.kx_search_docs("\"isik\"", &f, 10).unwrap().len(), 1);
    assert_eq!(
        db.kx_search_docs("\"olcumu\" AND \"gizli\"", &f, 10)
            .unwrap()
            .len(),
        1
    );
    assert!(db.kx_search_docs("\"yok\"", &f, 10).unwrap().is_empty());
    // the main database never holds document text; its backups therefore never do either
    let main_has_text: i64 = db
        .c()
        .query_row(
            "SELECT count(*) FROM main.sqlite_master WHERE sql LIKE '%doc_text%'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(main_has_text, 0);
    // tags keyed by path survive re-index; filters apply
    db.k_doc_set_tags(src, "a/b.md", &["mimari".into()])
        .unwrap();
    let tagged = KFilter {
        tag: Some("MIMARI"),
        ..Default::default()
    };
    assert_eq!(
        db.kx_search_docs("\"isik\"", &tagged, 10).unwrap().len(),
        1,
        "tag names are case-insensitive"
    );
    // missing: text and index entry removed
    assert_eq!(db.kx_mark_missing(src, now_ms() + 1).unwrap(), 1);
    assert!(db.kx_doc_text(id).unwrap().is_none());
    assert!(db.kx_search_docs("\"isik\"", &f, 10).unwrap().is_empty());
    // notes are user data in main; their search rows are derived
    let n = db
        .k_note_create("Toplantı", "Karar: **Rust**", None, true)
        .unwrap();
    db.kx_note_index(n, "toplanti", "karar rust").unwrap();
    assert_eq!(db.kx_search_notes("\"rust\"", &f, 10).unwrap().len(), 1);
    db.k_note_set_tags(n, &["karar".into(), "toplantı".into()])
        .unwrap();
    assert_eq!(db.k_note_tags(n).unwrap().len(), 2);
    let l = db.k_link_add(n, None, Some((src, "a/b.md"))).unwrap();
    assert_eq!(
        db.k_link_add(n, None, Some((src, "a/b.md"))).unwrap(),
        l,
        "no duplicate links"
    );
    assert!(
        db.k_link_add(n, Some(n), None).is_err(),
        "a note cannot link itself"
    );
    // revoking the source removes its documents, doc tags and links; the note stays
    db.kx_doc_set_content(
        id,
        &KDocContent {
            state: "indexed",
            hash: None,
            text: Some("x"),
            fold: Some(("b", "x")),
            truncated: false,
            title: None,
            meta: None,
        },
    )
    .unwrap();
    assert_eq!(db.k_source_remove(src).unwrap(), 1);
    assert!(db.kx_doc(id).unwrap().is_none() && db.kx_doc_text(id).unwrap().is_none());
    assert!(db.k_links().unwrap().is_empty());
    assert_eq!(
        db.k_tags()
            .unwrap()
            .iter()
            .filter(|t| t.0 == "mimari")
            .count(),
        1,
        "unused tags are pruned on the next tag write"
    );
    assert!(db.k_note(n).unwrap().is_some());
    // clearing the index keeps notes and sources
    assert_eq!(db.kx_clear().unwrap(), 0);
    assert!(
        db.kx_search_notes("\"rust\"", &f, 10).unwrap().is_empty(),
        "note rows are rebuilt by the engine"
    );
    assert!(db.k_note_delete(n).unwrap() && db.k_note(n).unwrap().is_none());
    drop(db);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn newer_knowledge_index_is_left_untouched() {
    let dir = tmp_dir("kxnew");
    let kx = dir.join("knowledge-index.db");
    {
        let c = Connection::open(&kx).unwrap();
        c.pragma_update(None, "user_version", 99).unwrap();
        c.execute("CREATE TABLE keep (x)", []).unwrap();
    }
    let (db, _) = Db::open(&dir.join("s.db"), "t").unwrap();
    assert!(matches!(
        db.kx_attach(&kx),
        Err(PersistError::NewerSchema { .. })
    ));
    assert!(!db.kx_attached());
    drop(db);
    let c = Connection::open(&kx).unwrap();
    let n: i64 = c
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name = 'keep'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 1);
    drop(c);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn v12_personal_intelligence_tables_are_bounded_and_wipeable() {
    let db = Db::open_in_memory("test").unwrap();
    assert!(db.schema_version().unwrap() >= 12);
    let row = |n: u32| crate::intel::MemoryRow {
        id: format!("mm{n:016x}"),
        category: "note".into(),
        state: "active".into(),
        project_id: None,
        updated_at: n as i64,
        json: "{}".into(),
    };
    db.intel_mem_put(&row(1)).unwrap();
    // the schema refuses malformed rows on its own
    assert!(
        db.intel_mem_put(&crate::intel::MemoryRow {
            id: "x".into(),
            ..row(2)
        })
        .is_err()
    );
    assert!(
        db.intel_mem_put(&crate::intel::MemoryRow {
            state: "secret".into(),
            ..row(3)
        })
        .is_err()
    );
    assert!(
        db.intel_mem_put(&crate::intel::MemoryRow {
            json: "x".repeat(9000),
            ..row(4)
        })
        .is_err()
    );
    for n in 0..(crate::intel::HISTORY_MAX + 50) {
        db.intel_hist_add("mm0000000000000001", "edited", n)
            .unwrap();
    }
    assert_eq!(
        db.intel_hist_list(u32::MAX).unwrap().len() as i64,
        crate::intel::HISTORY_MAX
    );
    db.intel_set_put("profile", "{}").unwrap();
    db.intel_dismiss_put("aiReview:tk1", i64::MAX).unwrap();
    assert!(db.intel_bytes().unwrap() > 0);
    assert!(db.intel_wipe().unwrap() > 0);
    assert_eq!(db.intel_mem_count().unwrap(), 0);
    assert!(
        db.intel_hist_list(10).unwrap().is_empty()
            && db.intel_set_get("profile").unwrap().is_none()
    );
}

#[test]
fn v13_research_tables_are_bounded_and_texts_go_with_their_research() {
    use crate::research::{CollectionRow, SessionFilter, SessionRow};
    let db = Db::open_in_memory("test").unwrap();
    assert!(db.schema_version().unwrap() >= 13);
    let row = |n: u32| SessionRow {
        id: format!("rs{n:016x}"),
        collection_id: None,
        project_id: None,
        mode: "standard".into(),
        stage: "completed".into(),
        created_at: n as i64,
        updated_at: n as i64,
        summary: "{}".into(),
        json: "{}".into(),
    };
    assert!(db.res_session_put(&row(1)).unwrap());
    db.res_text_put(&row(1).id, "S1", "page text").unwrap();
    assert!(db.res_text_bytes().unwrap() > 0);
    // ids and source ids are checked by the schema itself
    let mut bad = row(2);
    bad.id = "../x".into();
    assert!(db.res_session_put(&bad).is_err());
    assert!(db.res_text_put(&row(1).id, "X';--", "t").is_err());
    assert!(db.res_session_delete(&row(1).id).unwrap());
    assert_eq!(
        db.res_text_get(&row(1).id, "S1").unwrap(),
        None,
        "texts are removed with their research"
    );
    let c = CollectionRow {
        id: format!("rc{:016x}", 1),
        project_id: None,
        updated_at: 1,
        json: "{}".into(),
    };
    assert!(db.res_collection_put(&c).unwrap());
    assert_eq!(db.res_collection_list().unwrap().len(), 1);
    assert_eq!(
        db.res_session_list(&SessionFilter::default(), 0, 10)
            .unwrap()
            .1,
        0
    );
}
