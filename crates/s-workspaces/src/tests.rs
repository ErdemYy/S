//! Engine tests: in-memory database, throw-away temp files. No user window is moved and no user app is started
//! (the only program launched is a windowless copy of `where.exe` in a temp folder, which exits at once).
use crate::engine::{Engine, EngineError, outcome};
use crate::model::*;
use s_persistence::Db;
use s_security::apps::KnownApp;
use s_security::confirm::ConfirmError;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn engine() -> (Arc<Engine>, Arc<Db>) {
    let db = Arc::new(Db::open_in_memory("t").unwrap());
    let projects = Arc::new(s_projects::engine::Engine::new(Some(db.clone())));
    let e = Engine::new(
        Some(db.clone()),
        projects,
        s_security::audit::Audit::new(Some(db.clone())),
    );
    (Arc::new(e), db)
}

fn input(name: &str, apps: Vec<WsApp>) -> WorkspaceInput {
    WorkspaceInput {
        name: name.into(),
        description: String::new(),
        category: Room::Study,
        project_id: None,
        spec: WorkspaceSpec {
            apps,
            ..Default::default()
        },
    }
}

fn app(a: AppRef) -> WsApp {
    WsApp {
        app: a,
        with_project: false,
        launch: true,
        slot: None,
    }
}

/// A windowless program registered as a user-selected app (copied out of System32 so it passes vetting).
fn windowless_app(e: &Engine, tag: &str) -> (AppRef, PathBuf) {
    let d = std::env::temp_dir().join(format!("s-ws-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let exe = d.join("quiet-tool.exe");
    let sys = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    std::fs::copy(PathBuf::from(sys).join(r"System32\where.exe"), &exe).unwrap();
    let (token, name, _) = e.plan_add_app(&exe).unwrap();
    assert_eq!(name, "quiet-tool");
    (e.execute_add_app(&token).unwrap(), d)
}

fn collect() -> (crate::engine::Notify, Arc<Mutex<Vec<ActivationStatus>>>) {
    let seen = Arc::new(Mutex::new(vec![]));
    let s2 = seen.clone();
    (
        Arc::new(move |s: &ActivationStatus| s2.lock().unwrap().push(s.clone())),
        seen,
    )
}

fn wait_done(e: &Engine) -> ActivationStatus {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(15) {
        if let Some(s) = e.status().filter(|s| s.finished_at.is_some()) {
            return s;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("activation did not finish");
}

#[test]
fn crud_revision_duplicate_flags_and_record_only_delete() {
    let (e, db) = engine();
    let id = e.save(None, input("Ders", vec![]), None).unwrap();
    assert!(valid_workspace_id(&id));
    let w = e.get(&id).unwrap();
    assert_eq!(
        (w.name.as_str(), w.revision, w.state),
        ("Ders", 1, WsState::Idle)
    );
    e.save(Some(&id), input("Ders 2", vec![]), Some(1)).unwrap();
    assert_eq!(
        e.save(Some(&id), input("stale edit", vec![]), Some(1)),
        Err(EngineError::Invalid("errors.workspaces.conflict")),
        "older revision refused"
    );
    e.set_flags(
        &id,
        WorkspaceFlags {
            favorite: Some(true),
            archived: None,
        },
    )
    .unwrap();
    let copy = e.duplicate(&id, "Ders kopya").unwrap();
    let c = e.get(&copy).unwrap();
    assert!(
        c.name == "Ders kopya" && !c.favorite,
        "copy is a separate, unflagged record"
    );
    assert!(e.get(&id).unwrap().favorite);
    let (custom, dir) = windowless_app(&e, "crud");
    e.delete(&id).unwrap();
    assert_eq!(e.get(&id).unwrap_err(), EngineError::NotFound);
    assert_eq!(
        db.custom_apps_list().unwrap().len(),
        1,
        "registered apps are not deleted with a workspace"
    );
    assert!(dir.join("quiet-tool.exe").is_file(), "no file touched");
    assert_eq!(e.delete(&id), Err(EngineError::NotFound));
    // unknown custom app / project ids are refused
    assert_eq!(
        e.save(
            None,
            input("x", vec![app(AppRef::Custom("c0000000000000000".into()))]),
            None
        ),
        Err(EngineError::Invalid("errors.workspaces.app"))
    );
    let mut i = input("x", vec![]);
    i.project_id = Some("p0000000000000000".into());
    assert_eq!(
        e.save(None, i, None),
        Err(EngineError::Invalid("errors.workspaces.project"))
    );
    // an app in use cannot be unregistered
    let used = e
        .save(None, input("u", vec![app(custom.clone())]), None)
        .unwrap();
    let AppRef::Custom(cid) = &custom else {
        unreachable!()
    };
    assert_eq!(
        e.remove_app(cid),
        Err(EngineError::Invalid("errors.workspaces.appInUse"))
    );
    e.delete(&used).unwrap();
    e.remove_app(cid).unwrap();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn damaged_record_is_listed_but_never_activated() {
    let (e, db) = engine();
    let id = e.save(None, input("ok", vec![]), None).unwrap();
    let mut row = db.workspace_get(&id).unwrap().unwrap();
    row.spec = r#"{"v":1,"apps":[{"app":{"kind":"known","id":"cmd"}}]}"#.into();
    db.workspace_update(&row).unwrap();
    let w = e.list().unwrap().into_iter().find(|w| w.id == id).unwrap();
    assert!(w.spec.is_none(), "shown as damaged");
    assert_eq!(e.plan_activation(&id).unwrap_err(), EngineError::Corrupt);
    e.delete(&id).unwrap();
}

#[test]
fn templates_only_add_installed_apps_and_never_ai_clis() {
    let (e, _) = engine();
    let reg = e.registry();
    for t in e.templates() {
        let id = e.create_from_template(t.room, "T", None).unwrap();
        let w = e.get(&id).unwrap();
        for a in &w.spec.unwrap().apps {
            let AppRef::Known(k) = &a.app else {
                panic!("templates use known apps")
            };
            assert!(
                reg.get(&a.app).unwrap().status == AppStatus::Available,
                "{k:?} not installed but added"
            );
            assert!(!k.ai(), "AI CLIs are never pre-selected");
            assert!(!a.with_project);
        }
        for ta in &t.apps {
            assert_eq!(
                ta.installed,
                reg.get(&AppRef::Known(ta.app)).unwrap().status == AppStatus::Available
            );
        }
    }
}

#[test]
fn confirmation_is_single_use_bound_to_revision_and_scope() {
    let (e, _) = engine();
    let (quiet, dir) = windowless_app(&e, "confirm");
    let id = e
        .save(None, input("w", vec![app(quiet.clone())]), None)
        .unwrap();
    let (n, _) = collect();
    // forged / malformed tokens
    let fake = Confirmation {
        token: "0123456789abcdef0123456789abcdef".into(),
        choices: vec![],
        approved_ai: vec![],
    };
    assert_eq!(
        e.execute(fake, n.clone()).unwrap_err(),
        EngineError::Confirm(ConfirmError::Unknown)
    );
    // plan, then edit the workspace → the old confirmation is void
    let p = e.plan_activation(&id).unwrap();
    assert_eq!(e.get(&id).unwrap().state, WsState::AwaitingConfirmation);
    assert_eq!(p.steps.len(), 1);
    assert_eq!(p.steps[0].action, StepAction::Launch);
    e.save(Some(&id), input("w2", vec![app(quiet.clone())]), None)
        .unwrap();
    let c = Confirmation {
        token: p.token.clone(),
        choices: vec![],
        approved_ai: vec![],
    };
    assert_eq!(
        e.execute(c.clone(), n.clone()).unwrap_err(),
        EngineError::Stale("errors.workspaces.stale.record")
    );
    assert_eq!(
        e.execute(c, n.clone()).unwrap_err(),
        EngineError::Confirm(ConfirmError::Unknown),
        "single use"
    );
    // choices / AI approvals outside the plan are refused
    let p = e.plan_activation(&id).unwrap();
    let bad = Confirmation {
        token: p.token.clone(),
        choices: vec![Choice {
            idx: 0,
            window: Some("h0000000000000001".into()),
        }],
        approved_ai: vec![],
    };
    assert_eq!(
        e.execute(bad, n.clone()).unwrap_err(),
        EngineError::Invalid("errors.workspaces.choice")
    );
    let p = e.plan_activation(&id).unwrap();
    let bad = Confirmation {
        token: p.token,
        choices: vec![],
        approved_ai: vec![0],
    };
    assert_eq!(
        e.execute(bad, n).unwrap_err(),
        EngineError::Invalid("errors.workspaces.ai"),
        "step 0 is not an AI CLI"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn launch_timeout_partial_failure_and_history() {
    let (mut e, _) = engine();
    Arc::get_mut(&mut e).unwrap().launch_timeout = Duration::from_millis(600);
    let (quiet, dir) = windowless_app(&e, "timeout");
    let (gone, dir2) = windowless_app(&e, "gone");
    std::fs::remove_dir_all(&dir2).unwrap(); // registered, then deleted from disk
    let slot = |key: &str| {
        Some(Slot {
            monitor: MonitorRef {
                key: key.into(),
                index: 0,
                primary: true,
            },
            rect: s_window::geom::NRect::FULL,
            maximized: false,
        })
    };
    let mut a = app(quiet.clone());
    a.slot = slot("\\\\.\\DISPLAY-NONE"); // unknown monitor → explicit fallback, never silent
    let id = e.save(None, input("w", vec![a, app(gone)]), None).unwrap();
    let p = e.plan_activation(&id).unwrap();
    assert_eq!(p.steps[1].action, StepAction::Skip);
    assert_eq!(
        p.steps[1].note.as_deref(),
        Some("ws.r.notInstalled"),
        "missing app shown as not installed"
    );
    if let Some(sl) = &p.steps[0].slot {
        assert_ne!(sl.matched, s_window::geom::MonitorMatch::Exact);
        assert!(p.warnings.iter().any(|w| w == "ws.w.monitorFallback"));
    }
    let (n, seen) = collect();
    e.execute(
        Confirmation {
            token: p.token,
            choices: vec![],
            approved_ai: vec![],
        },
        n,
    )
    .unwrap();
    let st = wait_done(&e);
    assert_eq!(st.steps[0].status, StepStatus::Failed);
    assert_eq!(
        st.steps[0].reason.as_deref(),
        Some("ws.r.timeout"),
        "launched but no window: reported, not hidden"
    );
    assert_eq!(st.steps[1].status, StepStatus::Skipped);
    assert_eq!(st.state, WsState::Failed);
    let states: Vec<StepStatus> = seen
        .lock()
        .unwrap()
        .iter()
        .map(|s| s.steps[0].status)
        .collect();
    assert!(
        states.contains(&StepStatus::Launching) && states.contains(&StepStatus::Waiting),
        "progress is observable: {states:?}"
    );
    let h = e.history(Some(&id), 10).unwrap();
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].state, WsState::Failed);
    assert_eq!(e.get(&id).unwrap().state, WsState::Failed);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn cancel_stops_waiting_and_marks_remaining_steps() {
    let (mut e, _) = engine();
    Arc::get_mut(&mut e).unwrap().launch_timeout = Duration::from_secs(30);
    let (quiet, dir) = windowless_app(&e, "cancel");
    let mut a = app(quiet);
    a.slot = Some(Slot {
        monitor: MonitorRef {
            key: "x".into(),
            index: 0,
            primary: true,
        },
        rect: s_window::geom::NRect::FULL,
        maximized: false,
    });
    let (quiet2, dir2) = windowless_app(&e, "cancel2");
    let id = e
        .save(None, input("w", vec![a, app(quiet2)]), None)
        .unwrap();
    let p = e.plan_activation(&id).unwrap();
    let (n, _) = collect();
    let t = Instant::now();
    e.execute(
        Confirmation {
            token: p.token.clone(),
            choices: vec![],
            approved_ai: vec![],
        },
        n.clone(),
    )
    .unwrap();
    assert_eq!(
        e.execute(
            Confirmation {
                token: p.token,
                choices: vec![],
                approved_ai: vec![]
            },
            n
        )
        .unwrap_err(),
        EngineError::Busy
    );
    std::thread::sleep(Duration::from_millis(400));
    assert!(e.cancel());
    let st = wait_done(&e);
    assert!(
        t.elapsed() < Duration::from_secs(5),
        "cancel does not wait for the 30 s timeout"
    );
    assert_eq!(st.state, WsState::Cancelled);
    assert_eq!(st.steps[0].status, StepStatus::Cancelled);
    assert!(
        matches!(
            st.steps[1].status,
            StepStatus::Cancelled | StepStatus::Pending | StepStatus::Skipped
        ),
        "second app never started after cancel: {:?}",
        st.steps[1].status
    );
    assert!(!e.cancel(), "nothing running");
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(dir2);
}

#[test]
fn snapshot_rejects_forged_tokens_and_restore_of_damaged_data() {
    let (e, db) = engine();
    let id = e.save(None, input("w", vec![]), None).unwrap();
    let pick = SnapPick {
        window: "h0123456789abcdef".into(),
        app: AppRef::Known(KnownApp::Explorer),
    };
    assert_eq!(
        e.snapshot_save(&id, "s", vec![pick]),
        Err(EngineError::Invalid("errors.workspaces.window")),
        "unknown token: no raw handles"
    );
    assert_eq!(
        e.snapshot_save(&id, "s", vec![]),
        Err(EngineError::Invalid("errors.workspaces.snapshotSize"))
    );
    let sid = db.snapshot_insert(&id, "bad", r#"[{"app":{"kind":"known","id":"explorer"},"monitor":{"key":"k","index":0,"primary":true},"rect":{"x":0.9,"y":0,"w":0.5,"h":1},"frame":{"x":0,"y":0,"w":1,"h":1},"work":{"x":0,"y":0,"w":1,"h":1},"maximized":false}]"#).unwrap();
    assert_eq!(
        e.plan_restore(sid, false).unwrap_err(),
        EngineError::Corrupt,
        "overflowing saved rect refused"
    );
    assert!(e.snapshots(&id).unwrap()[0].items.is_none());
}

#[test]
fn outcome_rules() {
    let s = |status, reason: Option<&str>| StepResult {
        idx: 0,
        label: String::new(),
        status,
        reason: reason.map(Into::into),
        target: None,
        actual: None,
    };
    assert_eq!(
        outcome(&[
            s(StepStatus::Done, None),
            s(StepStatus::Adjusted, Some("ws.r.minSize"))
        ]),
        WsState::Active
    );
    assert_eq!(
        outcome(&[
            s(StepStatus::Done, None),
            s(StepStatus::Skipped, Some("ws.r.noChoice"))
        ]),
        WsState::Active,
        "user choice is not a failure"
    );
    assert_eq!(
        outcome(&[
            s(StepStatus::Done, None),
            s(StepStatus::Failed, Some("ws.r.permission"))
        ]),
        WsState::PartiallyActive
    );
    assert_eq!(
        outcome(&[s(StepStatus::Skipped, Some("ws.r.notInstalled"))]),
        WsState::Failed
    );
}

/// Phase 19: `current_project_id` (one row, read on every Island turn) agrees with the full list's `current` flag.
#[test]
fn current_project_id_matches_the_listed_current_workspace() {
    let (e, db) = engine();
    let from_list = |e: &Engine| {
        e.list()
            .unwrap()
            .into_iter()
            .find(|w| w.current && !w.archived)
            .and_then(|w| w.project.map(|p| p.id))
    };
    assert_eq!(e.current_project_id(), None, "nothing activated yet");
    let id = e.save(None, input("Ders", vec![]), None).unwrap();
    db.meta_set("workspaces.current", &id).unwrap();
    assert_eq!(
        e.current_project_id(),
        from_list(&e),
        "current workspace without a project"
    );
    db.meta_set("workspaces.current", "ws-gone").unwrap();
    assert_eq!(
        e.current_project_id(),
        None,
        "a deleted workspace is not current"
    );
    db.meta_set("workspaces.current", "").unwrap();
    assert_eq!(e.current_project_id(), from_list(&e));
}
