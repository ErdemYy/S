//! Engine tests: a fake host (counts every side effect), an in-memory or temp-file database, real threads.
use crate::cond::{Fact, FactState, FactVal, Facts};
use crate::host::*;
use crate::model::*;
use crate::sched::Utc;
use crate::validate::{blocking, validate};
use crate::{Engine, EngineError, TokenError};
use s_persistence::Db;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type FactRow = ((Field, Option<String>), Fact);

#[derive(Default)]
struct Fake {
    facts: Mutex<Vec<FactRow>>,
    performs: AtomicUsize,
    plans: AtomicUsize,
    applies: AtomicUsize,
    discards: AtomicUsize,
    uis: Mutex<Vec<UiEffect>>,
    fail_plan: AtomicBool,
    detached: AtomicBool,
    missing: AtomicBool,
}
impl Fake {
    fn set(&self, f: Field, fact: Fact) {
        let mut v = self.facts.lock().unwrap();
        v.retain(|(k, _)| k.0 != f);
        v.push(((f, None), fact));
    }
    fn side_effects(&self) -> usize {
        self.performs.load(Ordering::SeqCst)
            + self.plans.load(Ordering::SeqCst)
            + self.applies.load(Ordering::SeqCst)
            + self.uis.lock().unwrap().len()
    }
}
impl Probe for Fake {
    fn facts(&self, keys: &[(Field, Option<String>)]) -> Facts {
        let v = self.facts.lock().unwrap();
        Facts(
            v.iter()
                .filter(|(k, _)| keys.contains(k))
                .cloned()
                .collect(),
        )
    }
    fn alerts(&self) -> Option<Vec<(String, String)>> {
        Some(vec![])
    }
    fn check(&self, _: &Spec) -> (Readiness, Option<String>, Option<&'static str>) {
        if self.missing.load(Ordering::SeqCst) {
            (Readiness::Missing, None, Some("au.note.missing"))
        } else {
            (Readiness::Ready, Some("Target".into()), None)
        }
    }
    fn ui_attached(&self) -> bool {
        !self.detached.load(Ordering::SeqCst)
    }
    fn project_name(&self, _: &str) -> Option<String> {
        Some("Demo".into())
    }
}
impl Host for Fake {
    fn perform(&self, _: &Spec) -> Result<&'static str, ActError> {
        self.performs.fetch_add(1, Ordering::SeqCst);
        Ok("test")
    }
    fn summary(&self, _: &Spec) -> Result<String, ActError> {
        Ok("summary".into())
    }
    fn workspace_plan(&self, _: &str) -> Result<PreparedPlan, ActError> {
        if self.fail_plan.load(Ordering::SeqCst) {
            return Err(ActError::NotFound);
        }
        self.plans.fetch_add(1, Ordering::SeqCst);
        Ok(PreparedPlan {
            token: s_security::confirm::random_hex(16),
            steps: 2,
            warnings: vec![],
            target: Some("Study".into()),
        })
    }
    fn workspace_apply(&self, _: &str) -> Result<(), ActError> {
        self.applies.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    fn workspace_discard(&self, _: &str) {
        self.discards.fetch_add(1, Ordering::SeqCst);
    }
    fn ui(&self, e: UiEffect) {
        self.uis.lock().unwrap().push(e);
    }
    fn changed(&self) {}
}

fn mem_db() -> Arc<Db> {
    Arc::new(Db::open_in_memory("0.0.0-test").unwrap())
}
fn file_db(dir: &std::path::Path) -> Arc<Db> {
    std::fs::create_dir_all(dir).unwrap();
    Arc::new(Db::open(&dir.join("s.db"), "0.0.0-test").unwrap().0)
}
fn tmp() -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "s-test-auto-{}",
        s_security::confirm::random_hex(6)
    ))
}

fn engine_with(db: Arc<Db>, clock: Option<fn() -> f64>) -> (Arc<Engine>, Arc<Fake>) {
    let e = match clock {
        Some(c) => Engine::with_clock(Some(db), Box::new(Utc), c),
        None => Engine::new(Some(db), Box::new(Utc)),
    };
    let f = Arc::new(Fake::default());
    e.set_host(f.clone());
    (e, f)
}
fn engine() -> (Arc<Engine>, Arc<Fake>) {
    let (e, f) = engine_with(mem_db(), None);
    e.start();
    (e, f)
}

fn node(id: &str, spec: Spec) -> Node {
    Node {
        id: id.into(),
        x: 0.0,
        y: 0.0,
        spec,
    }
}
fn edge(a: &str, b: &str, port: Port) -> Edge {
    Edge {
        id: format!("{a}-{b}-{port:?}").to_lowercase(),
        from: a.into(),
        to: b.into(),
        port,
    }
}
fn chain(specs: Vec<Spec>) -> Graph {
    let nodes: Vec<Node> = specs
        .into_iter()
        .enumerate()
        .map(|(i, s)| node(&format!("n{i}"), s))
        .collect();
    let edges = (1..nodes.len())
        .map(|i| edge(&format!("n{}", i - 1), &format!("n{i}"), Port::Next))
        .collect();
    Graph { nodes, edges }
}
fn draft(g: Graph, enabled: bool) -> WorkflowDraft {
    WorkflowDraft {
        id: None,
        base_version: None,
        name: "Test".into(),
        description: String::new(),
        enabled,
        graph: g,
        policy: Policy {
            cooldown_s: 0,
            timeout_s: 60,
        },
    }
}
fn notify(t: &str) -> Spec {
    Spec::Notify { text: t.into() }
}
fn app() -> Spec {
    Spec::OpenApp {
        app_key: "c0123456789abcdef".into(),
    }
}
fn codes(g: &Graph) -> Vec<String> {
    validate(
        g,
        &Policy {
            cooldown_s: 0,
            timeout_s: 60,
        },
    )
    .into_iter()
    .filter(|i| i.severity == Severity::Error)
    .map(|i| i.code)
    .collect()
}

fn wait_for(e: &Engine, run: &str, ok: impl Fn(&RunRecord) -> bool) -> RunRecord {
    let t = Instant::now();
    loop {
        let r = e.run_get(run).unwrap();
        if ok(&r) {
            return r;
        }
        assert!(
            t.elapsed() < Duration::from_secs(10),
            "run stuck in {:?}",
            r.status
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn done(e: &Engine, run: &str) -> RunRecord {
    wait_for(e, run, |r| r.status.terminal())
}
fn pending(e: &Engine, run: &str) -> PendingApproval {
    wait_for(e, run, |r| r.approval.is_some()).approval.unwrap()
}

// ── validation ──

#[test]
fn valid_and_invalid_graphs() {
    assert!(codes(&chain(vec![Spec::Manual, notify("hi"), Spec::End])).is_empty());
    // no trigger, two triggers
    assert!(codes(&chain(vec![notify("a")])).contains(&"noTrigger".into()));
    assert!(codes(&chain(vec![Spec::Manual, Spec::Manual])).contains(&"manyTriggers".into()));
    // cycle
    let mut g = chain(vec![Spec::Manual, notify("a"), notify("b")]);
    g.edges.push(edge("n2", "n1", Port::Next));
    assert!(codes(&g).contains(&"cycle".into()));
    // missing link target, invalid node id reference, self loop, port the node does not have
    let mut g = chain(vec![Spec::Manual, notify("a")]);
    g.edges.push(edge("n1", "ghost", Port::Next));
    g.edges.push(edge("n1", "n1", Port::Error));
    g.edges.push(edge("n0", "n1", Port::True));
    let c = codes(&g);
    for want in ["badEdge", "selfLoop", "badPort"] {
        assert!(c.contains(&want.into()), "{want} in {c:?}");
    }
    // unreachable node
    let mut g = chain(vec![Spec::Manual, notify("a")]);
    g.nodes.push(node("lost", notify("b")));
    assert!(codes(&g).contains(&"unreachable".into()));
    // type mismatch in a condition, too deep / too large
    let bad = Spec::Condition {
        expr: Expr::Test {
            field: Field::CpuPct,
            cmp: Cmp::Contains { text: "x".into() },
            subject: None,
        },
        wait_s: 0,
        on_unknown: OnUnknown::Skip,
    };
    assert!(codes(&chain(vec![Spec::Manual, bad])).contains(&"exprType".into()));
    let big = Graph {
        nodes: (0..=MAX_NODES)
            .map(|i| node(&format!("n{i}"), Spec::End))
            .collect(),
        edges: vec![],
    };
    assert_eq!(codes(&big), vec!["tooLarge".to_string()]);
    // targets: empty → needTarget, AI CLI never started by an automation, AI trigger never leads to Confirm
    assert!(
        codes(&chain(vec![
            Spec::Manual,
            Spec::OpenProject {
                project_id: String::new()
            }
        ]))
        .contains(&"needTarget".into())
    );
    assert!(
        codes(&chain(vec![
            Spec::Manual,
            Spec::OpenApp {
                app_key: "k:claudeCli".into()
            }
        ]))
        .contains(&"aiApp".into())
    );
    let ai = Spec::AiEvent {
        event: AiEventKind::Completed,
        provider: None,
    };
    assert!(codes(&chain(vec![ai.clone(), app()])).contains(&"aiRisky".into()));
    assert!(codes(&chain(vec![ai, Spec::Approval, notify("x")])).contains(&"aiRisky".into()));
    // Phase 15: an orchestrated task's event is held to the same rule (task output can never lead to a side effect)
    let task = Spec::AiTaskEvent {
        event: AiTaskEventKind::Completed,
        provider: None,
    };
    assert!(codes(&chain(vec![task.clone(), app()])).contains(&"aiRisky".into()));
    assert!(
        codes(&chain(vec![task.clone(), Spec::Approval, notify("x")])).contains(&"aiRisky".into())
    );
    assert!(!codes(&chain(vec![task, notify("x")])).contains(&"aiRisky".into()));
    let ev = Event::AiTask {
        event: AiTaskEventKind::Failed,
        provider: AiProvider::Codex,
    };
    assert!(ev.matches(&Spec::AiTaskEvent {
        event: AiTaskEventKind::Failed,
        provider: Some(AiProvider::Codex)
    }));
    assert!(!ev.matches(&Spec::AiTaskEvent {
        event: AiTaskEventKind::Failed,
        provider: Some(AiProvider::Claude)
    }));
    assert!(
        !ev.matches(&Spec::AiEvent {
            event: AiEventKind::Failed,
            provider: None
        }),
        "observed-session triggers never fire on orchestrated tasks"
    );
    assert_eq!(
        AiTaskEventKind::parse("planned"),
        Some(AiTaskEventKind::AwaitingApproval)
    );
    assert_eq!(AiTaskEventKind::parse("activity"), None);
}

#[test]
fn unsupported_actions_and_free_input_cannot_be_deserialised() {
    for bad in [
        r#"{"type":"shell","command":"cmd /c whoami"}"#,
        r#"{"type":"openApp","appKey":"k:x","path":"C:\\x.exe"}"#,
        r#"{"type":"http","url":"https://example.com"}"#,
        r#"{"type":"deleteFile","path":"C:\\x"}"#,
        r#"{"type":"killProcess","pid":4}"#,
        r#"{"type":"notify","text":"x","script":"alert(1)"}"#,
    ] {
        assert!(serde_json::from_str::<Spec>(bad).is_err(), "{bad}");
    }
    // the hard save limits refuse control characters / bidi overrides in user text
    let mut d = draft(chain(vec![Spec::Manual, notify("a\u{202E}b")]), false);
    let (e, _) = engine();
    assert!(matches!(e.save(d.clone()), Err(EngineError::Invalid(_))));
    d.graph = chain(vec![Spec::Manual, notify("ok")]);
    d.graph.nodes[0].x = f64::NAN;
    assert!(matches!(e.save(d), Err(EngineError::Invalid(_))));
}

#[test]
fn conditions_are_three_valued_and_never_guess() {
    let f = Fake::default();
    let test = |field, cmp| Expr::Test {
        field,
        cmp,
        subject: None,
    };
    let gt = |v| Cmp::Gt { value: v };
    let ev = |e: &Expr| {
        crate::cond::eval(
            e,
            &f.facts(&[(Field::CpuPct, None), (Field::FocusState, None)]),
        )
    };
    // unavailable is unknown — never 0 / false
    assert_eq!(ev(&test(Field::CpuPct, gt(50.0))), Tri::Unknown);
    assert_eq!(
        ev(&test(Field::CpuPct, Cmp::Lt { value: 50.0 })),
        Tri::Unknown
    );
    assert_eq!(ev(&test(Field::CpuPct, Cmp::IsUnavailable)), Tri::True);
    f.set(Field::CpuPct, Fact::none(FactState::Stale, "system:cache"));
    assert_eq!(
        ev(&test(Field::CpuPct, gt(50.0))),
        Tri::Unknown,
        "stale is unknown"
    );
    assert_eq!(ev(&test(Field::CpuPct, Cmp::IsAvailable)), Tri::False);
    f.set(Field::CpuPct, Fact::ok(FactVal::Num(72.0), "system:cache"));
    assert_eq!(ev(&test(Field::CpuPct, gt(50.0))), Tri::True);
    assert_eq!(
        ev(&test(Field::CpuPct, Cmp::Between { lo: 70.0, hi: 80.0 })),
        Tri::True
    );
    assert_eq!(
        ev(&test(
            Field::CpuPct,
            Cmp::Ne {
                value: Val::Num(72.0)
            }
        )),
        Tri::False
    );
    // Kleene AND / OR / NOT with an unknown operand
    let unknown = test(
        Field::FocusState,
        Cmp::Eq {
            value: Val::Text("running".into()),
        },
    );
    let yes = test(Field::CpuPct, gt(50.0));
    let no = test(Field::CpuPct, gt(90.0));
    assert_eq!(
        ev(&Expr::And {
            items: vec![yes.clone(), unknown.clone()]
        }),
        Tri::Unknown
    );
    assert_eq!(
        ev(&Expr::And {
            items: vec![no.clone(), unknown.clone()]
        }),
        Tri::False
    );
    assert_eq!(
        ev(&Expr::Or {
            items: vec![yes, unknown.clone()]
        }),
        Tri::True
    );
    assert_eq!(
        ev(&Expr::Or {
            items: vec![no, unknown.clone()]
        }),
        Tri::Unknown
    );
    assert_eq!(
        ev(&Expr::Not {
            item: Box::new(unknown)
        }),
        Tri::Unknown
    );
    f.set(
        Field::FocusState,
        Fact::ok(FactVal::Text("Running".into()), "focus:ui"),
    );
    assert_eq!(
        ev(&test(
            Field::FocusState,
            Cmp::Contains { text: "RUN".into() }
        )),
        Tri::True
    );
}

// ── runs ──

#[test]
fn manual_run_completes_and_is_recorded() {
    let (e, f) = engine();
    let w = e
        .save(draft(
            chain(vec![
                Spec::Manual,
                notify("hello"),
                Spec::ActivityLog { text: "log".into() },
                Spec::Success,
            ]),
            true,
        ))
        .unwrap()
        .workflow;
    assert!(w.enabled);
    let run = e.run(&w.id).unwrap();
    let r = done(&e, &run);
    assert_eq!(r.status, RunStatus::Completed, "{:?}", r.steps);
    let r = e.run_get(&run).unwrap();
    assert_eq!(r.steps.len(), 4);
    assert!(
        r.steps
            .iter()
            .all(|s| s.result == Some(StepResult::Ok) && s.ended_at.is_some())
    );
    assert_eq!(f.uis.lock().unwrap().len(), 2);
    assert!(matches!(&f.uis.lock().unwrap()[0], UiEffect::Notify { text, .. } if text == "hello"));
    // history survives (from SQLite) and can be cleared
    assert_eq!(e.runs(Some(&w.id), 10).unwrap().len(), 1);
    assert_eq!(e.clear_history(None).unwrap(), 1);
    assert!(e.runs(None, 10).unwrap().is_empty());
    // re-entrancy: a second manual start while one is active is refused
    let w2 = e
        .save(draft(
            chain(vec![Spec::Manual, Spec::Delay { seconds: 30 }, notify("x")]),
            true,
        ))
        .unwrap()
        .workflow;
    let r1 = e.run(&w2.id).unwrap();
    assert_eq!(e.run(&w2.id), Err(EngineError::Busy));
    e.cancel(&r1).unwrap();
    assert_eq!(done(&e, &r1).status, RunStatus::Cancelled);
}

#[test]
fn approval_is_bound_single_use_and_invalidated_by_changes() {
    let (e, f) = engine();
    let w = e
        .save(draft(chain(vec![Spec::Manual, app(), Spec::End]), true))
        .unwrap()
        .workflow;
    let run = e.run(&w.id).unwrap();
    let p = pending(&e, &run);
    assert_eq!(
        e.run_get(&run).unwrap().status,
        RunStatus::WaitingForApproval
    );
    assert_eq!(
        (p.spec.as_str(), p.risk, p.workflow_version),
        ("openApp", Risk::Confirm, w.version)
    );
    assert_eq!(
        f.performs.load(Ordering::SeqCst),
        0,
        "nothing runs before approval"
    );
    // a token the backend did not issue, a malformed one
    assert_eq!(
        e.approve(&"0".repeat(32)),
        Err(EngineError::Token(TokenError::Unknown))
    );
    assert_eq!(
        e.approve("../x"),
        Err(EngineError::Token(TokenError::Malformed))
    );
    e.approve(&p.token).unwrap();
    let r = done(&e, &run);
    assert_eq!(r.status, RunStatus::Completed);
    assert_eq!(r.steps[1].approval, ApprovalState::Approved);
    assert_eq!(f.performs.load(Ordering::SeqCst), 1);
    // single use
    assert_eq!(
        e.approve(&p.token),
        Err(EngineError::Token(TokenError::Unknown))
    );
    assert_eq!(e.approvals_outstanding(), 0);

    // the workflow changes while the approval is pending → the old approval is void
    let run = e.run(&w.id).unwrap();
    let p = pending(&e, &run);
    let mut d = draft(
        chain(vec![
            Spec::Manual,
            Spec::OpenApp {
                app_key: "cfedcba9876543210".into(),
            },
            Spec::End,
        ]),
        true,
    );
    d.id = Some(w.id.clone());
    d.base_version = Some(w.version);
    e.save(d).unwrap();
    assert_eq!(
        e.approve(&p.token),
        Err(EngineError::Token(TokenError::Unknown))
    );
    let r = done(&e, &run);
    assert_eq!(r.status, RunStatus::Failed);
    assert_eq!(r.steps[1].error.as_deref(), Some("changed"));
    assert_eq!(
        f.performs.load(Ordering::SeqCst),
        1,
        "nothing ran on the stale approval"
    );

    // deny → error branch if present, otherwise the run fails
    let w = e.get(&w.id).unwrap();
    let run = e.run(&w.id).unwrap();
    let p = pending(&e, &run);
    e.deny(&p.token).unwrap();
    let r = done(&e, &run);
    assert_eq!(r.status, RunStatus::Failed);
    assert_eq!(r.steps[1].result, Some(StepResult::Denied));
    assert_eq!(f.performs.load(Ordering::SeqCst), 1);

    // saving with a stale base version is refused (optimistic concurrency)
    let mut d = draft(chain(vec![Spec::Manual, notify("x")]), true);
    d.id = Some(w.id.clone());
    d.base_version = Some(1);
    assert_eq!(e.save(d), Err(EngineError::Conflict));
}

static CLOCK_A: AtomicU64 = AtomicU64::new(1_800_000_000_000);
fn clock_a() -> f64 {
    CLOCK_A.load(Ordering::SeqCst) as f64
}

#[test]
fn approval_expires_and_run_timeout() {
    let (e, f) = engine_with(mem_db(), Some(clock_a));
    e.start();
    let mut d = draft(chain(vec![Spec::Manual, app()]), true);
    d.policy.timeout_s = 3600;
    let w = e.save(d).unwrap().workflow;
    let run = e.run(&w.id).unwrap();
    let p = pending(&e, &run);
    CLOCK_A.fetch_add(
        crate::engine::APPROVAL_TTL_MS as u64 + 1_000,
        Ordering::SeqCst,
    );
    let r = done(&e, &run);
    assert_eq!(r.status, RunStatus::Failed);
    assert_eq!(r.steps[1].result, Some(StepResult::Expired));
    assert_eq!(
        e.approve(&p.token),
        Err(EngineError::Token(TokenError::Unknown))
    );
    assert_eq!(f.performs.load(Ordering::SeqCst), 0);
    // whole-run timeout (policy 60 s) while a delay waits
    let w = e
        .save(draft(
            chain(vec![
                Spec::Manual,
                Spec::Delay { seconds: 50 },
                notify("late"),
            ]),
            true,
        ))
        .unwrap()
        .workflow;
    let run = e.run(&w.id).unwrap();
    wait_for(&e, &run, |r| r.status == RunStatus::WaitingForDelay);
    CLOCK_A.fetch_add(120_000, Ordering::SeqCst);
    let r = done(&e, &run);
    assert_eq!(
        (r.status, r.error.as_deref()),
        (RunStatus::Failed, Some("timeout"))
    );
    assert!(
        f.uis.lock().unwrap().is_empty(),
        "nothing after the timeout"
    );
}

#[test]
fn cancellation_is_fast_and_closes_nothing() {
    let (e, f) = engine();
    let w = e
        .save(draft(
            chain(vec![
                Spec::Manual,
                notify("first"),
                Spec::Delay { seconds: 50 },
                notify("never"),
            ]),
            true,
        ))
        .unwrap()
        .workflow;
    let run = e.run(&w.id).unwrap();
    wait_for(&e, &run, |r| r.status == RunStatus::WaitingForDelay);
    let t = Instant::now();
    e.cancel(&run).unwrap();
    let r = done(&e, &run);
    let ms = t.elapsed().as_millis();
    assert_eq!(r.status, RunStatus::Cancelled);
    assert!(ms < 500, "cancellation latency {ms} ms");
    assert_eq!(
        f.uis.lock().unwrap().len(),
        1,
        "the first effect stays, nothing after"
    );
    // cancelling while waiting for approval drops the approval
    let w = e
        .save(draft(chain(vec![Spec::Manual, app()]), true))
        .unwrap()
        .workflow;
    let run = e.run(&w.id).unwrap();
    let p = pending(&e, &run);
    e.cancel(&run).unwrap();
    assert_eq!(done(&e, &run).status, RunStatus::Cancelled);
    assert!(e.approve(&p.token).is_err());
    assert_eq!(f.performs.load(Ordering::SeqCst), 0);
    println!("cancellation latency: {ms} ms");
}

#[test]
fn partial_failure_and_explicit_error_branch() {
    let (e, f) = engine();
    f.fail_plan.store(true, Ordering::SeqCst);
    let prep = Spec::WorkspacePrepare {
        workspace_id: "w0123456789abcdef".into(),
    };
    let w = e
        .save(draft(
            chain(vec![
                Spec::Manual,
                notify("ok"),
                prep.clone(),
                notify("after"),
            ]),
            true,
        ))
        .unwrap()
        .workflow;
    let r = done(&e, &e.run(&w.id).unwrap());
    assert_eq!(
        (r.status, r.error.as_deref()),
        (RunStatus::PartiallyCompleted, Some("notFound"))
    );
    assert_eq!(
        f.uis.lock().unwrap().len(),
        1,
        "the branch stops after the failure"
    );
    // explicit failure branch
    let mut g = chain(vec![Spec::Manual, prep, notify("never")]);
    g.nodes.push(node("onerr", notify("handled")));
    g.nodes.push(node("fail", Spec::Failure));
    g.edges.push(edge("n1", "onerr", Port::Error));
    g.edges.push(edge("onerr", "fail", Port::Next));
    let w = e.save(draft(g, true)).unwrap().workflow;
    let r = done(&e, &e.run(&w.id).unwrap());
    assert_eq!(
        (r.status, r.error.as_deref()),
        (RunStatus::Failed, Some("failureBranch"))
    );
    let uis = f.uis.lock().unwrap();
    assert!(matches!(uis.last(), Some(UiEffect::Notify { text, .. }) if text == "handled"));
}

#[test]
fn unknown_condition_skips_or_fails_never_acts() {
    let (e, f) = engine();
    let cond = |on_unknown| Spec::Condition {
        expr: Expr::Test {
            field: Field::MemoryUsedPct,
            cmp: Cmp::Gt { value: 10.0 },
            subject: None,
        },
        wait_s: 0,
        on_unknown,
    };
    let mut g = chain(vec![Spec::Manual, cond(OnUnknown::Skip)]);
    g.nodes.push(node("act", notify("x")));
    g.edges.push(edge("n1", "act", Port::True));
    let w = e.save(draft(g.clone(), true)).unwrap().workflow;
    let r = done(&e, &e.run(&w.id).unwrap());
    assert_eq!(r.status, RunStatus::Completed);
    assert_eq!(
        (r.steps[1].result, r.steps[1].error.as_deref()),
        (Some(StepResult::Unknown), Some("unavailable"))
    );
    g.nodes[1].spec = cond(OnUnknown::Fail);
    let w = e.save(draft(g, true)).unwrap().workflow;
    f.set(
        Field::MemoryUsedPct,
        Fact::none(FactState::Stale, "system:cache"),
    );
    let r = done(&e, &e.run(&w.id).unwrap());
    assert_eq!(
        (r.status, r.error.as_deref()),
        (RunStatus::Failed, Some("stale"))
    );
    assert_eq!(f.side_effects(), 0);
}

#[test]
fn dry_run_has_no_side_effects() {
    let (e, f) = engine();
    let cond = Spec::Condition {
        expr: Expr::Test {
            field: Field::CpuPct,
            cmp: Cmp::Lt { value: 50.0 },
            subject: None,
        },
        wait_s: 0,
        on_unknown: OnUnknown::Skip,
    };
    f.set(Field::CpuPct, Fact::ok(FactVal::Num(20.0), "system:cache"));
    let mut g = chain(vec![
        Spec::Manual,
        cond,
        Spec::WorkspaceApply {
            workspace_id: "w0123456789abcdef".into(),
        },
        app(),
        Spec::StorageScan { root_id: 3 },
        Spec::FocusStart {
            preset: FocusPreset::P25,
        },
    ]);
    g.edges[1].port = Port::True;
    g.edges[1].id = "true".into();
    let rep = e.dry_run(&g, &Policy::default()).unwrap();
    assert!(rep.valid && rep.simulated, "{:?}", rep.issues);
    assert_eq!(rep.approvals, 3);
    assert_eq!(rep.max_risk, Risk::Confirm);
    assert_eq!(rep.steps[1].decision, Some(Tri::True));
    assert!(rep.steps.iter().all(|s| s.reached));
    assert_eq!(f.side_effects(), 0, "dry-run never acts");
    assert_eq!(e.approvals_outstanding(), 0, "dry-run issues no approval");
    assert!(e.runs(None, 10).unwrap().is_empty(), "dry-run is not a run");
}

#[test]
fn persistence_revalidates_and_interrupted_runs_are_not_resumed() {
    let dir = tmp();
    let db = file_db(&dir);
    let (e, _) = engine_with(db.clone(), None);
    e.start();
    let w = e
        .save(draft(chain(vec![Spec::Manual, app()]), true))
        .unwrap()
        .workflow;
    let run = e.run(&w.id).unwrap();
    pending(&e, &run);
    // a crash: the process disappears without shutdown
    drop(e);
    let (e2, f2) = engine_with(file_db(&dir), None);
    e2.start();
    let r = e2.run_get(&run).unwrap();
    assert_eq!(r.status, RunStatus::Interrupted);
    assert_eq!(
        f2.performs.load(Ordering::SeqCst),
        0,
        "never re-run after restart"
    );
    assert!(e2.get(&w.id).unwrap().enabled);
    assert_eq!(e2.revisions(&w.id).unwrap().len(), 1);
    // a tampered record is shown as damaged and can neither be enabled nor run
    rusqlite::Connection::open(dir.join("s.db"))
        .unwrap()
        .execute(
            "UPDATE automation_workflows SET definition = ?1 WHERE id = ?2",
            rusqlite::params![r#"{"graph":{"nodes":[{"id":"a","x":0,"y":0,"spec":{"type":"shell","cmd":"x"}}],"edges":[]},"policy":{"cooldownS":0,"timeoutS":60}}"#, w.id],
        )
        .unwrap();
    let (e3, f3) = engine_with(file_db(&dir), None);
    let w3 = e3.get(&w.id).unwrap();
    assert!(w3.damaged && !w3.enabled && w3.graph.nodes.is_empty());
    assert!(e3.run(&w.id).is_err());
    assert!(e3.set_enabled(&w.id, true).is_err());
    assert_eq!(f3.side_effects(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn templates_are_disabled_and_pick_no_targets() {
    let (e, _) = engine();
    for t in crate::templates::list() {
        let w = e.create_from_template(&t.id, "tr").unwrap();
        assert!(!w.enabled, "{}", t.id);
        let issues = validate(&w.graph, &w.policy);
        let needs_target = issues.iter().any(|i| i.code == "needTarget");
        assert_eq!(needs_target, !t.needs.is_empty(), "{}: {issues:?}", t.id);
        if t.needs.is_empty() {
            assert!(!blocking(&issues), "{}: {issues:?}", t.id);
        } else {
            assert!(
                e.set_enabled(&w.id, true).is_err(),
                "{} cannot be enabled without targets",
                t.id
            );
        }
    }
    assert!(e.create_from_template("../x", "tr").is_err());
}

// ── triggers / scheduler ──

static CLOCK_B: AtomicU64 = AtomicU64::new(0);
fn clock_b() -> f64 {
    CLOCK_B.load(Ordering::SeqCst) as f64
}

#[test]
fn scheduler_fires_once_and_never_makes_up_missed_times() {
    // 2027-03-01 08:00 UTC (a Monday); the engine is not started: `tick` is driven by hand
    let t0 = crate::sched::days_from_civil(2027, 3, 1) as f64 * 86_400_000.0 + 8.0 * 3_600_000.0;
    CLOCK_B.store(t0 as u64, Ordering::SeqCst);
    let (e, _) = engine_with(mem_db(), Some(clock_b));
    let sched = Spec::Schedule {
        at: "09:00".into(),
        days: Days::Daily,
        date: None,
    };
    let w = e
        .save(draft(chain(vec![sched, notify("x")]), true))
        .unwrap()
        .workflow;
    let wake = e.tick(t0);
    assert_eq!(
        wake,
        t0 + 300_000.0,
        "idle heartbeat caps the wait (clock changes / sleep)"
    );
    assert_eq!(
        e.list()[0].next_fire,
        Some(t0 + 3_600_000.0),
        "armed for 09:00"
    );
    assert_eq!(e.overview().scheduler.timers, 1);
    // on time → one queued run
    e.tick(t0 + 3_600_000.0 + 1_000.0);
    assert_eq!(e.overview().scheduler.queued, 1);
    let first = e.runs(Some(&w.id), 5).unwrap()[0].id.clone();
    e.cancel(&first).unwrap();
    // the next day the computer slept through 09:00 and woke at 09:30: missed, not run
    let day2 = t0 + 86_400_000.0;
    e.tick(day2);
    e.tick(day2 + 3_600_000.0 + 30.0 * 60_000.0);
    assert_eq!(e.overview().scheduler.queued, 0);
    assert_eq!(
        e.runs(Some(&w.id), 5).unwrap().len(),
        1,
        "missed fire not made up"
    );
    // disabled → no timer
    e.set_enabled(&w.id, false).unwrap();
    e.tick(day2 + 4_000_000.0);
    assert_eq!(e.overview().scheduler.timers, 0);
}

static CLOCK_C: AtomicU64 = AtomicU64::new(1_900_000_000_000);
fn clock_c() -> f64 {
    CLOCK_C.load(Ordering::SeqCst) as f64
}

#[test]
fn sustained_threshold_needs_fresh_data() {
    let (e, f) = engine_with(mem_db(), Some(clock_c));
    let w = e
        .save(draft(
            chain(vec![
                Spec::MemoryHigh {
                    pct: 85,
                    minutes: 1,
                },
                notify("mem"),
            ]),
            true,
        ))
        .unwrap()
        .workflow;
    let t = clock_c();
    f.set(
        Field::MemoryUsedPct,
        Fact::ok(FactVal::Num(90.0), "system:cache"),
    );
    e.tick(t);
    // the value goes stale in between: the sustained window restarts
    f.set(
        Field::MemoryUsedPct,
        Fact::none(FactState::Stale, "system:cache"),
    );
    e.tick(t + 31_000.0);
    f.set(
        Field::MemoryUsedPct,
        Fact::ok(FactVal::Num(90.0), "system:cache"),
    );
    e.tick(t + 62_000.0);
    assert!(e.runs(Some(&w.id), 5).unwrap().is_empty(), "not sustained");
    e.tick(t + 93_000.0);
    assert!(e.runs(Some(&w.id), 5).unwrap().is_empty());
    e.tick(t + 124_000.0);
    assert_eq!(
        e.runs(Some(&w.id), 5).unwrap().len(),
        1,
        "fired after 1 verified minute"
    );
    // latched: no second fire while it stays high
    e.tick(t + 200_000.0);
    assert_eq!(e.runs(Some(&w.id), 5).unwrap().len(), 1);
}

#[test]
fn events_are_deduplicated_rate_limited_and_never_recursive() {
    let (e, _) = engine();
    let w = e
        .save(draft(
            chain(vec![
                Spec::ProjectOpened { project_id: None },
                notify("opened"),
            ]),
            true,
        ))
        .unwrap()
        .workflow;
    let ev = |p: &str| Event::ProjectOpened {
        project_id: p.into(),
    };
    let count = || e.runs(Some(&w.id), 50).unwrap().len();
    let settle = || {
        let t = Instant::now();
        while e
            .runs(Some(&w.id), 50)
            .unwrap()
            .iter()
            .any(|r| !r.status.terminal())
        {
            assert!(t.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    e.event(ev("p0000000000000001"));
    e.event(ev("p0000000000000001"));
    settle();
    assert_eq!(count(), 1, "duplicate within the debounce window");
    for i in 2..=8 {
        e.event(ev(&format!("p000000000000000{i}")));
        settle();
    }
    assert_eq!(count(), crate::engine::RATE_MAX, "rate limit per workflow");
    let before = e.overview().scheduler.suppressed;
    assert!(before >= 2);
    // synthetic AI events never fire
    let ai = e
        .save(draft(
            chain(vec![
                Spec::AiEvent {
                    event: AiEventKind::Completed,
                    provider: None,
                },
                notify("ai"),
            ]),
            true,
        ))
        .unwrap()
        .workflow;
    e.event(Event::Ai {
        event: AiEventKind::Completed,
        provider: AiProvider::Claude,
        project_id: None,
        synthetic: true,
    });
    settle();
    assert!(e.runs(Some(&ai.id), 5).unwrap().is_empty());
    e.event(Event::Ai {
        event: AiEventKind::Completed,
        provider: AiProvider::Codex,
        project_id: Some("p0000000000000009".into()),
        synthetic: false,
    });
    let r = e.runs(Some(&ai.id), 5).unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].evidence, "hook");
    // recursion: a workflow whose Focus action would re-trigger a Focus-started workflow
    let _loop = e
        .save(draft(
            chain(vec![
                Spec::FocusEvent {
                    event: FocusEventKind::Started,
                },
                Spec::FocusStart {
                    preset: FocusPreset::P25,
                },
            ]),
            true,
        ))
        .unwrap()
        .workflow;
    e.event(Event::Focus {
        event: FocusEventKind::Started,
    });
    let t = Instant::now();
    while e
        .runs(Some(&_loop.id), 5)
        .unwrap()
        .iter()
        .any(|r| !r.status.terminal())
        || e.runs(Some(&_loop.id), 5).unwrap().is_empty()
    {
        assert!(t.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(5));
    }
    // the UI reports the Focus start the automation itself caused
    e.event(Event::Focus {
        event: FocusEventKind::Started,
    });
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(
        e.runs(Some(&_loop.id), 5).unwrap().len(),
        1,
        "own effect does not re-trigger"
    );
}

#[test]
fn bounded_event_load() {
    let (e, _) = engine();
    let _w = e
        .save(draft(
            chain(vec![Spec::ProjectOpened { project_id: None }, notify("x")]),
            true,
        ))
        .unwrap()
        .workflow;
    let t = Instant::now();
    for i in 0..5_000u32 {
        e.event(Event::ProjectOpened {
            project_id: format!("p{:016x}", i),
        });
    }
    let per = t.elapsed().as_secs_f64() * 1e6 / 5_000.0;
    let o = e.overview();
    assert!(o.scheduler.dropped as usize >= 5_000 - crate::engine::EVENTS_PER_MIN);
    assert!(e.runs(None, 200).unwrap().len() <= crate::engine::RATE_MAX);
    println!("trigger processing: {per:.1} µs/event (5000 events, storm guard active)");
}

#[test]
fn validation_and_planning_latency() {
    let n = MAX_NODES;
    let mut specs = vec![Spec::Manual];
    specs.extend((1..n).map(|i| notify(&format!("n{i}"))));
    let g = chain(specs);
    let p = Policy::default();
    let t = Instant::now();
    for _ in 0..200 {
        assert!(validate(&g, &p).is_empty());
    }
    let v = t.elapsed().as_secs_f64() * 1000.0 / 200.0;
    let f = Fake::default();
    let t = Instant::now();
    for _ in 0..200 {
        let r = crate::dry::dry_run(&f, &Utc, &g, &p, 0.0);
        assert!(r.valid);
    }
    let d = t.elapsed().as_secs_f64() * 1000.0 / 200.0;
    println!("validate {n} nodes: {v:.3} ms · dry-run plan: {d:.3} ms");
    assert!(v < 20.0 && d < 50.0);
}

#[test]
fn node_specs_reject_unknown_fields_at_every_depth() {
    let parse = |j: &str| serde_json::from_str::<Node>(j);
    assert!(parse(r#"{"id":"t","x":0,"y":0,"spec":{"type":"manual"}}"#).is_ok());
    assert!(parse(r#"{"id":"s","x":0,"y":0,"spec":{"type":"schedule","at":"09:00","days":"daily","date":null}}"#).is_ok());
    // unit variants: serde alone would drop these keys
    assert!(parse(r#"{"id":"t","x":0,"y":0,"spec":{"type":"manual","run":"calc.exe"}}"#).is_err());
    assert!(parse(r#"{"id":"e","x":0,"y":0,"spec":{"type":"end","cmd":"x"}}"#).is_err());
    // nested unit variant inside a condition
    let ok = r#"{"id":"c","x":0,"y":0,"spec":{"type":"condition","waitS":0,"onUnknown":"skip","expr":{"kind":"test","field":"cpuPct","subject":null,"cmp":{"op":"isAvailable"}}}}"#;
    assert!(parse(ok).is_ok());
    assert!(
        parse(&ok.replace(r#""op":"isAvailable""#, r#""op":"isAvailable","shell":"x""#)).is_err()
    );
}

#[test]
fn phase14_desktop_triggers_and_control_actions() {
    // closed trigger: a desktop event starts only workflows waiting for that exact kind
    let ev = Event::Desktop {
        event: DesktopEventKind::AcDisconnected,
    };
    assert!(ev.matches(&Spec::DesktopEvent {
        event: DesktopEventKind::AcDisconnected
    }));
    assert!(!ev.matches(&Spec::DesktopEvent {
        event: DesktopEventKind::AcConnected
    }));
    assert!(!ev.matches(&Spec::FocusEvent {
        event: FocusEventKind::Completed
    }));
    assert_eq!(ev.domain(), "desktop");
    assert_ne!(
        ev.key(),
        Event::Desktop {
            event: DesktopEventKind::DisplayChanged
        }
        .key(),
        "duplicate keys per kind"
    );
    // risk classes: every Windows-control action changes something outside S → approval on every run (ADR-0019)
    for s in [
        Spec::SetVolume { percent: 20 },
        Spec::SetBrightness { percent: 20 },
        Spec::PauseMedia,
        Spec::LockComputer,
    ] {
        assert_eq!(s.risk(), Risk::Confirm, "{s:?}");
        assert!(s.needs_approval(), "{s:?}");
        assert!(!s.idempotent(), "never retried");
    }
    assert_eq!(
        Spec::DesktopEvent {
            event: DesktopEventKind::BatteryLow
        }
        .kind(),
        NodeKind::Trigger
    );
    // there is no workflow node that powers off, restarts, sleeps, disconnects or kills anything
    for t in crate::catalog::catalog().iter().map(|s| s.id.clone()) {
        for bad in [
            "shutdown",
            "restart",
            "sleep",
            "kill",
            "disconnect",
            "registry",
            "format",
        ] {
            assert!(!t.to_lowercase().contains(bad), "{t}");
        }
    }
    // unknown fields / out-of-range values are refused
    assert!(
        serde_json::from_str::<Spec>(r#"{"type":"setVolume","percent":20,"force":true}"#).is_err()
    );
    let p = Policy {
        cooldown_s: 0,
        timeout_s: 60,
    };
    let ok = chain(vec![
        Spec::DesktopEvent {
            event: DesktopEventKind::AcDisconnected,
        },
        Spec::SetBrightness { percent: 40 },
        Spec::End,
    ]);
    assert!(validate(&ok, &p).is_empty(), "{:?}", validate(&ok, &p));
    let bad = chain(vec![
        Spec::DesktopEvent {
            event: DesktopEventKind::AcDisconnected,
        },
        Spec::SetBrightness { percent: 150 },
        Spec::End,
    ]);
    assert!(!validate(&bad, &p).is_empty(), "percent > 100 refused");
}
