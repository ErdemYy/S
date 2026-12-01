use super::*;
use crate::migrations::run;
use std::fs;

fn tmp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("s-persist-test-{name}-{}-{}", std::process::id(), now_ms()));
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
    assert_eq!(db.prefs_get().unwrap().unwrap(), (2, r#"{"theme":"light"}"#.to_owned()));
    let g = WindowGeom { x: -1900, y: 40, width: 1440, height: 900, maximized: true, monitor: Some("\\\\.\\DISPLAY2".into()), scale: 1.5 };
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
        (2, "CREATE TABLE extra (a INTEGER); INSERT INTO no_such_table VALUES (1);"),
    ];
    let err = run(&conn, &path, true, "0.3.0", &steps).unwrap_err();
    assert!(matches!(err, PersistError::Migration { version: 2, .. }), "{err:?}");
    let v: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
    assert_eq!(v, 1, "version unchanged after failed step");
    let extra: i64 = conn.query_row("SELECT count(*) FROM sqlite_master WHERE name = 'extra'", [], |r| r.get(0)).unwrap();
    assert_eq!(extra, 0, "partial DDL rolled back");
    let doc: String = conn.query_row("SELECT document FROM preferences", [], |r| r.get(0)).unwrap();
    assert_eq!(doc, r#"{"theme":"dark"}"#);
    // a backup was taken before attempting the upgrade
    assert!(path.with_extension("v1.bak").exists());
    drop(conn);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn newer_schema_is_refused_and_untouched() {
    let dir = tmp_dir("newer");
    let path = dir.join("s.db");
    {
        let c = Connection::open(&path).unwrap();
        c.execute_batch("CREATE TABLE future (x); PRAGMA user_version = 99;").unwrap();
    }
    let err = Db::open(&path, "0.2.0").err().unwrap();
    assert!(matches!(err, PersistError::NewerSchema { found: 99, .. }));
    let c = Connection::open(&path).unwrap();
    let v: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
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
    assert_eq!(fs::read(&path).unwrap(), junk.to_vec(), "no automatic reset");
    let _ = fs::remove_dir_all(dir);
}
