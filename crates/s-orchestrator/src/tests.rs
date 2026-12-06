//! Engine rules with a scripted fake process (no AI tool, no account). The real process path (spawn, console
//! Ctrl+C, Job Object, git worktrees) is covered end to end by `qa-orchestration.mjs` with the synthetic fixture.
use crate::engine::*;
use crate::model::*;
use crate::proc::{Out, Proc, Spawned, Spawner};
use crate::provider::Launch;
use s_ai::model::ProviderId;
use s_persistence::Db;
use s_security::scope::ScopedPath;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

struct FakeHost {
    dir: PathBuf,
    exe: PathBuf,
}

impl Host for FakeHost {
    fn project(&self, id: &str) -> Result<ProjectRepo, String> {
        if id != "p1" {
            return Err("nope".into());
        }
        let d = self.dir.join("proj");
        std::fs::create_dir_all(&d).unwrap();
        Ok(ProjectRepo {
            name: "Demo".into(),
            dir: ScopedPath::root(&d).map_err(|_| "x".to_string())?,
            git: Err("notRepository".into()),
        })
    }
    fn work_dir(&self) -> PathBuf {
        self.dir.join("work")
    }
    fn fixture(&self) -> Option<PathBuf> {
        Some(self.exe.clone())
    }
}

#[derive(Default)]
struct FakeSpawner {
    spawned: AtomicU32,
    last_args: Mutex<Vec<String>>,
}

struct FakeProc {
    int: Arc<AtomicBool>,
    killed: Arc<AtomicBool>,
    done: Arc<Mutex<Option<i32>>>,
}

impl Proc for FakeProc {
    fn interrupt(&mut self) -> bool {
        self.int.store(true, Ordering::SeqCst);
        true
    }
    fn terminate(&mut self) {
        self.killed.store(true, Ordering::SeqCst);
    }
    fn try_wait(&mut self) -> Option<Option<i32>> {
        (*self.done.lock().unwrap()).map(Some)
    }
    fn pid(&self) -> u32 {
        1
    }
}

impl Spawner for FakeSpawner {
    fn spawn(&self, _: &Path, l: &Launch) -> Result<Spawned, String> {
        self.spawned.fetch_add(1, Ordering::SeqCst);
        *self.last_args.lock().unwrap() = l
            .args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let (tx, rx) = mpsc::channel();
        let int = Arc::new(AtomicBool::new(false));
        let killed = Arc::new(AtomicBool::new(false));
        let done = Arc::new(Mutex::new(None));
        let (i2, k2, d2) = (int.clone(), killed.clone(), done.clone());
        let prompt = l.stdin.clone();
        // like the real client: the effective configuration comes from the argv it received
        let args: Vec<String> = l
            .args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let arg = |k: &str| {
            args.iter()
                .position(|a| a == k)
                .and_then(|i| args.get(i + 1))
                .cloned()
                .unwrap_or_default()
        };
        let mut tools: Vec<String> = arg("--tools")
            .split(',')
            .filter(|x| !x.is_empty())
            .map(str::to_owned)
            .collect();
        if prompt.contains("[fx:badinit]") {
            tools.push("Bash".into());
        }
        let init = serde_json::json!({"type":"system","subtype":"init","session_id":"00000000-0000-4000-8000-000000000001",
            "tools": tools, "permissionMode": arg("--permission-mode"), "mcp_servers": [], "cwd": l.cwd.to_string_lossy()})
        .to_string();
        std::thread::spawn(move || {
            let line = |s: &str| {
                let _ = tx.send(Out::Line(s.into()));
            };
            if !prompt.contains("[fx:noinit]") {
                line(&init);
            }
            if prompt.contains("[fx:badtool]") {
                line(
                    r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Read"},{"type":"tool_use","name":"Bash"}]}}"#,
                );
            }
            let code = if prompt.contains("[fx:slow]")
                || prompt.contains("[fx:hang]")
                || prompt.contains("[fx:badtool]")
            {
                let hang = prompt.contains("[fx:hang]");
                loop {
                    std::thread::sleep(Duration::from_millis(20));
                    if k2.load(Ordering::SeqCst) {
                        break 1;
                    }
                    if !hang && i2.load(Ordering::SeqCst) {
                        line(
                            r#"{"type":"result","subtype":"error_during_execution","is_error":true,"result":"interrupted"}"#,
                        );
                        break 130;
                    }
                }
            } else if prompt.contains("[fx:ratelimit]") {
                line(
                    r#"{"type":"result","subtype":"error_during_execution","is_error":true,"result":"rate limit exceeded"}"#,
                );
                1
            } else if prompt.contains("[fx:nofinal]") {
                0
            } else {
                line(
                    r#"{"type":"assistant","message":{"content":[{"type":"text","text":"All tests passed"}]}}"#,
                );
                line(
                    r#"{"type":"result","subtype":"success","is_error":false,"result":"All tests passed","session_id":"00000000-0000-4000-8000-000000000001","usage":{"input_tokens":3,"output_tokens":4}}"#,
                );
                0
            };
            *d2.lock().unwrap() = Some(code);
            let _ = tx.send(Out::Eof);
        });
        Ok(Spawned {
            proc: Box::new(FakeProc { int, killed, done }),
            lines: rx,
            stderr: Arc::new(Mutex::new(String::new())),
        })
    }
    fn version(&self, _: &Path) -> Option<String> {
        Some("fixture".into())
    }
}

struct Rig {
    e: Arc<Engine>,
    sp: Arc<FakeSpawner>,
    host: Arc<FakeHost>,
    db: Arc<Db>,
    events: Arc<Mutex<Vec<Event>>>,
}

fn rig_with(db: Option<Arc<Db>>, dir: Option<PathBuf>) -> Rig {
    let dir = dir.unwrap_or_else(|| {
        let d = std::env::temp_dir().join(format!(
            "s-test-orch-{}",
            s_security::confirm::random_hex(6)
        ));
        std::fs::create_dir_all(&d).unwrap();
        d
    });
    let exe = dir.join("fixture.exe");
    if !exe.exists() {
        std::fs::write(&exe, b"MZ").unwrap();
    }
    let host = Arc::new(FakeHost { dir, exe });
    let sp = Arc::new(FakeSpawner::default());
    let db = db.unwrap_or_else(|| Arc::new(Db::open_in_memory("test").unwrap()));
    let events = Arc::new(Mutex::new(Vec::new()));
    let ev = events.clone();
    let e = Engine::with_grace(
        Some(db.clone()),
        host.clone(),
        sp.clone(),
        Arc::new(move |x| ev.lock().unwrap().push(x)),
        Duration::from_millis(150),
    );
    Rig {
        e,
        sp,
        host,
        db,
        events,
    }
}

fn rig() -> Rig {
    rig_with(None, None)
}

fn draft(title: &str, instr: &str) -> Draft {
    Draft {
        id: None,
        title: title.into(),
        objective: "Review".into(),
        instructions: instr.into(),
        provider: ProviderId::Claude,
        agent_id: None,
        model: None,
        project_id: Some("p1".into()),
        dept: None,
        task_type: TaskType::CodeReview,
        scope: Scope::ReadOnly,
        deps: Vec::new(),
        gate: Gate::Auto,
        max_minutes: 0,
    }
}

fn wait_for(e: &Engine, id: &str, f: impl Fn(&Task) -> bool) -> Task {
    let until = Instant::now() + Duration::from_secs(8);
    loop {
        let t = e.task(id).unwrap();
        if f(&t) {
            return t;
        }
        assert!(Instant::now() < until, "timed out in state {:?}", t.state);
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn drafts_are_validated() {
    let r = rig();
    let mut bad = draft("", "x");
    assert!(
        r.e.save_draft(bad.clone(), Origin::User).is_err(),
        "empty title"
    );
    bad = draft("t", "");
    assert!(
        r.e.save_draft(bad, Origin::User).is_err(),
        "empty instructions"
    );
    bad = draft(
        "t", "  
	 ",
    );
    assert!(
        r.e.save_draft(bad, Origin::User).is_err(),
        "whitespace-only instructions"
    );
    for p in [
        ProviderId::Antigravity,
        ProviderId::Gemini,
        ProviderId::Ollama,
    ] {
        let mut d = draft("t", "x");
        d.provider = p;
        assert!(
            matches!(
                r.e.save_draft(d, Origin::User),
                Err(OrchError::Unsupported(_))
            ),
            "{p:?} has no dispatch"
        );
    }
    let mut d = draft("t", "x");
    d.model = Some("--dangerously-skip-permissions".into());
    assert_eq!(
        r.e.save_draft(d, Origin::User),
        Err(OrchError::Invalid("model".into()))
    );
    let mut d = draft("t", "x");
    d.project_id = Some("unknown".into());
    assert!(r.e.save_draft(d, Origin::User).is_err());
    let mut d = draft("t", "x");
    d.provider = ProviderId::Gemini;
    d.scope = Scope::WorkspaceWrite;
    assert!(matches!(
        r.e.save_draft(d, Origin::User),
        Err(OrchError::Unsupported(_))
    ));
    let mut d = draft("t", "x");
    d.max_minutes = 9999;
    assert!(
        r.e.save_draft(d, Origin::User).is_err(),
        "above the user's limit"
    );
    let ok = r.e.save_draft(draft("t", "x"), Origin::User).unwrap();
    assert_eq!((ok.state, ok.version), (TaskState::Draft, 1));
    assert_eq!(
        ok.dept,
        Some(s_ai::model::AiDept::Qa),
        "default department from type"
    );
}

#[test]
fn dependency_cycles_and_limits_are_refused() {
    let r = rig();
    let a = r.e.save_draft(draft("a", "x"), Origin::User).unwrap();
    let mut db = draft("b", "x");
    db.deps = vec![Dep {
        task: a.id.clone(),
        kind: DepKind::AfterSuccess,
    }];
    let b = r.e.save_draft(db, Origin::User).unwrap();
    // a → b → a
    let mut da = draft("a", "x");
    da.id = Some(a.id.clone());
    da.deps = vec![Dep {
        task: b.id.clone(),
        kind: DepKind::AfterSuccess,
    }];
    assert_eq!(
        r.e.save_draft(da, Origin::User),
        Err(OrchError::Invalid("cycle".into()))
    );
    let mut self_dep = draft("c", "x");
    self_dep.deps = vec![Dep {
        task: "tk0000000000000000".into(),
        kind: DepKind::AfterSuccess,
    }];
    assert!(
        r.e.save_draft(self_dep, Origin::User).is_err(),
        "unknown dependency"
    );
    // b alone: its dependency is an unapproved draft outside the plan
    assert!(
        matches!(r.e.plan(std::slice::from_ref(&b.id), Origin::User), Err(OrchError::Invalid(k)) if k == "outside")
    );
    // chain depth
    let mut s = r.e.settings();
    s.limits.max_chain_depth = 1;
    r.e.set_settings(s).unwrap();
    assert!(
        matches!(r.e.plan(&[a.id.clone(), b.id.clone()], Origin::User), Err(OrchError::Invalid(k)) if k == "depth")
    );
    // plan size
    let many: Vec<String> = (0..13).map(|i| format!("tk{:016x}", i)).collect();
    assert!(r.e.plan(&many, Origin::User).is_err());
}

#[test]
fn plan_preview_shows_the_exact_prompt_and_no_paths() {
    let r = rig();
    let t =
        r.e.save_draft(draft("t", "[fx:slow] review"), Origin::User)
            .unwrap();
    let p = r.e.plan(std::slice::from_ref(&t.id), Origin::User).unwrap();
    assert!(
        p.tasks[0].prompt.contains("[fx:slow] review"),
        "exact prompt shown"
    );
    assert!(p.tasks[0].prompt.contains("READ-ONLY"));
    assert!(
        p.tasks[0].argv.iter().all(|a| !a.contains(":\\")),
        "no paths in preview argv"
    );
    assert!(
        p.tasks[0]
            .warnings
            .contains(&"orch.w.synthetic".to_string())
    );
    assert_eq!(r.e.task(&t.id).unwrap().state, TaskState::AwaitingApproval);
    r.e.reject(&p.token);
    let t = r.e.task(&t.id).unwrap();
    assert_eq!(
        (t.state, t.approval),
        (TaskState::Draft, ApprovalState::Rejected)
    );
    assert_eq!(
        r.e.execute(&p.token),
        Err(OrchError::Token),
        "rejected plan cannot run"
    );
}

#[test]
fn changed_prompt_invalidates_the_plan() {
    let r = rig();
    let t = r.e.save_draft(draft("t", "one"), Origin::User).unwrap();
    let p = r.e.plan(std::slice::from_ref(&t.id), Origin::User).unwrap();
    let mut d = draft("t", "two");
    d.id = Some(t.id.clone());
    let edited = r.e.save_draft(d, Origin::User).unwrap();
    assert_eq!(edited.approval, ApprovalState::Invalidated);
    assert_eq!(r.e.execute(&p.token), Err(OrchError::Stale));
    assert_eq!(r.sp.spawned.load(Ordering::SeqCst), 0);
    assert_eq!(r.e.execute(&p.token), Err(OrchError::Token), "single use");
    assert_eq!(r.e.execute("forged"), Err(OrchError::Token));
}

#[test]
fn approved_task_runs_and_provider_claims_are_not_evidence() {
    let r = rig();
    let t =
        r.e.save_draft(draft("t", "review it"), Origin::User)
            .unwrap();
    let p = r.e.plan(std::slice::from_ref(&t.id), Origin::User).unwrap();
    r.e.execute(&p.token).unwrap();
    let done = wait_for(&r.e, &t.id, |t| t.state.finished());
    assert_eq!(done.state, TaskState::Completed);
    assert_eq!(done.exit_code, Some(0));
    assert_eq!(done.review, Some(ReviewState::Pending));
    assert!(done.session_id.is_some());
    let d = r.e.detail(&t.id).unwrap();
    let res = d.result.unwrap();
    assert_eq!(res.summary, "All tests passed");
    assert!(
        res.verified_tests.is_empty(),
        "a provider saying tests passed is not evidence"
    );
    let args = r.sp.last_args.lock().unwrap().clone();
    assert!(args.contains(&"--restricted".into()) && args.contains(&"dontAsk".into()));
    assert!(
        !args.iter().any(|a| a.contains("review it")),
        "prompt only on stdin"
    );
    // no second run from the same approval
    r.e.tick();
    assert_eq!(r.sp.spawned.load(Ordering::SeqCst), 1);
}

#[test]
fn output_without_result_event_is_not_success() {
    let r = rig();
    let t =
        r.e.save_draft(draft("t", "[fx:nofinal]"), Origin::User)
            .unwrap();
    let p = r.e.plan(std::slice::from_ref(&t.id), Origin::User).unwrap();
    r.e.execute(&p.token).unwrap();
    let done = wait_for(&r.e, &t.id, |t| t.state.finished());
    assert_eq!(
        (done.state, done.error),
        (TaskState::Failed, Some(ErrorCategory::OutputInvalid))
    );
}

#[test]
fn dependencies_and_gates_decide_when_tasks_start() {
    let r = rig();
    let a =
        r.e.save_draft(draft("a", "[fx:ratelimit]"), Origin::User)
            .unwrap();
    let mut db = draft("b", "after a");
    db.deps = vec![Dep {
        task: a.id.clone(),
        kind: DepKind::AfterSuccess,
    }];
    let b = r.e.save_draft(db, Origin::User).unwrap();
    let mut dc = draft("c", "only if a failed");
    dc.deps = vec![Dep {
        task: a.id.clone(),
        kind: DepKind::AfterFailure,
    }];
    dc.gate = Gate::Manual;
    let c = r.e.save_draft(dc, Origin::User).unwrap();
    let p =
        r.e.plan(&[a.id.clone(), b.id.clone(), c.id.clone()], Origin::User)
            .unwrap();
    assert_eq!(p.tasks[0].id, a.id, "dependency order");
    r.e.execute(&p.token).unwrap();
    let a_done = wait_for(&r.e, &a.id, |t| t.state.finished());
    assert_eq!(a_done.error, Some(ErrorCategory::RateLimited));
    let b_done = wait_for(&r.e, &b.id, |t| t.state.finished());
    assert_eq!(
        (b_done.state, b_done.error),
        (TaskState::Cancelled, Some(ErrorCategory::DependencyNotMet))
    );
    // c waits for the user's Start; the rate-limited provider is paused (no automatic retry)
    let c_wait = wait_for(&r.e, &c.id, |t| t.state == TaskState::WaitingForUser);
    assert_eq!(c_wait.waiting.as_deref(), Some("orch.w.manual"));
    r.e.release(&c.id).unwrap();
    let c_paused = wait_for(&r.e, &c.id, |t| {
        t.waiting.as_deref() == Some("orch.w.providerPaused")
    });
    assert_eq!(c_paused.state, TaskState::WaitingForUser);
    assert_eq!(r.sp.spawned.load(Ordering::SeqCst), 1, "nothing retried");
    r.e.unpause(ProviderId::Claude);
    let c_done = wait_for(&r.e, &c.id, |t| t.state.finished());
    assert_eq!(c_done.state, TaskState::Completed);
}

#[test]
fn review_gate_waits_for_the_users_acceptance() {
    let r = rig();
    let a = r.e.save_draft(draft("a", "x"), Origin::User).unwrap();
    let mut db = draft("b", "y");
    db.deps = vec![Dep {
        task: a.id.clone(),
        kind: DepKind::AfterSuccess,
    }];
    db.gate = Gate::Review;
    let b = r.e.save_draft(db, Origin::User).unwrap();
    let p =
        r.e.plan(&[a.id.clone(), b.id.clone()], Origin::User)
            .unwrap();
    r.e.execute(&p.token).unwrap();
    wait_for(&r.e, &a.id, |t| t.state == TaskState::Completed);
    let w = wait_for(&r.e, &b.id, |t| {
        t.waiting.as_deref() == Some("orch.w.review")
    });
    assert_eq!(w.state, TaskState::WaitingForUser);
    r.e.set_review(&a.id, ReviewState::Accepted).unwrap();
    wait_for(&r.e, &b.id, |t| t.state == TaskState::Completed);
}

#[test]
fn concurrency_limit_holds_tasks_in_the_queue() {
    let r = rig();
    let a =
        r.e.save_draft(draft("a", "[fx:slow]"), Origin::User)
            .unwrap();
    let b =
        r.e.save_draft(draft("b", "[fx:slow]"), Origin::User)
            .unwrap();
    let p =
        r.e.plan(&[a.id.clone(), b.id.clone()], Origin::User)
            .unwrap();
    r.e.execute(&p.token).unwrap();
    wait_for(&r.e, &a.id, |t| t.state == TaskState::Running);
    std::thread::sleep(Duration::from_millis(300));
    let bq = r.e.task(&b.id).unwrap();
    assert_eq!(
        (bq.state, bq.waiting.as_deref()),
        (TaskState::Queued, Some("orch.w.concurrency")),
        "one Claude task at a time by default"
    );
    r.e.cancel(&b.id).unwrap();
    assert_eq!(
        r.e.task(&b.id).unwrap().state,
        TaskState::Cancelled,
        "queued task never starts"
    );
    // running task: Ctrl+C first, cancelled only once the process exited
    let c = r.e.cancel(&a.id).unwrap();
    assert!(c.cancel_requested && c.state == TaskState::Running);
    let done = wait_for(&r.e, &a.id, |t| t.state.finished());
    assert_eq!(done.state, TaskState::Cancelled);
    assert_eq!(r.sp.spawned.load(Ordering::SeqCst), 1);
}

#[test]
fn a_hung_task_needs_the_users_stop_after_grace() {
    let r = rig();
    let a =
        r.e.save_draft(draft("a", "[fx:hang]"), Origin::User)
            .unwrap();
    let p = r.e.plan(std::slice::from_ref(&a.id), Origin::User).unwrap();
    r.e.execute(&p.token).unwrap();
    wait_for(&r.e, &a.id, |t| t.state == TaskState::Running);
    assert!(
        r.e.plan_stop(&a.id).is_err(),
        "stop only after a graceful cancel"
    );
    r.e.cancel(&a.id).unwrap();
    wait_for(&r.e, &a.id, |t| {
        t.waiting.as_deref() == Some("orch.w.cancelPending")
    });
    assert_eq!(
        r.e.task(&a.id).unwrap().state,
        TaskState::Running,
        "never claimed stopped"
    );
    let sp = r.e.plan_stop(&a.id).unwrap();
    r.e.stop(&sp.token).unwrap();
    let done = wait_for(&r.e, &a.id, |t| t.state.finished());
    assert_eq!(done.state, TaskState::Cancelled);
    assert_eq!(r.e.stop(&sp.token), Err(OrchError::Token));
}

#[test]
fn replaced_executable_fails_the_approved_task() {
    let r = rig();
    let mut s = r.e.settings();
    s.limits.max_concurrent = 1;
    r.e.set_settings(s).unwrap();
    let a =
        r.e.save_draft(draft("a", "[fx:slow]"), Origin::User)
            .unwrap();
    let b = r.e.save_draft(draft("b", "x"), Origin::User).unwrap();
    let p =
        r.e.plan(&[a.id.clone(), b.id.clone()], Origin::User)
            .unwrap();
    r.e.execute(&p.token).unwrap();
    wait_for(&r.e, &a.id, |t| t.state == TaskState::Running);
    // b is approved and queued; the executable is swapped before it starts
    std::thread::sleep(Duration::from_millis(30));
    std::fs::write(&r.host.exe, b"MZ-replaced-binary").unwrap();
    r.e.cancel(&a.id).unwrap();
    let bd = wait_for(&r.e, &b.id, |t| t.state.finished());
    assert_eq!(
        (bd.state, bd.error),
        (TaskState::Failed, Some(ErrorCategory::ExecutableChanged))
    );
}

#[test]
fn restart_never_resumes_approvals_or_running_tasks() {
    let dir = std::env::temp_dir().join(format!(
        "s-test-orch-{}",
        s_security::confirm::random_hex(6)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let r = rig_with(None, Some(dir.clone()));
    let mut s = r.e.settings();
    s.limits.max_concurrent = 1;
    r.e.set_settings(s).unwrap();
    let a =
        r.e.save_draft(draft("a", "[fx:slow]"), Origin::User)
            .unwrap();
    let b = r.e.save_draft(draft("b", "x"), Origin::User).unwrap();
    let p =
        r.e.plan(&[a.id.clone(), b.id.clone()], Origin::User)
            .unwrap();
    r.e.execute(&p.token).unwrap();
    wait_for(&r.e, &a.id, |t| t.state == TaskState::Running);
    // a second engine on the same database = S restarted while a ran and b waited
    let r2 = rig_with(Some(r.db.clone()), Some(dir));
    let a2 = r2.e.task(&a.id).unwrap();
    let b2 = r2.e.task(&b.id).unwrap();
    assert_eq!(
        (a2.state, a2.error),
        (TaskState::Interrupted, Some(ErrorCategory::Interrupted))
    );
    assert_eq!(
        (b2.state, b2.approval),
        (TaskState::Draft, ApprovalState::Expired)
    );
    r2.e.tick();
    assert_eq!(
        r2.sp.spawned.load(Ordering::SeqCst),
        0,
        "nothing runs again on its own"
    );
    r.e.cancel(&a.id).unwrap();
    r.e.shutdown();
    r2.e.shutdown();
}

#[test]
fn privacy_off_keeps_only_metadata() {
    let r = rig();
    let mut s = r.e.settings();
    s.privacy.keep_content = false;
    r.e.set_settings(s).unwrap();
    let t =
        r.e.save_draft(draft("t", "secret instructions"), Origin::User)
            .unwrap();
    let rows = r.db.orch_task_list().unwrap();
    let row = rows.iter().find(|x| x.id == t.id).unwrap();
    assert!(!row.json.contains("secret instructions"));
    assert!(
        r.e.task(&t.id).unwrap().instructions.contains("secret"),
        "memory keeps it for this session"
    );
    assert_eq!(r.e.clear_history(), 0, "unfinished tasks stay");
    let ev = r.events.lock().unwrap();
    assert!(
        ev.iter().all(|e| !format!("{e:?}").contains("secret")),
        "events never carry content"
    );
}

#[test]
fn agents_and_teams_never_widen_permissions() {
    let r = rig();
    let mut a = Agent {
        id: String::new(),
        name: "Backend Claude".into(),
        provider: ProviderId::Claude,
        dept: s_ai::model::AiDept::Backend,
        preferred_types: vec![TaskType::Backend],
        default_scope: Scope::WorkspaceWrite,
        model: None,
        max_concurrent: 1,
        enabled: true,
    };
    a = r.e.save_agent(a).unwrap();
    let mut bad = a.clone();
    bad.provider = ProviderId::Antigravity;
    assert!(r.e.save_agent(bad).is_err(), "no dispatch → no agent");
    let mut team = team_templates().remove(0);
    team.roles[1].agent_id = Some(a.id.clone());
    let team = r.e.save_team(team).unwrap();
    let drafts =
        r.e.team_drafts(
            &team.id,
            "Check the API",
            Some("p1".into()),
            true,
            Origin::User,
        )
        .unwrap();
    assert_eq!(drafts.len(), 1);
    assert_eq!(
        drafts[0].scope,
        Scope::ReadOnly,
        "team drafts start read-only"
    );
    assert_eq!(drafts[0].state, TaskState::Draft);
    assert_eq!(r.sp.spawned.load(Ordering::SeqCst), 0);
}

#[test]
fn client_policy_is_verified_and_fails_closed() {
    let r = rig();
    // the client reports exactly the approved read-only access → runs
    let ok = r.e.save_draft(draft("ok", "x"), Origin::User).unwrap();
    let p =
        r.e.plan(std::slice::from_ref(&ok.id), Origin::User)
            .unwrap();
    r.e.execute(&p.token).unwrap();
    assert_eq!(
        wait_for(&r.e, &ok.id, |t| t.state.finished()).state,
        TaskState::Completed
    );
    for (m, why) in [
        ("[fx:badinit]", "orch.pv.tool:Bash"),
        ("[fx:noinit]", "orch.pv.unverified"),
        ("[fx:badtool]", "orch.pv.tool:Bash"),
    ] {
        let t = r.e.save_draft(draft("t", m), Origin::User).unwrap();
        let p = r.e.plan(std::slice::from_ref(&t.id), Origin::User).unwrap();
        r.e.execute(&p.token).unwrap();
        let done = wait_for(&r.e, &t.id, |t| t.state.finished());
        assert_eq!(
            (done.state, done.error),
            (TaskState::Failed, Some(ErrorCategory::PolicyViolation)),
            "{m}"
        );
        let d = r.e.detail(&t.id).unwrap();
        assert!(
            d.events.iter().any(|e| e.kind == "policy" && e.text == why),
            "{m}: {:?}",
            d.events
        );
        assert_ne!(
            d.result.and_then(|x| x.provider_success),
            Some(true),
            "{m}: never counted as success"
        );
    }
}

#[test]
fn check_policy_compares_reported_access() {
    use crate::events::ClientPolicy;
    let cwd = Path::new(r"\\?\C:\Work\proj");
    let good = ClientPolicy {
        tools: Some(vec!["Read".into(), "Grep".into(), "Glob".into()]),
        mode: Some("dontAsk".into()),
        cwd: Some("c:/work/proj/".into()),
        mcp_servers: Some(0),
    };
    let chk =
        |p: &ClientPolicy, sc| crate::engine::check_policy(ProviderId::Claude, sc, cwd, Some(p));
    assert_eq!(chk(&good, Scope::ReadOnly), Ok(()));
    assert_eq!(
        chk(&good, Scope::WorkspaceWrite),
        Err("orch.pv.mode".into()),
        "write task needs acceptEdits"
    );
    let mut b = good.clone();
    b.tools = Some(vec!["Read".into(), "Edit".into()]);
    assert_eq!(
        chk(&b, Scope::ReadOnly),
        Err("orch.pv.tool:Edit".into()),
        "read-only never gets a write tool"
    );
    b = good.clone();
    b.tools = None;
    assert_eq!(chk(&b, Scope::ReadOnly), Err("orch.pv.unverified".into()));
    b = good.clone();
    b.mcp_servers = Some(1);
    assert_eq!(chk(&b, Scope::ReadOnly), Err("orch.pv.mcp".into()));
    b = good.clone();
    b.mcp_servers = None;
    assert_eq!(
        chk(&b, Scope::ReadOnly),
        Err("orch.pv.mcp".into()),
        "not reported = not verified"
    );
    b = good.clone();
    b.cwd = Some(r"C:\Work\other".into());
    assert_eq!(chk(&b, Scope::ReadOnly), Err("orch.pv.cwd".into()));
    b = good.clone();
    b.mode = Some("bypassPermissions".into());
    assert_eq!(chk(&b, Scope::ReadOnly), Err("orch.pv.mode".into()));
    // a provider without a report is never verified
    assert_eq!(
        crate::engine::check_policy(ProviderId::Codex, Scope::ReadOnly, cwd, Some(&good)),
        Err("orch.pv.unverified".into())
    );
    // Codex is not offered for automatic tasks (fail-closed), drafts are refused
    let c = crate::provider::static_caps(ProviderId::Codex);
    assert!(!c.dispatch && c.reason.as_deref() == Some("orch.why.sandboxUnverified"));
    let r = rig();
    let mut d = draft("t", "x");
    d.provider = ProviderId::Codex;
    assert!(matches!(
        r.e.save_draft(d, Origin::User),
        Err(OrchError::Unsupported(_))
    ));
}
