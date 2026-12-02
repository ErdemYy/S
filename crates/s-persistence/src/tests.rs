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
        (
            4,
            "CREATE TABLE extra (a INTEGER); INSERT INTO no_such_table VALUES (1);",
        ),
    ];
    let err = run(&conn, &path, true, "0.3.0", &steps).unwrap_err();
    assert!(
        matches!(err, PersistError::Migration { version: 4, .. }),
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
    assert_eq!((rep.from_version, rep.to_version), (2, 3));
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
