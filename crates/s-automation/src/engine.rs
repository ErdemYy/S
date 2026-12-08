//! The automation engine: workflow records, trigger admission, a single coordinator thread (time triggers, a
//! low-frequency watcher over **cached** telemetry, the bounded run queue), run workers with timeouts and
//! cancellation, approvals and execution history.
//!
//! Rules this file enforces:
//! - Every stored workflow is re-validated when read and again right before a run starts.
//! - `Confirm` actions and `Approval` nodes wait for a single-use, time-limited approval bound to run + node +
//!   workflow version + the exact node parameters. Tokens live only in memory. Saving the workflow invalidates
//!   outstanding approvals. Nothing risky runs while no one approves (background / tray included).
//! - Triggers are debounced, duplicate-suppressed, rate-limited, cooled down and never re-entrant; events caused by
//!   an automation's own effects do not trigger automations (recursion protection).
//! - Time triggers fire only while S runs; a fire time that passed while S was closed or the computer slept is
//!   recorded as missed and **not** made up.
//! - Side effects are never retried and never re-run after a restart: open runs become `interrupted`.
//! - Cancelling stops the run between / during waits; it does not close anything that was already opened.
use crate::cond::{self, FactState, FactVal};
use crate::dry;
use crate::host::{ActError, Host, PreparedPlan, Probe};
use crate::model::*;
use crate::sched::{self, Zone};
use crate::templates;
use crate::validate::*;
use s_persistence::Db;
use s_persistence::automation::{RunRow, StepRow, TriggerRow, WorkflowRow};
use s_security::confirm::{random_hex, valid_token};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

/// workers running at the same time
pub const MAX_CONCURRENT: usize = 2;
/// queued + running + waiting runs
pub const LIVE_MAX: usize = 8;
pub const QUEUE_MAX: usize = 16;
pub const APPROVAL_TTL_MS: f64 = 300_000.0;
/// a time trigger observed later than this (sleep, S closed, clock change) is missed, not run
pub const LATE_MS: f64 = 120_000.0;
/// system-trigger check over cached telemetry
pub const WATCH_MS: f64 = 30_000.0;
pub const DEBOUNCE_MS: f64 = 2_000.0;
pub const RATE_WINDOW_MS: f64 = 600_000.0;
/// triggered runs per workflow per window
pub const RATE_MAX: usize = 6;
/// accepted events per minute (event storm guard)
pub const EVENTS_PER_MIN: usize = 120;
pub const RETRIES: u32 = 2;
pub const COND_POLL_MS: f64 = 5_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenError {
    Malformed,
    Unknown,
    Expired,
    /// the workflow, node or target changed after the approval was requested
    Changed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineError {
    NotFound,
    Invalid(&'static str),
    /// a run of this workflow is already active / too many runs
    Busy,
    /// optimistic concurrency: the workflow was saved elsewhere
    Conflict,
    Limit,
    NoDatabase,
    Db,
    Token(TokenError),
}

pub fn now_ms() -> f64 {
    s_persistence::now_ms() as f64
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Def {
    graph: Graph,
    policy: Policy,
}

enum Decision {
    Approved(Option<PreparedPlan>),
    Denied,
    Changed,
}

struct Bind {
    run_id: String,
    node_id: String,
    wf_id: String,
    version: u32,
    /// canonical JSON of the node's parameters at request time
    fp: String,
    expires_at: f64,
    plan: Option<PreparedPlan>,
}

struct Live {
    rec: RunRecord,
    cancel: bool,
    waiting: Option<String>,
    decision: Option<Decision>,
    /// display name of a related project (AI event)
    context: Option<String>,
}

#[derive(Default)]
struct Trig {
    last_fire: Option<f64>,
    day: i64,
    fired_today: u32,
    missed: u32,
    recent: VecDeque<f64>,
    keys: HashMap<String, f64>,
    above_since: Option<f64>,
    latched: bool,
    seen_alerts: HashSet<String>,
    next_due: Option<f64>,
    loaded: bool,
}

#[derive(Default)]
struct State {
    loaded: bool,
    wfs: HashMap<String, Workflow>,
    live: HashMap<String, Live>,
    queue: VecDeque<String>,
    running: usize,
    approvals: HashMap<String, Bind>,
    trig: HashMap<String, Trig>,
    effects: Vec<(&'static str, f64)>,
    events: VecDeque<f64>,
    paused: bool,
    suppressed: u32,
    dropped: u32,
    shutdown: bool,
    started: bool,
    next_watch: f64,
    /// a workflow or the pause flag changed: the coordinator recomputes its timers before sleeping
    rearm: bool,
}

pub struct Engine {
    db: Option<Arc<Db>>,
    zone: Box<dyn Zone>,
    host: OnceLock<Arc<dyn Host>>,
    st: Mutex<State>,
    cv: Condvar,
    clock: fn() -> f64,
    /// Phase 21: another engine's schedule (S Backup) served by this coordinator instead of a thread of its own
    timer: OnceLock<Timer>,
}

/// Called with the current time; returns when it wants to be called again.
pub type Timer = Box<dyn Fn(f64) -> Option<f64> + Send + Sync>;

enum Stop {
    Cancelled,
    Timeout,
    Fail(&'static str),
}

enum Gate {
    Approved(Option<PreparedPlan>),
    Denied,
    Expired,
    Changed,
    Failed(&'static str),
}

fn fp(s: &Spec) -> String {
    serde_json::to_string(s).unwrap_or_default()
}

impl Engine {
    pub fn new(db: Option<Arc<Db>>, zone: Box<dyn Zone>) -> Arc<Engine> {
        Self::with_clock(db, zone, now_ms)
    }
    pub fn with_clock(db: Option<Arc<Db>>, zone: Box<dyn Zone>, clock: fn() -> f64) -> Arc<Engine> {
        Arc::new(Engine {
            db,
            zone,
            host: OnceLock::new(),
            st: Mutex::new(State::default()),
            cv: Condvar::new(),
            clock,
            timer: OnceLock::new(),
        })
    }
    pub fn set_host(&self, h: Arc<dyn Host>) {
        let _ = self.host.set(h);
    }
    fn host(&self) -> Option<&Arc<dyn Host>> {
        self.host.get()
    }
    fn lock(&self) -> MutexGuard<'_, State> {
        self.st.lock().unwrap_or_else(|p| p.into_inner())
    }
    fn now(&self) -> f64 {
        (self.clock)()
    }
    fn changed(&self) {
        self.cv.notify_all();
        if let Some(h) = self.host() {
            h.changed();
        }
    }

    /// Mark runs a previous process left open as interrupted, then start the coordinator thread.
    pub fn start(self: &Arc<Self>) {
        if let Some(db) = &self.db {
            let _ = db.auto_runs_interrupt_open(self.now() as i64);
        }
        {
            let mut s = self.lock();
            if s.started {
                return;
            }
            s.started = true;
        }
        let me = self.clone();
        let _ = std::thread::Builder::new()
            .name("s-automation".into())
            .spawn(move || me.coordinator());
    }

    /// Exit: open runs are recorded as interrupted (never resumed), approvals and prepared plans are dropped.
    pub fn shutdown(&self) {
        let plans: Vec<String> = {
            let mut s = self.lock();
            s.shutdown = true;
            let now = self.now();
            for l in s.live.values_mut() {
                l.cancel = true;
                l.rec.status = RunStatus::Interrupted;
                l.rec.ended_at = Some(now);
                l.rec.error = Some("interrupted".into());
                l.rec.approval = None;
                if let Some(db) = &self.db {
                    let _ = db.auto_run_put(&run_row(&l.rec));
                }
            }
            s.approvals
                .drain()
                .filter_map(|(_, b)| b.plan.map(|p| p.token))
                .collect()
        };
        if let Some(h) = self.host() {
            for t in plans {
                h.workspace_discard(&t);
            }
        }
        self.cv.notify_all();
    }

    // ── records ──

    fn ensure_loaded(&self, s: &mut State) {
        if s.loaded {
            return;
        }
        s.loaded = true;
        let Some(db) = &self.db else { return };
        s.paused = db
            .meta_get("automation.paused")
            .ok()
            .flatten()
            .is_some_and(|v| v == "1");
        if let Ok(rows) = db.auto_wf_list() {
            for r in rows {
                let w = from_row(&r);
                s.wfs.insert(w.id.clone(), w);
            }
        }
    }

    fn trig<'a>(&self, s: &'a mut State, id: &str) -> &'a mut Trig {
        let t = s.trig.entry(id.to_owned()).or_default();
        if !t.loaded {
            t.loaded = true;
            if let Some(db) = &self.db
                && let Ok(r) = db.auto_trigger_get(id)
            {
                t.last_fire = r.last_fired.map(|x| x as f64);
                t.day = r.day;
                t.fired_today = r.fired_today.max(0) as u32;
                t.missed = r.missed.max(0) as u32;
            }
        }
        t
    }

    fn save_trig(&self, id: &str, t: &Trig) {
        if let Some(db) = &self.db {
            let _ = db.auto_trigger_put(
                id,
                &TriggerRow {
                    last_fired: t.last_fire.map(|x| x as i64),
                    day: t.day,
                    fired_today: t.fired_today as i64,
                    missed: t.missed as i64,
                },
            );
        }
    }

    pub fn catalog(&self) -> Vec<SpecInfo> {
        crate::catalog::catalog()
    }
    pub fn templates(&self) -> Vec<TemplateInfo> {
        templates::list()
    }

    pub fn list(&self) -> Vec<WorkflowSummary> {
        let mut s = self.lock();
        self.ensure_loaded(&mut s);
        let mut ids: Vec<(f64, String)> = s
            .wfs
            .values()
            .map(|w| (w.created_at, w.id.clone()))
            .collect();
        ids.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mut out = vec![];
        for (_, id) in ids {
            let next = s.trig.get(&id).and_then(|t| t.next_due);
            let w = &s.wfs[&id];
            let mut projects: Vec<String> = vec![];
            let mut workspaces: Vec<String> = vec![];
            for n in &w.graph.nodes {
                if let Some(p) = n.spec.project_ref()
                    && !p.is_empty()
                    && !projects.iter().any(|x| x == p)
                {
                    projects.push(p.into());
                }
                if let Some(x) = n.spec.workspace_ref()
                    && !x.is_empty()
                    && !workspaces.iter().any(|y| y == x)
                {
                    workspaces.push(x.into());
                }
            }
            out.push(WorkflowSummary {
                id: w.id.clone(),
                name: w.name.clone(),
                enabled: w.enabled,
                version: w.version,
                template: w.template.clone(),
                trigger: trigger_of(&w.graph).map(|t| t.spec.type_id().into()),
                nodes: w.graph.nodes.len() as u32,
                max_risk: max_risk(&w.graph),
                valid: !w.damaged && !blocking(&validate(&w.graph, &w.policy)),
                damaged: w.damaged,
                updated_at: w.updated_at,
                last_run: self.last_run(&s, &w.id),
                next_fire: if w.enabled && !s.paused { next } else { None },
                projects,
                workspaces,
            });
        }
        out
    }

    fn last_run(&self, s: &State, wf: &str) -> Option<RunBrief> {
        if let Some(l) = s
            .live
            .values()
            .filter(|l| l.rec.workflow_id == wf)
            .max_by(|a, b| a.rec.started_at.total_cmp(&b.rec.started_at))
        {
            return Some(brief(&l.rec));
        }
        let db = self.db.as_ref()?;
        let r = db.auto_runs(Some(wf), 1).ok()?.into_iter().next()?;
        Some(RunBrief {
            id: r.id,
            status: RunStatus::parse(&r.status),
            at: r.started_at as f64,
        })
    }

    pub fn get(&self, id: &str) -> Result<Workflow, EngineError> {
        if !valid_workflow_id(id) {
            return Err(EngineError::Invalid("errors.automation.badId"));
        }
        let mut s = self.lock();
        self.ensure_loaded(&mut s);
        let mut w = s.wfs.get(id).cloned().ok_or(EngineError::NotFound)?;
        w.last_run = self.last_run(&s, id);
        Ok(w)
    }

    pub fn issues(&self, g: &Graph, p: &Policy) -> Vec<Issue> {
        validate(g, p)
    }

    pub fn save(&self, d: WorkflowDraft) -> Result<SaveResult, EngineError> {
        self.save_as(d, None)
    }

    fn save_as(&self, d: WorkflowDraft, template: Option<&str>) -> Result<SaveResult, EngineError> {
        check_draft(&d).map_err(EngineError::Invalid)?;
        let issues = validate(&d.graph, &d.policy);
        let ok = !blocking(&issues);
        let now = self.now();
        let def = serde_json::to_string(&Def {
            graph: d.graph.clone(),
            policy: d.policy.clone(),
        })
        .map_err(|_| EngineError::Invalid("errors.automation.tooLarge"))?;
        if def.len() > 131_072 {
            return Err(EngineError::Invalid("errors.automation.tooLarge"));
        }
        let mut s = self.lock();
        self.ensure_loaded(&mut s);
        let (id, version, created, tpl) = match &d.id {
            Some(id) => {
                let cur = s.wfs.get(id).ok_or(EngineError::NotFound)?;
                if d.base_version != Some(cur.version) {
                    return Err(EngineError::Conflict);
                }
                (
                    id.clone(),
                    cur.version + 1,
                    cur.created_at,
                    cur.template.clone(),
                )
            }
            None => {
                if s.wfs.len() >= MAX_WORKFLOWS {
                    return Err(EngineError::Limit);
                }
                (
                    format!("wf{}", random_hex(8)),
                    1,
                    now,
                    template.map(Into::into),
                )
            }
        };
        let w = Workflow {
            id: id.clone(),
            name: d.name.trim().to_owned(),
            description: d.description.clone(),
            enabled: d.enabled && ok,
            version,
            schema: DEF_SCHEMA,
            template: tpl,
            graph: d.graph,
            policy: d.policy,
            created_at: created,
            updated_at: now,
            last_run: None,
            damaged: false,
        };
        if let Some(db) = &self.db {
            db.auto_wf_put(&WorkflowRow {
                id: w.id.clone(),
                name: w.name.clone(),
                description: w.description.clone(),
                enabled: w.enabled,
                version: w.version as i64,
                schema: DEF_SCHEMA as i64,
                template: w.template.clone(),
                definition: def,
                created_at: w.created_at as i64,
                updated_at: w.updated_at as i64,
            })
            .map_err(|_| EngineError::Db)?;
        }
        let plans = self.invalidate(&mut s, &id);
        s.wfs.insert(id.clone(), w.clone());
        s.rearm = true;
        self.trig(&mut s, &id).next_due = None;
        drop(s);
        self.discard(plans);
        self.changed();
        Ok(SaveResult {
            workflow: w,
            issues,
        })
    }

    /// Outstanding approvals of a workflow become invalid (its definition changed / it was deleted).
    fn invalidate(&self, s: &mut State, wf: &str) -> Vec<String> {
        let gone: Vec<String> = s
            .approvals
            .iter()
            .filter(|(_, b)| b.wf_id == wf)
            .map(|(t, _)| t.clone())
            .collect();
        let mut plans = vec![];
        for t in gone {
            if let Some(b) = s.approvals.remove(&t) {
                if let Some(l) = s.live.get_mut(&b.run_id) {
                    l.decision = Some(Decision::Changed);
                }
                if let Some(p) = b.plan {
                    plans.push(p.token);
                }
            }
        }
        plans
    }
    fn discard(&self, plans: Vec<String>) {
        if let Some(h) = self.host() {
            for p in plans {
                h.workspace_discard(&p);
            }
        }
    }

    pub fn set_enabled(&self, id: &str, enabled: bool) -> Result<(), EngineError> {
        if !valid_workflow_id(id) {
            return Err(EngineError::Invalid("errors.automation.badId"));
        }
        let mut s = self.lock();
        self.ensure_loaded(&mut s);
        let w = s.wfs.get(id).ok_or(EngineError::NotFound)?;
        if enabled && (w.damaged || blocking(&validate(&w.graph, &w.policy))) {
            return Err(EngineError::Invalid("errors.automation.invalid"));
        }
        if let Some(db) = &self.db {
            db.auto_wf_set_enabled(id, enabled)
                .map_err(|_| EngineError::Db)?;
        }
        s.rearm = true;
        if let Some(w) = s.wfs.get_mut(id) {
            w.enabled = enabled;
        }
        let t = self.trig(&mut s, id);
        t.next_due = None;
        t.above_since = None;
        t.latched = false;
        drop(s);
        self.changed();
        Ok(())
    }

    pub fn duplicate(&self, id: &str) -> Result<Workflow, EngineError> {
        let w = self.get(id)?;
        if w.damaged {
            return Err(EngineError::Invalid("errors.automation.damaged"));
        }
        let mut name: String = w.name.chars().take(MAX_NAME - 7).collect();
        name.push_str(" (copy)");
        let r = self.save(WorkflowDraft {
            id: None,
            base_version: None,
            name,
            description: w.description,
            enabled: false,
            graph: w.graph,
            policy: w.policy,
        })?;
        Ok(r.workflow)
    }

    pub fn delete(&self, id: &str) -> Result<(), EngineError> {
        if !valid_workflow_id(id) {
            return Err(EngineError::Invalid("errors.automation.badId"));
        }
        let mut s = self.lock();
        self.ensure_loaded(&mut s);
        if !s.wfs.contains_key(id) {
            return Err(EngineError::NotFound);
        }
        if s.live.values().any(|l| l.rec.workflow_id == id) {
            return Err(EngineError::Busy);
        }
        if let Some(db) = &self.db {
            db.auto_wf_delete(id).map_err(|_| EngineError::Db)?;
        }
        let plans = self.invalidate(&mut s, id);
        s.wfs.remove(id);
        s.rearm = true;
        s.trig.remove(id);
        drop(s);
        self.discard(plans);
        self.changed();
        Ok(())
    }

    pub fn create_from_template(&self, tid: &str, lang: &str) -> Result<Workflow, EngineError> {
        let (name, description, graph, policy) = templates::build(tid, lang)
            .ok_or(EngineError::Invalid("errors.automation.template"))?;
        Ok(self
            .save_as(
                WorkflowDraft {
                    id: None,
                    base_version: None,
                    name,
                    description,
                    enabled: false,
                    graph,
                    policy,
                },
                Some(tid),
            )?
            .workflow)
    }

    pub fn revisions(&self, id: &str) -> Result<Vec<WorkflowRevision>, EngineError> {
        self.get(id)?;
        let db = self.db.as_ref().ok_or(EngineError::NoDatabase)?;
        Ok(db
            .auto_revisions(id)
            .map_err(|_| EngineError::Db)?
            .into_iter()
            .map(|(v, at, def)| WorkflowRevision {
                version: v as u32,
                saved_at: at as f64,
                nodes: serde_json::from_str::<Def>(&def)
                    .map(|d| d.graph.nodes.len() as u32)
                    .unwrap_or(0),
            })
            .collect())
    }

    pub fn set_paused(&self, paused: bool) -> Result<(), EngineError> {
        if let Some(db) = &self.db {
            db.meta_set("automation.paused", if paused { "1" } else { "0" })
                .map_err(|_| EngineError::Db)?;
        }
        let mut s = self.lock();
        self.ensure_loaded(&mut s);
        s.paused = paused;
        s.rearm = true;
        for t in s.trig.values_mut() {
            t.next_due = None;
        }
        drop(s);
        self.changed();
        Ok(())
    }

    // ── dry-run ──

    /// Simulation with current data; nothing is executed (the probe is read-only by type).
    pub fn dry_run(&self, g: &Graph, p: &Policy) -> Result<DryRunReport, EngineError> {
        let probe: &dyn Probe = match self.host() {
            Some(h) => h.as_ref(),
            None => return Err(EngineError::Invalid("errors.automation.unavailable")),
        };
        Ok(dry::dry_run(probe, self.zone.as_ref(), g, p, self.now()))
    }

    // ── runs: admission ──

    /// User-started run (Run button, S Command, Home, Project Details). Ignores cooldown, never re-entrant.
    pub fn run(&self, id: &str) -> Result<String, EngineError> {
        if !valid_workflow_id(id) {
            return Err(EngineError::Invalid("errors.automation.badId"));
        }
        let mut s = self.lock();
        self.ensure_loaded(&mut s);
        let w = s.wfs.get(id).ok_or(EngineError::NotFound)?;
        if w.damaged || blocking(&validate(&w.graph, &w.policy)) {
            return Err(EngineError::Invalid("errors.automation.invalid"));
        }
        if s.live.values().any(|l| l.rec.workflow_id == id)
            || s.live.len() >= LIVE_MAX
            || s.queue.len() >= QUEUE_MAX
        {
            return Err(EngineError::Busy);
        }
        let trigger = "manual";
        let r = self.enqueue(&mut s, id, Origin::Manual, trigger, "user", None);
        drop(s);
        self.changed();
        Ok(r)
    }

    fn enqueue(
        &self,
        s: &mut State,
        id: &str,
        origin: Origin,
        trigger: &str,
        evidence: &str,
        context: Option<String>,
    ) -> String {
        let w = &s.wfs[id];
        let run_id = format!("run{}", random_hex(8));
        let rec = RunRecord {
            id: run_id.clone(),
            workflow_id: w.id.clone(),
            workflow_version: w.version,
            workflow_name: w.name.clone(),
            origin,
            trigger: trigger.into(),
            evidence: evidence.into(),
            status: RunStatus::Queued,
            started_at: self.now(),
            ended_at: None,
            error: None,
            steps: vec![],
            approval: None,
        };
        if let Some(db) = &self.db {
            let _ = db.auto_run_put(&run_row(&rec));
        }
        s.live.insert(
            run_id.clone(),
            Live {
                rec,
                cancel: false,
                waiting: None,
                decision: None,
                context,
            },
        );
        s.queue.push_back(run_id.clone());
        run_id
    }

    /// Admission of a triggered run. Returns the run id or why it was suppressed.
    fn admit(
        &self,
        s: &mut State,
        id: &str,
        trigger: &str,
        evidence: &str,
        context: Option<String>,
        now: f64,
    ) -> Result<String, &'static str> {
        if s.paused || s.shutdown {
            return Err("paused");
        }
        let Some(w) = s.wfs.get(id) else {
            return Err("missing");
        };
        if !w.enabled || w.damaged {
            return Err("disabled");
        }
        let cooldown = w.policy.cooldown_s as f64 * 1000.0;
        if s.live.values().any(|l| l.rec.workflow_id == id) {
            s.suppressed += 1;
            return Err("reentrant");
        }
        if s.live.len() >= LIVE_MAX || s.queue.len() >= QUEUE_MAX {
            s.dropped += 1;
            return Err("queueFull");
        }
        let day = self.zone.to_local(now).days();
        let t = self.trig(s, id);
        if t.last_fire.is_some_and(|l| now - l < cooldown) {
            s.suppressed += 1;
            return Err("cooldown");
        }
        let t = self.trig(s, id);
        while t.recent.front().is_some_and(|x| now - x > RATE_WINDOW_MS) {
            t.recent.pop_front();
        }
        if t.recent.len() >= RATE_MAX {
            s.suppressed += 1;
            return Err("rate");
        }
        t.recent.push_back(now);
        t.last_fire = Some(now);
        if t.day != day {
            t.day = day;
            t.fired_today = 0;
        }
        t.fired_today += 1;
        t.next_due = None;
        let snapshot = Trig {
            last_fire: t.last_fire,
            day: t.day,
            fired_today: t.fired_today,
            missed: t.missed,
            ..Default::default()
        };
        self.save_trig(id, &snapshot);
        Ok(self.enqueue(s, id, Origin::Trigger, trigger, evidence, context))
    }

    /// An S event (project opened, workspace activated, verified AI event, Focus timer).
    pub fn event(&self, ev: Event) {
        let now = self.now();
        let mut s = self.lock();
        self.ensure_loaded(&mut s);
        while s.events.front().is_some_and(|x| now - x > 60_000.0) {
            s.events.pop_front();
        }
        if s.events.len() >= EVENTS_PER_MIN {
            s.dropped += 1;
            return;
        }
        s.events.push_back(now);
        if matches!(
            ev,
            Event::Ai {
                synthetic: true,
                ..
            }
        ) {
            s.suppressed += 1;
            return;
        }
        s.effects.retain(|(_, until)| *until > now);
        if s.effects.iter().any(|(d, _)| *d == ev.domain()) {
            // caused by an automation's own effect: never triggers automations
            s.suppressed += 1;
            return;
        }
        let matching: Vec<String> = s
            .wfs
            .values()
            .filter(|w| w.enabled && trigger_of(&w.graph).is_some_and(|t| ev.matches(&t.spec)))
            .map(|w| w.id.clone())
            .collect();
        let key = ev.key();
        let ctx = ev
            .project()
            .and_then(|p| self.host().and_then(|h| h.project_name(p)));
        let mut any = false;
        for id in matching {
            let t = self.trig(&mut s, &id);
            t.keys.retain(|_, at| now - *at < DEBOUNCE_MS);
            if t.keys.contains_key(&key) {
                s.suppressed += 1;
                continue;
            }
            t.keys.insert(key.clone(), now);
            let trigger = trigger_of(&s.wfs[&id].graph)
                .map(|t| t.spec.type_id())
                .unwrap_or("event");
            any |= self
                .admit(&mut s, &id, trigger, ev.evidence(), ctx.clone(), now)
                .is_ok();
        }
        drop(s);
        if any {
            self.changed();
        }
    }

    // ── coordinator ──

    /// Serve one more schedule. Not affected by the automation pause switch.
    pub fn set_timer(&self, t: Timer) {
        let _ = self.timer.set(t);
    }
    /// The other schedule changed: ask it again now.
    pub fn wake(&self) {
        self.lock().rearm = true;
        self.cv.notify_all();
    }

    fn coordinator(self: Arc<Self>) {
        loop {
            let mut wake = self.tick(self.now());
            self.pump();
            if let Some(t) = self.timer.get()
                && let Some(next) = t(self.now())
            {
                wake = wake.min(next);
            }
            let mut s = self.lock();
            if s.shutdown {
                break;
            }
            // condvar predicate, checked under the lock: a notification sent while tick()/pump() ran (lock released)
            // must not be lost, or a queued run / newly armed timer would wait for the next heartbeat
            if s.rearm || (!s.queue.is_empty() && s.running < MAX_CONCURRENT) {
                s.rearm = false;
                continue;
            }
            let wait = (wake - self.now()).clamp(20.0, 300_000.0);
            let _ = self
                .cv
                .wait_timeout(s, Duration::from_millis(wait as u64))
                .unwrap_or_else(|p| p.into_inner());
        }
    }

    /// Start queued runs up to the concurrency limit.
    fn pump(self: &Arc<Self>) {
        loop {
            let id = {
                let mut s = self.lock();
                if s.shutdown || s.running >= MAX_CONCURRENT {
                    return;
                }
                let Some(id) = s.queue.pop_front() else {
                    return;
                };
                s.running += 1;
                id
            };
            let me = self.clone();
            let id2 = id.clone();
            if std::thread::Builder::new()
                .name("s-automation-run".into())
                .spawn(move || me.work(&id2))
                .is_err()
            {
                let mut s = self.lock();
                s.running -= 1;
                drop(s);
                self.finish(&id, RunStatus::Failed, Some("internal"));
            }
        }
    }

    /// Fire due time triggers, run the watcher when due; returns the next wake-up time.
    pub fn tick(&self, now: f64) -> f64 {
        let mut fires: Vec<String> = vec![];
        let mut watch = false;
        let mut any = false;
        let mut next = now + 300_000.0;
        {
            let mut s = self.lock();
            self.ensure_loaded(&mut s);
            if s.shutdown {
                return next;
            }
            let ids: Vec<String> = s
                .wfs
                .values()
                .filter(|w| w.enabled && !s.paused)
                .map(|w| w.id.clone())
                .collect();
            let mut watchers = false;
            for id in ids {
                let spec = trigger_of(&s.wfs[&id].graph).map(|t| t.spec.clone());
                let Some(spec) = spec else { continue };
                match spec {
                    Spec::Schedule { .. } | Spec::Interval { .. } => {
                        let due = {
                            let t = self.trig(&mut s, &id);
                            t.next_due
                        };
                        match due {
                            Some(d) if d <= now => {
                                if now - d > LATE_MS {
                                    // slept / closed / clock moved: recorded, not made up
                                    let t = self.trig(&mut s, &id);
                                    t.missed += 1;
                                    t.next_due = None;
                                    let snap = Trig {
                                        last_fire: t.last_fire,
                                        day: t.day,
                                        fired_today: t.fired_today,
                                        missed: t.missed,
                                        ..Default::default()
                                    };
                                    self.save_trig(&id, &snap);
                                    s.suppressed += 1;
                                } else {
                                    fires.push(id.clone());
                                }
                            }
                            Some(_) => {}
                            None => {
                                let n = self.next_time(&mut s, &id, &spec, now);
                                self.trig(&mut s, &id).next_due = n;
                            }
                        }
                    }
                    Spec::CpuHigh { .. }
                    | Spec::MemoryHigh { .. }
                    | Spec::DiskLow { .. }
                    | Spec::SystemAlert { .. } => watchers = true,
                    _ => {}
                }
            }
            if watchers && now >= s.next_watch {
                watch = true;
                s.next_watch = now + WATCH_MS;
            }
            if watchers {
                next = next.min(s.next_watch);
            }
            for id in &fires {
                let trigger = trigger_of(&s.wfs[id].graph)
                    .map(|t| t.spec.type_id())
                    .unwrap_or("schedule");
                any |= self
                    .admit(&mut s, id, trigger, "schedule", None, now)
                    .is_ok();
                self.trig(&mut s, id).next_due = None;
            }
            // re-arm what fired / was missed
            let ids: Vec<String> = s.trig.keys().cloned().collect();
            for id in ids {
                let Some(w) = s.wfs.get(&id) else { continue };
                if !w.enabled || s.paused {
                    continue;
                }
                let Some(spec) = trigger_of(&w.graph).map(|t| t.spec.clone()) else {
                    continue;
                };
                if self.trig(&mut s, &id).next_due.is_none() {
                    let n = self.next_time(&mut s, &id, &spec, now);
                    self.trig(&mut s, &id).next_due = n;
                }
                if let Some(d) = self.trig(&mut s, &id).next_due {
                    next = next.min(d);
                }
            }
        }
        if watch {
            any |= self.watch(now);
        }
        if any {
            self.changed();
        }
        next
    }

    fn next_time(&self, s: &mut State, id: &str, spec: &Spec, now: f64) -> Option<f64> {
        match spec {
            Spec::Interval {
                minutes,
                max_per_day,
            } => {
                let today = self.zone.to_local(now).days();
                let t = self.trig(s, id);
                let fired = if t.day == today { t.fired_today } else { 0 };
                sched::next_interval(
                    self.zone.as_ref(),
                    *minutes,
                    *max_per_day,
                    t.last_fire,
                    fired,
                    now,
                )
            }
            _ => dry::next_fire(self.zone.as_ref(), spec, now),
        }
    }

    /// System triggers over cached telemetry (no new sampling). Unavailable / stale data never fires and resets a
    /// "sustained" window (it cannot be verified).
    fn watch(&self, now: f64) -> bool {
        let Some(h) = self.host() else { return false };
        let facts = h.facts(&[
            (Field::CpuPct, None),
            (Field::MemoryUsedPct, None),
            (Field::DiskFreePct, None),
        ]);
        let alerts = h.alerts();
        let num = |f: Field| match facts.get(f, &None) {
            Some(cond::Fact {
                value: Some(FactVal::Num(x)),
                state: FactState::Available,
                ..
            }) => Some(*x),
            _ => None,
        };
        let mut s = self.lock();
        let ids: Vec<(String, Spec)> = s
            .wfs
            .values()
            .filter(|w| w.enabled && !s.paused)
            .filter_map(|w| Some((w.id.clone(), trigger_of(&w.graph)?.spec.clone())))
            .collect();
        let mut fires: Vec<(String, &'static str)> = vec![];
        for (id, spec) in ids {
            let t = self.trig(&mut s, &id);
            match spec {
                Spec::CpuHigh { pct, minutes } | Spec::MemoryHigh { pct, minutes } => {
                    let field = if matches!(spec, Spec::CpuHigh { .. }) {
                        Field::CpuPct
                    } else {
                        Field::MemoryUsedPct
                    };
                    match num(field) {
                        Some(x) if x > pct as f64 => {
                            let since = *t.above_since.get_or_insert(now);
                            if !t.latched && now - since >= minutes as f64 * 60_000.0 {
                                t.latched = true;
                                fires.push((id, spec.type_id()));
                            }
                        }
                        Some(_) => {
                            t.above_since = None;
                            t.latched = false;
                        }
                        None => t.above_since = None,
                    }
                }
                Spec::DiskLow { free_pct } => match num(Field::DiskFreePct) {
                    Some(x) if x < free_pct as f64 => {
                        if !t.latched {
                            t.latched = true;
                            fires.push((id, "diskLow"));
                        }
                    }
                    Some(_) => t.latched = false,
                    None => {}
                },
                Spec::SystemAlert { rule } => {
                    if let Some(al) = &alerts {
                        let mut new = false;
                        for (aid, r) in al {
                            if dry::alert_matches(rule, r) && t.seen_alerts.insert(aid.clone()) {
                                new = true;
                            }
                        }
                        t.seen_alerts.retain(|x| al.iter().any(|(a, _)| a == x));
                        if new {
                            fires.push((id, "systemAlert"));
                        }
                    }
                }
                _ => {}
            }
        }
        let mut any = false;
        for (id, trig) in fires {
            any |= self.admit(&mut s, &id, trig, "system", None, now).is_ok();
        }
        any
    }

    // ── runs: execution ──

    fn work(self: &Arc<Self>, run_id: &str) {
        let (status, err) = match self.execute(run_id) {
            Ok(st) => st,
            Err(Stop::Cancelled) => (RunStatus::Cancelled, Some("cancelled")),
            Err(Stop::Timeout) => (RunStatus::Failed, Some("timeout")),
            Err(Stop::Fail(c)) => (RunStatus::Failed, Some(c)),
        };
        {
            let mut s = self.lock();
            s.running = s.running.saturating_sub(1);
        }
        self.finish(run_id, status, err);
    }

    fn finish(&self, run_id: &str, status: RunStatus, err: Option<&str>) {
        let plans = {
            let mut s = self.lock();
            let shutdown = s.shutdown;
            let gone: Vec<String> = s
                .approvals
                .iter()
                .filter(|(_, b)| b.run_id == run_id)
                .map(|(t, _)| t.clone())
                .collect();
            let plans: Vec<String> = gone
                .into_iter()
                .filter_map(|t| s.approvals.remove(&t).and_then(|b| b.plan.map(|p| p.token)))
                .collect();
            if let Some(mut l) = s.live.remove(run_id)
                && !shutdown
            {
                l.rec.status = status;
                l.rec.ended_at = Some(self.now());
                l.rec.error = err.map(Into::into);
                l.rec.approval = None;
                if let Some(db) = &self.db {
                    let _ = db.auto_run_put(&run_row(&l.rec));
                }
            }
            plans
        };
        self.discard(plans);
        self.changed();
    }

    fn set_status(&self, run_id: &str, st: RunStatus) {
        let mut s = self.lock();
        let shutdown = s.shutdown;
        if let Some(l) = s.live.get_mut(run_id)
            && l.rec.status != st
            && !shutdown
        {
            l.rec.status = st;
            if let Some(db) = &self.db {
                let _ = db.auto_run_put(&run_row(&l.rec));
            }
            drop(s);
            self.changed();
        }
    }

    fn step_begin(&self, run_id: &str, node: &Node) -> usize {
        let mut s = self.lock();
        let Some(l) = s.live.get_mut(run_id) else {
            return usize::MAX;
        };
        l.rec.steps.push(StepRecord {
            node_id: node.id.clone(),
            spec: node.spec.type_id().into(),
            started_at: self.now(),
            ended_at: None,
            result: None,
            error: None,
            approval: if node.spec.needs_approval() {
                ApprovalState::Required
            } else {
                ApprovalState::None
            },
            evidence: None,
            note: None,
        });
        l.rec.steps.len() - 1
    }

    #[allow(clippy::too_many_arguments)]
    fn step_end(
        &self,
        run_id: &str,
        idx: usize,
        result: StepResult,
        error: Option<&str>,
        evidence: Option<&str>,
        note: Option<&str>,
        approval: Option<ApprovalState>,
    ) {
        let mut s = self.lock();
        let Some(l) = s.live.get_mut(run_id) else {
            return;
        };
        let Some(st) = l.rec.steps.get_mut(idx) else {
            return;
        };
        st.ended_at = Some(self.now());
        st.result = Some(result);
        st.error = error.map(Into::into);
        st.evidence = evidence.map(Into::into);
        st.note = note.map(Into::into);
        if let Some(a) = approval {
            st.approval = a;
        }
        if let Some(db) = &self.db {
            let _ = db.auto_step_put(run_id, &step_row(idx, st));
        }
        drop(s);
        self.changed();
    }

    fn cancelled(&self, run_id: &str) -> bool {
        let s = self.lock();
        s.shutdown || s.live.get(run_id).is_none_or(|l| l.cancel)
    }

    /// Wait until `until` (ms) or cancellation; `true` = cancelled.
    fn sleep(&self, run_id: &str, until: f64) -> bool {
        let mut s = self.lock();
        loop {
            if s.shutdown || s.live.get(run_id).is_none_or(|l| l.cancel) {
                return true;
            }
            let left = until - self.now();
            if left <= 0.0 {
                return false;
            }
            s = self
                .cv
                .wait_timeout(s, Duration::from_millis(left.min(1_000.0) as u64 + 1))
                .unwrap_or_else(|p| p.into_inner())
                .0;
        }
    }

    fn execute(&self, run_id: &str) -> Result<(RunStatus, Option<&'static str>), Stop> {
        self.set_status(run_id, RunStatus::Validating);
        let (wf_id, version, evidence) = {
            let s = self.lock();
            let l = s.live.get(run_id).ok_or(Stop::Cancelled)?;
            (
                l.rec.workflow_id.clone(),
                l.rec.workflow_version,
                l.rec.evidence.clone(),
            )
        };
        // re-read the stored definition and validate it again right before running
        let wf = self.reload(&wf_id).ok_or(Stop::Fail("notFound"))?;
        if wf.version != version {
            return Err(Stop::Fail("changed"));
        }
        if wf.damaged || blocking(&validate(&wf.graph, &wf.policy)) {
            return Err(Stop::Fail("validation"));
        }
        let host = self.host().cloned().ok_or(Stop::Fail("unavailable"))?;
        self.set_status(run_id, RunStatus::Running);
        let g = &wf.graph;
        let edges = index_edges(g);
        let order = topo_of(g.nodes.len(), &edges).ok_or(Stop::Fail("validation"))?;
        let deadline = self.now() + wf.policy.timeout_s as f64 * 1000.0;
        let mut active = vec![false; g.nodes.len()];
        if let Some(t) = g
            .nodes
            .iter()
            .position(|n| n.spec.kind() == NodeKind::Trigger)
        {
            active[t] = true;
        }
        let has_error = |i: usize| edges.iter().any(|&(a, _, p)| a == i && p == Port::Error);
        let mut done_actions = 0u32;
        let mut problem: Option<&'static str> = None;
        let mut failure_node = false;
        for &i in &order {
            if !active[i] {
                continue;
            }
            if self.cancelled(run_id) {
                return Err(Stop::Cancelled);
            }
            if self.now() > deadline {
                return Err(Stop::Timeout);
            }
            let node = &g.nodes[i];
            let port: Option<Port> = match node.spec.kind() {
                NodeKind::Trigger => {
                    let k = self.step_begin(run_id, node);
                    self.step_end(run_id, k, StepResult::Ok, None, Some(&evidence), None, None);
                    Some(Port::Next)
                }
                NodeKind::Condition => {
                    match self.condition(run_id, node, host.as_ref(), deadline)? {
                        Ok(p) => Some(p),
                        Err(skip_or_fail) => match skip_or_fail {
                            None => None,
                            Some(cat) if has_error(i) => {
                                let _ = cat;
                                Some(Port::Error)
                            }
                            Some(cat) => return Err(Stop::Fail(cat)),
                        },
                    }
                }
                NodeKind::Delay => {
                    let Spec::Delay { seconds } = node.spec else {
                        continue;
                    };
                    let k = self.step_begin(run_id, node);
                    self.set_status(run_id, RunStatus::WaitingForDelay);
                    let until = self.now() + seconds as f64 * 1000.0;
                    let cancelled = self.sleep(run_id, until.min(deadline));
                    if cancelled {
                        self.step_end(
                            run_id,
                            k,
                            StepResult::Cancelled,
                            Some("cancelled"),
                            None,
                            None,
                            None,
                        );
                        return Err(Stop::Cancelled);
                    }
                    if until > deadline {
                        self.step_end(
                            run_id,
                            k,
                            StepResult::Failed,
                            Some("timeout"),
                            None,
                            None,
                            None,
                        );
                        return Err(Stop::Timeout);
                    }
                    self.step_end(run_id, k, StepResult::Ok, None, Some("clock"), None, None);
                    self.set_status(run_id, RunStatus::Running);
                    Some(Port::Next)
                }
                NodeKind::Approval | NodeKind::Action => {
                    let k = self.step_begin(run_id, node);
                    let mut plan = None;
                    if node.spec.needs_approval() {
                        match self.gate(run_id, &wf, node, host.as_ref(), deadline)? {
                            Gate::Approved(p) => plan = p,
                            g2 => {
                                let (res, cat, ap) = match g2 {
                                    Gate::Denied => {
                                        (StepResult::Denied, "denied", ApprovalState::Denied)
                                    }
                                    Gate::Expired => {
                                        (StepResult::Expired, "expired", ApprovalState::Expired)
                                    }
                                    Gate::Changed => {
                                        (StepResult::Failed, "changed", ApprovalState::Expired)
                                    }
                                    Gate::Failed(c) => {
                                        (StepResult::Failed, c, ApprovalState::Required)
                                    }
                                    Gate::Approved(_) => unreachable!(),
                                };
                                self.step_end(
                                    run_id,
                                    k,
                                    res,
                                    Some(cat),
                                    Some("user"),
                                    None,
                                    Some(ap),
                                );
                                if has_error(i) {
                                    self.set_status(run_id, RunStatus::Running);
                                    for &(a, b, p) in &edges {
                                        if a == i && p == Port::Error {
                                            active[b] = true;
                                        }
                                    }
                                } else {
                                    problem.get_or_insert(cat);
                                }
                                self.set_status(run_id, RunStatus::Running);
                                continue;
                            }
                        }
                        self.set_status(run_id, RunStatus::Running);
                    }
                    if node.spec.kind() == NodeKind::Approval {
                        self.step_end(
                            run_id,
                            k,
                            StepResult::Ok,
                            None,
                            Some("user"),
                            None,
                            Some(ApprovalState::Approved),
                        );
                        Some(Port::Next)
                    } else {
                        let approved = node
                            .spec
                            .needs_approval()
                            .then_some(ApprovalState::Approved);
                        match self.act(run_id, &wf, node, host.clone(), plan, deadline)? {
                            Ok((ev, note)) => {
                                done_actions += 1;
                                self.step_end(
                                    run_id,
                                    k,
                                    StepResult::Ok,
                                    None,
                                    Some(ev),
                                    note,
                                    approved,
                                );
                                Some(Port::Next)
                            }
                            Err(e) => {
                                let skipped = e == ActError::NoWindow;
                                self.step_end(
                                    run_id,
                                    k,
                                    if skipped {
                                        StepResult::Skipped
                                    } else {
                                        StepResult::Failed
                                    },
                                    Some(e.category()),
                                    Some(node.spec.source()),
                                    skipped.then_some("au.note.noWindow"),
                                    approved,
                                );
                                if has_error(i) {
                                    Some(Port::Error)
                                } else {
                                    problem.get_or_insert(e.category());
                                    None
                                }
                            }
                        }
                    }
                }
                NodeKind::Success | NodeKind::End | NodeKind::Failure => {
                    let k = self.step_begin(run_id, node);
                    let f = node.spec.kind() == NodeKind::Failure;
                    failure_node |= f;
                    self.step_end(
                        run_id,
                        k,
                        StepResult::Ok,
                        None,
                        None,
                        f.then_some("au.note.failureNode"),
                        None,
                    );
                    None
                }
            };
            if let Some(p) = port {
                for &(a, b, ep) in &edges {
                    if a == i && ep == p {
                        active[b] = true;
                    }
                }
            }
        }
        Ok(if failure_node {
            (RunStatus::Failed, Some("failureBranch"))
        } else if let Some(c) = problem {
            if done_actions > 0 {
                (RunStatus::PartiallyCompleted, Some(c))
            } else {
                (RunStatus::Failed, Some(c))
            }
        } else {
            (RunStatus::Completed, None)
        })
    }

    fn reload(&self, id: &str) -> Option<Workflow> {
        if let Some(db) = &self.db {
            let r = db.auto_wf_get(id).ok()??;
            return Some(from_row(&r));
        }
        self.lock().wfs.get(id).cloned()
    }

    /// `Ok(port)` decided; `Err(None)` unknown → skip branch; `Err(Some(cat))` unknown → fail.
    #[allow(clippy::type_complexity)]
    fn condition(
        &self,
        run_id: &str,
        node: &Node,
        host: &dyn Host,
        deadline: f64,
    ) -> Result<Result<Port, Option<&'static str>>, Stop> {
        let Spec::Condition {
            expr,
            wait_s,
            on_unknown,
        } = &node.spec
        else {
            return Ok(Err(None));
        };
        let mut keys = vec![];
        cond::needed(expr, &mut keys);
        let k = self.step_begin(run_id, node);
        let until = self.now() + *wait_s as f64 * 1000.0;
        loop {
            let facts = host.facts(&keys);
            let src = keys.first().and_then(|x| facts.0.get(x)).map(|f| f.source);
            let stale = keys
                .iter()
                .any(|x| facts.0.get(x).is_some_and(|f| f.state == FactState::Stale));
            let d = cond::eval(expr, &facts);
            if d == Tri::True {
                self.step_end(run_id, k, StepResult::True, None, src, None, None);
                self.set_status(run_id, RunStatus::Running);
                return Ok(Ok(Port::True));
            }
            if *wait_s > 0 && self.now() < until {
                self.set_status(run_id, RunStatus::WaitingForCondition);
                let next = (self.now() + COND_POLL_MS).min(until).min(deadline);
                if self.sleep(run_id, next) {
                    self.step_end(
                        run_id,
                        k,
                        StepResult::Cancelled,
                        Some("cancelled"),
                        src,
                        None,
                        None,
                    );
                    return Err(Stop::Cancelled);
                }
                if self.now() >= deadline {
                    self.step_end(
                        run_id,
                        k,
                        StepResult::Failed,
                        Some("timeout"),
                        src,
                        None,
                        None,
                    );
                    return Err(Stop::Timeout);
                }
                continue;
            }
            self.set_status(run_id, RunStatus::Running);
            return Ok(match d {
                Tri::False => {
                    self.step_end(run_id, k, StepResult::False, None, src, None, None);
                    Ok(Port::False)
                }
                _ => {
                    let cat = if stale { "stale" } else { "unavailable" };
                    match on_unknown {
                        OnUnknown::Skip => {
                            self.step_end(
                                run_id,
                                k,
                                StepResult::Unknown,
                                Some(cat),
                                src,
                                Some("au.note.unknownSkip"),
                                None,
                            );
                            Err(None)
                        }
                        OnUnknown::Fail => {
                            self.step_end(
                                run_id,
                                k,
                                StepResult::Unknown,
                                Some(cat),
                                src,
                                Some("au.note.unknownFail"),
                                None,
                            );
                            Err(Some(cat))
                        }
                    }
                }
            });
        }
    }

    /// Ask for a single-use approval bound to run + node + version + parameters and wait for the answer.
    fn gate(
        &self,
        run_id: &str,
        wf: &Workflow,
        node: &Node,
        host: &dyn Host,
        deadline: f64,
    ) -> Result<Gate, Stop> {
        let (ready, target, _) = host.check(&node.spec);
        match ready {
            Readiness::Missing => return Ok(Gate::Failed("notFound")),
            Readiness::Forbidden => return Ok(Gate::Failed("forbidden")),
            _ => {}
        }
        // Apply: a fresh workspace plan (the user approves exactly these steps)
        let plan = match &node.spec {
            Spec::WorkspaceApply { workspace_id } => match host.workspace_plan(workspace_id) {
                Ok(p) => Some(p),
                Err(e) => return Ok(Gate::Failed(e.category())),
            },
            _ => None,
        };
        let token = random_hex(16);
        let expires_at = (self.now() + APPROVAL_TTL_MS).min(deadline);
        {
            let mut s = self.lock();
            let Some(l) = s.live.get_mut(run_id) else {
                return Err(Stop::Cancelled);
            };
            l.waiting = Some(node.id.clone());
            l.decision = None;
            l.rec.approval = Some(PendingApproval {
                token: token.clone(),
                run_id: run_id.into(),
                workflow_id: wf.id.clone(),
                workflow_name: wf.name.clone(),
                workflow_version: wf.version,
                node_id: node.id.clone(),
                spec: node.spec.type_id().into(),
                risk: node.spec.risk(),
                target: target.or_else(|| plan.as_ref().and_then(|p| p.target.clone())),
                effect: node.spec.effect().into(),
                plan_steps: plan.as_ref().map(|p| p.steps),
                warnings: plan
                    .as_ref()
                    .map(|p| p.warnings.clone())
                    .unwrap_or_default(),
                expires_at,
            });
            s.approvals.insert(
                token.clone(),
                Bind {
                    run_id: run_id.into(),
                    node_id: node.id.clone(),
                    wf_id: wf.id.clone(),
                    version: wf.version,
                    fp: fp(&node.spec),
                    expires_at,
                    plan,
                },
            );
        }
        self.set_status(run_id, RunStatus::WaitingForApproval);
        let out = {
            let mut s = self.lock();
            loop {
                if s.shutdown || s.live.get(run_id).is_none_or(|l| l.cancel) {
                    break None;
                }
                if let Some(d) = s.live.get_mut(run_id).and_then(|l| l.decision.take()) {
                    break Some(d);
                }
                let left = expires_at - self.now();
                if left <= 0.0 {
                    break None;
                }
                s = self
                    .cv
                    .wait_timeout(s, Duration::from_millis(left.min(1_000.0) as u64 + 1))
                    .unwrap_or_else(|p| p.into_inner())
                    .0;
            }
        };
        // cleanup: the token is single-use and dies with the wait
        let leftover = {
            let mut s = self.lock();
            let p = s.approvals.remove(&token).and_then(|b| b.plan);
            if let Some(l) = s.live.get_mut(run_id) {
                l.waiting = None;
                l.rec.approval = None;
            }
            p
        };
        let cancelled = self.cancelled(run_id);
        let res = match out {
            Some(Decision::Approved(p)) => Gate::Approved(p),
            Some(Decision::Denied) => Gate::Denied,
            Some(Decision::Changed) => Gate::Changed,
            None if cancelled => {
                if let Some(p) = leftover {
                    host.workspace_discard(&p.token);
                }
                return Err(Stop::Cancelled);
            }
            None if self.now() >= deadline => {
                if let Some(p) = leftover {
                    host.workspace_discard(&p.token);
                }
                return Err(Stop::Timeout);
            }
            None => Gate::Expired,
        };
        if let Some(p) = leftover {
            host.workspace_discard(&p.token);
        }
        Ok(res)
    }

    /// Approve a pending step. The token must exist (S issued it), be unexpired, belong to a run still waiting at
    /// that node, and the stored workflow must still have the same version and the same node parameters.
    pub fn approve(&self, token: &str) -> Result<(), EngineError> {
        self.answer(token, true)
    }
    pub fn deny(&self, token: &str) -> Result<(), EngineError> {
        self.answer(token, false)
    }
    fn answer(&self, token: &str, yes: bool) -> Result<(), EngineError> {
        if !valid_token(token) {
            return Err(EngineError::Token(TokenError::Malformed));
        }
        let now = self.now();
        let mut s = self.lock();
        let b = s
            .approvals
            .remove(token)
            .ok_or(EngineError::Token(TokenError::Unknown))?;
        let current = s.wfs.get(&b.wf_id).and_then(|w| {
            (w.version == b.version)
                .then(|| w.graph.nodes.iter().find(|n| n.id == b.node_id))
                .flatten()
                .map(|n| fp(&n.spec))
        });
        let waiting = s
            .live
            .get(&b.run_id)
            .is_some_and(|l| !l.cancel && l.waiting.as_deref() == Some(b.node_id.as_str()));
        let err = if now >= b.expires_at {
            Some(TokenError::Expired)
        } else if !waiting || current.as_deref() != Some(b.fp.as_str()) {
            Some(TokenError::Changed)
        } else {
            None
        };
        let plan = b.plan;
        if let Some(l) = s.live.get_mut(&b.run_id) {
            l.decision = Some(match (err, yes) {
                (Some(_), _) => Decision::Changed,
                (None, true) => Decision::Approved(plan),
                (None, false) => Decision::Denied,
            });
        }
        drop(s);
        self.cv.notify_all();
        match err {
            Some(e) => Err(EngineError::Token(e)),
            None => Ok(()),
        }
    }

    pub fn cancel(&self, run_id: &str) -> Result<(), EngineError> {
        if !valid_run_id(run_id) {
            return Err(EngineError::Invalid("errors.automation.badId"));
        }
        let mut s = self.lock();
        let l = s.live.get_mut(run_id).ok_or(EngineError::NotFound)?;
        l.cancel = true;
        let queued = l.rec.status == RunStatus::Queued;
        if queued {
            s.queue.retain(|x| x != run_id);
        }
        drop(s);
        self.cv.notify_all();
        if queued {
            self.finish(run_id, RunStatus::Cancelled, Some("cancelled"));
        }
        Ok(())
    }

    fn effect(&self, domain: &'static str, ms: f64) {
        let until = self.now() + ms;
        self.lock().effects.push((domain, until));
    }

    /// Perform one action. Side effects run once (no retry); idempotent reads retry on transient errors.
    #[allow(clippy::type_complexity)]
    fn act(
        &self,
        run_id: &str,
        wf: &Workflow,
        node: &Node,
        host: Arc<dyn Host>,
        plan: Option<PreparedPlan>,
        deadline: f64,
    ) -> Result<Result<(&'static str, Option<&'static str>), ActError>, Stop> {
        let ctx = self.lock().live.get(run_id).and_then(|l| l.context.clone());
        match &node.spec {
            Spec::WorkspaceApply { .. } => self.effect("workspace", 180_000.0),
            Spec::FocusStart { .. } | Spec::FocusStop => self.effect("focus", 10_000.0),
            Spec::OpenProject { .. } | Spec::OpenIde { .. } | Spec::OpenProjectFolder { .. } => {
                self.effect("project", 10_000.0)
            }
            _ => {}
        }
        let mut attempt = 0;
        loop {
            let spec = node.spec.clone();
            let h = host.clone();
            let run = run_id.to_owned();
            let name = wf.name.clone();
            let ctx2 = ctx.clone();
            let plan2 = plan.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            let _ = std::thread::Builder::new()
                .name("s-automation-act".into())
                .spawn(move || {
                    let _ = tx.send(perform(h.as_ref(), &spec, &run, &name, ctx2, plan2));
                });
            let limit =
                (crate::catalog::ACTION_TIMEOUT_MS as f64).min((deadline - self.now()).max(0.0));
            let r = match rx.recv_timeout(Duration::from_millis(limit as u64)) {
                Ok(r) => r,
                // the call may still finish in the background; it is not retried and reported as a timeout
                Err(_) => return Ok(Err(ActError::Timeout)),
            };
            match r {
                Err(e) if node.spec.idempotent() && e.transient() && attempt < RETRIES => {
                    attempt += 1;
                    if self.sleep(run_id, self.now() + 1_000.0) {
                        return Err(Stop::Cancelled);
                    }
                }
                other => return Ok(other),
            }
        }
    }

    // ── queries ──

    pub fn runs(&self, wf: Option<&str>, limit: u32) -> Result<Vec<RunRecord>, EngineError> {
        if wf.is_some_and(|w| !valid_workflow_id(w)) {
            return Err(EngineError::Invalid("errors.automation.badId"));
        }
        let limit = limit.clamp(1, 200) as usize;
        let mut out: Vec<RunRecord> = {
            let s = self.lock();
            s.live
                .values()
                .filter(|l| wf.is_none_or(|w| l.rec.workflow_id == w))
                .map(|l| l.rec.clone())
                .collect()
        };
        if let Some(db) = &self.db {
            for r in db
                .auto_runs(wf, limit as i64)
                .map_err(|_| EngineError::Db)?
            {
                if !out.iter().any(|x| x.id == r.id) {
                    out.push(from_run_row(&r, vec![]));
                }
            }
        }
        out.sort_by(|a, b| b.started_at.total_cmp(&a.started_at));
        out.truncate(limit);
        Ok(out)
    }

    pub fn run_get(&self, id: &str) -> Result<RunRecord, EngineError> {
        if !valid_run_id(id) {
            return Err(EngineError::Invalid("errors.automation.badId"));
        }
        if let Some(l) = self.lock().live.get(id) {
            return Ok(l.rec.clone());
        }
        let db = self.db.as_ref().ok_or(EngineError::NotFound)?;
        let (r, steps) = db
            .auto_run_get(id)
            .map_err(|_| EngineError::Db)?
            .ok_or(EngineError::NotFound)?;
        Ok(from_run_row(&r, steps))
    }

    pub fn clear_history(&self, wf: Option<&str>) -> Result<u32, EngineError> {
        if wf.is_some_and(|w| !valid_workflow_id(w)) {
            return Err(EngineError::Invalid("errors.automation.badId"));
        }
        let db = self.db.as_ref().ok_or(EngineError::NoDatabase)?;
        let n = db.auto_runs_clear(wf).map_err(|_| EngineError::Db)?;
        self.changed();
        Ok(n as u32)
    }

    pub fn overview(&self) -> AutomationOverview {
        let mut s = self.lock();
        self.ensure_loaded(&mut s);
        let mut running: Vec<RunBrief> = s.live.values().map(|l| brief(&l.rec)).collect();
        running.sort_by(|a, b| b.at.total_cmp(&a.at));
        let pending: Vec<PendingApproval> = s
            .live
            .values()
            .filter_map(|l| l.rec.approval.clone())
            .collect();
        let watchers = s
            .wfs
            .values()
            .filter(|w| {
                w.enabled
                    && trigger_of(&w.graph).is_some_and(|t| {
                        matches!(
                            t.spec,
                            Spec::CpuHigh { .. }
                                | Spec::MemoryHigh { .. }
                                | Spec::DiskLow { .. }
                                | Spec::SystemAlert { .. }
                        )
                    })
            })
            .count() as u32;
        let timers = s.trig.values().filter(|t| t.next_due.is_some()).count() as u32;
        let ov = AutomationOverview {
            workflows: s.wfs.len() as u32,
            enabled: s.wfs.values().filter(|w| w.enabled).count() as u32,
            running,
            pending,
            last: None,
            paused: s.paused,
            scheduler: SchedulerStatus {
                timers: if s.paused { 0 } else { timers },
                watchers: if s.paused { 0 } else { watchers },
                queued: s.queue.len() as u32,
                suppressed: s.suppressed,
                dropped: s.dropped,
                tick_ms: if watchers > 0 && !s.paused {
                    WATCH_MS as u32
                } else {
                    0
                },
            },
        };
        drop(s);
        let last = self
            .db
            .as_ref()
            .and_then(|db| db.auto_runs(None, 1).ok())
            .and_then(|v| v.into_iter().next())
            .map(|r| from_run_row(&r, vec![]));
        AutomationOverview { last, ..ov }
    }

    /// Number of approvals in memory (tests / diagnostics).
    pub fn approvals_outstanding(&self) -> usize {
        self.lock().approvals.len()
    }
}

/// The side effect of one action through the host (which applies the owning engine's own checks).
fn perform(
    h: &dyn Host,
    spec: &Spec,
    run_id: &str,
    workflow: &str,
    context: Option<String>,
    plan: Option<PreparedPlan>,
) -> Result<(&'static str, Option<&'static str>), ActError> {
    let ui = |e: UiEffect| -> Result<(&'static str, Option<&'static str>), ActError> {
        if !h.ui_attached() {
            return Err(ActError::NoWindow);
        }
        h.ui(e);
        Ok(("ui", None))
    };
    match spec {
        Spec::Notify { text } => ui(UiEffect::Notify {
            run_id: run_id.into(),
            workflow: workflow.into(),
            text: text.clone(),
            context,
        }),
        Spec::ActivityLog { text } => {
            // the run history is the record; the UI feed only mirrors it when the window exists
            if h.ui_attached() {
                h.ui(UiEffect::Activity {
                    run_id: run_id.into(),
                    workflow: workflow.into(),
                    text: text.clone(),
                });
                Ok(("ui", None))
            } else {
                Ok(("history", Some("au.note.historyOnly")))
            }
        }
        Spec::OpenScreen { screen } => ui(UiEffect::Navigate {
            route: screen.route().into(),
        }),
        Spec::OpenProject { project_id } => {
            match h.check(spec).0 {
                Readiness::Ready => {}
                Readiness::Missing => return Err(ActError::NotFound),
                Readiness::Forbidden => return Err(ActError::Forbidden),
                Readiness::Unknown => return Err(ActError::Unavailable),
            }
            ui(UiEffect::Navigate {
                route: format!("#/projects/{project_id}"),
            })
        }
        Spec::FocusStart { preset } => match h.focus_start(*preset, workflow) {
            Some(r) => r.map(|ev| (ev, None)),
            None => ui(UiEffect::FocusStart {
                preset: *preset,
                goal: workflow.into(),
            }),
        },
        Spec::FocusStop => match h.focus_stop() {
            Some(r) => r.map(|ev| (ev, None)),
            None => ui(UiEffect::FocusStop),
        },
        Spec::WorkspacePrepare { workspace_id } => {
            // a preview only: the plan is dropped again (Apply prepares and shows its own)
            let p = h.workspace_plan(workspace_id)?;
            h.workspace_discard(&p.token);
            Ok(("workspaces", Some("au.note.planReady")))
        }
        Spec::WorkspaceApply { .. } => {
            let p = plan.ok_or(ActError::Changed)?;
            h.workspace_apply(&p.token)?;
            Ok(("workspaces", None))
        }
        Spec::SystemSummary | Spec::StorageSummary => {
            let text = h.summary(spec)?;
            ui(UiEffect::Notify {
                run_id: run_id.into(),
                workflow: workflow.into(),
                text,
                context,
            })
            .map(|_| (spec.source(), None))
        }
        Spec::OpenProjectFolder { .. }
        | Spec::OpenIde { .. }
        | Spec::OpenApp { .. }
        | Spec::OpenKnowledgeDoc { .. }
        | Spec::StorageScan { .. }
        | Spec::RunProfile { .. }
        | Spec::SetVolume { .. }
        | Spec::PauseMedia
        | Spec::SetBrightness { .. }
        | Spec::LockComputer => h.perform(spec).map(|ev| (ev, None)),
        _ => Err(ActError::Internal),
    }
}

fn brief(r: &RunRecord) -> RunBrief {
    RunBrief {
        id: r.id.clone(),
        status: r.status,
        at: r.started_at,
    }
}

/// Stored record → workflow, re-validated (stored data is untrusted). A record that cannot be parsed or breaks a
/// hard limit is shown as damaged and can never run; one that fails semantic validation is never enabled.
pub fn from_row(r: &WorkflowRow) -> Workflow {
    let parsed = serde_json::from_str::<Def>(&r.definition).ok();
    let (graph, policy, mut damaged) = match parsed {
        Some(d) => (d.graph, d.policy, false),
        None => (
            Graph {
                nodes: vec![],
                edges: vec![],
            },
            Policy::default(),
            true,
        ),
    };
    if r.schema != DEF_SCHEMA as i64 || !valid_workflow_id(&r.id) || r.version < 1 {
        damaged = true;
    }
    let draft = WorkflowDraft {
        id: Some(r.id.clone()),
        base_version: None,
        name: r.name.clone(),
        description: r.description.clone(),
        enabled: r.enabled,
        graph,
        policy,
    };
    if check_draft(&draft).is_err() {
        damaged = true;
    }
    let ok = !damaged && !blocking(&validate(&draft.graph, &draft.policy));
    Workflow {
        id: r.id.clone(),
        name: draft.name,
        description: draft.description,
        enabled: r.enabled && ok,
        version: r.version.clamp(1, u32::MAX as i64) as u32,
        schema: r.schema.clamp(0, u32::MAX as i64) as u32,
        template: r.template.clone(),
        graph: if damaged {
            Graph {
                nodes: vec![],
                edges: vec![],
            }
        } else {
            draft.graph
        },
        policy: draft.policy,
        created_at: r.created_at as f64,
        updated_at: r.updated_at as f64,
        last_run: None,
        damaged,
    }
}

fn run_row(r: &RunRecord) -> RunRow {
    RunRow {
        id: r.id.clone(),
        workflow_id: r.workflow_id.clone(),
        workflow_version: r.workflow_version as i64,
        workflow_name: r.workflow_name.chars().take(MAX_NAME).collect(),
        origin: match r.origin {
            Origin::Manual => "manual",
            Origin::Trigger => "trigger",
        }
        .into(),
        trigger_kind: r.trigger.clone(),
        evidence: r.evidence.clone(),
        status: r.status.as_str().into(),
        started_at: r.started_at as i64,
        ended_at: r.ended_at.map(|x| x as i64),
        error: r.error.clone(),
    }
}

fn step_row(seq: usize, s: &StepRecord) -> StepRow {
    StepRow {
        seq: seq as i64,
        node_id: s.node_id.clone(),
        spec: s.spec.clone(),
        started_at: s.started_at as i64,
        ended_at: s.ended_at.map(|x| x as i64),
        result: s.result.map(|x| x.as_str().into()),
        error: s.error.clone(),
        approval: s.approval.as_str().into(),
        evidence: s.evidence.clone(),
        note: s.note.clone(),
    }
}

fn from_run_row(r: &RunRow, steps: Vec<StepRow>) -> RunRecord {
    RunRecord {
        id: r.id.clone(),
        workflow_id: r.workflow_id.clone(),
        workflow_version: r.workflow_version.clamp(0, u32::MAX as i64) as u32,
        workflow_name: r.workflow_name.clone(),
        origin: if r.origin == "manual" {
            Origin::Manual
        } else {
            Origin::Trigger
        },
        trigger: r.trigger_kind.clone(),
        evidence: r.evidence.clone(),
        status: RunStatus::parse(&r.status),
        started_at: r.started_at as f64,
        ended_at: r.ended_at.map(|x| x as f64),
        error: r.error.clone(),
        steps: steps
            .into_iter()
            .map(|s| StepRecord {
                node_id: s.node_id,
                spec: s.spec,
                started_at: s.started_at as f64,
                ended_at: s.ended_at.map(|x| x as f64),
                result: s.result.as_deref().map(StepResult::parse),
                error: s.error,
                approval: ApprovalState::parse(&s.approval),
                evidence: s.evidence,
                note: s.note,
            })
            .collect(),
        approval: None,
    }
}
