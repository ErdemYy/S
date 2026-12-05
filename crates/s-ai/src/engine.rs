//! AI engine: provider registry and capabilities, accept-only event ingestion (validation, duplicate / stale /
//! rate checks, project correlation, state machine), departments, user-consented hook setup, Ollama connection
//! and privacy settings. Events change state and history only; nothing here starts a program, sends a prompt,
//! answers an approval or contacts a network host other than Ollama on loopback (when the user connected it).
use crate::detect::{self, ProcSample};
use crate::hooks::{self, HookError};
use crate::model::*;
use crate::ollama;
use crate::wire::{EventKind, Frame, HookProvider};
use s_persistence::Db;
use s_persistence::ai::{AI_RETENTION_DAYS_DEFAULT, AI_RETENTION_DAYS_MAX, AiSessionRow};
use s_security::confirm::{ConfirmError, Confirmations, random_hex};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiError {
    NotFound,
    NoDatabase,
    Invalid(&'static str),
    /// the settings file is not valid JSON / has an unexpected shape — S does not overwrite it
    HookFile,
    /// the helper is missing or its location cannot be written into a hook command safely
    Helper,
    /// the file changed after the plan was shown
    Changed,
    Io,
    Db(String),
    Token(ConfirmError),
}

impl From<s_persistence::PersistError> for AiError {
    fn from(e: s_persistence::PersistError) -> Self {
        AiError::Db(e.to_string())
    }
}

/// Why a frame was not accepted (counted; never shown per event).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reject {
    NotObserved,
    Duplicate,
    Stale,
    RateLimited,
    NoDatabase,
}

pub const MAX_AGE_MS: i64 = 5 * 60 * 1000;
pub const MAX_SKEW_MS: i64 = 60 * 1000;
const SEEN_CAP: usize = 4096;
const GLOBAL_RATE: f64 = 40.0;
const SESSION_RATE: f64 = 15.0;

struct Bucket {
    tokens: f64,
    at: Instant,
}
impl Bucket {
    fn new(rate: f64) -> Self {
        Bucket {
            tokens: rate * 2.0,
            at: Instant::now(),
        }
    }
    fn take(&mut self, rate: f64) -> bool {
        let now = Instant::now();
        self.tokens =
            (self.tokens + now.duration_since(self.at).as_secs_f64() * rate).min(rate * 2.0);
        self.at = now;
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

struct HookPlanInner {
    provider: ProviderId,
    action: HookAction,
    path: PathBuf,
    digest: u64,
}

/// (checked at, per provider: installation, hook file state)
type Detected = (f64, Vec<(ProviderId, detect::Found, AiHookState)>);

/// Inputs shared by every provider row of one overview.
struct Ctx<'a> {
    prefs: &'a HashMap<String, (bool, bool)>,
    bridge_ok: bool,
    procs: Option<&'a [ProcSample]>,
    ollama: Option<&'a OllamaInfo>,
    verified_at: f64,
}

#[derive(Default)]
struct Inner {
    seen: HashSet<String>,
    seen_q: VecDeque<String>,
    global: Option<Bucket>,
    per_session: HashMap<String, Bucket>,
    accepted: u64,
    rejected: u64,
    dropped: u64,
    last_event: Option<i64>,
    bridge: Option<(AiBridgeState, Option<String>)>,
    prefs: Option<HashMap<String, (bool, bool)>>,
    detected: Option<Detected>,
    ollama: Option<OllamaInfo>,
    projects: Option<(Instant, Vec<(String, String)>)>,
    pruned: bool,
}

/// One accepted hook event, for other engines (Phase 09 automation triggers). Carries no content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signal {
    pub provider: ProviderId,
    pub event: EventKind,
    pub project_id: Option<String>,
    /// the user marked this session as testing
    pub testing: bool,
}

pub struct Engine {
    db: Option<Arc<Db>>,
    home: PathBuf,
    helper: Option<PathBuf>,
    ollama_port: u16,
    inner: Mutex<Inner>,
    plans: Confirmations<HookPlanInner>,
    notify: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
    signal: Mutex<Option<SignalFn>>,
}

/// Callback for accepted events (Phase 09 automation triggers).
pub type SignalFn = Box<dyn Fn(&Signal) + Send + Sync>;

fn now_ms() -> i64 {
    s_persistence::now_ms()
}

/// Normalise a Windows or Git-Bash style directory for prefix matching: `\`, lowercase, no trailing separator.
fn norm_dir(p: &str) -> String {
    let mut s = p.replace('/', "\\");
    let b = s.as_bytes();
    if b.len() >= 3 && b[0] == b'\\' && b[1].is_ascii_alphabetic() && b[2] == b'\\' {
        s = format!("{}:{}", b[1] as char, &s[2..]);
    }
    s.trim_end_matches('\\').to_ascii_lowercase()
}

/// The registered project whose root contains `cwd` (deepest root wins). Only the id is kept.
pub fn correlate(cwd: &str, projects: &[(String, String)]) -> Option<String> {
    let c = norm_dir(cwd);
    projects
        .iter()
        .filter(|(_, root)| !root.is_empty() && (c == *root || c.starts_with(&format!("{root}\\"))))
        .max_by_key(|(_, root)| root.len())
        .map(|(id, _)| id.clone())
}

fn hook_target(
    home: &Path,
    p: ProviderId,
) -> Option<(PathBuf, &'static [&'static str], &'static str)> {
    match p {
        ProviderId::Claude => Some((
            home.join(".claude").join("settings.json"),
            hooks::CLAUDE_EVENTS,
            "~/.claude/settings.json",
        )),
        ProviderId::Codex => Some((
            home.join(".codex").join("hooks.json"),
            hooks::CODEX_EVENTS,
            "~/.codex/hooks.json",
        )),
        _ => None,
    }
}

fn hook_state(home: &Path, p: ProviderId) -> AiHookState {
    let Some((path, events, _)) = hook_target(home, p) else {
        return AiHookState::NotApplicable;
    };
    match hooks::read(&path) {
        Ok(None) => AiHookState::NotInstalled,
        Ok(Some((_, doc))) => {
            let (_, _, ev) = hooks::census(&doc);
            let have = events.iter().filter(|e| ev.iter().any(|x| x == *e)).count();
            if have == 0 {
                AiHookState::NotInstalled
            } else if have == events.len() {
                AiHookState::Installed
            } else {
                AiHookState::Partial
            }
        }
        Err(_) => AiHookState::Unreadable,
    }
}

impl Engine {
    /// `home` is the user's profile (a synthetic directory in test mode); `helper` is the hook helper next to S.
    pub fn new(db: Option<Arc<Db>>, home: PathBuf, helper: Option<PathBuf>) -> Self {
        Self::with_port(db, home, helper, ollama::PORT)
    }
    pub fn with_port(
        db: Option<Arc<Db>>,
        home: PathBuf,
        helper: Option<PathBuf>,
        ollama_port: u16,
    ) -> Self {
        Engine {
            db,
            home,
            helper,
            ollama_port,
            inner: Mutex::new(Inner::default()),
            plans: Confirmations::new(Duration::from_secs(120)),
            notify: Mutex::new(None),
            signal: Mutex::new(None),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }
    fn db(&self) -> Result<&Arc<Db>, AiError> {
        self.db.as_ref().ok_or(AiError::NoDatabase)
    }

    /// Phase 09: called once per **accepted** hook event (after it was validated and stored).
    pub fn on_signal(&self, f: SignalFn) {
        *self.signal.lock().unwrap_or_else(|p| p.into_inner()) = Some(f);
    }

    pub fn on_change(&self, f: Box<dyn Fn() + Send + Sync>) {
        *self.notify.lock().unwrap_or_else(|p| p.into_inner()) = Some(f);
    }
    fn changed(&self) {
        if let Some(f) = self
            .notify
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_ref()
        {
            f();
        }
    }

    pub fn set_bridge(&self, state: AiBridgeState, reason: Option<&str>) {
        self.lock().bridge = Some((state, reason.map(str::to_owned)));
        self.changed();
    }
    pub fn count_dropped(&self) {
        self.lock().dropped += 1;
    }
    pub fn count_rejected(&self) {
        self.lock().rejected += 1;
    }

    fn prefs(&self, inner: &mut Inner) -> HashMap<String, (bool, bool)> {
        if inner.prefs.is_none() {
            let m = self
                .db
                .as_ref()
                .and_then(|d| d.ai_prefs().ok())
                .unwrap_or_default()
                .into_iter()
                .map(|r| (r.provider, (r.observe, r.connect)))
                .collect();
            inner.prefs = Some(m);
        }
        inner.prefs.clone().unwrap_or_default()
    }

    fn projects(&self, inner: &mut Inner) -> Vec<(String, String)> {
        let fresh = inner
            .projects
            .as_ref()
            .is_some_and(|(at, _)| at.elapsed() < Duration::from_secs(30));
        if !fresh {
            let list = self
                .db
                .as_ref()
                .and_then(|d| d.projects_list().ok())
                .unwrap_or_default()
                .into_iter()
                .map(|p| (p.id, norm_dir(&p.path)))
                .collect();
            inner.projects = Some((Instant::now(), list));
        }
        inner
            .projects
            .as_ref()
            .map(|p| p.1.clone())
            .unwrap_or_default()
    }

    /// Accept one validated frame. `now` is S's clock (unix ms).
    pub fn ingest(&self, f: &Frame, now: i64) -> Result<(), Reject> {
        let r = self.ingest_inner(f, now);
        if let Ok(sig) = &r
            && let Some(cb) = self
                .signal
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .as_ref()
        {
            cb(sig);
        }
        let r = r.map(|_| ());
        {
            let mut g = self.lock();
            match r {
                Ok(()) => {
                    g.accepted += 1;
                    g.last_event = Some(now);
                }
                Err(_) => g.rejected += 1,
            }
        }
        if r.is_ok() {
            self.changed();
        }
        r
    }

    fn ingest_inner(&self, f: &Frame, now: i64) -> Result<Signal, Reject> {
        let db = self.db.as_ref().ok_or(Reject::NoDatabase)?;
        let mut g = self.lock();
        let provider = match f.provider {
            HookProvider::Claude => ProviderId::Claude,
            HookProvider::Codex => ProviderId::Codex,
        };
        if !self
            .prefs(&mut g)
            .get(provider.as_str())
            .is_some_and(|p| p.0)
        {
            return Err(Reject::NotObserved);
        }
        if f.ts < now - MAX_AGE_MS || f.ts > now + MAX_SKEW_MS {
            return Err(Reject::Stale);
        }
        if g.seen.contains(&f.id) {
            return Err(Reject::Duplicate);
        }
        if !g
            .global
            .get_or_insert_with(|| Bucket::new(GLOBAL_RATE))
            .take(GLOBAL_RATE)
        {
            return Err(Reject::RateLimited);
        }
        let key = format!("{}:{}", provider.as_str(), f.session);
        if g.per_session.len() > 512 {
            g.per_session
                .retain(|_, b| b.at.elapsed() < Duration::from_secs(60));
        }
        if !g
            .per_session
            .entry(key)
            .or_insert_with(|| Bucket::new(SESSION_RATE))
            .take(SESSION_RATE)
        {
            return Err(Reject::RateLimited);
        }
        g.seen.insert(f.id.clone());
        g.seen_q.push_back(f.id.clone());
        while g.seen_q.len() > SEEN_CAP {
            if let Some(old) = g.seen_q.pop_front() {
                g.seen.remove(&old);
            }
        }
        let projects = f.cwd.as_ref().map(|_| self.projects(&mut g));
        drop(g);

        let at = f.ts.min(now);
        let mut row = db
            .ai_session_find(provider.as_str(), &f.session)
            .map_err(|_| Reject::NoDatabase)?
            .unwrap_or_else(|| AiSessionRow {
                id: format!("ais-{}", random_hex(8)),
                provider: provider.as_str().into(),
                provider_session: Some(f.session.clone()),
                project_id: None,
                dept: None,
                state: AiSessionState::Unknown.as_str().into(),
                user_state: None,
                evidence: "hook".into(),
                first_seen: now,
                started_at: None,
                last_event: at,
                ended_at: None,
                events: 0,
            });
        let next = next_state(AiSessionState::parse(&row.state), f.event);
        if f.event == EventKind::SessionStart {
            row.started_at.get_or_insert(at);
            row.ended_at = None;
        }
        if next == AiSessionState::Disconnected && row.ended_at.is_none() {
            row.ended_at = Some(at);
            row.user_state = None;
        }
        if let (Some(cwd), Some(projects)) = (&f.cwd, &projects) {
            row.project_id = correlate(cwd, projects);
        }
        row.state = next.as_str().into();
        row.last_event = row.last_event.max(at);
        row.events += 1;
        db.ai_session_put(&row).map_err(|_| Reject::NoDatabase)?;
        db.ai_event_add(&row.id, at, f.event.as_str(), f.tool.as_deref())
            .map_err(|_| Reject::NoDatabase)?;
        Ok(Signal {
            provider,
            event: f.event,
            project_id: row.project_id.clone(),
            testing: row.user_state.as_deref() == Some("testing"),
        })
    }

    // ── providers ──

    /// Re-check installations and hook files (file existence / small JSON reads only).
    pub fn refresh(&self) {
        let list = ProviderId::ALL
            .into_iter()
            .map(|p| (p, detect::detect(p), hook_state(&self.home, p)))
            .collect();
        self.lock().detected = Some((now_ms() as f64, list));
    }

    fn provider_info(
        &self,
        p: ProviderId,
        found: &detect::Found,
        hooks: AiHookState,
        cx: &Ctx<'_>,
    ) -> ProviderInfo {
        let Ctx {
            prefs,
            bridge_ok,
            procs,
            ollama,
            verified_at,
        } = *cx;
        use AiCapability as C;
        use AiConnection as K;
        let (observe, connect) = prefs.get(p.as_str()).copied().unwrap_or((false, false));
        let installed = found.install == AiInstallState::Installed;
        let processes = detect::attribute(p, procs);
        let running = processes.as_ref().is_some_and(|x| x.count > 0);
        let (integration, mut caps, connection, reason): (
            AiIntegration,
            Vec<AiCapability>,
            K,
            Option<&str>,
        ) = match p {
            ProviderId::Claude | ProviderId::Codex => {
                let caps = vec![
                    C::Detect,
                    C::SessionEvents,
                    C::ToolEvents,
                    C::ApprovalEvents,
                    C::ProcessDetect,
                ];
                let (k, r) = if !installed && hooks != AiHookState::Installed {
                    (K::Unavailable, Some("ai.reason.notInstalled"))
                } else if !bridge_ok {
                    (K::Unavailable, Some("ai.reason.bridge"))
                } else {
                    match hooks {
                        AiHookState::Installed if observe => (K::Connected, None),
                        AiHookState::Installed => (K::NotConnected, Some("ai.reason.paused")),
                        AiHookState::Partial => (K::SetupRequired, Some("ai.reason.partial")),
                        AiHookState::Unreadable => (K::Unavailable, Some("ai.reason.unreadable")),
                        _ => (K::SetupRequired, Some("ai.reason.setup")),
                    }
                };
                (AiIntegration::Hooks, caps, k, r)
            }
            ProviderId::Antigravity => {
                let (k, r) = if !installed && !running {
                    (K::Unavailable, Some("ai.reason.notInstalled"))
                } else if running {
                    (K::ProcessDetected, Some("ai.reason.processOnly"))
                } else {
                    (K::Unsupported, Some("ai.reason.noOfficialEvents"))
                };
                (
                    AiIntegration::ProcessOnly,
                    vec![C::Detect, C::ProcessDetect],
                    k,
                    r,
                )
            }
            ProviderId::Gemini => {
                let (k, r) = if installed {
                    (K::Unsupported, Some("ai.reason.laterPhase"))
                } else {
                    (K::Unavailable, Some("ai.reason.notInstalled"))
                };
                (AiIntegration::None, vec![C::Detect], k, r)
            }
            ProviderId::Ollama => {
                let (k, r) = if !connect {
                    if installed || running {
                        (K::NotConnected, Some("ai.reason.connectOllama"))
                    } else {
                        (K::Unavailable, Some("ai.reason.notInstalled"))
                    }
                } else if ollama.is_some() {
                    (K::Connected, None)
                } else {
                    (K::Unavailable, Some("ai.reason.ollamaDown"))
                };
                (
                    AiIntegration::LocalApi,
                    vec![C::Detect, C::LocalModels, C::ProcessDetect],
                    k,
                    r,
                )
            }
        };
        if found.launchable {
            caps.insert(1, C::Launch);
        }
        let version = if p == ProviderId::Ollama && connect {
            ollama.and_then(|o| o.version.clone())
        } else {
            None
        };
        ProviderInfo {
            id: p,
            name: p.name().into(),
            version,
            install: found.install,
            install_kind: found.kind.map(str::to_owned),
            connection,
            integration,
            capabilities: caps,
            reason: reason.map(str::to_owned),
            verified_at,
            observe,
            connect,
            hooks,
            processes,
            ollama: if p == ProviderId::Ollama && connect {
                ollama.cloned()
            } else {
                None
            },
        }
    }

    pub fn overview(&self, procs: Option<&[ProcSample]>) -> Result<AiOverview, AiError> {
        if self.lock().detected.is_none() {
            self.refresh();
        }
        let db = self.db()?;
        let retention = self.retention_days();
        {
            let mut g = self.lock();
            if !g.pruned {
                g.pruned = true;
                drop(g);
                let _ = db.ai_prune(retention as i64);
            }
        }
        let now = now_ms() as f64;
        let mut g = self.lock();
        let prefs = self.prefs(&mut g);
        let (verified_at, detected) = g.detected.clone().unwrap_or_default();
        let bridge = g.bridge.clone().unwrap_or((
            AiBridgeState::Unavailable,
            Some("ai.reason.bridgeStarting".into()),
        ));
        let bridge_ok = bridge.0 == AiBridgeState::Listening;
        let providers = detected
            .iter()
            .map(|(p, f, h)| {
                self.provider_info(
                    *p,
                    f,
                    *h,
                    &Ctx {
                        prefs: &prefs,
                        bridge_ok,
                        procs,
                        ollama: g.ollama.as_ref(),
                        verified_at,
                    },
                )
            })
            .collect();
        let status = AiBridgeStatus {
            state: bridge.0,
            reason: bridge.1,
            accepted: g.accepted as f64,
            rejected: g.rejected as f64,
            dropped: g.dropped as f64,
            last_event: g.last_event.map(|x| x as f64),
        };
        drop(g);
        let sessions = db
            .ai_sessions(100)?
            .into_iter()
            .filter_map(|r| to_session(r, now))
            .collect();
        let (s, e) = db.ai_counts()?;
        Ok(AiOverview {
            providers,
            sessions,
            bridge: status,
            privacy: AiPrivacy {
                retention_days: retention,
                sessions: s as u32,
                events: e as u32,
            },
            at: now,
        })
    }

    /// Phase 13 (S Island): the most recent sessions only — no provider detection, no process list, no pruning.
    pub fn sessions(&self, limit: u32) -> Result<Vec<AiSession>, AiError> {
        let db = self.db()?;
        let now = now_ms() as f64;
        Ok(db
            .ai_sessions(limit.clamp(1, 100))?
            .into_iter()
            .filter_map(|r| to_session(r, now))
            .collect())
    }

    // ── preferences ──

    pub fn set_observe(&self, p: ProviderId, observe: bool) -> Result<(), AiError> {
        if !matches!(p, ProviderId::Claude | ProviderId::Codex) {
            return Err(AiError::Invalid("errors.ai.noEvents"));
        }
        let db = self.db()?;
        let connect = self
            .prefs(&mut self.lock())
            .get(p.as_str())
            .map(|x| x.1)
            .unwrap_or(false);
        db.ai_pref_set(p.as_str(), observe, connect)?;
        self.lock().prefs = None;
        self.changed();
        Ok(())
    }

    /// Connect / disconnect Ollama. Connecting probes loopback once (≤ 4.5 s); nothing else is contacted.
    pub fn set_connect(&self, p: ProviderId, connect: bool) -> Result<(), AiError> {
        if p != ProviderId::Ollama {
            return Err(AiError::Invalid("errors.ai.noConnect"));
        }
        self.db()?.ai_pref_set(p.as_str(), false, connect)?;
        {
            let mut g = self.lock();
            g.prefs = None;
            g.ollama = None;
        }
        if connect {
            self.ollama_refresh();
        }
        self.changed();
        Ok(())
    }

    /// Re-read Ollama's fixed endpoints — only while the user has it connected.
    pub fn ollama_refresh(&self) -> bool {
        let connected = self
            .prefs(&mut self.lock())
            .get(ProviderId::Ollama.as_str())
            .is_some_and(|x| x.1);
        let info = connected
            .then(|| ollama::probe(self.ollama_port, now_ms() as f64))
            .flatten();
        let ok = info.is_some();
        self.lock().ollama = info;
        ok
    }

    // ── sessions ──

    pub fn set_dept(&self, id: &str, dept: Option<AiDept>) -> Result<(), AiError> {
        let db = self.db()?;
        let mut row = db.ai_session_get(id)?.ok_or(AiError::NotFound)?;
        row.dept = dept.map(|d| d.as_str().to_owned());
        db.ai_session_put(&row)?;
        self.changed();
        Ok(())
    }

    /// The user's explicit "testing" mark (never derived from events). Not allowed on an ended session.
    pub fn set_testing(&self, id: &str, testing: bool) -> Result<(), AiError> {
        let db = self.db()?;
        let mut row = db.ai_session_get(id)?.ok_or(AiError::NotFound)?;
        if testing && AiSessionState::parse(&row.state) == AiSessionState::Disconnected {
            return Err(AiError::Invalid("errors.ai.sessionEnded"));
        }
        row.user_state = testing.then(|| "testing".to_owned());
        db.ai_session_put(&row)?;
        self.changed();
        Ok(())
    }

    pub fn events(
        &self,
        before: Option<i64>,
        limit: u32,
        session: Option<&str>,
    ) -> Result<Vec<AiEvent>, AiError> {
        Ok(self
            .db()?
            .ai_events(before, limit, session)?
            .into_iter()
            .map(|e| AiEvent {
                id: e.id as f64,
                session_id: e.session_id,
                at: e.at as f64,
                kind: e.kind,
                detail: e.detail,
            })
            .collect())
    }

    // ── privacy ──

    pub fn retention_days(&self) -> u32 {
        self.db
            .as_ref()
            .and_then(|d| d.ai_setting_get("retention_days").ok().flatten())
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|d| (1..=AI_RETENTION_DAYS_MAX as u32).contains(d))
            .unwrap_or(AI_RETENTION_DAYS_DEFAULT as u32)
    }

    pub fn set_retention(&self, days: u32) -> Result<(), AiError> {
        if !(1..=AI_RETENTION_DAYS_MAX as u32).contains(&days) {
            return Err(AiError::Invalid("errors.ai.retention"));
        }
        let db = self.db()?;
        db.ai_setting_set("retention_days", &days.to_string())?;
        db.ai_prune(days as i64)?;
        self.changed();
        Ok(())
    }

    pub fn clear(&self, provider: Option<ProviderId>) -> Result<AiClearResult, AiError> {
        let n = self.db()?.ai_clear(provider.map(|p| p.as_str()))?;
        if let Some(db) = &self.db {
            let _ = db.audit_append(
                "ai.clear",
                provider.map(|p| p.as_str()).unwrap_or("all"),
                &format!("sessions={n}"),
                500,
            );
        }
        self.changed();
        Ok(AiClearResult { sessions: n as u32 })
    }

    // ── hooks (plan → token → execute) ──

    pub fn plan_hooks(&self, p: ProviderId, action: HookAction) -> Result<HookPlan, AiError> {
        let (path, events, display) =
            hook_target(&self.home, p).ok_or(AiError::Invalid("errors.ai.noHooks"))?;
        let helper = self
            .helper
            .as_ref()
            .filter(|h| h.is_file())
            .ok_or(AiError::Helper)?;
        let command = hooks::command_for(helper, p.as_str()).map_err(|_| AiError::Helper)?;
        let existing = hooks::read(&path).map_err(hook_err)?;
        let digest = hooks::digest(existing.as_ref().map(|e| e.0.as_slice()));
        let (s_hooks, user_hooks, s_events) = existing
            .as_ref()
            .map(|e| hooks::census(&e.1))
            .unwrap_or((0, 0, Vec::new()));
        if action == HookAction::Remove && s_hooks == 0 {
            return Err(AiError::Invalid("errors.ai.nothingToRemove"));
        }
        let token = self.plans.issue(HookPlanInner {
            provider: p,
            action,
            path,
            digest,
        });
        Ok(HookPlan {
            token,
            provider: p,
            action,
            file: display.into(),
            file_exists: existing.is_some(),
            events: match action {
                HookAction::Install => events.iter().map(|e| e.to_string()).collect(),
                HookAction::Remove => s_events,
            },
            user_hooks,
            s_hooks,
            command,
            backup: existing.is_some(),
            needs_provider_trust: p == ProviderId::Codex && action == HookAction::Install,
        })
    }

    pub fn discard_plan(&self, token: &str) {
        let _ = self.plans.take(token);
    }

    pub fn execute_hooks(&self, token: &str) -> Result<HookResult, AiError> {
        let plan = self.plans.take(token).map_err(AiError::Token)?;
        let (_, events, _) =
            hook_target(&self.home, plan.provider).ok_or(AiError::Invalid("errors.ai.noHooks"))?;
        let helper = self
            .helper
            .as_ref()
            .filter(|h| h.is_file())
            .ok_or(AiError::Helper)?;
        let command =
            hooks::command_for(helper, plan.provider.as_str()).map_err(|_| AiError::Helper)?;
        let existing = hooks::read(&plan.path).map_err(hook_err)?;
        if hooks::digest(existing.as_ref().map(|e| e.0.as_slice())) != plan.digest {
            return Err(AiError::Changed);
        }
        let (raw, mut doc) = match existing {
            Some((r, d)) => (Some(r), d),
            None => (None, serde_json::Value::Object(Default::default())),
        };
        let changed = match plan.action {
            HookAction::Install => hooks::install(&mut doc, events, &command).map_err(hook_err)?,
            HookAction::Remove => hooks::remove(&mut doc).map_err(hook_err)?,
        };
        let backup = hooks::write(&plan.path, raw.as_deref(), &doc, now_ms()).map_err(hook_err)?;
        let db = self.db()?;
        let connect = self
            .prefs(&mut self.lock())
            .get(plan.provider.as_str())
            .map(|x| x.1)
            .unwrap_or(false);
        db.ai_pref_set(
            plan.provider.as_str(),
            plan.action == HookAction::Install,
            connect,
        )?;
        let kind = match plan.action {
            HookAction::Install => "ai.hooks.install",
            HookAction::Remove => "ai.hooks.remove",
        };
        let _ = db.audit_append(
            kind,
            plan.provider.as_str(),
            &format!("handlers={changed}"),
            500,
        );
        self.lock().prefs = None;
        self.refresh();
        self.changed();
        Ok(HookResult {
            provider: plan.provider,
            action: plan.action,
            changed,
            backup_file: backup,
        })
    }
}

fn hook_err(e: HookError) -> AiError {
    match e {
        HookError::Unreadable | HookError::Shape | HookError::TooLarge => AiError::HookFile,
        HookError::Helper => AiError::Helper,
        HookError::Io => AiError::Io,
    }
}

fn to_session(r: AiSessionRow, now: f64) -> Option<AiSession> {
    let provider = ProviderId::parse(&r.provider)?;
    let testing = r.user_state.as_deref() == Some("testing");
    Some(AiSession {
        state: display_state(
            AiSessionState::parse(&r.state),
            testing,
            r.last_event as f64,
            now,
        ),
        id: r.id,
        provider,
        provider_session: r.provider_session,
        project_id: r.project_id,
        dept: r.dept.as_deref().and_then(AiDept::parse),
        user_testing: testing,
        evidence: AiEvidence::Hook,
        first_seen: r.first_seen as f64,
        started_at: r.started_at.map(|x| x as f64),
        last_event: r.last_event as f64,
        ended_at: r.ended_at.map(|x| x as f64),
        events: r.events.max(0) as u32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::VERSION;

    fn frame(n: u32, ev: EventKind, session: &str, ts: i64) -> Frame {
        Frame {
            v: VERSION,
            id: format!("{n:032x}"),
            ts,
            provider: HookProvider::Claude,
            event: ev,
            session: session.into(),
            cwd: None,
            tool: (ev == EventKind::Tool).then(|| "Bash".into()),
        }
    }

    fn engine() -> (Engine, Arc<Db>, PathBuf) {
        let db = Arc::new(Db::open_in_memory("t").unwrap());
        let home = std::env::temp_dir().join(format!(
            "s-test-ai-engine-{}-{}",
            std::process::id(),
            random_hex(4)
        ));
        (Engine::new(Some(db.clone()), home.clone(), None), db, home)
    }

    #[test]
    fn events_need_consent_and_are_validated() {
        let (e, db, _) = engine();
        let now = now_ms();
        assert_eq!(
            e.ingest(&frame(1, EventKind::SessionStart, "s1", now), now),
            Err(Reject::NotObserved)
        );
        db.ai_pref_set("claude", true, false).unwrap();
        e.lock().prefs = None;
        assert_eq!(
            e.ingest(&frame(2, EventKind::SessionStart, "s1", now), now),
            Ok(())
        );
        assert_eq!(
            e.ingest(&frame(2, EventKind::Prompt, "s1", now), now),
            Err(Reject::Duplicate)
        );
        assert_eq!(
            e.ingest(
                &frame(3, EventKind::Prompt, "s1", now - MAX_AGE_MS - 1),
                now
            ),
            Err(Reject::Stale)
        );
        assert_eq!(
            e.ingest(
                &frame(4, EventKind::Prompt, "s1", now + MAX_SKEW_MS + 1),
                now
            ),
            Err(Reject::Stale)
        );
        assert_eq!(e.ingest(&frame(5, EventKind::Tool, "s1", now), now), Ok(()));
        let s = &e.overview(None).unwrap().sessions[0];
        assert_eq!(s.state, AiSessionState::Working);
        assert_eq!(s.provider_session.as_deref(), Some("s1"));
        assert!(
            s.id.starts_with("ais-") && s.id != "s1",
            "S's id is separate from the provider's"
        );
        assert_eq!(s.started_at, Some(now as f64));
        let ev = e.events(None, 10, None).unwrap();
        assert_eq!(ev[0].kind, "tool");
        assert_eq!(ev[0].detail.as_deref(), Some("Bash"));
        let o = e.overview(None).unwrap();
        assert_eq!((o.bridge.accepted, o.bridge.rejected), (2.0, 4.0));
    }

    #[test]
    fn first_seen_is_not_start_and_rate_limit_applies() {
        let (e, db, _) = engine();
        db.ai_pref_set("claude", true, false).unwrap();
        let now = now_ms();
        e.ingest(&frame(1, EventKind::Prompt, "mid", now), now)
            .unwrap();
        let s = &e.overview(None).unwrap().sessions[0];
        assert_eq!(
            s.started_at, None,
            "a session joined mid-way has no known start"
        );
        assert_eq!(s.state, AiSessionState::Working);
        let mut limited = 0;
        for i in 10..200 {
            if e.ingest(&frame(i, EventKind::Tool, "burst", now), now) == Err(Reject::RateLimited) {
                limited += 1;
            }
        }
        assert!(limited > 100, "per-session burst is limited ({limited})");
    }

    #[test]
    fn project_correlation_and_departments() {
        let projects = vec![
            ("p1".to_string(), norm_dir(r"C:\Work\App")),
            ("p2".to_string(), norm_dir(r"C:\Work\App\packages\ui")),
        ];
        assert_eq!(
            correlate(r"c:/work/app/src", &projects).as_deref(),
            Some("p1")
        );
        assert_eq!(
            correlate(r"C:\Work\App\packages\ui\x", &projects).as_deref(),
            Some("p2"),
            "deepest root wins"
        );
        assert_eq!(
            correlate("/c/Work/App", &projects).as_deref(),
            Some("p1"),
            "Git Bash style path"
        );
        assert_eq!(
            correlate(r"C:\Work\Apple", &projects),
            None,
            "prefix must end at a separator"
        );
        assert_eq!(correlate(r"D:\Elsewhere", &projects), None);

        let (e, db, _) = engine();
        db.ai_pref_set("claude", true, false).unwrap();
        let now = now_ms();
        e.ingest(&frame(1, EventKind::SessionStart, "d1", now), now)
            .unwrap();
        let id = e.overview(None).unwrap().sessions[0].id.clone();
        assert_eq!(
            e.overview(None).unwrap().sessions[0].dept,
            None,
            "unassigned until the user chooses"
        );
        e.set_dept(&id, Some(AiDept::Qa)).unwrap();
        e.set_testing(&id, true).unwrap();
        let s = &e.overview(None).unwrap().sessions[0];
        assert_eq!(
            (s.dept, s.state),
            (Some(AiDept::Qa), AiSessionState::Testing)
        );
        e.ingest(&frame(2, EventKind::SessionEnd, "d1", now), now)
            .unwrap();
        let s = &e.overview(None).unwrap().sessions[0];
        assert_eq!(
            (s.state, s.user_testing),
            (AiSessionState::Disconnected, false)
        );
        assert_eq!(
            e.set_testing(&id, true),
            Err(AiError::Invalid("errors.ai.sessionEnded"))
        );
        assert_eq!(e.set_dept("ais-nope", None), Err(AiError::NotFound));
        assert_eq!(e.clear(None).unwrap().sessions, 1);
        assert!(e.overview(None).unwrap().sessions.is_empty());
    }

    #[test]
    fn nothing_sensitive_is_stored() {
        let (e, db, _) = engine();
        db.ai_pref_set("claude", true, false).unwrap();
        let now = now_ms();
        let input = serde_json::json!({
            "session_id": "priv", "hook_event_name": "UserPromptSubmit", "cwd": "C:/Users/someone/secret-project",
            "prompt": "PROMPT_SECRET", "transcript_path": "C:/t.jsonl"
        });
        let f =
            crate::wire::extract(HookProvider::Claude, &input, format!("{:032x}", 9), now).unwrap();
        e.ingest(&f, now).unwrap();
        let dump = format!(
            "{:?}{:?}",
            db.ai_sessions(10).unwrap(),
            db.ai_events(None, 10, None).unwrap()
        );
        for s in ["PROMPT_SECRET", "secret-project", "someone", "t.jsonl"] {
            assert!(!dump.contains(s), "{s} was stored (rows not printed)");
        }
    }

    #[test]
    fn hook_plan_execute_preserves_user_hooks() {
        let (mut e, _db, home) = engine();
        // the hook command refuses `~` and spaces; CI temp paths can be 8.3 short names (`RUNNER~1`), so the fake
        // helper lives under the long (canonical) form of the temp folder, like a real S install path
        std::fs::create_dir_all(&home).unwrap();
        let helper_dir = s_security::scope::canonical(&home).unwrap().join("bin");
        std::fs::create_dir_all(&helper_dir).unwrap();
        let helper = helper_dir.join("s-ai-hook.exe");
        std::fs::write(&helper, b"").unwrap();
        e.helper = Some(helper);
        let settings = home.join(".claude").join("settings.json");
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        std::fs::write(
            &settings,
            r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"say done"}]}]}}"#,
        )
        .unwrap();
        assert_eq!(
            e.plan_hooks(ProviderId::Claude, HookAction::Remove)
                .unwrap_err(),
            AiError::Invalid("errors.ai.nothingToRemove")
        );
        let plan = e
            .plan_hooks(ProviderId::Claude, HookAction::Install)
            .unwrap();
        assert_eq!(
            (plan.user_hooks, plan.s_hooks, plan.events.len()),
            (1, 0, 6)
        );
        assert!(!plan.command.contains("--") && plan.command.ends_with("s-ai-hook.exe claude"));
        let r = e.execute_hooks(&plan.token).unwrap();
        assert!(r.backup_file.is_some());
        assert_eq!(
            e.execute_hooks(&plan.token).unwrap_err(),
            AiError::Token(ConfirmError::Unknown),
            "single use"
        );
        let o = e.overview(None).unwrap();
        let c = o
            .providers
            .iter()
            .find(|p| p.id == ProviderId::Claude)
            .unwrap();
        assert_eq!((c.hooks, c.observe), (AiHookState::Installed, true));
        // a change between plan and execute is refused
        let p2 = e
            .plan_hooks(ProviderId::Claude, HookAction::Remove)
            .unwrap();
        std::fs::write(&settings, std::fs::read_to_string(&settings).unwrap() + " ").unwrap();
        assert_eq!(e.execute_hooks(&p2.token).unwrap_err(), AiError::Changed);
        let p3 = e
            .plan_hooks(ProviderId::Claude, HookAction::Remove)
            .unwrap();
        assert_eq!(p3.s_hooks, 6);
        e.execute_hooks(&p3.token).unwrap();
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
        assert_eq!(
            v,
            serde_json::json!({"hooks":{"Stop":[{"hooks":[{"type":"command","command":"say done"}]}]}})
        );
        // a broken file is never overwritten
        std::fs::write(&settings, "{ broken").unwrap();
        assert_eq!(
            e.plan_hooks(ProviderId::Claude, HookAction::Install)
                .unwrap_err(),
            AiError::HookFile
        );
        assert_eq!(std::fs::read_to_string(&settings).unwrap(), "{ broken");
        assert_eq!(
            e.plan_hooks(ProviderId::Ollama, HookAction::Install)
                .unwrap_err(),
            AiError::Invalid("errors.ai.noHooks")
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn ollama_connect_is_opt_in() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        drop(l);
        let db = Arc::new(Db::open_in_memory("t").unwrap());
        let e = Engine::with_port(Some(db), std::env::temp_dir(), None, port);
        assert!(!e.ollama_refresh(), "not connected → never contacted");
        e.set_connect(ProviderId::Ollama, true).unwrap();
        let o = e.overview(None).unwrap();
        let ol = o
            .providers
            .iter()
            .find(|p| p.id == ProviderId::Ollama)
            .unwrap();
        assert_eq!(
            ol.connection,
            AiConnection::Unavailable,
            "connected but not answering"
        );
        assert_eq!(
            e.set_connect(ProviderId::Claude, true),
            Err(AiError::Invalid("errors.ai.noConnect"))
        );
        assert_eq!(
            e.set_observe(ProviderId::Ollama, true),
            Err(AiError::Invalid("errors.ai.noEvents"))
        );
        assert_eq!(
            e.set_retention(0),
            Err(AiError::Invalid("errors.ai.retention"))
        );
        e.set_retention(30).unwrap();
        assert_eq!(e.retention_days(), 30);
    }
}
