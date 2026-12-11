use crate::compare::compare;
use crate::contracts::SessionEvent;
use crate::engine::*;
use crate::model::*;
use s_persistence::Db;
use s_security::audit::Audit;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Default)]
struct Fake {
    ran: Mutex<Vec<String>>,
    dropped: AtomicU32,
    events: Mutex<Vec<SessionEvent>>,
    memory: AtomicU32,
    slow: AtomicBool,
    gone: Mutex<Vec<String>>,
}
impl Host for Fake {
    fn preview(&self, d: &Doc, exclude: &[String]) -> Preview {
        let mut steps = vec![];
        for (i, a) in d.apps.iter().enumerate() {
            let mut s = PlanStep::new(
                format!("app:{}", a.key),
                Category::Apps,
                &a.label,
                Action::Launch,
            );
            s.idx = i as u32;
            if a.label == "pick" {
                s.action = Action::Choose;
                s.candidates = vec![Candidate {
                    token: "w1".into(),
                    label: "1".into(),
                }];
            }
            s.ai = a.label == "ai";
            steps.push(s);
        }
        let apps = d
            .apps
            .iter()
            .any(|a| !exclude.contains(&format!("app:{}", a.key)))
            .then(|| "apps-token".to_owned());
        if d.browser.is_some() {
            steps.push(PlanStep::new(
                "browser".into(),
                Category::Browser,
                "tabs",
                Action::Open,
            ));
        }
        for (i, t) in d.terminals.iter().enumerate() {
            steps.push(PlanStep::new(
                format!("term:{i}"),
                Category::Terminals,
                &t.name,
                Action::Open,
            ));
        }
        for s in &d.services {
            // a host that wrongly says "ready": the engine must still ask
            steps.push(PlanStep::new(
                format!("svc:{}", s.id),
                Category::Services,
                &s.label,
                Action::Start,
            ));
        }
        for a in &d.ai {
            steps.push(PlanStep::new(
                format!("ai:{}", a.id),
                Category::Ai,
                &a.label,
                Action::Present,
            ));
        }
        for k in &d.knowledge {
            let s = PlanStep::new(
                format!("know:{}", k.id),
                Category::Knowledge,
                &k.label,
                Action::Present,
            );
            steps.push(if self.gone.lock().unwrap().contains(&k.label) {
                s.unavailable("ses.r.gone")
            } else {
                s
            });
        }
        Preview {
            steps,
            apps,
            warnings: vec![],
        }
    }
    fn drop_apps(&self, _t: &str) {
        self.dropped.fetch_add(1, Ordering::SeqCst);
    }
    fn run_apps(
        &self,
        _t: &str,
        steps: &[PlanStep],
        _c: &[Choice],
        _ai: &[String],
        _cancel: &AtomicBool,
        report: &dyn Fn(&str, Outcome),
    ) -> Result<(), &'static str> {
        for s in steps {
            self.ran.lock().unwrap().push(s.key.clone());
            report(&s.key, Outcome::done());
        }
        Ok(())
    }
    fn run_step(&self, _d: &Doc, s: &PlanStep, cancel: &AtomicBool) -> Outcome {
        self.ran.lock().unwrap().push(s.key.clone());
        while self.slow.load(Ordering::SeqCst) && !cancel.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(5));
        }
        Outcome::done()
    }
    fn ask(&self, _d: &Doc, key: &str) -> Result<Ask, &'static str> {
        Ok(Ask {
            details: vec![Detail::new("program", key)],
            warnings: vec![],
            token: Some("inner".into()),
        })
    }
    fn approve(&self, _d: &Doc, key: &str, t: Option<&str>) -> Outcome {
        assert_eq!(t, Some("inner"));
        self.ran.lock().unwrap().push(format!("started {key}"));
        Outcome::done()
    }
    fn memory_load(&self) -> Option<u32> {
        Some(self.memory.load(Ordering::SeqCst))
    }
    fn changed(&self) {}
    fn event(&self, e: SessionEvent) {
        self.events.lock().unwrap().push(e);
    }
}

struct Rig {
    db: Arc<Db>,
    host: Arc<Fake>,
    s: Arc<Sessions>,
}
fn rig() -> Rig {
    let db = Arc::new(Db::open_in_memory("test").unwrap());
    let host = Arc::new(Fake::default());
    let s = Arc::new(Sessions::new(
        Some(db.clone()),
        host.clone(),
        Audit::new(None),
    ));
    Rig { db, host, s }
}
fn app(key: &str, label: &str) -> App {
    App {
        key: key.into(),
        label: label.into(),
        with_project: false,
        launch: true,
        slot: None,
    }
}
fn tab(url: &str) -> Tab {
    Tab {
        url: url.into(),
        pinned: false,
        group: None,
    }
}
fn full() -> Doc {
    let mut d = Doc::new("S work", Kind::Project);
    d.apps = vec![app("k:vscode", "VS Code")];
    d.browser = Some(Browser {
        tabs: vec![tab("https://a.example/")],
        active: Some(0),
        ..Default::default()
    });
    d.terminals = vec![Terminal {
        name: "PowerShell".into(),
        shell: "powerShell".into(),
        project_id: None,
        distro: None,
        venv: None,
    }];
    d.services = vec![Ref {
        id: "rp0123456789abcdef".into(),
        label: "dev".into(),
    }];
    d.ai = vec![AiRef {
        id: "t1".into(),
        label: "task".into(),
        provider: "claude".into(),
        last_state: "completed".into(),
        wants_continue: true,
    }];
    d
}
fn now(id: &str) -> Point {
    Point {
        id: id.into(),
        revision: None,
    }
}
fn yes(p: &Plan) -> Approval {
    Approval {
        token: p.token.clone(),
        digest: p.digest.clone(),
        choices: vec![],
        ai: vec![],
    }
}
fn wait(s: &Sessions) -> Run {
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        let r = s.status_run().unwrap();
        if r.state != RunState::Running && !s.active() || Instant::now() > end {
            return r;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn state(r: &Run, key: &str) -> StepState {
    r.steps.iter().find(|s| s.key == key).unwrap().state
}

#[test]
fn documents_are_strict() {
    assert!(check(&full()).is_ok());
    type Edit = fn(&mut Doc);
    let bad: [(&str, Edit); 14] = [
        ("name", |d| d.name = " ".into()),
        ("name", |d| d.name = "a\u{0}".into()),
        ("v", |d| d.v = 2),
        ("tags", |d| d.tags = vec!["a".into(); 2]),
        ("apps", |d| {
            d.apps[0].key = r"C:\Windows\System32\cmd.exe".into()
        }),
        ("apps", |d| d.apps.push(app("k:vscode", "twice"))),
        ("apps", |d| d.apps[0].with_project = true),
        ("browser", |d| {
            d.browser.as_mut().unwrap().tabs[0].url = "file:///C:/x".into()
        }),
        ("browser", |d| {
            d.browser.as_mut().unwrap().tabs[0].url = "https://user:pw@a.example/".into()
        }),
        ("browser", |d| {
            d.browser.as_mut().unwrap().tabs = vec![tab("https://a.example/"); 41]
        }),
        ("browser", |d| d.browser.as_mut().unwrap().active = Some(9)),
        ("terminals", |d| d.terminals[0].shell = "cmd /c calc".into()),
        ("services", |d| {
            d.services[0].id = "npm run dev; calc".into()
        }),
        ("autoUpdate", |d| d.auto_update = vec![Category::Browser]),
    ];
    for (field, f) in bad {
        let mut d = full();
        f(&mut d);
        assert_eq!(check(&d), Err(field));
    }
    // nothing else fits in: no command, path, cookie or transcript field exists
    let mut v = serde_json::to_value(full()).unwrap();
    v["terminals"][0]["command"] = "calc.exe".into();
    assert!(serde_json::from_value::<Doc>(v).is_err());
    let mut v = serde_json::to_value(full()).unwrap();
    v["browser"]["cookies"] = serde_json::json!([]);
    assert!(serde_json::from_value::<Doc>(v).is_err());
}

#[test]
fn addresses_lose_query_and_fragment() {
    assert_eq!(
        strip_query("https://a.example/p?token=secret#x"),
        "https://a.example/p"
    );
    assert!(valid_url("https://a.example/p?q=1"));
    for bad in [
        "javascript:alert(1)",
        "https://u@a.example/",
        "ftp://a.example/",
        "https://a.example/ x",
        "ms-settings:",
    ] {
        assert!(!valid_url(bad), "{bad}");
    }
}

#[test]
fn records_revisions_and_conflicts() {
    let r = rig();
    let id = r.s.save(None, full(), None, false).unwrap();
    assert_eq!(r.s.snapshot(&id, "first").unwrap(), 1);
    let mut d = full();
    d.notes.next_steps = "write tests".into();
    d.apps.push(app("k:figma", "Figma"));
    r.s.save(Some(&id), d, Some(1), false).unwrap();
    // a stale editor cannot overwrite
    assert_eq!(
        r.s.save(Some(&id), full(), Some(1), false),
        Err(SesError::Conflict)
    );
    assert_eq!(r.s.snapshot(&id, "").unwrap(), 2);
    let revs = r.s.revisions(&id).unwrap();
    assert_eq!(revs[0].number, 2);
    assert!(
        revs[0]
            .changes
            .iter()
            .any(|c| c.what == "apps" && c.change == Change::Added && c.label == "Figma")
    );
    assert!(revs[0].changes.iter().any(|c| c.what == "notes"));
    r.s.revert(&id, 1).unwrap();
    assert_eq!(r.s.doc(&now(&id)).unwrap(), full());
    // retention
    r.s.set_settings(Settings {
        keep_revisions: 2,
        ..Default::default()
    })
    .unwrap();
    for _ in 0..4 {
        r.s.snapshot(&id, "").unwrap();
    }
    assert_eq!(r.s.revisions(&id).unwrap().len(), 2);
    // a copy as a template carries no notes or AI tasks
    let t = r.s.duplicate(&id, "tpl", true).unwrap();
    let t = r.s.get(&t).unwrap();
    assert!(t.summary.template && t.doc.unwrap().ai.is_empty());
    let token = r.s.plan_delete(&id).unwrap();
    r.s.delete(&token).unwrap();
    assert_eq!(r.s.delete(&token), Err(SesError::Confirm));
    assert_eq!(r.s.get(&id), Err(SesError::NotFound));
    assert!(r.s.revisions(&id).is_err());
}

#[test]
fn a_damaged_record_is_shown_but_never_restored() {
    let r = rig();
    let id = r.s.save(None, full(), None, false).unwrap();
    let mut row = r.db.ses_get(&id).unwrap().unwrap();
    row.json = r#"{"v":1,"name":"x","exe":"calc.exe"}"#.into();
    r.db.ses_put(&row).unwrap();
    assert!(r.s.get(&id).unwrap().summary.damaged);
    assert_eq!(r.s.plan(&now(&id), &[], None), Err(SesError::Damaged));
}

#[test]
fn comparison_is_by_meaning() {
    let a = full();
    let mut b = full();
    b.apps[0].slot = Some(Slot {
        monitor: Monitor {
            key: "m".into(),
            index: 0,
            primary: true,
        },
        rect: Rect {
            x: 0.0,
            y: 0.0,
            w: 0.5,
            h: 1.0,
        },
        maximized: false,
    });
    b.browser.as_mut().unwrap().tabs = vec![tab("https://b.example/")];
    b.services.clear();
    b.project_id = Some("p1".into());
    let d = compare(&a, &b);
    let has = |w: &str, c: Change| d.iter().any(|x| x.what == w && x.change == c);
    assert!(has("layout", Change::Changed) && !has("apps", Change::Changed));
    assert!(has("browser", Change::Added) && has("browser", Change::Removed));
    assert!(has("services", Change::Removed) && has("project", Change::Changed));
    assert!(compare(&a, &a).is_empty());
}

#[test]
fn restore_runs_the_approved_plan_and_services_wait() {
    let r = rig();
    let id = r.s.save(None, full(), None, false).unwrap();
    let p = r.s.plan(&now(&id), &[], None).unwrap();
    assert!(r.host.ran.lock().unwrap().is_empty(), "a plan runs nothing");
    r.s.execute(&yes(&p)).unwrap();
    let run = wait(&r.s);
    assert_eq!(run.state, RunState::AwaitingApproval);
    assert_eq!(
        state(&run, "svc:rp0123456789abcdef"),
        StepState::AwaitingApproval
    );
    assert_eq!(state(&run, "ai:t1"), StepState::Completed);
    assert_eq!(
        *r.host.ran.lock().unwrap(),
        ["app:k:vscode", "browser", "term:0"],
        "apps first, then browser and terminals; no service, no AI task"
    );
    // single use
    assert_eq!(r.s.execute(&yes(&p)), Err(SesError::Busy));
    let a = r.s.step_plan(&run.id, "svc:rp0123456789abcdef").unwrap();
    let done = r.s.step_approve(&a.token).unwrap();
    assert_eq!(done.state, RunState::Completed);
    assert_eq!(r.s.step_approve(&a.token), Err(SesError::Confirm));
    assert!(r.s.step_plan(&run.id, "svc:rp0123456789abcdef").is_err());
    assert_eq!(
        r.host
            .ran
            .lock()
            .unwrap()
            .iter()
            .filter(|x| x.starts_with("started"))
            .count(),
        1
    );
    assert!(r.s.get(&id).unwrap().summary.last_restored.is_some());
    assert_eq!(r.s.execute(&yes(&p)), Err(SesError::Confirm));
}

#[test]
fn approvals_are_bound_to_what_was_shown() {
    let r = rig();
    let mut d = full();
    d.apps = vec![app("k:a", "pick"), app("k:b", "plain"), app("k:c", "ai")];
    let id = r.s.save(None, d.clone(), None, false).unwrap();
    // a newer preview voids the older one
    let p1 = r.s.plan(&now(&id), &[], None).unwrap();
    let p2 = r.s.plan(&now(&id), &["browser".into()], None).unwrap();
    assert_ne!(p1.digest, p2.digest);
    assert!(
        !p2.steps
            .iter()
            .find(|s| s.key == "browser")
            .unwrap()
            .selected
    );
    assert_eq!(r.s.execute(&yes(&p1)), Err(SesError::Confirm));
    // another digest
    assert_eq!(
        r.s.execute(&Approval {
            digest: p1.digest.clone(),
            ..yes(&p2)
        }),
        Err(SesError::Stale)
    );
    // an edited session
    let p = r.s.plan(&now(&id), &[], None).unwrap();
    r.s.save(Some(&id), d, None, false).unwrap();
    assert_eq!(r.s.execute(&yes(&p)), Err(SesError::Stale));
    // choices and AI ticks stay inside the plan
    for (c, ai) in [
        (
            vec![Choice {
                key: "app:k:a".into(),
                window: "other".into(),
            }],
            vec![],
        ),
        (
            vec![Choice {
                key: "app:k:b".into(),
                window: "w1".into(),
            }],
            vec![],
        ),
        (vec![], vec!["app:k:b".to_owned()]),
    ] {
        let p = r.s.plan(&now(&id), &[], None).unwrap();
        let a = Approval {
            choices: c,
            ai,
            ..yes(&p)
        };
        assert!(matches!(r.s.execute(&a), Err(SesError::Invalid(_))));
    }
    // left out = not run
    let p = r.s.plan(&now(&id), &["term:0".into()], None).unwrap();
    r.s.execute(&yes(&p)).unwrap();
    wait(&r.s);
    assert!(!r.host.ran.lock().unwrap().contains(&"term:0".to_owned()));
    // nothing selected
    r.s.cancel();
    let all: Vec<String> = p.steps.iter().map(|s| s.key.clone()).collect();
    let p = r.s.plan(&now(&id), &all, None).unwrap();
    assert_eq!(r.s.execute(&yes(&p)), Err(SesError::Invalid("empty")));
    assert!(r.host.dropped.load(Ordering::SeqCst) >= 4);
}

#[test]
fn cancel_and_partial() {
    let r = rig();
    r.host.slow.store(true, Ordering::SeqCst);
    let id = r.s.save(None, full(), None, false).unwrap();
    let p = r.s.plan(&now(&id), &[], None).unwrap();
    r.s.execute(&yes(&p)).unwrap();
    std::thread::sleep(Duration::from_millis(60));
    assert!(r.s.cancel());
    let run = wait(&r.s);
    assert_eq!(run.state, RunState::Cancelled);
    assert_eq!(state(&run, "app:k:vscode"), StepState::Completed);
    assert_eq!(state(&run, "term:0"), StepState::Cancelled);
    assert!(!r.s.cancel());
    r.host.slow.store(false, Ordering::SeqCst);
    // a missing resource: partial, never "completed"
    let mut d = full();
    d.services.clear();
    d.knowledge = vec![KnowRef {
        kind: KnowKind::Note,
        id: 1,
        label: "deleted".into(),
    }];
    r.host.gone.lock().unwrap().push("deleted".into());
    let id = r.s.save(None, d, None, false).unwrap();
    let p = r.s.plan(&now(&id), &[], None).unwrap();
    r.s.execute(&yes(&p)).unwrap();
    assert_eq!(wait(&r.s).state, RunState::Partial);
    let f = r.s.get(&id).unwrap().summary;
    assert_eq!(
        (f.last_result, f.last_restored),
        (Some(RunState::Partial), None)
    );
    assert_eq!(r.s.compare(&now(&id), &now(&id)).unwrap().missing.len(), 1);
}

#[test]
fn an_interrupted_restore_is_shown_and_nothing_repeats() {
    let r = rig();
    let id = r.s.save(None, full(), None, false).unwrap();
    // the terminal is left out by the user
    let p = r.s.plan(&now(&id), &["term:0".into()], None).unwrap();
    r.s.execute(&yes(&p)).unwrap();
    let run = wait(&r.s);
    assert_eq!(run.state, RunState::AwaitingApproval);
    // S ends and starts again
    let host = Arc::new(Fake::default());
    let again = Arc::new(Sessions::new(
        Some(r.db.clone()),
        host.clone(),
        Audit::new(None),
    ));
    let st = again.status();
    assert_eq!(st.interrupted.len(), 1);
    assert!(st.active.is_none());
    assert!(host.ran.lock().unwrap().is_empty());
    // the rest: everything that finished is left out
    let p = again.plan(&now(&id), &[], Some(&run.id)).unwrap();
    let sel: Vec<&str> = p
        .steps
        .iter()
        .filter(|s| s.selected)
        .map(|s| s.key.as_str())
        .collect();
    assert_eq!(sel, ["svc:rp0123456789abcdef"]);
    again.execute(&yes(&p)).unwrap();
    wait(&again);
    assert!(host.ran.lock().unwrap().is_empty());
    assert!(again.status().interrupted.is_empty());
    assert!(again.dismiss(&run.id).is_err());
}

#[test]
fn low_memory_warns_first_and_is_bounded() {
    let r = rig();
    let mut d = full();
    d.apps.clear();
    d.services.clear();
    d.terminals.clear();
    let id = r.s.save(None, d, None, false).unwrap();
    r.host.memory.store(90, Ordering::SeqCst);
    let p = r.s.plan(&now(&id), &[], None).unwrap();
    assert_eq!(p.warnings, ["ses.w.memory"]);
    r.s.execute(&yes(&p)).unwrap();
    assert_eq!(wait(&r.s).state, RunState::Completed);
}

#[test]
fn quitting_updates_only_what_the_user_allowed() {
    let r = rig();
    let mut d = full();
    d.auto_update = vec![Category::Services];
    let id = r.s.save(None, d.clone(), None, false).unwrap();
    let svc = vec![Ref {
        id: "rp1111111111111111".into(),
        label: "new".into(),
    }];
    let term = vec![Terminal {
        name: "Git Bash".into(),
        ..d.terminals[0].clone()
    }];
    r.s.auto_update(term.clone(), svc.clone());
    let now_doc = r.s.doc(&now(&id)).unwrap();
    assert_eq!(now_doc.services, svc);
    assert_eq!(now_doc.terminals, d.terminals, "not allowed, not touched");
    assert_eq!(
        r.s.revisions(&id).unwrap().len(),
        1,
        "the content before it is kept"
    );
    // off by default
    let id2 = r.s.save(None, full(), None, false).unwrap();
    r.s.auto_update(term, svc);
    assert_eq!(r.s.doc(&now(&id2)).unwrap(), full());
}

#[test]
fn environments_carry_counts_only() {
    let r = rig();
    r.s.save(None, full(), None, false).unwrap();
    let e = r.s.environments();
    let j = serde_json::to_string(&e).unwrap();
    assert_eq!((e[0].apps, e[0].tabs, e[0].references), (1, 1, 1));
    assert!(!j.contains("a.example") && !j.contains("task"));
}
