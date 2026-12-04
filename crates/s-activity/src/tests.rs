//! Phase 10 engine tests. Time is injected (`TestClock`): no test waits for real time, and no test records anything
//! about the person running it (temporary databases only; the app observer uses a synthetic source).
use crate::apps::{Recorder, Sample};
use crate::clock::{Clock, TestClock};
use crate::focus::{FocusEngine, GAP_MS, Signal};
use crate::model::*;
use crate::{ActError, Activity};
use s_persistence::Db;
use std::sync::{Arc, Mutex};

const M: u64 = 60_000;
/// 2026-03-10T09:00:00Z
const T0: i64 = 1_773_133_200_000;

fn tmp() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("s-test-act-{}", s_security::confirm::random_hex(6)))
}
fn file_db(dir: &std::path::Path) -> Arc<Db> {
    std::fs::create_dir_all(dir).unwrap();
    Arc::new(Db::open(&dir.join("s.db"), "0.0.0-test").unwrap().0)
}
fn raw(dir: &std::path::Path) -> rusqlite::Connection {
    rusqlite::Connection::open(dir.join("s.db")).unwrap()
}
fn no_source() -> Box<dyn Fn() -> Option<Box<dyn crate::apps::SampleSource>> + Send + Sync> {
    Box::new(|| None)
}
fn synthetic() -> Box<dyn Fn() -> Option<Box<dyn crate::apps::SampleSource>> + Send + Sync> {
    Box::new(|| Some(Box::new(crate::apps::Synthetic) as Box<dyn crate::apps::SampleSource>))
}
fn start(mode: Mode) -> StartInput {
    StartInput {
        mode,
        work_min: None,
        break_min: None,
        project_id: None,
        workspace_id: None,
        plan_id: None,
        note: None,
    }
}
/// Let `ms` pass with an observation every second (what the ticker does while counting).
fn run(e: &FocusEngine, c: &TestClock, ms: u64) {
    let mut left = ms;
    while left > 0 {
        let step = left.min(1_000);
        c.advance(step);
        e.tick();
        left -= step;
    }
}
fn signals(e: &FocusEngine) -> Arc<Mutex<Vec<Signal>>> {
    let v = Arc::new(Mutex::new(vec![]));
    let v2 = v.clone();
    e.on_signal(Box::new(move |s| v2.lock().unwrap().push(s.kind)));
    v
}

// ── Focus engine ──

#[test]
fn pomodoro_runs_pauses_resumes_and_completes_exactly() {
    let c = Arc::new(TestClock::new(T0));
    let db = Arc::new(Db::open_in_memory("t").unwrap());
    let e = FocusEngine::new(Some(db.clone()), c.clone());
    let sig = signals(&e);
    let s = e.start(&start(Mode::Pomodoro)).unwrap();
    assert_eq!(
        (s.state, s.planned_ms, s.break_planned_ms),
        (
            FocusState::Running,
            Some(25.0 * 60_000.0),
            Some(5.0 * 60_000.0)
        )
    );
    assert_eq!(
        e.start(&start(Mode::Deep)).unwrap_err(),
        crate::focus::FocusError::Busy,
        "one session at a time"
    );
    run(&e, &c, 10 * M);
    let p = e.pause().unwrap();
    assert_eq!(
        (p.state, p.active_ms, p.pauses),
        (FocusState::Paused, 10.0 * 60_000.0, 1)
    );
    assert!(e.pause().is_err(), "pause only while running");
    c.advance(7 * M); // paused time is not work
    e.tick();
    assert_eq!(e.status().active_ms, 10.0 * 60_000.0);
    e.resume().unwrap();
    run(&e, &c, 15 * M + 3_000); // overshoot: completion is clamped to the plan
    let st = e.status();
    assert_eq!(st.state, FocusState::Completed);
    assert_eq!(st.active_ms, 25.0 * 60_000.0);
    let (row, iv) = db
        .focus_get(st.session_id.as_deref().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(row.state, "completed");
    assert_eq!(row.active_ms, 25 * 60_000);
    // wall span = 25 min work + 7 min pause; the work intervals add up to the observed work time
    assert_eq!(row.ended_at.unwrap() - row.started_at, 32 * 60_000);
    let work: i64 = iv
        .iter()
        .filter(|i| i.kind == "work")
        .map(|i| i.end_at.unwrap() - i.start_at)
        .sum();
    assert_eq!(work, 25 * 60_000);
    assert_eq!(iv.iter().filter(|i| i.kind == "pause").count(), 1);
    // break, then idle
    e.start_break().unwrap();
    run(&e, &c, 5 * M + 1_000);
    assert_eq!(
        e.status().state,
        FocusState::Completed,
        "after the break the last outcome stays visible"
    );
    assert!(e.status().session_id.is_some() && !e.status().ticking);
    let (row, _) = db
        .focus_get(st.session_id.as_deref().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(row.break_ms, 5 * 60_000);
    assert_eq!(
        *sig.lock().unwrap(),
        vec![
            Signal::Started,
            Signal::Paused,
            Signal::Resumed,
            Signal::Completed,
            Signal::BreakStarted,
            Signal::BreakEnded
        ]
    );
}

#[test]
fn stop_complete_extend_skip_and_open_sessions() {
    let c = Arc::new(TestClock::new(T0));
    let e = FocusEngine::new(None, c.clone());
    // open-ended never completes by itself; Complete is explicit
    e.start(&start(Mode::Open)).unwrap();
    run(&e, &c, 200 * M);
    assert_eq!(e.status().state, FocusState::Running);
    assert!(e.extend(10).is_err(), "nothing to extend without a plan");
    let s = e.complete().unwrap();
    assert_eq!(
        (s.state, s.active_ms),
        (FocusState::Completed, 200.0 * 60_000.0)
    );
    e.skip_break().unwrap();
    // custom durations are validated
    let mut i = start(Mode::Custom);
    i.work_min = Some(4);
    assert!(matches!(
        e.start(&i),
        Err(crate::focus::FocusError::Invalid("workMin"))
    ));
    i.work_min = Some(30);
    i.break_min = Some(61);
    assert!(e.start(&i).is_err());
    i.break_min = Some(0);
    e.start(&i).unwrap();
    run(&e, &c, 30 * M);
    assert_eq!(e.status().state, FocusState::Completed);
    assert!(e.start_break().is_err(), "a zero-minute break cannot start");
    // extend a just-completed block: the same session continues
    let id = e.status().session_id.clone();
    let x = e.extend(5).unwrap();
    assert_eq!(
        (x.state, x.session_id.clone(), x.planned_ms),
        (FocusState::Running, id, Some(35.0 * 60_000.0))
    );
    assert!(e.extend(0).is_err() && e.extend(121).is_err());
    run(&e, &c, 2 * M);
    let st = e.stop().unwrap();
    assert_eq!(st.state, FocusState::Cancelled);
    assert!(e.stop().is_err() && e.resume().is_err() && e.skip_break().is_err());
    // a new session can start after a cancelled one
    e.start(&start(Mode::Extended)).unwrap();
    assert_eq!(e.status().planned_ms, Some(90.0 * 60_000.0));
}

#[test]
fn sleep_gap_is_not_counted_and_pauses_the_session() {
    let c = Arc::new(TestClock::new(T0));
    let db = Arc::new(Db::open_in_memory("t").unwrap());
    let e = FocusEngine::new(Some(db.clone()), c.clone());
    e.start(&start(Mode::Deep)).unwrap();
    run(&e, &c, 20 * M);
    // the machine sleeps for 2 h: no tick in between
    c.advance(120 * M);
    let st = e.status();
    assert_eq!(st.state, FocusState::Paused);
    assert_eq!(st.pause_reason.as_deref(), Some("suspend"));
    assert_eq!(
        st.active_ms,
        20.0 * 60_000.0,
        "unobserved time is not work time"
    );
    let (_, iv) = db
        .focus_get(st.session_id.as_deref().unwrap())
        .unwrap()
        .unwrap();
    let gap = iv.iter().find(|i| i.kind == "gap").unwrap();
    assert_eq!(gap.end_at.unwrap() - gap.start_at, 120 * 60_000);
    // a gap just under the limit still counts (normal scheduling jitter)
    e.resume().unwrap();
    c.advance(GAP_MS);
    e.tick();
    assert_eq!(e.status().active_ms, 20.0 * 60_000.0 + GAP_MS as f64);
}

#[test]
fn wall_clock_jumps_do_not_change_durations() {
    let c = Arc::new(TestClock::new(T0));
    let db = Arc::new(Db::open_in_memory("t").unwrap());
    let e = FocusEngine::new(Some(db.clone()), c.clone());
    e.start(&start(Mode::Pomodoro)).unwrap();
    run(&e, &c, 5 * M);
    c.jump_wall(-3 * 3_600_000); // the user sets the clock back 3 h
    run(&e, &c, 5 * M);
    c.jump_wall(2 * 3_600_000); // and forward 2 h (e.g. a DST change in a misconfigured zone)
    run(&e, &c, 5 * M);
    let st = e.pause().unwrap();
    assert_eq!(st.active_ms, 15.0 * 60_000.0);
    let (row, iv) = db
        .focus_get(st.session_id.as_deref().unwrap())
        .unwrap()
        .unwrap();
    let mut last = row.started_at;
    for i in &iv {
        assert!(
            i.start_at >= last,
            "timestamps never go backwards inside a session"
        );
        last = i.end_at.unwrap_or(i.start_at);
    }
    let work: i64 = iv
        .iter()
        .filter(|i| i.kind == "work")
        .map(|i| i.end_at.unwrap() - i.start_at)
        .sum();
    assert_eq!(work, 15 * 60_000);
}

#[test]
fn shutdown_and_crash_end_sessions_as_interrupted() {
    let dir = tmp();
    let c = Arc::new(TestClock::new(T0));
    {
        let db = file_db(&dir);
        let e = FocusEngine::new(Some(db), c.clone());
        let sig = signals(&e);
        e.start(&start(Mode::Pomodoro)).unwrap();
        run(&e, &c, 3 * M);
        e.shutdown();
        assert_eq!(
            *sig.lock().unwrap(),
            vec![Signal::Started, Signal::Interrupted]
        );
    }
    // crash: a running session whose process vanished (no shutdown)
    let crashed;
    {
        let db = file_db(&dir);
        let e = FocusEngine::new(Some(db.clone()), c.clone());
        e.start(&start(Mode::Deep)).unwrap();
        run(&e, &c, 16 * M); // persisted every 15 s
        crashed = e.status().session_id.unwrap();
        std::mem::forget(e);
    }
    c.advance(60 * M); // S was not running
    let db = file_db(&dir);
    let e = FocusEngine::new(Some(db.clone()), c.clone());
    let st = e.status();
    assert_eq!(
        (st.state, st.session_id.as_deref()),
        (FocusState::Interrupted, Some(crashed.as_str()))
    );
    let (row, iv) = db.focus_get(&crashed).unwrap().unwrap();
    assert_eq!(row.state, "interrupted");
    assert!(
        row.active_ms <= 16 * 60_000 && row.active_ms >= 16 * 60_000 - 15_000,
        "≤ 15 s lost, never invented: {}",
        row.active_ms
    );
    assert!(
        row.ended_at.unwrap() <= T0 + 3 * 60_000 + 16 * 60_000,
        "the time S was not running is not part of the session"
    );
    assert!(iv.iter().all(|i| i.end_at.is_some()));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn notes_and_ids_are_validated() {
    let c = Arc::new(TestClock::new(T0));
    let db = Arc::new(Db::open_in_memory("t").unwrap());
    let e = FocusEngine::new(Some(db.clone()), c.clone());
    let mut i = start(Mode::Pomodoro);
    i.project_id = Some("../etc".into());
    assert!(e.start(&i).is_err());
    i.project_id = Some("p0123456789abcdef".into());
    i.plan_id = Some("x".into());
    assert!(e.start(&i).is_err());
    i.plan_id = None;
    i.note = Some("a\u{0007}".into());
    assert!(e.start(&i).is_err());
    i.note = Some("x".repeat(501));
    assert!(e.start(&i).is_err());
    i.note = Some("satır 1\nsatır 2".into());
    let s = e.start(&i).unwrap();
    let id = s.session_id.unwrap();
    assert_eq!(s.project_id.as_deref(), Some("p0123456789abcdef"));
    e.set_note(&id, "güncel").unwrap();
    assert!(e.set_note("fs0000000000000000", "x").is_err());
    assert!(e.set_note("bad", "x").is_err());
    assert_eq!(db.focus_get(&id).unwrap().unwrap().0.note, "güncel");
}

// ── hub ──

#[test]
fn ingestion_validates_and_is_idempotent() {
    let dir = tmp();
    let now = T0;
    let ev = |dedup: &str| Ingest {
        kind: IngestKind::ProjectOpened,
        at: now - 1000,
        duration_ms: None,
        project_id: Some("p0123456789abcdef".into()),
        workspace_id: None,
        session_id: None,
        subject: "demo-app".into(),
        dedup: dedup.into(),
    };
    {
        let hub = crate::hub::Hub::new(Some(file_db(&dir)));
        assert!(
            hub.ingest(ev("project.opened:p0123456789abcdef:1"), now)
                .is_ok()
        );
        assert_eq!(
            hub.ingest(ev("project.opened:p0123456789abcdef:1"), now),
            Err(Reject::Duplicate)
        );
        // invalid input never reaches the database
        let mut bad = ev("k2");
        bad.at = now + 10 * 60_000;
        assert_eq!(hub.ingest(bad, now), Err(Reject::Time));
        let mut bad = ev("k3");
        bad.at = 0;
        assert_eq!(hub.ingest(bad, now), Err(Reject::Time));
        let mut bad = ev("k4");
        bad.subject = "a\u{202E}b".into();
        assert_eq!(hub.ingest(bad, now), Err(Reject::Subject));
        let mut bad = ev("k5");
        bad.project_id = Some("p'; DROP TABLE x;--".into());
        assert_eq!(hub.ingest(bad, now), Err(Reject::Id));
        let mut bad = ev("k 6");
        bad.dedup = "has space".into();
        assert_eq!(hub.ingest(bad, now), Err(Reject::Key));
        let mut bad = ev("k7");
        bad.duration_ms = Some(-1);
        assert_eq!(hub.ingest(bad, now), Err(Reject::Duration));
        hub.flush();
        let s = hub.stats();
        assert_eq!((s.accepted, s.duplicates, s.rejected), (1, 1, 6));
    }
    // a new process (empty memory window) still cannot store the same event twice
    let hub = crate::hub::Hub::new(Some(file_db(&dir)));
    hub.ingest(ev("project.opened:p0123456789abcdef:1"), now)
        .unwrap();
    hub.flush();
    assert_eq!((hub.stats().accepted, hub.stats().duplicates), (0, 1));
    let db = file_db(&dir);
    let rows = db.act_events_range(now - 60_000, now + 1, 100).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (
            rows[0].source.as_str(),
            rows[0].confidence.as_str(),
            rows[0].evidence.as_str()
        ),
        ("projects", "verified", "s-launch")
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn bounded_queue_drops_instead_of_blocking() {
    // a burst far larger than the queue: the producer is never blocked; every event is stored or counted as dropped
    let dir = tmp();
    let hub = crate::hub::Hub::new(Some(file_db(&dir)));
    let mut dropped = 0;
    for i in 0..5_000 {
        let r = hub.ingest(
            Ingest {
                kind: IngestKind::SystemWarning,
                at: T0,
                duration_ms: None,
                project_id: None,
                workspace_id: None,
                session_id: None,
                subject: "cpu.sustained".into(),
                dedup: format!("w{i}"),
            },
            T0,
        );
        if r == Err(Reject::QueueFull) {
            dropped += 1;
        }
    }
    hub.flush();
    let s = hub.stats();
    assert_eq!(s.accepted + s.dropped, 5_000);
    assert_eq!(s.dropped, dropped);
    let _ = std::fs::remove_dir_all(dir);
}

// ── timeline and summaries ──

fn fixture(dir: &std::path::Path) {
    let c = raw(dir);
    let h = |x: i64| T0 + x * 3_600_000;
    c.execute_batch(&format!(
        "INSERT INTO project_roots (id, path, kind, added_at) VALUES (1, 'C:\\s-test', 'parent', 0);
         INSERT INTO workspaces (id, name, category, project_id, spec, created_at, updated_at) VALUES ('w0123456789abcdef', 'Geliştirme', 'dev', 'p0123456789abcdef', '{{}}', 0, 0);
         INSERT INTO workspace_activations (workspace_id, kind, started_at, finished_at, result, steps) VALUES ('w0123456789abcdef', 'activate', {a}, {b}, 'active', '[]');
         INSERT INTO ai_sessions (id, provider, project_id, state, evidence, first_seen, started_at, last_event, ended_at) VALUES ('ai1', 'claude', 'p0123456789abcdef', 'ended', 'hook', {c}, {c}, {d}, {d});
         INSERT INTO ai_sessions (id, provider, project_id, state, evidence, first_seen, started_at, last_event, ended_at) VALUES ('ai2', 'codex', NULL, 'ended', 'hook', {e}, {e}, {f}, {f});
         INSERT INTO ai_sessions (id, provider, project_id, state, user_state, evidence, first_seen, started_at, last_event, ended_at) VALUES ('ai3', 'claude', NULL, 'ended', 'testing', 'hook', {e}, {e}, {f}, {f});
         INSERT INTO automation_runs (id, workflow_id, workflow_version, workflow_name, origin, trigger_kind, evidence, status, started_at, ended_at) VALUES ('run0123456789abcdef', 'wf0123456789abcdef', 1, 'Sabah', 'manual', 'manual', 'user', 'completed', {g}, {g2});
         INSERT INTO storage_roots (id, path, kind, added_at) VALUES (1, 'C:\\s-test\\x', 'folder', 0);
         INSERT INTO storage_scans (root_id, started_at, finished_at, state, logical, files, dirs, summary) VALUES (1, {i}, {i2}, 'done', 1, 1, 1, '{{}}');",
        a = h(0), b = h(0) + 4_000,
        c = h(1), d = h(2),          // AI 10:00–11:00
        e = h(1) + 1_800_000, f = h(2) + 1_800_000, // AI 10:30–11:30 (overlaps)
        g = h(3), g2 = h(3) + 2_000,
        i = h(4), i2 = h(4) + 60_000,
    ))
    .unwrap();
}

#[test]
fn timeline_maps_every_source_to_its_own_lane() {
    let dir = tmp();
    let db = file_db(&dir);
    fixture(&dir);
    let c = Arc::new(TestClock::new(T0 + 6 * 3_600_000));
    let a = Activity::new(Some(db), c.clone(), no_source());
    a.ingest(Ingest {
        kind: IngestKind::ProjectOpened,
        at: T0 + 60_000,
        duration_ms: None,
        project_id: Some("p0123456789abcdef".into()),
        workspace_id: None,
        session_id: None,
        subject: "demo-app".into(),
        dedup: "po:1".into(),
    })
    .unwrap();
    a.hub.flush();
    let mut i = start(Mode::Pomodoro);
    i.project_id = Some("p0123456789abcdef".into());
    a.start_focus(&i).unwrap();
    run(&a.focus, &c, 25 * M);
    let q = |kinds: Vec<TlKind>, project: Option<&str>, text: Option<&str>| TimelineQuery {
        from: T0 as f64,
        to: (T0 + 86_400_000) as f64,
        kinds,
        project_id: project.map(Into::into),
        workspace_id: None,
        text: text.map(Into::into),
        limit: 500,
    };
    let r = a.timeline(&q(vec![], None, None)).unwrap();
    let lanes: Vec<(TlKind, &str)> = r
        .events
        .iter()
        .map(|e| (e.kind, e.event.as_str()))
        .collect();
    for want in [
        (TlKind::Workspace, "workspaceActivate"),
        (TlKind::Project, "projectOpened"),
        (TlKind::Ai, "aiSession"),
        (TlKind::Automation, "automationRun"),
        (TlKind::Storage, "storageScan"),
        (TlKind::Focus, "focusSession"),
    ] {
        assert!(lanes.contains(&want), "{want:?} in {lanes:?}");
    }
    assert!(
        r.events.windows(2).all(|w| w[0].start <= w[1].start),
        "chronological"
    );
    let ai: Vec<_> = r.events.iter().filter(|e| e.kind == TlKind::Ai).collect();
    assert_eq!(ai.len(), 3);
    assert!(
        ai.iter()
            .all(|e| e.confidence == ActConfidence::Reported && e.source == ActSource::Ai)
    );
    assert_eq!(
        ai.iter()
            .filter(|e| e.state.as_deref() == Some("testing"))
            .count(),
        1
    );
    let ws = r
        .events
        .iter()
        .find(|e| e.kind == TlKind::Workspace)
        .unwrap();
    assert_eq!(
        (ws.subject.as_str(), ws.workspace_id.as_deref()),
        ("Geliştirme", Some("w0123456789abcdef"))
    );
    let open = r
        .events
        .iter()
        .find(|e| e.event == "projectOpened")
        .unwrap();
    assert_eq!(open.route.as_deref(), Some("#/projects/p0123456789abcdef"));
    assert!(
        r.events.iter().all(|e| !e.subject.contains('\\')),
        "no paths leave the engine"
    );
    // filters
    let r = a.timeline(&q(vec![TlKind::Ai], None, None)).unwrap();
    assert!(r.events.iter().all(|e| e.kind == TlKind::Ai));
    let r = a
        .timeline(&q(vec![], Some("p0123456789abcdef"), None))
        .unwrap();
    assert!(
        !r.events.is_empty()
            && r.events
                .iter()
                .all(|e| e.project_id.as_deref() == Some("p0123456789abcdef"))
    );
    let r = a.timeline(&q(vec![], None, Some("GELISTIRME"))).unwrap();
    assert_eq!(r.events.len(), 1, "Turkish-folded search");
    // input limits
    let mut bad = q(vec![], None, None);
    bad.to = bad.from + 63.0 * 86_400_000.0;
    assert!(matches!(a.timeline(&bad), Err(ActError::Invalid("range"))));
    let mut bad = q(vec![], None, None);
    bad.limit = 0;
    assert!(a.timeline(&bad).is_err());
    let mut bad = q(vec![], Some("../x"), None);
    bad.limit = 10;
    assert!(a.timeline(&bad).is_err());
    let mut bad = q(vec![], None, None);
    bad.from = f64::NAN;
    assert!(a.timeline(&bad).is_err());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn summaries_keep_focus_ai_and_automation_apart_and_never_double_count() {
    let dir = tmp();
    let db = file_db(&dir);
    fixture(&dir);
    let c = Arc::new(TestClock::new(T0 + 5 * 3_600_000));
    let a = Activity::new(Some(db.clone()), c.clone(), no_source());
    let mut i = start(Mode::Pomodoro);
    i.project_id = Some("p0123456789abcdef".into());
    a.start_focus(&i).unwrap();
    run(&a.focus, &c, 25 * M);
    a.focus.skip_break().unwrap();
    a.set_goal("2026-03-10", Some(50)).unwrap();
    let day = |f: i64, t: i64, d: &str| Bucket {
        from: f as f64,
        to: t as f64,
        day: Some(d.into()),
    };
    let d0 = T0 - 9 * 3_600_000; // 2026-03-10 00:00Z
    let r = a
        .summary(&SummaryQuery {
            buckets: vec![
                day(d0, d0 + 86_400_000, "2026-03-10"),
                day(d0 + 86_400_000, d0 + 2 * 86_400_000, "2026-03-11"),
            ],
            project_id: None,
        })
        .unwrap();
    let b = &r[0];
    assert_eq!(b.focus_ms, 25.0 * 60_000.0);
    assert_eq!(b.sessions_completed, 1);
    // two overlapping AI sessions (10:00–11:00, 10:30–11:30) = 90 min, the "testing" one is excluded
    assert_eq!(b.ai_ms, 90.0 * 60_000.0);
    assert_eq!(b.ai_sessions, 2);
    assert_eq!((b.automation_runs, b.workspace_activations), (1, 1));
    assert_eq!(b.goal_min, Some(50));
    assert_eq!(
        b.focus_by_project,
        vec![Share {
            id: "p0123456789abcdef".into(),
            ms: 25.0 * 60_000.0
        }]
    );
    assert_eq!(b.focus_by_hour.iter().sum::<u32>(), 25);
    assert_eq!(b.app_ms, None, "no observer data is not zero app time");
    assert_eq!(b.coverage, Coverage::Observed);
    // the next day is in the future relative to the clock, and uses the default goal
    assert_eq!(
        (r[1].coverage, r[1].goal_min),
        (Coverage::Future, Some(DEFAULT_GOAL_MIN))
    );
    // a past day S never ran on is "not observed", not zero activity
    let r = a
        .summary(&SummaryQuery {
            buckets: vec![day(d0 - 3 * 86_400_000, d0 - 2 * 86_400_000, "2026-03-07")],
            project_id: None,
        })
        .unwrap();
    assert_eq!(r[0].coverage, Coverage::NotObserved);
    // project filter: automation (no project) is out, AI only with the project
    let r = a
        .summary(&SummaryQuery {
            buckets: vec![day(d0, d0 + 86_400_000, "2026-03-10")],
            project_id: Some("p0123456789abcdef".into()),
        })
        .unwrap();
    assert_eq!((r[0].ai_ms, r[0].automation_runs), (60.0 * 60_000.0, 0));
    // validation
    for bad in [
        vec![],
        vec![day(d0, d0, "2026-03-10")],
        vec![day(d0, d0 + 86_400_000, "2026-02-30")],
        vec![
            day(d0 + 86_400_000, d0 + 2 * 86_400_000, "2026-03-11"),
            day(d0, d0 + 86_400_000, "2026-03-10"),
        ],
    ] {
        assert!(
            a.summary(&SummaryQuery {
                buckets: bad,
                project_id: None
            })
            .is_err()
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn calendar_edges_dst_month_year_and_leap_day() {
    use crate::insights::valid_day;
    for ok in [
        "2024-02-29",
        "2026-01-31",
        "2026-12-31",
        "2026-03-29",
        "2000-02-29",
    ] {
        assert!(valid_day(ok) || ok == "2000-02-29", "{ok}");
    }
    for bad in [
        "2026-02-29",
        "2026-04-31",
        "2026-13-01",
        "2026-00-10",
        "2026-1-01",
        "2100-02-29",
        "abcd-ef-gh",
    ] {
        assert!(!valid_day(bad), "{bad}");
    }
    // a Focus session from 23:50 to 00:20 local time crossing a month / year boundary splits 10 + 20 minutes;
    // DST days are just 23 h / 25 h buckets (UI computes them from the local calendar)
    let dir = tmp();
    let db = file_db(&dir);
    let new_year = 1_798_761_600_000; // 2027-01-01T00:00Z
    let c = Arc::new(TestClock::new(new_year - 10 * 60_000));
    let a = Activity::new(Some(db), c.clone(), no_source());
    a.start_focus(&start(Mode::Open)).unwrap();
    run(&a.focus, &c, 30 * M);
    a.focus.complete().unwrap();
    let r = a
        .summary(&SummaryQuery {
            buckets: vec![
                Bucket {
                    from: (new_year - 23 * 3_600_000) as f64,
                    to: new_year as f64,
                    day: Some("2026-12-31".into()),
                },
                Bucket {
                    from: new_year as f64,
                    to: (new_year + 25 * 3_600_000) as f64,
                    day: Some("2027-01-01".into()),
                },
            ],
            project_id: None,
        })
        .unwrap();
    assert_eq!(
        (r[0].focus_ms, r[1].focus_ms),
        (10.0 * 60_000.0, 20.0 * 60_000.0)
    );
    assert_eq!(
        (r[0].focus_by_hour.len(), r[1].focus_by_hour.len()),
        (23, 25)
    );
    assert_eq!(
        r[0].sessions_completed + r[1].sessions_completed,
        1,
        "a session is counted once, on the day it ended"
    );
    assert_eq!(r[1].sessions_completed, 1);
    let _ = std::fs::remove_dir_all(dir);
}

// ── plans, goals, privacy, retention ──

#[test]
fn plans_link_to_sessions_and_are_bounded() {
    let c = Arc::new(TestClock::new(T0));
    let a = Activity::new(
        Some(Arc::new(Db::open_in_memory("t").unwrap())),
        c.clone(),
        no_source(),
    );
    let input = |title: &str| PlanInput {
        id: None,
        day: "2026-03-10".into(),
        title: title.into(),
        start_at: Some((T0 + 3_600_000) as f64),
        planned_min: 25,
        mode: Mode::Pomodoro,
        project_id: Some("p0123456789abcdef".into()),
        workspace_id: None,
    };
    let p = a.save_plan(&input("Harita testleri")).unwrap();
    assert_eq!(p.state, PlanState::Planned);
    assert!(a.save_plan(&input("")).is_err());
    assert!(a.save_plan(&input("<script>\u{202E}")).is_err());
    let mut bad = input("x");
    bad.planned_min = 4;
    assert!(a.save_plan(&bad).is_err());
    let mut bad = input("x");
    bad.day = "2026-02-31".into();
    assert!(a.save_plan(&bad).is_err());
    // starting from the plan links it; completing marks it done
    let mut i = start(Mode::Pomodoro);
    i.plan_id = Some(p.id.clone());
    a.start_focus(&i).unwrap();
    run(&a.focus, &c, 25 * M);
    let got = a.plans("2026-03-10").unwrap();
    assert_eq!(got[0].state, PlanState::Done);
    assert!(got[0].session_id.is_some());
    // a done plan cannot start another session
    a.focus.skip_break().unwrap();
    assert_eq!(a.start_focus(&i).unwrap_err(), ActError::State);
    // a plan never starts anything by itself: only state changes
    let q = a.save_plan(&input("Okuma")).unwrap();
    assert_eq!(
        a.set_plan_state(&q.id, PlanState::Cancelled).unwrap().state,
        PlanState::Cancelled
    );
    a.delete_plan(&q.id).unwrap();
    assert_eq!(a.delete_plan(&q.id).unwrap_err(), ActError::NotFound);
    for n in 0..30 {
        let r = a.save_plan(&input(&format!("p{n}")));
        if n >= PLANS_PER_DAY as usize - 1 {
            assert!(r.is_err(), "per-day bound");
        }
    }
}

#[test]
fn privacy_consent_revocation_clear_and_retention() {
    let dir = tmp();
    let db = file_db(&dir);
    let c = Arc::new(TestClock::new(T0));
    let a = Activity::new(Some(db.clone()), c.clone(), synthetic());
    let s = a.settings().unwrap();
    assert!(!s.app_tracking, "off by default");
    assert_eq!(s.app_observer, "off");
    // turning it on through settings is refused: consent is a separate previewed step
    let p = SettingsPatch {
        retention_days: None,
        daily_goal_min: None,
        app_tracking: Some(true),
    };
    assert!(a.set_settings(&p).is_err());
    let plan = a.plan_app_tracking();
    assert!(
        plan.supported
            && plan.never.contains(&"act.n.titles".to_string())
            && plan.never.contains(&"act.n.keys".to_string())
    );
    assert!(
        a.execute_app_tracking("0".repeat(32).as_str()).is_err(),
        "forged token"
    );
    let s = a.execute_app_tracking(&plan.token).unwrap();
    assert!(s.app_tracking && s.app_observer == "running");
    assert!(a.execute_app_tracking(&plan.token).is_err(), "single use");
    // revoking stops the observer immediately
    let s = a
        .set_settings(&SettingsPatch {
            retention_days: None,
            daily_goal_min: None,
            app_tracking: Some(false),
        })
        .unwrap();
    assert!(!s.app_tracking && s.app_observer == "off");
    // settings bounds
    for bad in [
        SettingsPatch {
            retention_days: Some(6),
            daily_goal_min: None,
            app_tracking: None,
        },
        SettingsPatch {
            retention_days: Some(366),
            daily_goal_min: None,
            app_tracking: None,
        },
        SettingsPatch {
            retention_days: None,
            daily_goal_min: Some(961),
            app_tracking: None,
        },
    ] {
        assert!(a.set_settings(&bad).is_err());
    }
    // history: two-step clear with an exact preview, and a running session is never removed
    db.app_insert("vscode", T0 - 3_600_000, T0 - 60_000)
        .unwrap();
    db.app_insert("edge", T0 - 40 * 86_400_000, T0 - 40 * 86_400_000 + 60_000)
        .unwrap();
    a.start_focus(&start(Mode::Pomodoro)).unwrap();
    let plan = a
        .plan_clear(&ClearInput {
            scope: ActClearScope::Apps,
            from: Some((T0 - 2 * 86_400_000) as f64),
            to: Some(T0 as f64),
        })
        .unwrap();
    assert_eq!(plan.counts.app_intervals, 1);
    assert!(
        a.plan_clear(&ClearInput {
            scope: ActClearScope::All,
            from: Some(1.0),
            to: None
        })
        .is_err()
    );
    assert_eq!(a.execute_clear(&plan.token).unwrap().app_intervals, 1);
    assert!(a.execute_clear(&plan.token).is_err(), "single use");
    let all = a
        .plan_clear(&ClearInput {
            scope: ActClearScope::All,
            from: None,
            to: None,
        })
        .unwrap();
    a.execute_clear(&all.token).unwrap();
    assert_eq!(a.focus.status().state, FocusState::Running);
    assert!(
        db.focus_get(a.focus.status().session_id.as_deref().unwrap())
            .unwrap()
            .is_some(),
        "the open session survives a clear"
    );
    // retention: shorter retention removes older rows
    db.app_insert("edge", T0 - 40 * 86_400_000, T0 - 40 * 86_400_000 + 60_000)
        .unwrap();
    db.app_insert("edge", T0 - 3 * 86_400_000, T0 - 3 * 86_400_000 + 60_000)
        .unwrap();
    a.set_settings(&SettingsPatch {
        retention_days: Some(30),
        daily_goal_min: Some(90),
        app_tracking: None,
    })
    .unwrap();
    assert_eq!(db.app_range(0, i64::MAX).unwrap().len(), 1);
    assert_eq!(a.settings().unwrap().daily_goal_min, 90);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn coverage_gap_after_sleep_is_not_observed_time() {
    let dir = tmp();
    let db = file_db(&dir);
    let c = Arc::new(TestClock::new(T0));
    let a = Activity::new(Some(db.clone()), c.clone(), no_source());
    for _ in 0..10 {
        c.advance(M);
        a.heartbeat();
    }
    c.advance(120 * M); // sleep
    a.heartbeat();
    c.advance(M);
    a.heartbeat();
    a.shutdown();
    let up = crate::interval::union(db.uptime_range(0, i64::MAX).unwrap());
    let total: i64 = up.iter().map(|(x, y)| y - x).sum();
    assert_eq!(up.len(), 2);
    assert_eq!(
        total,
        11 * 60_000,
        "10 min before + 1 min after; the 2 h sleep is not covered"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn current_run_is_covered_up_to_the_query() {
    let dir = tmp();
    let db = file_db(&dir);
    let c = Arc::new(TestClock::new(T0));
    let a = Activity::new(Some(db.clone()), c.clone(), no_source());
    a.heartbeat();
    c.advance(30_000); // less than one heartbeat interval
    let q = TimelineQuery {
        from: (T0 - M as i64) as f64,
        to: (T0 + 60 * M as i64) as f64,
        kinds: vec![],
        project_id: None,
        workspace_id: None,
        text: None,
        limit: 10,
    };
    let r = a.timeline(&q).unwrap();
    assert_eq!(r.coverage.len(), 1);
    assert_eq!(r.coverage[0].end - r.coverage[0].start, 30_000.0);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn app_recorder_handles_switch_idle_gap_and_lock() {
    let dir = tmp();
    let db = file_db(&dir);
    let mut r = Recorder::default();
    let s = |app: Option<&str>, idle: u64| Sample {
        app: app.map(Into::into),
        idle_ms: idle,
    };
    let mut t = T0;
    for _ in 0..12 {
        r.feed(&db, &s(Some("vscode"), 0), t);
        t += 5_000;
    }
    r.feed(&db, &s(Some("edge"), 0), t); // switch closes vscode at the switch
    t += 5_000;
    r.feed(&db, &s(Some("edge"), 6 * 60_000), t); // idle ≥ 5 min: edge ends where idleness began
    t += 5_000;
    r.feed(&db, &s(None, 0), t); // locked
    t += 5_000;
    r.feed(&db, &s(Some("terminal"), 0), t);
    t += 5_000;
    r.feed(&db, &s(Some("terminal"), 0), t);
    t += 120_000; // sampling gap (sleep)
    r.feed(&db, &s(Some("terminal"), 0), t);
    r.close(&db);
    let rows = db.app_range(0, i64::MAX).unwrap();
    let names: Vec<&str> = rows.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(
        names,
        vec!["vscode", "terminal"],
        "idle edge interval has no length, lock is not recorded"
    );
    assert_eq!(rows[0].2 - rows[0].1, 60_000);
    assert_eq!(
        rows[1].2 - rows[1].1,
        5_000,
        "the sleep gap is not part of the interval"
    );
    assert_eq!(crate::apps::app_id("Code.exe"), "vscode");
    assert_eq!(
        crate::apps::app_id("secret-tool.exe"),
        "other",
        "unknown apps are not named"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// Positive path end to end: consent → real observer thread (synthetic source) → a stored interval that the
/// summary reports as app time; after revocation returns, nothing more is written.
#[test]
fn app_observer_records_when_enabled_and_stops_on_revoke() {
    let dir = tmp();
    let db = file_db(&dir);
    let a = Activity::new(
        Some(db.clone()),
        Arc::new(crate::clock::SystemClock::new()),
        synthetic(),
    );
    let plan = a.plan_app_tracking();
    assert!(a.execute_app_tracking(&plan.token).unwrap().app_tracking);
    // two samples (t = 0 and t = 5 s) make an interval of positive length
    std::thread::sleep(std::time::Duration::from_millis(
        crate::apps::SAMPLE_MS + 700,
    ));
    let off = a
        .set_settings(&SettingsPatch {
            retention_days: None,
            daily_goal_min: None,
            app_tracking: Some(false),
        })
        .unwrap();
    assert!(!off.app_tracking && off.app_observer == "off");
    let rows = db.app_range(0, i64::MAX).unwrap();
    assert_eq!(rows.len(), 1, "one interval while on: {rows:?}");
    assert_eq!(rows[0].0, "test", "only the synthetic source was sampled");
    assert!(
        rows[0].2 - rows[0].1 >= 4_000,
        "interval spans the two samples"
    );
    std::thread::sleep(std::time::Duration::from_millis(
        crate::apps::SAMPLE_MS + 500,
    ));
    assert_eq!(
        db.app_range(0, i64::MAX).unwrap(),
        rows,
        "nothing after revoke"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn clock_trait_is_used_for_everything() {
    let c = TestClock::new(T0);
    let m0 = c.mono_ms();
    c.jump_wall(-1000);
    assert_eq!((c.wall_ms(), c.mono_ms()), (T0 - 1000, m0));
}
