use crate::backup::*;
use crate::{Db, LATEST_VERSION};
use rusqlite::{Connection, params};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

struct Dir(PathBuf);
impl Dir {
    fn new(n: &str) -> Self {
        // a space, `#` and `%` in the path: the read-only URI must escape them
        let p = std::env::temp_dir().join(format!("s-test-bkdb {n}#%-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Dir(p)
    }
    fn f(&self, n: &str) -> PathBuf {
        self.0.join(n)
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn no() -> Arc<AtomicBool> {
    Arc::new(AtomicBool::new(false))
}
fn all() -> Selection {
    Selection {
        groups: Group::ALL.to_vec(),
        ..Default::default()
    }
}
fn raw(p: &Path) -> Connection {
    let c = Connection::open(p).unwrap();
    c.pragma_update(None, "foreign_keys", "ON").unwrap();
    c
}
fn n(c: &Connection, sql: &str) -> i64 {
    c.query_row(sql, [], |r| r.get(0)).unwrap()
}
fn s(c: &Connection, sql: &str) -> String {
    c.query_row(sql, [], |r| r.get(0)).unwrap()
}

const SEED: &str = r#"
INSERT INTO preferences VALUES (1, 2, '{"theme":"dark","lang":"en","dock":{"position":"left"},"prefs":{"accent":"graphite","clock":"12h","privacy":{"aiShare":"ask"}}}', 1);
INSERT INTO app_meta VALUES ('desktop.settings', '{"dock":{"enabled":true},"startup":{"enabled":true},"island":{"size":"l"}}', 1),
  ('remote.settings', 'SECRET-REMOTE', 1), ('remote.state', 'SECRET-DEVICE', 1), ('voice.settings', 'SECRET-VOICE', 1),
  ('control.snippets', '["hello"]', 1), ('control.prefs', 'SECRET-CTL', 1);
INSERT INTO audit_log (at, kind, subject) VALUES (1, 'x', 'SECRET-AUDIT');
INSERT INTO project_roots (id, path, kind, added_at) VALUES (7, 'C:\p', 'parent', 1);
INSERT INTO projects (id, root_id, path, name, scan, status, first_seen, last_scan) VALUES ('p1', 7, 'C:\p\a', 'Alpha', '{}', 'active', 1, 1);
INSERT INTO workspaces (id, name, category, spec, created_at, updated_at) VALUES ('w1', 'Dev', 'dev', '{}', 1, 1);
INSERT INTO custom_apps VALUES ('a1', 'Tool', 'C:\tool.exe', 10, 20, 1);
INSERT INTO automation_workflows VALUES ('wf0000000000000001', 'Flow', '', 1, 1, 1, NULL, '{}', 1, 1);
INSERT INTO focus_sessions (id, mode, started_at, state, last_seen) VALUES ('fs0000000000000001', 'deep', 100, 'running', 150);
INSERT INTO focus_intervals VALUES ('fs0000000000000001', 0, 'work', 100, NULL, NULL);
INSERT INTO activity_events VALUES ('ev0000000000000001', 'projectOpened', 'projects', 5, NULL, NULL, NULL, NULL, 'native', 'verified', 'Alpha', 'd1');
INSERT INTO activity_uptime (start_at, last_seen) VALUES (1, 9);
INSERT INTO assistant_settings VALUES ('retention_days', '30'), ('share', 'SECRET-SHARE'), ('endpoint', 'SECRET-ENDPOINT'), ('provider', 'openai'), ('consent.openai', 'SECRET-CONSENT');
INSERT INTO assistant_conversations VALUES ('cv0000000000000001', 'One', 'local', NULL, 1, 1), ('cv0000000000000002', 'Two', 'local', NULL, 2, 2);
INSERT INTO assistant_messages VALUES ('cv0000000000000001', 0, 'user', 'hi one', '{}', 1), ('cv0000000000000002', 0, 'user', 'hi two', '{}', 2);
INSERT INTO orch_tasks VALUES ('tk0000000000000001', NULL, 'claude', 'draft', 1, 1, NULL, '{}');
INSERT INTO orch_results VALUES ('tk0000000000000001', '{"r":"SECRET-RESULT"}', 1);
INSERT INTO intel_settings VALUES ('profile', '{"name":"Test"}');
INSERT INTO intel_memories VALUES ('mm0000000000000001', 'note', 'active', NULL, 1, '{"t":"remember"}');
INSERT INTO intel_goals VALUES ('gl0000000000000001', '{}', 1);
INSERT INTO knowledge_sources (id, kind, path, scope, added_at, last_indexed) VALUES (3, 'folder', 'C:\docs', 'folder', 1, 99);
INSERT INTO knowledge_notes (id, title, body, created_at, updated_at) VALUES (5, 'N1', 'body1', 1000, 1000), (6, 'N2', 'body2', 2000, 2000);
INSERT INTO knowledge_tags (id, name) VALUES (9, 'red');
INSERT INTO knowledge_note_tags VALUES (5, 9);
INSERT INTO knowledge_links (note_id, target_note, created_at) VALUES (5, 6, 1);
INSERT INTO knowledge_links (note_id, target_source, target_path, created_at) VALUES (5, 3, 'x.md', 1);
"#;

fn seeded(d: &Dir, name: &str) -> (PathBuf, Db) {
    let p = d.f(name);
    let (db, _) = Db::open(&p, "t").unwrap();
    raw(&p).execute_batch(SEED).unwrap();
    (p, db)
}
fn clean_of(d: &Dir, live: &Path, sel: &Selection) -> PathBuf {
    let (x, c) = (d.f("x.db"), d.f("c.db"));
    let _ = std::fs::remove_file(&x);
    let _ = std::fs::remove_file(&c);
    let (v, _) = export(live, &x, sel, "t", &no(), &mut |_, _| {}).unwrap();
    import(&x, &c, &sel.groups, Some(v), "t", &no()).unwrap();
    c
}

#[test]
fn export_holds_the_groups_and_never_a_secret() {
    let d = Dir::new("export");
    let (live, _db) = seeded(&d, "s.db");
    // everything is still in the WAL: the copy must see it anyway
    assert!(std::fs::metadata(d.f("s.db-wal")).unwrap().len() > 0);
    let out = d.f("x.db");
    let (v, counts) = export(&live, &out, &all(), "t", &no(), &mut |_, _| {}).unwrap();
    assert_eq!(v, LATEST_VERSION);
    let rows = |g| counts.iter().find(|c| c.group == g).unwrap().rows;
    assert_eq!(
        (
            rows(Group::Projects),
            rows(Group::Chats),
            rows(Group::Notes)
        ),
        (1, 2, 2)
    );
    assert_eq!(rows(Group::AssistantPrefs), 1, "allow-listed keys only");
    let bytes = std::fs::read(&out).unwrap();
    for bad in ["SECRET", "aiShare", "startup", "openai"] {
        assert!(
            !bytes.windows(bad.len()).any(|w| w == bad.as_bytes()),
            "{bad} must not be in a backup"
        );
    }
    let est = estimate(&live).unwrap();
    assert_eq!(est.len(), Group::ALL.len());
    assert!(
        est.iter().all(|e| e.rows == rows(e.group)),
        "estimate = copy"
    );
}

#[test]
fn export_takes_only_the_selected_records() {
    let d = Dir::new("sel");
    let (live, _db) = seeded(&d, "s.db");
    let sel = Selection {
        groups: vec![Group::Chats, Group::Notes],
        chats: Some(vec!["cv0000000000000002".into(), "cvnothere".into()]),
        notes: Some(vec![6]),
    };
    let out = d.f("x.db");
    export(&live, &out, &sel, "t", &no(), &mut |_, _| {}).unwrap();
    let c = raw(&out);
    assert_eq!(
        s(&c, "SELECT group_concat(text) FROM assistant_messages"),
        "hi two"
    );
    assert_eq!(
        s(&c, "SELECT group_concat(title) FROM knowledge_notes"),
        "N2"
    );
    assert_eq!(n(&c, "SELECT count(*) FROM knowledge_links"), 0);
    assert_eq!(n(&c, "SELECT count(*) FROM projects"), 0);
    assert_eq!(n(&c, "SELECT count(*) FROM preferences"), 0);
}

#[test]
fn export_is_one_snapshot_while_s_keeps_writing() {
    let d = Dir::new("snap");
    let (live, _db) = seeded(&d, "s.db");
    let stop = Arc::new(AtomicBool::new(false));
    let (w, p) = (stop.clone(), live.clone());
    // a writer that always inserts a pair (session + interval) in one transaction
    let t = std::thread::spawn(move || {
        let mut c = raw(&p);
        c.busy_timeout(std::time::Duration::from_secs(5)).unwrap();
        let mut i = 10u64;
        while !w.load(Ordering::SeqCst) {
            let id = format!("fs{i:016}");
            let tx = c.transaction().unwrap();
            tx.execute("INSERT INTO focus_sessions (id, mode, started_at, state, last_seen) VALUES (?1, 'deep', 1, 'completed', 1)", params![id]).unwrap();
            tx.execute(
                "INSERT INTO focus_intervals VALUES (?1, 0, 'work', 1, 2, NULL)",
                params![id],
            )
            .unwrap();
            tx.commit().unwrap();
            i += 1;
        }
        i
    });
    for k in 0..15 {
        let out = d.f(&format!("x{k}.db"));
        export(&live, &out, &all(), "t", &no(), &mut |_, _| {}).unwrap();
        let c = raw(&out);
        assert_eq!(
            n(&c, "SELECT count(*) FROM focus_sessions"),
            n(&c, "SELECT count(*) FROM focus_intervals"),
            "both tables from the same moment"
        );
    }
    stop.store(true, Ordering::SeqCst);
    assert!(t.join().unwrap() > 10, "the writer was never blocked out");
}

#[test]
fn cancel_stops_the_copy() {
    let d = Dir::new("cancel");
    let (live, _db) = seeded(&d, "s.db");
    raw(&live).execute_batch("WITH RECURSIVE q(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM q WHERE i < 200000) INSERT INTO app_intervals (app, start_at, end_at) SELECT 'x', i, i FROM q").unwrap();
    let flag = no();
    flag.store(true, Ordering::SeqCst);
    assert!(matches!(
        export(&live, &d.f("x.db"), &all(), "t", &flag, &mut |_, _| {}),
        Err(BackupDbError::Cancelled)
    ));
}

#[test]
fn import_refuses_what_s_did_not_create() {
    let d = Dir::new("hostile");
    let (live, _db) = seeded(&d, "s.db");
    let good = d.f("x.db");
    export(&live, &good, &all(), "t", &no(), &mut |_, _| {}).unwrap();
    let run = |name: &str, sql: &str, expect: Option<i64>| {
        let p = d.f(name);
        std::fs::copy(&good, &p).unwrap();
        raw(&p).execute_batch(sql).unwrap();
        import(
            &p,
            &d.f(&format!("{name}.out")),
            &Group::ALL,
            expect,
            "t",
            &no(),
        )
        .map(|_| ())
    };
    let v = Some(LATEST_VERSION);
    assert!(run("ok", "SELECT 1", v).is_ok());
    for (name, sql) in [
        (
            "trigger",
            "CREATE TRIGGER t AFTER INSERT ON projects BEGIN DELETE FROM projects; END",
        ),
        ("view", "CREATE VIEW evil AS SELECT 1"),
        ("table", "CREATE TABLE extra (x)"),
        ("column", "ALTER TABLE projects ADD COLUMN extra TEXT"),
        ("dropped", "DROP TABLE intel_goals"),
    ] {
        assert!(
            matches!(run(name, sql, v), Err(BackupDbError::Schema)),
            "{name}"
        );
    }
    assert!(matches!(
        run("claim", "SELECT 1", Some(5)),
        Err(BackupDbError::Schema)
    ));
    assert!(matches!(
        run("newer", "PRAGMA user_version = 999", Some(999)),
        Err(BackupDbError::Newer { found: 999, .. })
    ));
    // rows that break S's own rules
    assert!(matches!(
        run(
            "check",
            "PRAGMA ignore_check_constraints = ON; INSERT INTO focus_goals VALUES ('2026-01-01', 99999)",
            v
        ),
        Err(BackupDbError::Corrupt)
    ));
    assert!(matches!(
        run(
            "orphan",
            "PRAGMA foreign_keys = OFF; DELETE FROM project_roots",
            v
        ),
        Err(BackupDbError::Inconsistent)
    ));
    // a row planted outside the groups is simply not read
    assert!(run("planted", "INSERT INTO app_meta VALUES ('remote.settings', '{\"enabled\":true}', 1); INSERT INTO assistant_settings VALUES ('share', 'all')", v).is_ok());
    let c = raw(&d.f("planted.out"));
    assert_eq!(
        n(&c, "SELECT count(*) FROM app_meta WHERE key LIKE 'remote%'"),
        0
    );
    assert_eq!(
        n(
            &c,
            "SELECT count(*) FROM assistant_settings WHERE key = 'share'"
        ),
        0
    );
    // damaged pages and files that are no database
    let mut b = std::fs::read(&good).unwrap();
    let at = b.len() / 2;
    b[at..at + 3000].fill(0xAA);
    std::fs::write(d.f("bad.db"), &b).unwrap();
    assert!(import(&d.f("bad.db"), &d.f("bad.out"), &Group::ALL, v, "t", &no()).is_err());
    std::fs::write(d.f("text.db"), b"not a database at all, just text").unwrap();
    assert!(
        import(
            &d.f("text.db"),
            &d.f("text.out"),
            &Group::ALL,
            v,
            "t",
            &no()
        )
        .is_err()
    );
}

#[test]
fn an_older_schema_is_migrated_in_the_staging_copy() {
    let d = Dir::new("old");
    let old = d.f("old.db");
    let c = raw(&old);
    crate::migrations::create_at(&c, 4, "old").unwrap();
    c.execute_batch("INSERT INTO workspaces (id, name, category, spec, created_at, updated_at) VALUES ('w9', 'Old', 'dev', '{}', 1, 1)").unwrap();
    drop(c);
    let x = d.f("x.db");
    let (v, _) = export(&old, &x, &all(), "t", &no(), &mut |_, _| {}).unwrap();
    assert_eq!(v, 4);
    let out = d.f("c.db");
    import(&x, &out, &Group::ALL, Some(4), "t", &no()).unwrap();
    let c = raw(&out);
    assert_eq!(n(&c, "PRAGMA user_version"), LATEST_VERSION);
    assert_eq!(s(&c, "SELECT name FROM workspaces"), "Old");
    assert_eq!(
        n(&raw(&x), "PRAGMA user_version"),
        4,
        "the archive copy is untouched"
    );
}

#[test]
fn a_restore_into_an_empty_s_brings_everything_back_safely() {
    let d = Dir::new("empty");
    let (live, _db) = seeded(&d, "s.db");
    let clean = clean_of(&d, &live, &all());
    let other = d.f("new.db");
    drop(Db::open(&other, "t").unwrap());
    let df = diff(&other, &clean, &Group::ALL, &no()).unwrap();
    assert!(
        df.iter()
            .all(|x| x.add == x.backup && x.change == 0 && x.remove == 0),
        "{df:?}"
    );
    apply(&other, &clean, &Group::ALL, "op1").unwrap();
    assert_eq!(last_restore(&other).as_deref(), Some("op1"));
    let c = raw(&other);
    for (t, want) in [
        ("projects", 1),
        ("workspaces", 1),
        ("assistant_messages", 2),
        ("intel_memories", 1),
        ("intel_goals", 1),
        ("knowledge_notes", 2),
        ("knowledge_note_tags", 1),
        ("knowledge_links", 1),
        ("focus_intervals", 1),
        ("orch_tasks", 1),
    ] {
        assert_eq!(n(&c, &format!("SELECT count(*) FROM {t}")), want, "{t}");
    }
    assert_eq!(
        n(&c, "SELECT enabled FROM automation_workflows"),
        0,
        "workflows come back off"
    );
    assert_eq!(
        n(&c, "SELECT size + mtime FROM custom_apps"),
        0,
        "an executable must be confirmed again"
    );
    assert_eq!(s(&c, "SELECT state FROM focus_sessions"), "interrupted");
    assert_eq!(
        n(
            &c,
            "SELECT count(*) FROM knowledge_sources WHERE last_indexed IS NULL"
        ),
        1
    );
    assert_eq!(
        s(
            &c,
            "SELECT value FROM app_meta WHERE key = 'backup.notes_dirty'"
        ),
        "1"
    );
    assert!(
        !s(
            &c,
            "SELECT value FROM app_meta WHERE key = 'desktop.settings'"
        )
        .contains("startup")
    );
    assert_eq!(n(&c, "PRAGMA user_version"), LATEST_VERSION);
}

#[test]
fn a_restore_changes_only_its_groups_and_keeps_newer_history() {
    let d = Dir::new("groups");
    let (live, _db) = seeded(&d, "s.db");
    let clean = clean_of(&d, &live, &all());
    raw(&live)
        .execute_batch(
            r#"UPDATE projects SET name = 'Renamed';
            INSERT INTO projects (id, root_id, path, name, scan, status, first_seen, last_scan) VALUES ('p2', 7, 'C:\p\b', 'New', '{}', 'active', 1, 1);
            UPDATE workspaces SET name = 'Kept';
            UPDATE knowledge_notes SET body = 'edited' WHERE id = 5;
            DELETE FROM knowledge_notes WHERE id = 6;
            INSERT INTO knowledge_notes (title, body, created_at, updated_at) VALUES ('Mine', 'mine', 3000, 3000);
            DELETE FROM assistant_conversations WHERE id = 'cv0000000000000001';
            UPDATE assistant_conversations SET title = 'Newer' WHERE id = 'cv0000000000000002';
            INSERT INTO activity_events VALUES ('ev0000000000000002', 'projectOpened', 'projects', 6, NULL, NULL, NULL, NULL, 'native', 'verified', 'x', 'd2');
            UPDATE preferences SET document = '{"theme":"light","lang":"tr","prefs":{"privacy":{"aiShare":"never"}}}';"#,
        )
        .unwrap();
    let g = [
        Group::Projects,
        Group::Notes,
        Group::Chats,
        Group::Timeline,
        Group::Appearance,
    ];
    let df = diff(&live, &clean, &g, &no()).unwrap();
    let of = |x| {
        let y = df.iter().find(|y| y.group == x).unwrap();
        (y.add, y.change, y.remove)
    };
    assert_eq!(of(Group::Projects), (0, 1, 1));
    assert_eq!(of(Group::Notes), (1, 1, 0));
    assert_eq!(of(Group::Chats), (1, 0, 0));
    assert_eq!(of(Group::Timeline), (0, 0, 0));
    apply(&live, &clean, &g, "op2").unwrap();
    let c = raw(&live);
    assert_eq!(s(&c, "SELECT group_concat(name) FROM projects"), "Alpha");
    assert_eq!(
        s(&c, "SELECT name FROM workspaces"),
        "Kept",
        "not part of this restore"
    );
    assert_eq!(
        s(&c, "SELECT body FROM knowledge_notes WHERE id = 5"),
        "body1"
    );
    assert_eq!(
        n(&c, "SELECT count(*) FROM knowledge_notes"),
        3,
        "own newer note stays"
    );
    assert_eq!(n(&c, "SELECT count(*) FROM assistant_messages"), 2);
    assert_eq!(
        s(
            &c,
            "SELECT title FROM assistant_conversations WHERE id = 'cv0000000000000002'"
        ),
        "Newer"
    );
    assert_eq!(n(&c, "SELECT count(*) FROM activity_events"), 2);
    assert_eq!(
        n(&c, "SELECT count(*) FROM activity_uptime"),
        1,
        "no duplicates"
    );
    let p = s(&c, "SELECT document FROM preferences");
    assert!(
        p.contains(r#""theme":"dark""#) && p.contains(r#""lang":"tr""#) && p.contains("never"),
        "{p}"
    );
    assert_eq!(
        s(&c, "SELECT value FROM app_meta WHERE key = 'remote.state'"),
        "SECRET-DEVICE",
        "remote untouched"
    );
    assert_eq!(
        n(&c, "SELECT size FROM custom_apps"),
        10,
        "this group was not restored"
    );
    // the same restore again changes nothing
    apply(&live, &clean, &g, "op3").unwrap();
    assert_eq!(n(&raw(&live), "SELECT count(*) FROM knowledge_notes"), 3);
}

#[test]
fn notes_created_in_the_same_millisecond_never_overwrite_each_other() {
    let d = Dir::new("twins");
    let (live, _db) = seeded(&d, "s.db");
    raw(&live)
        .execute_batch(
            "INSERT INTO knowledge_notes (id, title, body, created_at, updated_at)
             VALUES (7, 'A', 'a', 5000, 5000), (8, 'B', 'b', 5000, 5000)",
        )
        .unwrap();
    // only B is in the backup; here A is untouched and B was edited
    let sel = Selection {
        groups: vec![Group::Notes],
        notes: Some(vec![8]),
        ..Selection::default()
    };
    let clean = clean_of(&d, &live, &sel);
    raw(&live)
        .execute_batch("UPDATE knowledge_notes SET body = 'b2' WHERE id = 8")
        .unwrap();
    let g = [Group::Notes];
    let x = &diff(&live, &clean, &g, &no()).unwrap()[0];
    assert_eq!((x.add, x.change, x.remove), (1, 0, 0));
    apply(&live, &clean, &g, "op").unwrap();
    let all = "SELECT group_concat(title || body, ',') FROM
               (SELECT title, body FROM knowledge_notes WHERE created_at = 5000 ORDER BY body)";
    assert_eq!(s(&raw(&live), all), "Aa,Bb,Bb2");
    // a second restore finds the identical note: nothing is added twice
    apply(&live, &clean, &g, "op2").unwrap();
    assert_eq!(s(&raw(&live), all), "Aa,Bb,Bb2");
}

#[test]
fn a_failing_restore_leaves_the_database_as_it_was() {
    let d = Dir::new("rollback");
    let (live, _db) = seeded(&d, "s.db");
    let clean = clean_of(&d, &live, &all());
    let c = raw(&live);
    // the last group fails: everything before it must be rolled back too
    c.execute_batch("UPDATE projects SET name = 'Now'; CREATE TRIGGER boom BEFORE INSERT ON intel_goals BEGIN SELECT RAISE(ABORT, 'boom'); END").unwrap();
    assert!(apply(&live, &clean, &[Group::Projects, Group::Goals], "op9").is_err());
    assert_eq!(s(&c, "SELECT name FROM projects"), "Now");
    assert_eq!(n(&c, "SELECT count(*) FROM intel_goals"), 1);
    assert_eq!(
        last_restore(&live),
        None,
        "the marker is part of the transaction"
    );
}

#[test]
fn a_known_executable_keeps_its_confirmation() {
    let d = Dir::new("apps");
    let (live, _db) = seeded(&d, "s.db");
    let clean = clean_of(&d, &live, &all());
    apply(&live, &clean, &[Group::Workspaces], "op").unwrap();
    assert_eq!(n(&raw(&live), "SELECT size FROM custom_apps"), 10);
}
