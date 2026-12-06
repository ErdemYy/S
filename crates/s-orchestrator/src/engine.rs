//! The orchestrator. One path for every task:
//! draft (validated) → plan (DAG, provider, executable, workspace, exact prompt → digest) → single-use,
//! time-limited token → execute (digests recomputed: any change is refused) → queue → readiness (dependencies,
//! review / manual gates, limits) → start (digest and executable fingerprint checked again) → runner (structured
//! events, timeout, graceful cancel) → result (exit code + provider result event; changed files from git).
//!
//! Approvals live only in memory: a restart never resumes an approval or re-runs a task with side effects.
use crate::dag::{self, Ready};
use crate::events::{Norm, Parser, sanitize};
use crate::model::*;
use crate::proc::{Out, Spawner};
use crate::provider::{self, Caps, Enforcement, Exe, Launch, LaunchInput};
use s_ai::model::{AiDept, ProviderId};
use s_persistence::Db;
use s_persistence::orchestrator::{DocTable, TaskRow, WorkspaceRow};
use s_security::confirm::{ConfirmError, Confirmations, random_hex};
use s_security::git::{CommitId, TaskBranch, TaskGitRead, VettedRepo};
use s_security::scope::ScopedPath;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub const PLAN_TTL: Duration = Duration::from_secs(600);
pub const WS_TTL: Duration = Duration::from_secs(300);
pub const STOP_TTL: Duration = Duration::from_secs(60);
pub const EVENTS_KEEP: usize = 200;
pub const PATCH_MAX: usize = 512 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrchError {
    Invalid(String),
    NotFound,
    NotAllowed(String),
    Unsupported(String),
    /// the task, prompt, provider, workspace, scope or executable changed after the plan was made
    Stale,
    Token,
    Expired,
    Limit(String),
    Failed(String),
}

impl OrchError {
    pub fn key(&self) -> String {
        match self {
            OrchError::Invalid(f) => format!("orch.e.invalid.{f}"),
            OrchError::NotFound => "orch.e.notFound".into(),
            OrchError::NotAllowed(k)
            | OrchError::Unsupported(k)
            | OrchError::Limit(k)
            | OrchError::Failed(k) => k.clone(),
            OrchError::Stale => "orch.e.stale".into(),
            OrchError::Token => "orch.e.token".into(),
            OrchError::Expired => "orch.e.expired".into(),
        }
    }
}

fn cerr(e: ConfirmError) -> OrchError {
    match e {
        ConfirmError::Expired => OrchError::Expired,
        _ => OrchError::Token,
    }
}

/// A registered project as the shell resolves it now (validated folder; vetted repository proof when it is one).
pub struct ProjectRepo {
    pub name: String,
    pub dir: ScopedPath,
    pub git: Result<(VettedRepo, PathBuf), String>,
}

/// What the shell supplies (other engines' data, S's data folder, the test fixture).
pub trait Host: Send + Sync {
    fn project(&self, id: &str) -> Result<ProjectRepo, String>;
    /// S-owned folder for task worktrees and scratch folders (outside every project)
    fn work_dir(&self) -> PathBuf;
    /// test mode only: the synthetic AI CLI used instead of real executables
    fn fixture(&self) -> Option<PathBuf>;
}

/// Reported to the shell (UI refresh, Island, Timeline, Automation, audit). Never contains prompts or results.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiTaskEvent")]
pub struct Event {
    /// `created` · `planned` · `queued` · `started` · `running` · `waiting` · `completed` · `failed` · `cancelled`
    /// · `interrupted` · `cancelRequested` · `activity` · `rejected` · `invalidated` · `workspace`
    pub kind: String,
    pub task: String,
    pub title: String,
    pub provider: ProviderId,
    pub dept: Option<AiDept>,
    pub project_id: Option<String>,
    pub state: TaskState,
    pub origin: Origin,
}

pub type Sink = Arc<dyn Fn(Event) + Send + Sync>;

/// scheduler decision: task, event kind, new state, waiting reason, error
type Change = (
    String,
    &'static str,
    TaskState,
    Option<String>,
    Option<ErrorCategory>,
);

// ── plan previews ──

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiPlanTask")]
pub struct PlanTask {
    pub id: String,
    pub title: String,
    pub provider: ProviderId,
    pub provider_name: String,
    pub model: Option<String>,
    pub project: Option<String>,
    pub dept: Option<AiDept>,
    /// the exact text sent on stdin
    pub prompt: String,
    pub scope: Scope,
    pub enforced_by: Enforcement,
    pub workspace: Workspace,
    /// i18n keys: what the agent can reach
    pub access: Vec<String>,
    /// the argument list without paths (for transparency)
    pub argv: Vec<String>,
    pub executable: String,
    pub deps: Vec<Dep>,
    pub gate: Gate,
    pub timeout_min: u32,
    pub max_turns: u16,
    pub resume: Option<String>,
    pub warnings: Vec<String>,
    pub synthetic: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiExecPlan")]
pub struct ExecPlan {
    pub token: String,
    pub origin: Origin,
    pub tasks: Vec<PlanTask>,
    /// i18n keys shown once for the whole plan (sharing, usage, cancel behaviour)
    pub notes: Vec<String>,
    pub expires_at: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiWorkspacePlan")]
pub struct WorkspacePlan {
    pub token: String,
    pub task: String,
    pub project: String,
    pub branch: String,
    pub base: String,
    pub folder: String,
    pub notes: Vec<String>,
    pub expires_at: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiStopPlan")]
pub struct StopPlan {
    pub token: String,
    pub task: String,
    pub title: String,
    pub expires_at: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiTaskDetail")]
pub struct Detail {
    pub task: Task,
    pub result: Option<TaskResult>,
    pub events: Vec<LiveEvent>,
    pub project: Option<String>,
    pub dependents: Vec<String>,
    /// can the user stop the task process now (graceful cancel already asked)
    pub can_stop: bool,
    pub can_resume: bool,
    /// copy-only text: how the user can integrate the worktree themselves (S never merges / pushes)
    pub integration: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiDeptState")]
pub struct DeptState {
    pub dept: AiDept,
    pub agents: Vec<String>,
    pub active: Vec<String>,
    pub pending: u32,
    pub awaiting_approval: u32,
    pub completed: u32,
    pub failed: u32,
    /// working = a live task with a recent provider event; idle otherwise (never just "a process exists")
    pub working: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiTaskOverview")]
pub struct Overview {
    pub tasks: Vec<Task>,
    pub providers: Vec<Caps>,
    pub depts: Vec<DeptState>,
    pub active: u32,
    pub awaiting_approval: u32,
    pub waiting_user: u32,
    pub started_24h: u32,
    pub paused: Vec<ProviderId>,
    pub settings: Settings,
    /// persistence unavailable: tasks live only in memory
    pub memory_only: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiConflict")]
pub struct Conflict {
    pub path: String,
    pub tasks: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiReviewCenter")]
pub struct ReviewCenter {
    pub tasks: Vec<Task>,
    pub conflicts: Vec<Conflict>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiDiff")]
pub struct Diff {
    pub patch: String,
    pub truncated: bool,
    pub untracked: Vec<String>,
}

// ── internal state ──

struct StoredPlan {
    origin: Origin,
    items: Vec<(String, String)>,
}

struct WsPlan {
    task: String,
    project_id: String,
    branch: String,
    base: String,
    dir: PathBuf,
}

#[derive(Clone)]
struct WsRec {
    project_id: String,
    dir: PathBuf,
    branch: String,
    base: String,
}

struct RunCtl {
    cancel: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    interrupted_at: Option<Instant>,
}

struct State {
    tasks: HashMap<String, Task>,
    agents: Vec<Agent>,
    teams: Vec<Team>,
    settings: Settings,
    runs: HashMap<String, RunCtl>,
    events: HashMap<String, VecDeque<LiveEvent>>,
    results: HashMap<String, TaskResult>,
    paused: HashSet<ProviderId>,
    ws: HashMap<String, WsRec>,
    /// task → (approved digest, approved executable fingerprint); memory only
    approved: HashMap<String, (String, String)>,
    shutting: bool,
    /// a change arrived since the scheduler's last pass (no lost wake-up while it was busy)
    dirty: bool,
}

/// What a task needs to run (computed for the plan and again at start).
struct Prepared {
    exe: Exe,
    launch: Launch,
    project: Option<String>,
    enforced: Enforcement,
    digest: String,
}

pub struct Engine {
    db: Option<Arc<Db>>,
    host: Arc<dyn Host>,
    spawner: Arc<dyn Spawner>,
    sink: Sink,
    st: Arc<Mutex<State>>,
    wake: Arc<Condvar>,
    plans: Confirmations<StoredPlan>,
    ws_plans: Confirmations<WsPlan>,
    stop_plans: Confirmations<String>,
    clear_plans: Confirmations<usize>,
    versions: Mutex<HashMap<String, Option<String>>>,
    grace: Duration,
    scheduler: Mutex<Option<std::thread::JoinHandle<()>>>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as f64)
        .unwrap_or(0.0)
}

fn new_id(prefix: &str) -> String {
    format!("{prefix}{}", random_hex(8))
}

fn text_ok(s: &str, min: usize, max: usize) -> bool {
    let n = s.chars().count();
    // a required text must have visible content (whitespace only is empty)
    (min == 0 || !s.trim().is_empty())
        && n >= min
        && n <= max
        && !s.chars().any(|c| c.is_control() && c != '\n' && c != '\t')
}

pub fn sha256_hex(data: &[u8]) -> String {
    #[cfg(windows)]
    {
        use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
        let mut out = [0u8; 32];
        // SAFETY: pseudo-handle algorithm, output buffer of the exact digest size
        let st = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut out) };
        if st.is_ok() {
            return out.iter().map(|b| format!("{b:02x}")).collect();
        }
    }
    // non-Windows / failure: FNV-1a 64 over the data twice (tests only; S ships on Windows)
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in data.iter().chain(data.iter().rev()) {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

impl Engine {
    pub fn new(
        db: Option<Arc<Db>>,
        host: Arc<dyn Host>,
        spawner: Arc<dyn Spawner>,
        sink: Sink,
    ) -> Arc<Self> {
        Self::with_grace(db, host, spawner, sink, Duration::from_secs(10))
    }

    /// `grace`: how long a task gets to stop after Ctrl+C before the user may stop its process (tests: short).
    pub fn with_grace(
        db: Option<Arc<Db>>,
        host: Arc<dyn Host>,
        spawner: Arc<dyn Spawner>,
        sink: Sink,
        grace: Duration,
    ) -> Arc<Self> {
        let e = Arc::new(Engine {
            db,
            host,
            spawner,
            sink,
            st: Arc::new(Mutex::new(State {
                tasks: HashMap::new(),
                agents: Vec::new(),
                teams: Vec::new(),
                settings: Settings {
                    limits: Limits::default(),
                    privacy: Privacy::default(),
                },
                runs: HashMap::new(),
                events: HashMap::new(),
                results: HashMap::new(),
                paused: HashSet::new(),
                ws: HashMap::new(),
                approved: HashMap::new(),
                shutting: false,
                dirty: true,
            })),
            wake: Arc::new(Condvar::new()),
            plans: Confirmations::new(PLAN_TTL),
            ws_plans: Confirmations::new(WS_TTL),
            stop_plans: Confirmations::new(STOP_TTL),
            clear_plans: Confirmations::new(STOP_TTL),
            versions: Mutex::new(HashMap::new()),
            grace,
            scheduler: Mutex::new(None),
        });
        e.load();
        let me = e.clone();
        let h = std::thread::Builder::new()
            .name("s-orch-scheduler".into())
            .spawn(move || me.scheduler_loop())
            .ok();
        *lock(&e.scheduler) = h;
        e
    }

    // ── persistence ──

    fn load(&self) {
        let Some(db) = &self.db else { return };
        let mut st = lock(&self.st);
        if let Ok(Some(v)) = db.orch_setting_get("settings")
            && let Ok(s) = serde_json::from_str::<Settings>(&v)
            && validate_settings(&s).is_ok()
        {
            st.settings = s;
        }
        let _ =
            db.orch_prune(now_ms() as i64 - st.settings.privacy.retention_days as i64 * 86_400_000);
        for (_, js) in db.orch_doc_list(DocTable::Agents).unwrap_or_default() {
            if let Ok(a) = serde_json::from_str::<Agent>(&js)
                && validate_agent(&a).is_ok()
            {
                st.agents.push(a);
            }
        }
        for (_, js) in db.orch_doc_list(DocTable::Teams).unwrap_or_default() {
            if let Ok(t) = serde_json::from_str::<Team>(&js)
                && validate_team_shape(&t).is_ok()
            {
                st.teams.push(t);
            }
        }
        for w in db.orch_ws_list().unwrap_or_default() {
            if TaskBranch::parse(&w.branch).is_some() && CommitId::parse(&w.base).is_some() {
                st.ws.insert(
                    w.task_id,
                    WsRec {
                        project_id: w.project_id,
                        dir: PathBuf::from(w.dir),
                        branch: w.branch,
                        base: w.base,
                    },
                );
            }
        }
        let mut recovered = Vec::new();
        for r in db.orch_task_list().unwrap_or_default() {
            let Ok(mut t) = serde_json::from_str::<Task>(&r.json) else {
                continue;
            };
            if t.id != r.id || !valid_id(&t.id, "tk") {
                continue;
            }
            // S restarted: nothing resumes on its own
            if t.state.live() || t.state == TaskState::PreparingWorkspace {
                t.state = TaskState::Interrupted;
                t.error = Some(ErrorCategory::Interrupted);
                t.ended_at = Some(now_ms());
                t.waiting = None;
                recovered.push(t.id.clone());
            } else if t.state.pending_run() || t.state == TaskState::AwaitingApproval {
                t.state = TaskState::Draft;
                t.approval = ApprovalState::Expired;
                t.waiting = None;
                recovered.push(t.id.clone());
            }
            if let Ok(Some(js)) = db.orch_result_get(&t.id)
                && let Ok(res) = serde_json::from_str::<TaskResult>(&js)
            {
                st.results.insert(t.id.clone(), res);
            }
            st.tasks.insert(t.id.clone(), t);
        }
        // dependency edges stored separately must agree with the documents
        let ids: HashSet<String> = st.tasks.keys().cloned().collect();
        for t in st.tasks.values_mut() {
            t.deps.retain(|d| ids.contains(&d.task));
        }
        for id in recovered {
            if let Some(t) = st.tasks.get(&id).cloned() {
                self.persist(&st, &t);
            }
        }
    }

    fn persist(&self, st: &State, t: &Task) {
        let Some(db) = &self.db else { return };
        let mut doc = t.clone();
        if !st.settings.privacy.keep_content {
            doc.objective.clear();
            doc.instructions.clear();
            doc.last_event = None;
            doc.content_dropped = true;
        }
        let Ok(js) = serde_json::to_string(&doc) else {
            return;
        };
        let deps: Vec<(String, String)> = t
            .deps
            .iter()
            .map(|d| (d.task.clone(), d.kind.as_str().to_string()))
            .collect();
        let _ = db.orch_task_put(
            &TaskRow {
                id: t.id.clone(),
                project_id: t.project_id.clone(),
                provider: t.provider.as_str().into(),
                state: t.state.as_str().into(),
                created_at: t.created_at as i64,
                updated_at: t.updated_at as i64,
                started_at: t.started_at.map(|x| x as i64),
                json: js,
            },
            &deps,
        );
    }

    fn persist_result(&self, st: &State, id: &str, r: &TaskResult) {
        let Some(db) = &self.db else { return };
        let mut doc = r.clone();
        if !st.settings.privacy.keep_content {
            doc.summary.clear();
        }
        if !st.settings.privacy.keep_events {
            doc.events.clear();
        }
        if let Ok(js) = serde_json::to_string(&doc) {
            let _ = db.orch_result_put(id, &js, now_ms() as i64);
        }
    }

    fn emit(&self, kind: &str, t: &Task) {
        (self.sink)(Event {
            kind: kind.into(),
            task: t.id.clone(),
            title: t.title.clone(),
            provider: t.provider,
            dept: t.dept,
            project_id: t.project_id.clone(),
            state: t.state,
            origin: t.origin,
        });
    }

    /// Wake the scheduler; the flag survives a notification sent while it was not waiting.
    fn poke(&self) {
        lock(&self.st).dirty = true;
        self.wake.notify_all();
    }

    fn update(&self, id: &str, kind: &str, f: impl FnOnce(&mut Task)) -> Option<Task> {
        let mut st = lock(&self.st);
        let t = st.tasks.get_mut(id)?;
        f(t);
        t.updated_at = now_ms();
        let t = t.clone();
        self.persist(&st, &t);
        drop(st);
        self.emit(kind, &t);
        self.poke();
        Some(t)
    }

    // ── providers ──

    /// The executable S would run for `p` (fixture in test mode), with its version gate.
    fn exe(&self, p: ProviderId) -> Result<Exe, OrchError> {
        if !provider::dispatchable(p) {
            return Err(OrchError::Unsupported("orch.why.noOfficialDispatch".into()));
        }
        if let Some(f) = self.host.fixture() {
            let fp =
                provider::vet(&f).ok_or(OrchError::Unsupported("orch.why.notInstalled".into()))?;
            return Ok(Exe {
                path: f,
                fingerprint: fp,
                version: Some("fixture".into()),
                synthetic: true,
            });
        }
        let (path, fp) = provider::candidates(p)
            .into_iter()
            .find_map(|c| provider::vet(&c).map(|fp| (c, fp)))
            .ok_or(OrchError::Unsupported("orch.why.notInstalled".into()))?;
        let key = format!("{}|{fp}", path.display());
        let cached = lock(&self.versions).get(&key).cloned();
        let version = match cached {
            Some(v) => v,
            None => {
                let v = self.spawner.version(&path);
                lock(&self.versions).insert(key, v.clone());
                v
            }
        };
        let ok = version
            .as_deref()
            .and_then(provider::parse_version)
            .is_some_and(|v| v >= provider::min_version(p));
        if !ok {
            return Err(OrchError::Unsupported("orch.why.updateRequired".into()));
        }
        Ok(Exe {
            path,
            fingerprint: fp,
            version,
            synthetic: false,
        })
    }

    pub fn caps(&self) -> Vec<Caps> {
        ProviderId::ALL
            .into_iter()
            .map(|p| {
                let mut c = provider::static_caps(p);
                if provider::dispatchable(p) {
                    match self.exe(p) {
                        Ok(x) => {
                            c.installed = true;
                            c.synthetic = x.synthetic;
                            c.executable =
                                x.path.file_name().map(|n| n.to_string_lossy().into_owned());
                            c.version = x.version;
                        }
                        Err(e) => {
                            c.installed = e.key() == "orch.why.updateRequired";
                            c.dispatch = false;
                            c.level = if c.installed {
                                provider::SupportLevel::LaunchOnly
                            } else {
                                provider::SupportLevel::None
                            };
                            c.reason = Some(e.key());
                        }
                    }
                } else {
                    c.installed =
                        s_ai::detect::detect(p).install == s_ai::model::AiInstallState::Installed;
                    if !c.installed && c.level == provider::SupportLevel::LaunchOnly {
                        c.level = provider::SupportLevel::None;
                        c.reason = Some("orch.why.notInstalled".into());
                    }
                }
                c
            })
            .collect()
    }

    // ── settings ──

    pub fn settings(&self) -> Settings {
        lock(&self.st).settings.clone()
    }

    pub fn set_settings(&self, s: Settings) -> Result<Settings, OrchError> {
        validate_settings(&s)?;
        let mut st = lock(&self.st);
        st.settings = s.clone();
        if let Some(db) = &self.db
            && let Ok(js) = serde_json::to_string(&s)
        {
            let _ = db.orch_setting_put("settings", &js);
        }
        // switching content keeping off drops stored content now
        let tasks: Vec<Task> = st.tasks.values().cloned().collect();
        for t in &tasks {
            self.persist(&st, t);
        }
        let results: Vec<(String, TaskResult)> = st
            .results
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        for (k, r) in &results {
            self.persist_result(&st, k, r);
        }
        drop(st);
        self.poke();
        Ok(s)
    }

    /// Resume a provider paused after a real rate-limit / quota error (the user's explicit choice; no auto retry).
    pub fn unpause(&self, p: ProviderId) {
        lock(&self.st).paused.remove(&p);
        self.poke();
    }

    // ── agents & teams ──

    pub fn agents(&self) -> Vec<Agent> {
        lock(&self.st).agents.clone()
    }

    pub fn save_agent(&self, mut a: Agent) -> Result<Agent, OrchError> {
        if a.id.is_empty() {
            a.id = new_id("ag");
        }
        validate_agent(&a)?;
        let mut st = lock(&self.st);
        match st.agents.iter_mut().find(|x| x.id == a.id) {
            Some(x) => *x = a.clone(),
            None => {
                if st.agents.len() >= s_persistence::orchestrator::AGENTS_MAX as usize {
                    return Err(OrchError::Limit("orch.e.tooManyAgents".into()));
                }
                st.agents.push(a.clone())
            }
        }
        if let Some(db) = &self.db
            && let Ok(js) = serde_json::to_string(&a)
        {
            let _ = db.orch_doc_put(DocTable::Agents, &a.id, &js, now_ms() as i64);
        }
        Ok(a)
    }

    pub fn remove_agent(&self, id: &str) -> Result<(), OrchError> {
        let mut st = lock(&self.st);
        let before = st.agents.len();
        st.agents.retain(|a| a.id != id);
        if st.agents.len() == before {
            return Err(OrchError::NotFound);
        }
        for t in st.teams.iter_mut() {
            for r in t.roles.iter_mut() {
                if r.agent_id.as_deref() == Some(id) {
                    r.agent_id = None;
                }
            }
        }
        if let Some(db) = &self.db {
            let _ = db.orch_doc_delete(DocTable::Agents, id);
            for t in &st.teams {
                if let Ok(js) = serde_json::to_string(t) {
                    let _ = db.orch_doc_put(DocTable::Teams, &t.id, &js, now_ms() as i64);
                }
            }
        }
        Ok(())
    }

    pub fn teams(&self) -> Vec<Team> {
        lock(&self.st).teams.clone()
    }

    pub fn save_team(&self, mut t: Team) -> Result<Team, OrchError> {
        if t.id.is_empty() {
            t.id = new_id("tm");
        }
        validate_team_shape(&t)?;
        let mut st = lock(&self.st);
        for r in &t.roles {
            if let Some(a) = &r.agent_id
                && !st.agents.iter().any(|x| &x.id == a)
            {
                return Err(OrchError::Invalid("agent".into()));
            }
        }
        match st.teams.iter_mut().find(|x| x.id == t.id) {
            Some(x) => *x = t.clone(),
            None => {
                if st.teams.len() >= s_persistence::orchestrator::TEAMS_MAX as usize {
                    return Err(OrchError::Limit("orch.e.tooManyTeams".into()));
                }
                st.teams.push(t.clone())
            }
        }
        if let Some(db) = &self.db
            && let Ok(js) = serde_json::to_string(&t)
        {
            let _ = db.orch_doc_put(DocTable::Teams, &t.id, &js, now_ms() as i64);
        }
        Ok(t)
    }

    pub fn remove_team(&self, id: &str) -> Result<(), OrchError> {
        let mut st = lock(&self.st);
        let before = st.teams.len();
        st.teams.retain(|a| a.id != id);
        if st.teams.len() == before {
            return Err(OrchError::NotFound);
        }
        if let Some(db) = &self.db {
            let _ = db.orch_doc_delete(DocTable::Teams, id);
        }
        Ok(())
    }

    /// Drafts for every role of a team (one per role with an enabled agent), sequential by default:
    /// role N depends on role N-1 when `sequential`. Nothing runs until the user approves the plan.
    pub fn team_drafts(
        &self,
        team_id: &str,
        objective: &str,
        project_id: Option<String>,
        sequential: bool,
        origin: Origin,
    ) -> Result<Vec<Task>, OrchError> {
        let (team, agents) = {
            let st = lock(&self.st);
            let t = st
                .teams
                .iter()
                .find(|t| t.id == team_id)
                .cloned()
                .ok_or(OrchError::NotFound)?;
            (t, st.agents.clone())
        };
        let mut out = Vec::new();
        let mut prev: Option<String> = None;
        for r in &team.roles {
            let Some(a) = r
                .agent_id
                .as_ref()
                .and_then(|id| agents.iter().find(|a| &a.id == id && a.enabled))
            else {
                continue;
            };
            let t = self.save_draft(
                Draft {
                    id: None,
                    title: format!("{} — {}", team.name, r.role)
                        .chars()
                        .take(TITLE_MAX)
                        .collect(),
                    objective: objective.chars().take(OBJECTIVE_MAX).collect(),
                    instructions: format!("Role: {}\n\n{}", r.role, objective)
                        .chars()
                        .take(INSTRUCTIONS_MAX)
                        .collect(),
                    provider: a.provider,
                    agent_id: Some(a.id.clone()),
                    model: a.model.clone(),
                    project_id: project_id.clone(),
                    dept: Some(a.dept),
                    task_type: r.task_type,
                    scope: Scope::ReadOnly,
                    deps: match (&prev, sequential) {
                        (Some(p), true) => vec![Dep {
                            task: p.clone(),
                            kind: DepKind::AfterSuccess,
                        }],
                        _ => Vec::new(),
                    },
                    gate: Gate::Auto,
                    max_minutes: 0,
                },
                origin,
            )?;
            prev = Some(t.id.clone());
            out.push(t);
        }
        if out.is_empty() {
            return Err(OrchError::Invalid("teamAgents".into()));
        }
        Ok(out)
    }

    // ── drafts ──

    pub fn save_draft(&self, d: Draft, origin: Origin) -> Result<Task, OrchError> {
        if !text_ok(&d.title, 1, TITLE_MAX) {
            return Err(OrchError::Invalid("title".into()));
        }
        if !text_ok(&d.objective, 0, OBJECTIVE_MAX) {
            return Err(OrchError::Invalid("objective".into()));
        }
        if !text_ok(&d.instructions, 1, INSTRUCTIONS_MAX) {
            return Err(OrchError::Invalid("instructions".into()));
        }
        if d.model.as_deref().is_some_and(|m| !valid_model(m)) {
            return Err(OrchError::Invalid("model".into()));
        }
        if d.deps.len() > dag::DEPS_MAX {
            return Err(OrchError::Invalid("deps".into()));
        }
        // a task can only be drafted for a provider S can dispatch through an official interface
        if !provider::dispatchable(d.provider) {
            return Err(OrchError::Unsupported("orch.why.noOfficialDispatch".into()));
        }
        let caps = provider::static_caps(d.provider);
        if d.scope == Scope::WorkspaceWrite {
            if caps.workspace_write == Enforcement::NotEnforced {
                return Err(OrchError::Unsupported("orch.why.writeNotEnforced".into()));
            }
            if d.project_id.is_none() {
                return Err(OrchError::Invalid("project".into()));
            }
        }
        if let Some(p) = &d.project_id {
            self.host
                .project(p)
                .map_err(|_| OrchError::Invalid("project".into()))?;
        }
        let mut st = lock(&self.st);
        let max_min = st.settings.limits.max_minutes;
        let minutes = if d.max_minutes == 0 {
            max_min
        } else {
            d.max_minutes
        };
        if minutes == 0 || minutes > max_min {
            return Err(OrchError::Invalid("maxMinutes".into()));
        }
        if let Some(a) = &d.agent_id {
            let ag = st
                .agents
                .iter()
                .find(|x| &x.id == a)
                .ok_or(OrchError::Invalid("agent".into()))?;
            if ag.provider != d.provider {
                return Err(OrchError::Invalid("agent".into()));
            }
        }
        let id = match &d.id {
            Some(id) => {
                if !valid_id(id, "tk") {
                    return Err(OrchError::Invalid("id".into()));
                }
                let t = st.tasks.get(id).ok_or(OrchError::NotFound)?;
                if !t.state.editable() {
                    return Err(OrchError::NotAllowed("orch.e.notEditable".into()));
                }
                id.clone()
            }
            None => {
                if st.tasks.len() >= s_persistence::orchestrator::TASKS_MAX as usize {
                    return Err(OrchError::Limit("orch.e.tooManyTasks".into()));
                }
                new_id("tk")
            }
        };
        let mut seen = HashSet::new();
        for dep in &d.deps {
            if dep.task == id || !seen.insert(dep.task.clone()) || !st.tasks.contains_key(&dep.task)
            {
                return Err(OrchError::Invalid("deps".into()));
            }
        }
        if dag::creates_cycle(&id, &d.deps, &st.tasks) {
            return Err(OrchError::Invalid("cycle".into()));
        }
        let now = now_ms();
        let prev = st.tasks.get(&id).cloned();
        let workspace = match (&prev, d.scope) {
            (Some(p), Scope::WorkspaceWrite) if p.project_id == d.project_id => p.workspace.clone(),
            (_, Scope::ReadOnly) => d.project_id.as_ref().map(|_| Workspace::Project),
            _ => None,
        };
        let invalidated = prev.as_ref().is_some_and(|p| {
            matches!(p.approval, ApprovalState::Pending | ApprovalState::Approved)
        });
        let t = Task {
            id: id.clone(),
            title: d.title,
            objective: d.objective,
            instructions: d.instructions,
            provider: d.provider,
            agent_id: d.agent_id,
            model: d.model,
            project_id: d.project_id,
            dept: d.dept.or(Some(d.task_type.default_dept())),
            task_type: d.task_type,
            scope: d.scope,
            deps: d.deps,
            gate: d.gate,
            max_minutes: minutes,
            state: TaskState::Draft,
            approval: if invalidated {
                ApprovalState::Invalidated
            } else {
                ApprovalState::NotRequested
            },
            version: prev.as_ref().map(|p| p.version + 1).unwrap_or(1),
            origin: prev.as_ref().map(|p| p.origin).unwrap_or(origin),
            workspace,
            resume_session: prev.as_ref().and_then(|p| p.resume_session.clone()),
            // strictly increasing: creation order decides queue order even within one millisecond
            created_at: prev.as_ref().map(|p| p.created_at).unwrap_or_else(|| {
                let last = st.tasks.values().map(|x| x.created_at).fold(0.0, f64::max);
                if now > last { now } else { last + 1.0 }
            }),
            updated_at: now,
            started_at: None,
            ended_at: None,
            session_id: None,
            exit_code: None,
            error: None,
            usage: None,
            review: None,
            released: false,
            cancel_requested: false,
            waiting: None,
            last_event: None,
            last_event_at: None,
            content_dropped: false,
        };
        st.approved.remove(&id);
        st.tasks.insert(id, t.clone());
        self.persist(&st, &t);
        drop(st);
        self.emit(
            if prev.is_some() {
                "invalidated"
            } else {
                "created"
            },
            &t,
        );
        Ok(t)
    }

    pub fn delete_draft(&self, id: &str) -> Result<(), OrchError> {
        let mut st = lock(&self.st);
        let t = st.tasks.get(id).ok_or(OrchError::NotFound)?;
        if !(t.state.editable() || t.state.finished()) {
            return Err(OrchError::NotAllowed("orch.e.notEditable".into()));
        }
        if st
            .tasks
            .values()
            .any(|x| !x.state.finished() && x.deps.iter().any(|d| d.task == id))
        {
            return Err(OrchError::NotAllowed("orch.e.hasDependents".into()));
        }
        st.tasks.remove(id);
        st.results.remove(id);
        st.events.remove(id);
        st.ws.remove(id);
        for t in st.tasks.values_mut() {
            t.deps.retain(|d| d.task != id);
        }
        if let Some(db) = &self.db {
            let _ = db.orch_task_delete(id);
        }
        Ok(())
    }

    /// Copy a finished task into a new draft (the user's explicit "recreate"; never automatic).
    pub fn recreate(&self, id: &str, resume: bool) -> Result<Task, OrchError> {
        let t = lock(&self.st)
            .tasks
            .get(id)
            .cloned()
            .ok_or(OrchError::NotFound)?;
        if !t.state.finished() {
            return Err(OrchError::NotAllowed("orch.e.notFinished".into()));
        }
        if resume && t.session_id.as_deref().is_none_or(|s| !valid_session(s)) {
            return Err(OrchError::Unsupported("orch.e.noSession".into()));
        }
        if t.content_dropped && !resume {
            return Err(OrchError::NotAllowed("orch.e.contentDropped".into()));
        }
        let mut nt = self.save_draft(
            Draft {
                id: None,
                title: t.title.clone(),
                objective: t.objective.clone(),
                instructions: if resume {
                    "Continue the previous task and report the result.".into()
                } else {
                    t.instructions.clone()
                },
                provider: t.provider,
                agent_id: t.agent_id.clone(),
                model: t.model.clone(),
                project_id: t.project_id.clone(),
                dept: t.dept,
                task_type: t.task_type,
                scope: Scope::ReadOnly,
                deps: Vec::new(),
                gate: Gate::Auto,
                max_minutes: t.max_minutes,
            },
            Origin::User,
        )?;
        if resume {
            nt = self
                .update(&nt.id, "created", |x| {
                    x.resume_session = t.session_id.clone()
                })
                .ok_or(OrchError::NotFound)?;
        }
        Ok(nt)
    }

    // ── reads ──

    pub fn overview(&self) -> Overview {
        let caps = self.caps();
        let started_24h = self
            .db
            .as_ref()
            .and_then(|d| d.orch_started_since(now_ms() as i64 - 86_400_000).ok())
            .unwrap_or_else(|| {
                let cut = now_ms() - 86_400_000.0;
                lock(&self.st)
                    .tasks
                    .values()
                    .filter(|t| t.started_at.is_some_and(|s| s >= cut))
                    .count() as i64
            }) as u32;
        let st = lock(&self.st);
        let mut tasks: Vec<Task> = st.tasks.values().cloned().collect();
        tasks.sort_by(|a, b| b.created_at.total_cmp(&a.created_at));
        let count = |f: &dyn Fn(&Task) -> bool| tasks.iter().filter(|t| f(t)).count() as u32;
        Overview {
            active: count(&|t| t.state.live()),
            awaiting_approval: count(&|t| t.state == TaskState::AwaitingApproval),
            waiting_user: count(&|t| t.state == TaskState::WaitingForUser),
            depts: depts(&st),
            started_24h,
            paused: st.paused.iter().copied().collect(),
            settings: st.settings.clone(),
            memory_only: self.db.is_none(),
            providers: caps,
            tasks,
        }
    }

    /// Cheap snapshot of unfinished tasks (Island, Home, Atlas): no executable or version checks.
    pub fn open_tasks(&self) -> Vec<Task> {
        let mut v: Vec<Task> = lock(&self.st)
            .tasks
            .values()
            .filter(|t| !t.state.finished() && t.state != TaskState::Draft)
            .cloned()
            .collect();
        v.sort_by(|a, b| b.updated_at.total_cmp(&a.updated_at));
        v
    }

    pub fn task(&self, id: &str) -> Option<Task> {
        lock(&self.st).tasks.get(id).cloned()
    }

    pub fn detail(&self, id: &str) -> Result<Detail, OrchError> {
        let st = lock(&self.st);
        let t = st.tasks.get(id).cloned().ok_or(OrchError::NotFound)?;
        let run = st.runs.get(id);
        let can_stop = run.is_some_and(|r| {
            r.interrupted_at
                .is_some_and(|at| at.elapsed() >= self.grace)
        });
        let integration = match (&t.workspace, st.ws.get(id)) {
            (Some(Workspace::Worktree { branch, base, .. }), Some(_)) => vec![
                "orch.int.review".into(),
                format!("git diff {} -- .", &base[..12.min(base.len())]),
                "orch.int.commitYourself".into(),
                format!("git merge --no-ff {branch}"),
                "orch.int.neverAutomatic".into(),
            ],
            _ => Vec::new(),
        };
        Ok(Detail {
            result: st.results.get(id).cloned(),
            events: st
                .events
                .get(id)
                .map(|q| q.iter().cloned().collect())
                .unwrap_or_default(),
            project: None,
            dependents: st
                .tasks
                .values()
                .filter(|x| x.deps.iter().any(|d| d.task == id))
                .map(|x| x.id.clone())
                .collect(),
            can_stop,
            can_resume: t.state.finished()
                && t.session_id.as_deref().is_some_and(valid_session)
                && provider::static_caps(t.provider).resume,
            integration,
            task: t,
        })
        .map(|mut d| {
            if let Some(p) = d.task.project_id.as_deref() {
                d.project = self.host.project(p).ok().map(|r| r.name);
            }
            d
        })
    }

    pub fn review_center(&self) -> ReviewCenter {
        let st = lock(&self.st);
        let mut tasks: Vec<Task> = st
            .tasks
            .values()
            .filter(|t| t.state == TaskState::Completed || t.state == TaskState::Failed)
            .filter(|t| t.state == TaskState::Completed || st.results.contains_key(&t.id))
            .cloned()
            .collect();
        tasks.sort_by(|a, b| {
            b.ended_at
                .unwrap_or(0.0)
                .total_cmp(&a.ended_at.unwrap_or(0.0))
        });
        // the same file changed by more than one not-rejected task of the same project
        let mut by: HashMap<(String, String), Vec<String>> = HashMap::new();
        for t in &tasks {
            if t.review == Some(ReviewState::Rejected) {
                continue;
            }
            let (Some(p), Some(r)) = (&t.project_id, st.results.get(&t.id)) else {
                continue;
            };
            for f in &r.changed_files {
                by.entry((p.clone(), f.path.clone()))
                    .or_default()
                    .push(t.id.clone());
            }
        }
        let mut conflicts: Vec<Conflict> = by
            .into_iter()
            .filter(|(_, v)| v.len() > 1)
            .map(|((_, path), tasks)| Conflict { path, tasks })
            .collect();
        conflicts.sort_by(|a, b| a.path.cmp(&b.path));
        ReviewCenter { tasks, conflicts }
    }

    pub fn set_review(&self, id: &str, r: ReviewState) -> Result<Task, OrchError> {
        let t = self.task(id).ok_or(OrchError::NotFound)?;
        if !t.state.finished() {
            return Err(OrchError::NotAllowed("orch.e.notFinished".into()));
        }
        self.update(id, "reviewed", |x| x.review = Some(r))
            .ok_or(OrchError::NotFound)
    }

    /// The user's Start on a manual gate.
    pub fn release(&self, id: &str) -> Result<Task, OrchError> {
        let t = self.task(id).ok_or(OrchError::NotFound)?;
        if t.gate != Gate::Manual || !t.state.pending_run() {
            return Err(OrchError::NotAllowed("orch.e.notGated".into()));
        }
        self.update(id, "queued", |x| x.released = true)
            .ok_or(OrchError::NotFound)
    }

    // ── plans ──

    fn cwd_for(&self, t: &Task) -> Result<(PathBuf, bool, Option<String>), OrchError> {
        match (&t.project_id, t.scope) {
            (Some(p), Scope::WorkspaceWrite) => {
                let ws = lock(&self.st)
                    .ws
                    .get(&t.id)
                    .cloned()
                    .ok_or(OrchError::NotAllowed("orch.e.workspaceRequired".into()))?;
                if &ws.project_id != p {
                    return Err(OrchError::Stale);
                }
                let repo = self
                    .host
                    .project(p)
                    .map_err(|_| OrchError::Failed("orch.err.workspaceUnavailable".into()))?;
                let (_, common) = repo
                    .git
                    .map_err(|_| OrchError::Unsupported("orch.why.gitUnvetted".into()))?;
                self.vet_worktree(&ws.dir, &common)?;
                Ok((ws.dir, true, Some(repo.name)))
            }
            (Some(p), Scope::ReadOnly) => {
                let repo = self
                    .host
                    .project(p)
                    .map_err(|_| OrchError::Failed("orch.err.workspaceUnavailable".into()))?;
                Ok((
                    repo.dir.as_path().to_path_buf(),
                    repo.git.is_ok(),
                    Some(repo.name),
                ))
            }
            (None, Scope::ReadOnly) => Ok((
                self.host.work_dir().join("scratch").join(&t.id),
                false,
                None,
            )),
            (None, Scope::WorkspaceWrite) => Err(OrchError::Invalid("project".into())),
        }
    }

    /// The worktree folder is S's own (under `work_dir/worktrees`), a real directory whose `.git` file points into
    /// the project's repository, and that repository's config is still vetted.
    fn vet_worktree(&self, dir: &Path, common: &Path) -> Result<VettedRepo, OrchError> {
        let root = self.host.work_dir().join("worktrees");
        let canon_root = s_security::scope::canonical(&root).map_err(|_| OrchError::Stale)?;
        let sp = ScopedPath::new(dir, std::slice::from_ref(&canon_root))
            .map_err(|_| OrchError::Stale)?;
        let dotgit = sp.as_path().join(".git");
        let m = std::fs::symlink_metadata(&dotgit).map_err(|_| OrchError::Stale)?;
        if !m.is_file() || s_security::scope::is_reparse_point(&m) || m.len() > 4096 {
            return Err(OrchError::Stale);
        }
        let text = std::fs::read_to_string(&dotgit).map_err(|_| OrchError::Stale)?;
        let gd = text
            .lines()
            .find_map(|l| l.strip_prefix("gitdir:"))
            .map(|s| PathBuf::from(s.trim()))
            .ok_or(OrchError::Stale)?;
        let common_c = s_security::scope::canonical(common).map_err(|_| OrchError::Stale)?;
        let gd =
            ScopedPath::new(&gd, &[common_c.join("worktrees")]).map_err(|_| OrchError::Stale)?;
        s_security::git::vet_repo(gd.as_path(), &common_c)
            .map_err(|_| OrchError::Unsupported("orch.why.gitUnvetted".into()))
    }

    fn prepare(&self, t: &Task, limits: &Limits) -> Result<Prepared, OrchError> {
        let exe = self.exe(t.provider)?;
        let (cwd, git, project) = self.cwd_for(t)?;
        let prompt = provider::compose_prompt(t.scope, &t.title, &t.objective, &t.instructions);
        let launch = provider::build(&LaunchInput {
            provider: t.provider,
            scope: t.scope,
            cwd: &cwd,
            prompt: &prompt,
            model: t.model.as_deref(),
            resume: t.resume_session.as_deref(),
            max_turns: limits.max_turns,
            git,
        })
        .map_err(|f| match f {
            "git" => OrchError::Unsupported("orch.why.gitRequired".into()),
            f => OrchError::Invalid(f.into()),
        })?;
        let caps = provider::static_caps(t.provider);
        let enforced = match t.scope {
            Scope::ReadOnly => caps.read_only,
            Scope::WorkspaceWrite => caps.workspace_write,
        };
        if enforced == Enforcement::NotEnforced {
            return Err(OrchError::Unsupported("orch.why.noEnforceableScope".into()));
        }
        let ws = lock(&self.st).ws.get(&t.id).cloned();
        let identity = serde_json::json!([
            t.id,
            t.version,
            prompt,
            t.provider.as_str(),
            t.model,
            t.project_id,
            cwd.to_string_lossy(),
            ws.as_ref().map(|w| (&w.branch, &w.base)),
            t.scope,
            exe.path.to_string_lossy(),
            exe.fingerprint,
            t.deps,
            t.gate,
            t.max_minutes,
            limits.max_turns,
            t.resume_session,
        ]);
        let digest = sha256_hex(identity.to_string().as_bytes());
        Ok(Prepared {
            exe,
            launch,
            project,
            enforced,
            digest,
        })
    }

    /// Build the approval plan for `ids` (one task or a dependency group). Nothing runs before `execute`.
    pub fn plan(&self, ids: &[String], origin: Origin) -> Result<ExecPlan, OrchError> {
        let (tasks, limits, started) = {
            let st = lock(&self.st);
            if st.shutting {
                return Err(OrchError::NotAllowed("orch.e.shutting".into()));
            }
            let order = dag::validate(ids, &st.tasks, st.settings.limits.max_chain_depth as usize)
                .map_err(|e| OrchError::Invalid(e.key().trim_start_matches("orch.dag.").into()))?;
            let mut v = Vec::new();
            for id in &order {
                let t = st.tasks.get(id).cloned().ok_or(OrchError::NotFound)?;
                if !matches!(t.state, TaskState::Draft | TaskState::AwaitingApproval) {
                    return Err(OrchError::NotAllowed("orch.e.notDraft".into()));
                }
                if t.content_dropped {
                    return Err(OrchError::NotAllowed("orch.e.contentDropped".into()));
                }
                v.push(t);
            }
            let started = st
                .tasks
                .values()
                .filter(|t| t.started_at.is_some_and(|s| s >= now_ms() - 86_400_000.0))
                .count();
            (v, st.settings.limits.clone(), started)
        };
        if started + tasks.len() > limits.daily_tasks as usize {
            return Err(OrchError::Limit("orch.e.dailyLimit".into()));
        }
        let mut out = Vec::new();
        let mut items = Vec::new();
        for t in &tasks {
            let p = self.prepare(t, &limits)?;
            let mut warnings = vec![match t.provider {
                ProviderId::Claude => "orch.w.usageClaude".to_string(),
                _ => "orch.w.usageCodex".to_string(),
            }];
            if p.enforced == Enforcement::ProviderSandbox {
                warnings.push("orch.w.sandboxUnverified".into());
            }
            if t.scope == Scope::WorkspaceWrite {
                warnings.push("orch.w.worktreeNotSandbox".into());
            }
            if t.origin != Origin::User {
                warnings.push("orch.w.proposedBy".into());
            }
            if p.exe.synthetic {
                warnings.push("orch.w.synthetic".into());
            }
            let access = match (t.scope, &t.project_id) {
                (Scope::ReadOnly, Some(_)) => {
                    vec!["orch.a.readProject".into(), "orch.a.noCommands".into()]
                }
                (Scope::ReadOnly, None) => {
                    vec!["orch.a.emptyFolder".into(), "orch.a.noCommands".into()]
                }
                (Scope::WorkspaceWrite, _) => vec![
                    "orch.a.writeWorktree".into(),
                    match t.provider {
                        ProviderId::Claude => "orch.a.noCommands".into(),
                        _ => "orch.a.sandboxCommands".into(),
                    },
                ],
            };
            let argv = p
                .launch
                .args
                .iter()
                .map(|a| a.to_string_lossy().into_owned())
                .map(|a| {
                    if Path::new(&a).is_absolute() {
                        "<folder>".into()
                    } else {
                        a
                    }
                })
                .collect();
            out.push(PlanTask {
                id: t.id.clone(),
                title: t.title.clone(),
                provider: t.provider,
                provider_name: t.provider.name().into(),
                model: t.model.clone(),
                project: p.project.clone(),
                dept: t.dept,
                prompt: p.launch.stdin.clone(),
                scope: t.scope,
                enforced_by: p.enforced,
                workspace: t.workspace.clone().unwrap_or(Workspace::Project),
                access,
                argv,
                executable: format!(
                    "{} {}",
                    p.exe
                        .path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    p.exe.version.clone().unwrap_or_default()
                ),
                deps: t.deps.clone(),
                gate: t.gate,
                timeout_min: t.max_minutes,
                max_turns: limits.max_turns,
                resume: t.resume_session.clone(),
                warnings,
                synthetic: p.exe.synthetic,
            });
            items.push((t.id.clone(), p.digest));
        }
        let token = self.plans.issue(StoredPlan {
            origin,
            items: items.clone(),
        });
        for (id, _) in &items {
            self.update(id, "planned", |x| {
                x.state = TaskState::AwaitingApproval;
                x.approval = ApprovalState::Pending;
            });
        }
        Ok(ExecPlan {
            token,
            origin,
            tasks: out,
            notes: vec![
                "orch.n.sharing".into(),
                "orch.n.providerRetention".into(),
                "orch.n.cancel".into(),
                "orch.n.noMerge".into(),
                "orch.n.outputIsData".into(),
            ],
            expires_at: now_ms() + PLAN_TTL.as_millis() as f64,
        })
    }

    /// Redeem a plan token (the user's own click). Every digest is recomputed: any change since the plan → refused.
    pub fn execute(&self, token: &str) -> Result<Vec<Task>, OrchError> {
        let plan = self.plans.take(token).map_err(cerr)?;
        let limits = self.settings().limits;
        let mut checked = Vec::new();
        for (id, digest) in &plan.items {
            let t = self.task(id).ok_or(OrchError::NotFound)?;
            let fresh =
                if t.state == TaskState::AwaitingApproval && t.approval == ApprovalState::Pending {
                    self.prepare(&t, &limits).ok()
                } else {
                    None
                };
            if fresh.as_ref().map(|p| p.digest.as_str()) != Some(digest.as_str()) {
                for (id, _) in &plan.items {
                    self.update(id, "invalidated", |x| {
                        if x.state == TaskState::AwaitingApproval {
                            x.state = TaskState::Draft;
                            x.approval = ApprovalState::Invalidated;
                        }
                    });
                }
                return Err(OrchError::Stale);
            }
            let fp = fresh.map(|p| p.exe.fingerprint).unwrap_or_default();
            checked.push((id.clone(), (digest.clone(), fp)));
        }
        let mut out = Vec::new();
        {
            let mut st = lock(&self.st);
            for (id, d) in &checked {
                st.approved.insert(id.clone(), d.clone());
            }
        }
        for (id, _) in &checked {
            if let Some(t) = self.update(id, "queued", |x| {
                x.state = TaskState::Queued;
                x.approval = ApprovalState::Approved;
                x.waiting = None;
            }) {
                out.push(t);
            }
        }
        let _ = plan.origin;
        Ok(out)
    }

    pub fn reject(&self, token: &str) {
        if let Ok(p) = self.plans.take(token) {
            for (id, _) in &p.items {
                self.update(id, "rejected", |x| {
                    if x.state == TaskState::AwaitingApproval {
                        x.state = TaskState::Draft;
                        x.approval = ApprovalState::Rejected;
                    }
                });
            }
        }
    }

    // ── isolated workspaces ──

    pub fn plan_workspace(&self, id: &str) -> Result<WorkspacePlan, OrchError> {
        let t = self.task(id).ok_or(OrchError::NotFound)?;
        if t.scope != Scope::WorkspaceWrite || !t.state.editable() {
            return Err(OrchError::NotAllowed("orch.e.notWriteDraft".into()));
        }
        if lock(&self.st).ws.contains_key(id) {
            return Err(OrchError::NotAllowed("orch.e.workspaceExists".into()));
        }
        let pid = t
            .project_id
            .clone()
            .ok_or(OrchError::Invalid("project".into()))?;
        let repo = self
            .host
            .project(&pid)
            .map_err(|_| OrchError::Invalid("project".into()))?;
        let (vetted, _) = repo
            .git
            .map_err(|_| OrchError::Unsupported("orch.why.gitUnvetted".into()))?;
        let head = s_security::git::task_read(TaskGitRead::Head, &repo.dir, None, &vetted)
            .ok()
            .filter(|o| o.code == Some(0))
            .and_then(|o| CommitId::parse(&String::from_utf8_lossy(&o.stdout)))
            .ok_or(OrchError::Unsupported("orch.why.noHead".into()))?;
        let slug: String = format!("{:?}", t.task_type)
            .chars()
            .flat_map(|c| {
                if c.is_ascii_uppercase() {
                    vec!['-', c.to_ascii_lowercase()]
                } else {
                    vec![c]
                }
            })
            .collect::<String>()
            .trim_start_matches('-')
            .to_string();
        let branch = format!("s-task/{slug}-{}", &t.id[2..10]);
        TaskBranch::parse(&branch).ok_or(OrchError::Invalid("branch".into()))?;
        let dir = self.host.work_dir().join("worktrees").join(&t.id);
        if dir.exists() {
            return Err(OrchError::NotAllowed("orch.e.workspaceExists".into()));
        }
        let token = self.ws_plans.issue(WsPlan {
            task: id.into(),
            project_id: pid,
            branch: branch.clone(),
            base: head.as_str().into(),
            dir,
        });
        Ok(WorkspacePlan {
            token,
            task: id.into(),
            project: repo.name,
            branch,
            base: head.as_str()[..12].into(),
            folder: t.id.clone(),
            notes: vec![
                "orch.ws.userTreeUntouched".into(),
                "orch.ws.noStash".into(),
                "orch.ws.hooksOff".into(),
                "orch.ws.noMerge".into(),
                "orch.ws.notSandbox".into(),
            ],
            expires_at: now_ms() + WS_TTL.as_millis() as f64,
        })
    }

    pub fn prepare_workspace(&self, token: &str) -> Result<Task, OrchError> {
        let p = self.ws_plans.take(token).map_err(cerr)?;
        let t = self.task(&p.task).ok_or(OrchError::NotFound)?;
        if t.scope != Scope::WorkspaceWrite || t.project_id.as_deref() != Some(&p.project_id) {
            return Err(OrchError::Stale);
        }
        let repo = self
            .host
            .project(&p.project_id)
            .map_err(|_| OrchError::Stale)?;
        let (vetted, _) = repo
            .git
            .map_err(|_| OrchError::Unsupported("orch.why.gitUnvetted".into()))?;
        let base = CommitId::parse(&p.base).ok_or(OrchError::Stale)?;
        let head = s_security::git::task_read(TaskGitRead::Head, &repo.dir, None, &vetted)
            .ok()
            .and_then(|o| CommitId::parse(&String::from_utf8_lossy(&o.stdout)));
        if head.as_ref() != Some(&base) {
            return Err(OrchError::Stale);
        }
        let branch = TaskBranch::parse(&p.branch).ok_or(OrchError::Stale)?;
        let parent = p.dir.parent().ok_or(OrchError::Stale)?;
        std::fs::create_dir_all(parent)
            .map_err(|_| OrchError::Failed("orch.err.workspaceUnavailable".into()))?;
        self.update(&t.id, "workspace", |x| {
            x.state = TaskState::PreparingWorkspace
        });
        let r = s_security::git::task_worktree_add(&repo.dir, &p.dir, &branch, &base, &vetted);
        let ok = matches!(&r, Ok(o) if o.code == Some(0)) && p.dir.join(".git").is_file();
        if !ok {
            self.update(&t.id, "workspace", |x| x.state = TaskState::Draft);
            return Err(OrchError::Failed("orch.err.workspaceUnavailable".into()));
        }
        let rec = WsRec {
            project_id: p.project_id.clone(),
            dir: p.dir.clone(),
            branch: p.branch.clone(),
            base: p.base.clone(),
        };
        if let Some(db) = &self.db {
            let _ = db.orch_ws_put(&WorkspaceRow {
                task_id: t.id.clone(),
                project_id: rec.project_id.clone(),
                dir: rec.dir.to_string_lossy().into_owned(),
                branch: rec.branch.clone(),
                base: rec.base.clone(),
                created_at: now_ms() as i64,
            });
        }
        lock(&self.st).ws.insert(t.id.clone(), rec);
        self.update(&t.id, "workspace", |x| {
            x.state = TaskState::Draft;
            x.version += 1;
            x.approval = ApprovalState::NotRequested;
            x.workspace = Some(Workspace::Worktree {
                branch: p.branch.clone(),
                base: p.base.clone(),
                folder: x.id.clone(),
            });
        })
        .ok_or(OrchError::NotFound)
    }

    // ── cancellation ──

    /// Cancel: a task that never started is cancelled now; a running one gets Ctrl+C and stays "cancel requested"
    /// until its process has really exited.
    pub fn cancel(&self, id: &str) -> Result<Task, OrchError> {
        let t = self.task(id).ok_or(OrchError::NotFound)?;
        if t.state.finished() {
            return Err(OrchError::NotAllowed("orch.e.finished".into()));
        }
        if t.state.live() {
            if let Some(r) = lock(&self.st).runs.get(id) {
                r.cancel.store(true, Ordering::SeqCst);
            }
            return self
                .update(id, "cancelRequested", |x| {
                    x.cancel_requested = true;
                    x.waiting = Some("orch.w.cancelling".into());
                })
                .ok_or(OrchError::NotFound);
        }
        if t.state == TaskState::PreparingWorkspace {
            return Err(OrchError::NotAllowed("orch.e.busy".into()));
        }
        lock(&self.st).approved.remove(id);
        self.update(id, "cancelled", |x| {
            x.state = TaskState::Cancelled;
            x.ended_at = Some(now_ms());
            x.waiting = None;
            if x.approval == ApprovalState::Pending {
                x.approval = ApprovalState::Rejected;
            }
        })
        .ok_or(OrchError::NotFound)
    }

    /// Stop the task's own process tree — only after a graceful cancel had its grace period (separate approval).
    pub fn plan_stop(&self, id: &str) -> Result<StopPlan, OrchError> {
        let d = self.detail(id)?;
        if !d.can_stop {
            return Err(OrchError::NotAllowed("orch.e.cancelFirst".into()));
        }
        Ok(StopPlan {
            token: self.stop_plans.issue(id.into()),
            task: id.into(),
            title: d.task.title,
            expires_at: now_ms() + STOP_TTL.as_millis() as f64,
        })
    }

    pub fn stop(&self, token: &str) -> Result<(), OrchError> {
        let id = self.stop_plans.take(token).map_err(cerr)?;
        let st = lock(&self.st);
        let r = st.runs.get(&id).ok_or(OrchError::NotFound)?;
        r.stop.store(true, Ordering::SeqCst);
        Ok(())
    }

    pub fn reject_stop(&self, token: &str) {
        let _ = self.stop_plans.take(token);
        let _ = self.ws_plans.take(token);
    }

    // ── results ──

    pub fn diff(&self, id: &str) -> Result<Diff, OrchError> {
        let (ws, base, project) = {
            let st = lock(&self.st);
            let w = st.ws.get(id).cloned().ok_or(OrchError::NotFound)?;
            (w.dir.clone(), w.base.clone(), w.project_id.clone())
        };
        let repo = self
            .host
            .project(&project)
            .map_err(|_| OrchError::NotFound)?;
        let (_, common) = repo
            .git
            .map_err(|_| OrchError::Unsupported("orch.why.gitUnvetted".into()))?;
        let vetted = self.vet_worktree(&ws, &common)?;
        let root = s_security::scope::canonical(&self.host.work_dir().join("worktrees"))
            .map_err(|_| OrchError::NotFound)?;
        let sp = ScopedPath::new(&ws, &[root]).map_err(|_| OrchError::NotFound)?;
        let base = CommitId::parse(&base).ok_or(OrchError::Stale)?;
        let patch = s_security::git::task_read(TaskGitRead::Patch, &sp, Some(&base), &vetted)
            .map_err(|_| OrchError::Failed("orch.err.gitFailed".into()))?;
        let raw = String::from_utf8_lossy(&patch.stdout);
        let truncated = raw.len() >= PATCH_MAX;
        let untracked = s_security::git::task_read(TaskGitRead::Untracked, &sp, None, &vetted)
            .ok()
            .map(|o| parse_untracked(&o.stdout))
            .unwrap_or_default();
        Ok(Diff {
            patch: sanitize(&raw, PATCH_MAX),
            truncated,
            untracked,
        })
    }

    /// A changed file of a finished task, as a real path inside its worktree (index into the verified list, never
    /// a path from the model). The shell reveals it with its existing safe opener.
    pub fn changed_file_path(&self, id: &str, index: usize) -> Result<PathBuf, OrchError> {
        let st = lock(&self.st);
        let r = st.results.get(id).ok_or(OrchError::NotFound)?;
        let f = r.changed_files.get(index).ok_or(OrchError::NotFound)?;
        let ws = st.ws.get(id).ok_or(OrchError::NotFound)?;
        let root = s_security::scope::canonical(&ws.dir).map_err(|_| OrchError::NotFound)?;
        let p = root.join(&f.path);
        let sp = ScopedPath::new(&p, std::slice::from_ref(&root))
            .map_err(|_| OrchError::NotAllowed("orch.e.outOfWorkspace".into()))?;
        Ok(sp.into_path())
    }

    fn changed_files(&self, id: &str) -> Vec<ChangedFile> {
        let Some(w) = lock(&self.st).ws.get(id).cloned() else {
            return Vec::new();
        };
        let Ok(repo) = self.host.project(&w.project_id) else {
            return Vec::new();
        };
        let Ok((_, common)) = repo.git else {
            return Vec::new();
        };
        let Ok(vetted) = self.vet_worktree(&w.dir, &common) else {
            return Vec::new();
        };
        let Some(root) = s_security::scope::canonical(&self.host.work_dir().join("worktrees")).ok()
        else {
            return Vec::new();
        };
        let Ok(sp) = ScopedPath::new(&w.dir, &[root]) else {
            return Vec::new();
        };
        let Some(base) = CommitId::parse(&w.base) else {
            return Vec::new();
        };
        let mut out: Vec<ChangedFile> = Vec::new();
        if let Ok(o) =
            s_security::git::task_read(TaskGitRead::NameStatus, &sp, Some(&base), &vetted)
        {
            out = parse_name_status(&o.stdout);
        }
        if let Ok(o) = s_security::git::task_read(TaskGitRead::NumStat, &sp, Some(&base), &vetted) {
            for (path, a, r) in parse_numstat(&o.stdout) {
                if let Some(f) = out.iter_mut().find(|f| f.path == path) {
                    f.added = a;
                    f.removed = r;
                }
            }
        }
        if let Ok(o) = s_security::git::task_read(TaskGitRead::Untracked, &sp, None, &vetted) {
            for p in parse_untracked(&o.stdout) {
                if !out.iter().any(|f| f.path == p) {
                    out.push(ChangedFile {
                        path: p,
                        status: "?".into(),
                        added: None,
                        removed: None,
                    });
                }
            }
        }
        out.truncate(500);
        out
    }

    /// Two-step clear of finished task records: the plan says how many records go.
    pub fn plan_clear(&self) -> (String, usize) {
        let n = lock(&self.st)
            .tasks
            .values()
            .filter(|t| t.state.finished())
            .count();
        (self.clear_plans.issue(n), n)
    }

    pub fn execute_clear(&self, token: &str) -> Result<usize, OrchError> {
        self.clear_plans.take(token).map_err(cerr)?;
        Ok(self.clear_history())
    }

    pub fn clear_history(&self) -> usize {
        let mut st = lock(&self.st);
        let ids: Vec<String> = st
            .tasks
            .values()
            .filter(|t| t.state.finished())
            .map(|t| t.id.clone())
            .collect();
        for id in &ids {
            st.tasks.remove(id);
            st.results.remove(id);
            st.events.remove(id);
        }
        for t in st.tasks.values_mut() {
            t.deps.retain(|d| !ids.contains(&d.task));
        }
        if let Some(db) = &self.db {
            let _ = db.orch_clear_finished();
        }
        ids.len()
    }

    pub fn dept_states(&self) -> Vec<DeptState> {
        depts(&lock(&self.st))
    }

    // ── scheduler ──

    fn scheduler_loop(self: Arc<Self>) {
        loop {
            {
                let mut st = lock(&self.st);
                if st.shutting {
                    return;
                }
                if std::mem::take(&mut st.dirty) {
                    drop(st);
                    self.tick();
                    continue;
                }
                // nothing approved or running: no 1 s polling, only a slow pass (expiry, daily window); every
                // approval, cancel and process event wakes the scheduler at once
                let busy = st
                    .tasks
                    .values()
                    .any(|t| !t.state.finished() && t.state != TaskState::Draft);
                let (st, _) = self
                    .wake
                    .wait_timeout(st, Duration::from_millis(if busy { 1000 } else { 30_000 }))
                    .unwrap_or_else(|e| e.into_inner());
                let mut st = st;
                st.dirty = false;
                if st.shutting {
                    return;
                }
            }
            self.tick();
        }
    }

    /// One scheduling pass (also callable from tests).
    pub fn tick(self: &Arc<Self>) {
        let mut to_start = Vec::new();
        let mut changes: Vec<Change> = Vec::new();
        {
            let st = lock(&self.st);
            if st.shutting {
                return;
            }
            let limits = &st.settings.limits;
            let mut live = st.tasks.values().filter(|t| t.state.live()).count();
            let mut per: HashMap<ProviderId, usize> = HashMap::new();
            let mut per_agent: HashMap<String, usize> = HashMap::new();
            for t in st.tasks.values().filter(|t| t.state.live()) {
                *per.entry(t.provider).or_default() += 1;
                if let Some(a) = &t.agent_id {
                    *per_agent.entry(a.clone()).or_default() += 1;
                }
            }
            let started_24h = st
                .tasks
                .values()
                .filter(|t| t.started_at.is_some_and(|s| s >= now_ms() - 86_400_000.0))
                .count();
            let mut cands: Vec<&Task> = st
                .tasks
                .values()
                .filter(|t| t.state.pending_run() && t.approval == ApprovalState::Approved)
                .collect();
            cands.sort_by(|a, b| {
                a.created_at
                    .total_cmp(&b.created_at)
                    .then_with(|| a.id.cmp(&b.id))
            });
            let mut starting = 0usize;
            for t in cands {
                match dag::readiness(t, &st.tasks) {
                    Ready::Never => changes.push((
                        t.id.clone(),
                        "cancelled",
                        TaskState::Cancelled,
                        None,
                        Some(ErrorCategory::DependencyNotMet),
                    )),
                    Ready::Wait(k) => {
                        let s = if k == "orch.w.dependency" {
                            TaskState::WaitingForDependency
                        } else {
                            TaskState::WaitingForUser
                        };
                        if t.state != s || t.waiting.as_deref() != Some(k) {
                            changes.push((t.id.clone(), "waiting", s, Some(k.into()), None));
                        }
                    }
                    Ready::Yes => {
                        let agent_max = t
                            .agent_id
                            .as_ref()
                            .and_then(|a| st.agents.iter().find(|x| &x.id == a))
                            .map(|a| a.max_concurrent as usize)
                            .unwrap_or(usize::MAX);
                        let why = if st.paused.contains(&t.provider) {
                            Some("orch.w.providerPaused")
                        } else if started_24h + starting >= limits.daily_tasks as usize {
                            Some("orch.w.dailyLimit")
                        } else if live >= limits.max_concurrent as usize
                            || per.get(&t.provider).copied().unwrap_or(0)
                                >= limits.per_provider as usize
                            || t.agent_id.as_ref().is_some_and(|a| {
                                per_agent.get(a).copied().unwrap_or(0) >= agent_max
                            })
                        {
                            Some("orch.w.concurrency")
                        } else {
                            None
                        };
                        match why {
                            Some(k) => {
                                let s = if k == "orch.w.concurrency" {
                                    TaskState::Queued
                                } else {
                                    TaskState::WaitingForUser
                                };
                                if t.state != s || t.waiting.as_deref() != Some(k) {
                                    changes.push((
                                        t.id.clone(),
                                        "waiting",
                                        s,
                                        Some(k.into()),
                                        None,
                                    ));
                                }
                            }
                            None => {
                                live += 1;
                                starting += 1;
                                *per.entry(t.provider).or_default() += 1;
                                if let Some(a) = &t.agent_id {
                                    *per_agent.entry(a.clone()).or_default() += 1;
                                }
                                to_start.push(t.id.clone());
                            }
                        }
                    }
                }
            }
        }
        for (id, kind, s, w, e) in changes {
            self.update(&id, kind, |x| {
                x.state = s;
                x.waiting = w;
                if e.is_some() {
                    x.error = e;
                    x.ended_at = Some(now_ms());
                }
            });
        }
        for id in to_start {
            self.start(&id);
        }
    }

    fn start(self: &Arc<Self>, id: &str) {
        let Some(t) = self.task(id) else { return };
        let limits = self.settings().limits;
        let approved = lock(&self.st).approved.get(id).cloned();
        let fail = |e: ErrorCategory| {
            self.update(id, "failed", |x| {
                x.state = TaskState::Failed;
                x.error = Some(e);
                x.ended_at = Some(now_ms());
                x.waiting = None;
            });
        };
        let p = match self.prepare(&t, &limits) {
            Ok(p) => p,
            Err(OrchError::Unsupported(k)) if k == "orch.why.notInstalled" => {
                return fail(ErrorCategory::NotInstalled);
            }
            Err(OrchError::Unsupported(k)) if k == "orch.why.updateRequired" => {
                return fail(ErrorCategory::UpdateRequired);
            }
            Err(_) => return fail(ErrorCategory::WorkspaceUnavailable),
        };
        if approved.as_ref().map(|a| a.0.as_str()) != Some(p.digest.as_str()) {
            // something changed after approval (task, prompt, workspace, limits) — or the executable was replaced
            if approved.as_ref().is_some_and(|a| a.1 != p.exe.fingerprint) {
                lock(&self.st).approved.remove(id);
                return fail(ErrorCategory::ExecutableChanged);
            }
            lock(&self.st).approved.remove(id);
            self.update(id, "invalidated", |x| {
                x.state = TaskState::Draft;
                x.approval = ApprovalState::Invalidated;
                x.waiting = None;
            });
            return;
        }
        if t.project_id.is_none() && std::fs::create_dir_all(&p.launch.cwd).is_err() {
            return fail(ErrorCategory::WorkspaceUnavailable);
        }
        // the approval is used once
        lock(&self.st).approved.remove(id);
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        lock(&self.st).runs.insert(
            id.into(),
            RunCtl {
                cancel: cancel.clone(),
                stop: stop.clone(),
                interrupted_at: None,
            },
        );
        self.update(id, "started", |x| {
            x.state = TaskState::Starting;
            x.started_at = Some(now_ms());
            x.session_id = p.launch.session.clone();
            x.waiting = None;
            x.error = None;
        });
        let me = self.clone();
        let id2 = id.to_string();
        let spawned = std::thread::Builder::new()
            .name("s-orch-run".into())
            .spawn(move || me.run(&id2, p, cancel, stop));
        if spawned.is_err() {
            lock(&self.st).runs.remove(id);
            fail(ErrorCategory::SpawnFailed);
        }
    }

    fn push_event(&self, id: &str, kind: &str, text: String) {
        let mut st = lock(&self.st);
        let q = st.events.entry(id.into()).or_default();
        if q.len() >= EVENTS_KEEP {
            q.pop_front();
        }
        q.push_back(LiveEvent {
            at: now_ms(),
            kind: kind.into(),
            text: text.clone(),
        });
        if let Some(t) = st.tasks.get_mut(id) {
            t.last_event = Some(text);
            t.last_event_at = Some(now_ms());
        }
    }

    fn run(&self, id: &str, p: Prepared, cancel: Arc<AtomicBool>, stop: Arc<AtomicBool>) {
        let Some(t) = self.task(id) else { return };
        let deadline = Instant::now() + Duration::from_secs(t.max_minutes as u64 * 60);
        let mut sp = match self.spawner.spawn(&p.exe.path, &p.launch) {
            Ok(s) => s,
            Err(_) => {
                lock(&self.st).runs.remove(id);
                self.update(id, "failed", |x| {
                    x.state = TaskState::Failed;
                    x.error = Some(ErrorCategory::SpawnFailed);
                    x.ended_at = Some(now_ms());
                });
                return;
            }
        };
        self.update(id, "running", |x| x.state = TaskState::Running);
        let mut parser = Parser::new(t.provider);
        let mut final_: Option<(bool, Option<String>, Option<ErrorCategory>)> = None;
        let mut err: Option<ErrorCategory> = None;
        let mut denials: Vec<String> = Vec::new();
        let mut claimed: Vec<String> = Vec::new();
        let mut usage: Option<Usage> = None;
        let mut session: Option<String> = p.launch.session.clone();
        let mut eof = false;
        let mut exit: Option<Option<i32>> = None;
        let mut interrupted: Option<Instant> = None;
        let mut timed_out = false;
        // ORC-03 fail-closed: the provider client's effective access must be verified (its own `init` report)
        // before any tool call or result is accepted; a mismatch or unverifiable run is stopped at once
        let mut verified = false;
        let mut policy_stopped = false;
        let mut violation: Option<String> = None;
        let mut overlong = 0u32;
        let mut exited_at: Option<Instant> = None;
        let mut last_emit = Instant::now() - Duration::from_secs(5);
        loop {
            match sp.lines.recv_timeout(Duration::from_millis(200)) {
                Ok(Out::Line(l)) => match parser.line(&l) {
                    Norm::Init {
                        session: s,
                        model,
                        policy,
                    } => {
                        if let Some(s) = s.filter(|s| valid_session(s)) {
                            session = Some(s);
                        }
                        match check_policy(t.provider, t.scope, &p.launch.cwd, policy.as_ref()) {
                            Ok(()) => verified = true,
                            Err(why) => {
                                violation.get_or_insert(why);
                            }
                        }
                        self.push_event(
                            id,
                            "init",
                            model.map(|m| format!("model {m}")).unwrap_or_default(),
                        );
                    }
                    Norm::Text(x) => self.push_event(id, "text", x),
                    Norm::Tool(names) => {
                        let allowed = allowed_tools(t.provider, t.scope);
                        if !verified {
                            violation.get_or_insert("orch.pv.unverified".into());
                        } else if let Some(bad) =
                            names.iter().find(|n| !allowed.contains(&n.as_str()))
                        {
                            violation.get_or_insert(format!("orch.pv.tool:{bad}"));
                        }
                        self.push_event(id, "tool", names.join(", "));
                    }
                    Norm::ToolResult => {}
                    Norm::Denied(n) => {
                        if !denials.contains(&n) && denials.len() < 20 {
                            denials.push(n.clone());
                        }
                        self.push_event(id, "denied", n);
                    }
                    Norm::Retry(x) => self.push_event(id, "retry", x),
                    Norm::FileClaim(v) => {
                        for f in v {
                            if !claimed.contains(&f) && claimed.len() < 200 {
                                claimed.push(f);
                            }
                        }
                    }
                    Norm::Final { .. } if !verified => {
                        violation.get_or_insert("orch.pv.unverified".into());
                    }
                    Norm::Final {
                        success,
                        text,
                        session: s,
                        usage: u,
                        denials: d,
                        error,
                    } => {
                        if let Some(s) = s.filter(|s| valid_session(s)) {
                            session = Some(s);
                        }
                        for n in d {
                            if !denials.contains(&n) && denials.len() < 20 {
                                denials.push(n);
                            }
                        }
                        if u.is_some() {
                            usage = u;
                        }
                        self.push_event(
                            id,
                            "result",
                            if success {
                                "success".into()
                            } else {
                                "error".into()
                            },
                        );
                        final_ = Some((success, text, error));
                    }
                    Norm::Error(c, x) => {
                        err = Some(c);
                        self.push_event(id, "error", x);
                    }
                    Norm::Ignore => {}
                },
                Ok(Out::Overlong) => overlong += 1,
                Ok(Out::Eof) => eof = true,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => eof = true,
            }
            if last_emit.elapsed() >= Duration::from_millis(800)
                && let Some(t) = self.task(id)
            {
                last_emit = Instant::now();
                self.persist(&lock(&self.st), &t);
                self.emit("activity", &t);
            }
            if let Some(v) = &violation
                && !policy_stopped
            {
                // S's own safety stop of the task's process tree (never another process): the access the provider
                // reported is not the access the user approved, or it could not be verified
                policy_stopped = true;
                if exit.is_none() {
                    sp.proc.terminate();
                }
                self.push_event(id, "policy", v.clone());
            }
            if exit.is_none() {
                exit = sp.proc.try_wait();
                if exit.is_some() {
                    exited_at = Some(Instant::now());
                }
            }
            if exit.is_some()
                && (eof || exited_at.is_some_and(|x| x.elapsed() > Duration::from_secs(2)))
            {
                break;
            }
            if exit.is_none() {
                let shutting = lock(&self.st).shutting;
                if interrupted.is_none() && (cancel.load(Ordering::SeqCst) || shutting) {
                    sp.proc.interrupt();
                    interrupted = Some(Instant::now());
                    if let Some(r) = lock(&self.st).runs.get_mut(id) {
                        r.interrupted_at = interrupted;
                    }
                    self.push_event(id, "status", "Ctrl+C".into());
                }
                if interrupted.is_none() && Instant::now() >= deadline {
                    timed_out = true;
                    sp.proc.interrupt();
                    interrupted = Some(Instant::now());
                    if let Some(r) = lock(&self.st).runs.get_mut(id) {
                        r.interrupted_at = interrupted;
                    }
                    self.push_event(id, "status", "timeout".into());
                }
                let grace_over = interrupted.is_some_and(|i| i.elapsed() >= self.grace);
                // the user's explicit Stop, the approved time limit, or S exiting: end the task's own process tree
                if stop.load(Ordering::SeqCst) || (grace_over && (timed_out || shutting)) {
                    sp.proc.terminate();
                }
                if grace_over && !timed_out && !shutting {
                    let t = self.task(id);
                    if t.is_some_and(|t| t.waiting.as_deref() != Some("orch.w.cancelPending")) {
                        self.update(id, "waiting", |x| {
                            x.waiting = Some("orch.w.cancelPending".into())
                        });
                    }
                }
            }
        }
        let code = exit.flatten();
        let stderr = sp.stderr.lock().map(|s| s.clone()).unwrap_or_default();
        if err.is_none() && final_.is_none() && !stderr.is_empty() {
            let c = crate::events::classify(&stderr);
            if c != ErrorCategory::ProviderError {
                err = Some(c);
            }
        }
        let cancelled = cancel.load(Ordering::SeqCst);
        let shutting = lock(&self.st).shutting;
        let (state, error) = if violation.is_some() {
            (TaskState::Failed, Some(ErrorCategory::PolicyViolation))
        } else if shutting && !matches!(final_, Some((true, _, _))) {
            (TaskState::Interrupted, Some(ErrorCategory::Interrupted))
        } else if cancelled {
            (TaskState::Cancelled, None)
        } else if timed_out {
            (TaskState::Failed, Some(ErrorCategory::Timeout))
        } else {
            match (&final_, code) {
                (Some((true, _, _)), Some(0)) => (TaskState::Completed, None),
                (Some((true, _, _)), _) => (TaskState::Failed, Some(ErrorCategory::ExitNonZero)),
                (Some((false, _, e)), _) => (
                    TaskState::Failed,
                    Some(e.or(err).unwrap_or(ErrorCategory::ProviderError)),
                ),
                (None, _) => (
                    TaskState::Failed,
                    Some(err.unwrap_or(if code == Some(0) {
                        ErrorCategory::OutputInvalid
                    } else {
                        ErrorCategory::ExitNonZero
                    })),
                ),
            }
        };
        let changed = if t.scope == Scope::WorkspaceWrite {
            self.changed_files(id)
        } else {
            Vec::new()
        };
        let text = final_
            .as_ref()
            .and_then(|f| f.1.clone())
            .unwrap_or_default();
        let summary = sanitize(&text, SUMMARY_MAX);
        let result = TaskResult {
            summary_truncated: text.chars().count() > SUMMARY_MAX,
            summary,
            provider_success: final_.as_ref().map(|f| f.0),
            exit_code: code,
            changed_files: changed,
            claimed_files: claimed,
            permission_denials: denials,
            verified_tests: Vec::new(),
            events: lock(&self.st)
                .events
                .get(id)
                .map(|q| q.iter().cloned().collect())
                .unwrap_or_default(),
        };
        if overlong > 0 || parser.malformed > 0 {
            self.push_event(
                id,
                "status",
                format!(
                    "ignored {} malformed / {} overlong lines",
                    parser.malformed, overlong
                ),
            );
        }
        {
            let mut st = lock(&self.st);
            st.runs.remove(id);
            if error == Some(ErrorCategory::RateLimited)
                || error == Some(ErrorCategory::AuthRequired)
            {
                // no retry, no switch to another (possibly paid) provider: the user resumes it explicitly
                st.paused.insert(t.provider);
            }
            self.persist_result(&st, id, &result);
            st.results.insert(id.into(), result);
        }
        let kind = match state {
            TaskState::Completed => "completed",
            TaskState::Cancelled => "cancelled",
            TaskState::Interrupted => "interrupted",
            _ => "failed",
        };
        self.update(id, kind, |x| {
            x.state = state;
            x.error = error;
            x.exit_code = code;
            x.ended_at = Some(now_ms());
            x.session_id = session.clone();
            x.usage = usage.clone();
            x.waiting = None;
            if state == TaskState::Completed {
                x.review = Some(ReviewState::Pending);
            }
        });
    }

    /// S is exiting: running tasks get Ctrl+C, a short grace, then their own job closes with S.
    pub fn shutdown(&self) {
        let live: Vec<String> = {
            let mut st = lock(&self.st);
            st.shutting = true;
            st.runs.keys().cloned().collect()
        };
        self.poke();
        if live.is_empty() {
            return;
        }
        let until = Instant::now() + Duration::from_secs(3);
        while Instant::now() < until && !lock(&self.st).runs.is_empty() {
            std::thread::sleep(Duration::from_millis(100));
        }
        // anything still live is recorded as interrupted (its real state is unknown to S now)
        let left: Vec<String> = lock(&self.st).runs.keys().cloned().collect();
        for id in left {
            self.update(&id, "interrupted", |x| {
                x.state = TaskState::Interrupted;
                x.error = Some(ErrorCategory::Interrupted);
                x.ended_at = Some(now_ms());
            });
        }
    }
}

/// The tools a verified run may call.
fn allowed_tools(p: ProviderId, scope: Scope) -> &'static [&'static str] {
    match p {
        ProviderId::Claude => provider::claude_tools(scope),
        _ => &[],
    }
}

/// Compare the provider client's own report of its effective configuration with what the user approved.
/// Only Claude Code reports it; every other provider is unverifiable → refused (fail-closed).
pub(crate) fn check_policy(
    p: ProviderId,
    scope: Scope,
    cwd: &std::path::Path,
    policy: Option<&crate::events::ClientPolicy>,
) -> Result<(), String> {
    let Some(pol) = policy.filter(|_| p == ProviderId::Claude) else {
        return Err("orch.pv.unverified".into());
    };
    let Some(tools) = &pol.tools else {
        return Err("orch.pv.unverified".into());
    };
    let want = provider::claude_tools(scope);
    if let Some(bad) = tools.iter().find(|t| !want.contains(&t.as_str())) {
        return Err(format!("orch.pv.tool:{bad}"));
    }
    if pol.mode.as_deref() != Some(provider::claude_mode(scope)) {
        return Err("orch.pv.mode".into());
    }
    match pol.mcp_servers {
        Some(0) => {}
        _ => return Err("orch.pv.mcp".into()),
    }
    let same = pol.cwd.as_deref().is_some_and(|c| {
        let norm = |x: &str| {
            let x = x.replace('/', "\\");
            let x = x.strip_prefix(r"\\?\").unwrap_or(&x);
            x.trim_end_matches('\\').to_lowercase()
        };
        norm(c) == norm(&cwd.to_string_lossy())
    });
    if !same {
        return Err("orch.pv.cwd".into());
    }
    Ok(())
}

fn depts(st: &State) -> Vec<DeptState> {
    AiDept::ALL
        .into_iter()
        .map(|d| {
            let ts: Vec<&Task> = st.tasks.values().filter(|t| t.dept == Some(d)).collect();
            let recent = now_ms() - 120_000.0;
            DeptState {
                dept: d,
                agents: st
                    .agents
                    .iter()
                    .filter(|a| a.dept == d && a.enabled)
                    .map(|a| a.id.clone())
                    .collect(),
                active: ts
                    .iter()
                    .filter(|t| t.state.live())
                    .map(|t| t.id.clone())
                    .collect(),
                pending: ts.iter().filter(|t| t.state.pending_run()).count() as u32,
                awaiting_approval: ts
                    .iter()
                    .filter(|t| t.state == TaskState::AwaitingApproval)
                    .count() as u32,
                completed: ts
                    .iter()
                    .filter(|t| t.state == TaskState::Completed)
                    .count() as u32,
                failed: ts.iter().filter(|t| t.state == TaskState::Failed).count() as u32,
                working: ts.iter().any(|t| {
                    t.state == TaskState::Running && t.last_event_at.is_some_and(|a| a >= recent)
                }),
            }
        })
        .collect()
}

fn parse_name_status(raw: &[u8]) -> Vec<ChangedFile> {
    let parts: Vec<&[u8]> = raw.split(|b| *b == 0).filter(|p| !p.is_empty()).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < parts.len() {
        let st = String::from_utf8_lossy(parts[i]).to_string();
        let code = st.chars().next().unwrap_or('M');
        let take = if code == 'R' || code == 'C' { 2 } else { 1 };
        if let Some(p) = parts.get(i + take) {
            out.push(ChangedFile {
                path: sanitize(&String::from_utf8_lossy(p), 400),
                status: code.to_string(),
                added: None,
                removed: None,
            });
        }
        i += take + 1;
    }
    out
}

fn parse_numstat(raw: &[u8]) -> Vec<(String, Option<u32>, Option<u32>)> {
    let mut out = Vec::new();
    for rec in raw.split(|b| *b == 0).filter(|p| !p.is_empty()) {
        let s = String::from_utf8_lossy(rec);
        let mut it = s.splitn(3, '\t');
        let (a, r, p) = (it.next(), it.next(), it.next());
        if let (Some(a), Some(r), Some(p)) = (a, r, p)
            && !p.is_empty()
        {
            out.push((sanitize(p, 400), a.parse().ok(), r.parse().ok()));
        }
    }
    out
}

fn parse_untracked(raw: &[u8]) -> Vec<String> {
    raw.split(|b| *b == 0)
        .filter_map(|r| {
            let s = String::from_utf8_lossy(r);
            s.strip_prefix("?? ").map(|p| sanitize(p, 400))
        })
        .take(500)
        .collect()
}

pub fn validate_settings(s: &Settings) -> Result<(), OrchError> {
    let l = &s.limits;
    if !(1..=4).contains(&l.max_concurrent)
        || !(1..=3).contains(&l.per_provider)
        || !(1..=200).contains(&l.daily_tasks)
        || !(5..=240).contains(&l.max_minutes)
        || !(1..=8).contains(&l.max_chain_depth)
        || !(5..=200).contains(&l.max_turns)
    {
        return Err(OrchError::Invalid("limits".into()));
    }
    if !(1..=365).contains(&s.privacy.retention_days) {
        return Err(OrchError::Invalid("retention".into()));
    }
    Ok(())
}

pub fn validate_agent(a: &Agent) -> Result<(), OrchError> {
    if !valid_id(&a.id, "ag") {
        return Err(OrchError::Invalid("id".into()));
    }
    if !text_ok(&a.name, 1, NAME_MAX) {
        return Err(OrchError::Invalid("name".into()));
    }
    if !(1..=4).contains(&a.max_concurrent) {
        return Err(OrchError::Invalid("maxConcurrent".into()));
    }
    if a.preferred_types.len() > TaskType::ALL.len()
        || a.preferred_types.iter().collect::<HashSet<_>>().len() != a.preferred_types.len()
    {
        return Err(OrchError::Invalid("preferredTypes".into()));
    }
    if a.model.as_deref().is_some_and(|m| !valid_model(m)) {
        return Err(OrchError::Invalid("model".into()));
    }
    if !provider::dispatchable(a.provider) {
        return Err(OrchError::Unsupported("orch.why.noOfficialDispatch".into()));
    }
    if a.default_scope == Scope::WorkspaceWrite
        && provider::static_caps(a.provider).workspace_write == Enforcement::NotEnforced
    {
        return Err(OrchError::Unsupported("orch.why.writeNotEnforced".into()));
    }
    Ok(())
}

fn validate_team_shape(t: &Team) -> Result<(), OrchError> {
    if !valid_id(&t.id, "tm") {
        return Err(OrchError::Invalid("id".into()));
    }
    if !text_ok(&t.name, 1, NAME_MAX) {
        return Err(OrchError::Invalid("name".into()));
    }
    if t.roles.is_empty() || t.roles.len() > 8 {
        return Err(OrchError::Invalid("roles".into()));
    }
    for r in &t.roles {
        if !text_ok(&r.role, 1, 40) {
            return Err(OrchError::Invalid("role".into()));
        }
        if r.agent_id.as_deref().is_some_and(|a| !valid_id(a, "ag")) {
            return Err(OrchError::Invalid("agent".into()));
        }
    }
    Ok(())
}

/// Editable starting points for teams (no agents assigned: the user picks them).
pub fn team_templates() -> Vec<Team> {
    let t = |name: &str, roles: &[(&str, TaskType)]| Team {
        id: String::new(),
        name: name.into(),
        roles: roles
            .iter()
            .map(|(r, ty)| Role {
                role: (*r).into(),
                agent_id: None,
                task_type: *ty,
            })
            .collect(),
    };
    vec![
        t(
            "Software Development Team",
            &[
                ("Architect", TaskType::Research),
                ("Frontend developer", TaskType::Frontend),
                ("Backend developer", TaskType::Backend),
                ("QA reviewer", TaskType::CodeReview),
            ],
        ),
        t(
            "Game Development Team",
            &[
                ("Game mechanics developer", TaskType::GameDev),
                ("UI developer", TaskType::Frontend),
                ("Technical artist", TaskType::Design),
                ("QA reviewer", TaskType::Testing),
            ],
        ),
        t(
            "Security Review Team",
            &[
                ("Code security reviewer", TaskType::SecurityReview),
                ("Dependency reviewer", TaskType::SecurityReview),
                ("Documentation reviewer", TaskType::Documentation),
            ],
        ),
        t(
            "Research Team",
            &[
                ("Research agent", TaskType::Research),
                ("Technical analyst", TaskType::Research),
                ("Documentation agent", TaskType::Documentation),
            ],
        ),
    ]
}
