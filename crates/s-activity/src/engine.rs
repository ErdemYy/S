//! The Activity engine: owns the Focus engine, the ingestion hub, S's run-time coverage, retention, day plans,
//! settings, the two confirmation-gated actions (enable the app observer, clear history) and a 1 s ticker that only
//! does work while a Focus segment is counting (otherwise a 5 s idle loop with one coverage write per minute).
use crate::apps::{Observer, SampleSource};
use crate::clock::Clock;
use crate::focus::{FocusEngine, FocusSignal, Signal};
use crate::hub::Hub;
use crate::insights;
use crate::model::*;
use crate::query::{self, QueryError};
use s_persistence::Db;
use s_persistence::activity::PlanRow;
use s_security::confirm::{ConfirmError, Confirmations};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A coverage heartbeat gap above this means S was not running / the machine slept.
pub const UPTIME_GAP_MS: u64 = 3 * 60_000;
const HEARTBEAT_MS: u64 = 60_000;
const PRUNE_MS: u64 = 3_600_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActError {
    Invalid(&'static str),
    NotFound,
    Busy,
    State,
    Confirm(ConfirmError),
    Unavailable,
    Storage,
    Unsupported,
}
impl From<QueryError> for ActError {
    fn from(e: QueryError) -> Self {
        match e {
            QueryError::Invalid(f) => ActError::Invalid(f),
            QueryError::Storage => ActError::Storage,
        }
    }
}
impl From<s_persistence::PersistError> for ActError {
    fn from(_: s_persistence::PersistError) -> Self {
        ActError::Storage
    }
}
impl From<crate::focus::FocusError> for ActError {
    fn from(e: crate::focus::FocusError) -> Self {
        use crate::focus::FocusError as F;
        match e {
            F::Busy => ActError::Busy,
            F::State => ActError::State,
            F::Invalid(f) => ActError::Invalid(f),
            F::NotFound => ActError::NotFound,
            F::Storage => ActError::Storage,
        }
    }
}

type SourceFactory = Box<dyn Fn() -> Option<Box<dyn SampleSource>> + Send + Sync>;
type FocusListener = Box<dyn Fn(&FocusSignal) + Send + Sync>;
/// Currently active, verified system warnings: (alert id, rule id). None = no data (sampler idle / alerts off).
type AlertSource = Box<dyn Fn() -> Option<Vec<(String, String)>> + Send + Sync>;

struct Uptime {
    id: i64,
    last_mono: u64,
    last_wall: i64,
}

struct Ticks {
    heartbeat: u64,
    prune: u64,
}

pub struct Activity {
    db: Option<Arc<Db>>,
    clock: Arc<dyn Clock>,
    pub focus: Arc<FocusEngine>,
    pub hub: Hub,
    uptime: Mutex<Option<Uptime>>,
    ticks: Mutex<Ticks>,
    clears: Confirmations<(ActClearScope, Option<(i64, i64)>)>,
    consents: Confirmations<()>,
    observer: Mutex<Option<Observer>>,
    source: SourceFactory,
    stop: AtomicBool,
    listener: Arc<Mutex<Option<FocusListener>>>,
    alerts: Mutex<Option<AlertSource>>,
    active_alerts: Mutex<std::collections::HashSet<String>>,
}

fn db_ok(db: &Option<Arc<Db>>) -> Result<&Db, ActError> {
    db.as_deref().ok_or(ActError::Unavailable)
}

impl Activity {
    /// `source` builds the foreground-app sample source (None = unsupported on this platform; tests: synthetic).
    pub fn new(db: Option<Arc<Db>>, clock: Arc<dyn Clock>, source: SourceFactory) -> Arc<Self> {
        let focus = FocusEngine::new(db.clone(), clock.clone());
        let now = clock.wall_ms();
        let uptime = db
            .as_deref()
            .and_then(|d| d.uptime_start(now).ok())
            .map(|id| Uptime {
                id,
                last_mono: clock.mono_ms(),
                last_wall: now,
            });
        let me = Arc::new(Self {
            hub: Hub::new(db.clone()),
            focus,
            uptime: Mutex::new(uptime),
            ticks: Mutex::new(Ticks {
                heartbeat: clock.mono_ms(),
                prune: 0,
            }),
            clears: Confirmations::new(Duration::from_secs(300)),
            consents: Confirmations::new(Duration::from_secs(300)),
            observer: Mutex::new(None),
            source,
            stop: AtomicBool::new(false),
            listener: Arc::new(Mutex::new(None)),
            alerts: Mutex::new(None),
            active_alerts: Mutex::new(Default::default()),
            clock,
            db,
        });
        // plan bookkeeping, then the shell's listener (automation + UI)
        let db2 = me.db.clone();
        let l2 = me.listener.clone();
        me.focus.on_signal(Box::new(move |s| {
            if s.kind == Signal::Completed
                && let (Some(db), Some(pid)) = (db2.as_deref(), s.plan_id.as_deref())
                && let Ok(Some(mut p)) = db.plan_get(pid)
                && p.state == "planned"
            {
                p.state = "done".into();
                p.session_id = Some(s.session_id.clone());
                let _ = db.plan_put(&p);
            }
            if let Some(l) = l2.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
                l(s);
            }
        }));
        let _ = me.prune();
        if me.setting_bool("app_tracking") {
            me.start_observer();
        }
        me
    }

    /// Where verified system warnings come from (the shell passes the sampler's cached alerts).
    pub fn set_alert_source(&self, a: AlertSource) {
        *self.alerts.lock().unwrap_or_else(|p| p.into_inner()) = Some(a);
    }

    /// A warning that became active since the last look is one event (no repeats while it stays active).
    pub fn poll_alerts(&self) {
        let cur = match self
            .alerts
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_ref()
        {
            Some(f) => f(),
            None => return,
        };
        let Some(cur) = cur else { return };
        let now = self.clock.wall_ms();
        let clean = |s: &str| -> String {
            s.chars()
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':'))
                .take(48)
                .collect()
        };
        let mut seen = self.active_alerts.lock().unwrap_or_else(|p| p.into_inner());
        let ids: std::collections::HashSet<String> = cur.iter().map(|(id, _)| clean(id)).collect();
        for (id, rule) in &cur {
            let key = clean(id);
            if key.is_empty() || seen.contains(&key) {
                continue;
            }
            let _ = self.hub.ingest(
                Ingest {
                    kind: IngestKind::SystemWarning,
                    at: now,
                    duration_ms: None,
                    project_id: None,
                    workspace_id: None,
                    session_id: None,
                    subject: clean(rule),
                    dedup: format!("sys:{key}:{now}"),
                },
                now,
            );
        }
        *seen = ids;
    }

    pub fn on_focus(&self, l: FocusListener) {
        *self.listener.lock().unwrap_or_else(|p| p.into_inner()) = Some(l);
    }

    /// Start the ticker thread (focus accounting, coverage heartbeat, retention).
    pub fn start(self: &Arc<Self>) {
        let me = Arc::downgrade(self);
        let _ = std::thread::Builder::new()
            .name("s-activity-tick".into())
            .spawn(move || {
                loop {
                    let Some(a) = me.upgrade() else { return };
                    if a.stop.load(Ordering::SeqCst) {
                        return;
                    }
                    let counting = a.focus.tick();
                    a.maintain();
                    drop(a);
                    std::thread::sleep(Duration::from_millis(if counting { 1_000 } else { 5_000 }));
                }
            });
    }

    /// Coverage heartbeat (once a minute) and retention (once an hour).
    pub fn maintain(&self) {
        let mono = self.clock.mono_ms();
        let (hb, pr) = {
            let mut t = self.ticks.lock().unwrap_or_else(|p| p.into_inner());
            let hb = mono.saturating_sub(t.heartbeat) >= HEARTBEAT_MS;
            if hb {
                t.heartbeat = mono;
            }
            let pr = t.prune == 0 || mono.saturating_sub(t.prune) >= PRUNE_MS;
            if pr {
                t.prune = mono.max(1);
            }
            (hb, pr)
        };
        if hb {
            self.heartbeat();
            self.poll_alerts();
        }
        if pr {
            let _ = self.prune();
        }
    }

    /// Extend the current coverage row, or — after a gap (sleep, freeze) — close it and open a new one.
    pub fn heartbeat(&self) {
        let Some(db) = self.db.as_deref() else { return };
        let mono = self.clock.mono_ms();
        let now = self.clock.wall_ms();
        let mut g = self.uptime.lock().unwrap_or_else(|p| p.into_inner());
        match g.as_mut() {
            Some(u) if mono.saturating_sub(u.last_mono) > UPTIME_GAP_MS => {
                // the old row keeps its last observation; the gap is not covered
                let _ = db.uptime_end(u.id, u.last_wall, "gap");
                if let Ok(id) = db.uptime_start(now) {
                    *u = Uptime {
                        id,
                        last_mono: mono,
                        last_wall: now,
                    };
                }
            }
            Some(u) => {
                let _ = db.uptime_touch(u.id, now);
                u.last_mono = mono;
                u.last_wall = now;
            }
            None => {
                if let Ok(id) = db.uptime_start(now) {
                    *g = Some(Uptime {
                        id,
                        last_mono: mono,
                        last_wall: now,
                    });
                }
            }
        }
    }

    /// S is closing.
    pub fn shutdown(&self) {
        self.stop.store(true, Ordering::SeqCst);
        self.focus.shutdown();
        self.stop_observer();
        self.hub.flush();
        if let (Some(db), Some(u)) = (
            self.db.as_deref(),
            self.uptime.lock().unwrap_or_else(|p| p.into_inner()).take(),
        ) {
            let _ = db.uptime_end(u.id, self.clock.wall_ms(), "exit");
        }
    }

    // ── settings ──
    fn setting(&self, key: &str) -> Option<String> {
        self.db.as_deref()?.act_setting_get(key).ok().flatten()
    }
    fn setting_bool(&self, key: &str) -> bool {
        self.setting(key).as_deref() == Some("1")
    }
    pub fn retention_days(&self) -> u32 {
        self.setting("retention_days")
            .and_then(|v| v.parse().ok())
            .filter(|v| RETENTION_DAYS.contains(v))
            .unwrap_or(DEFAULT_RETENTION_DAYS)
    }
    pub fn daily_goal(&self) -> u32 {
        self.setting("daily_goal_min")
            .and_then(|v| v.parse().ok())
            .filter(|v| GOAL_MIN.contains(v))
            .unwrap_or(DEFAULT_GOAL_MIN)
    }
    pub fn app_tracking(&self) -> bool {
        self.setting_bool("app_tracking")
    }

    pub fn settings(&self) -> Result<Settings, ActError> {
        let db = db_ok(&self.db)?;
        let (counts, oldest) = db.act_totals()?;
        let supported = (self.source)().is_some();
        Ok(Settings {
            app_tracking: self.app_tracking(),
            app_observer: if !supported {
                "unsupported".into()
            } else if self
                .observer
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .is_some()
            {
                "running".into()
            } else {
                "off".into()
            },
            retention_days: self.retention_days(),
            daily_goal_min: self.daily_goal(),
            counts: counts.into(),
            oldest: oldest.map(|v| v as f64),
            hub: self.hub.stats(),
        })
    }

    pub fn set_settings(&self, p: &SettingsPatch) -> Result<Settings, ActError> {
        let db = db_ok(&self.db)?;
        if let Some(d) = p.retention_days
            && !RETENTION_DAYS.contains(&d)
        {
            return Err(ActError::Invalid("retentionDays"));
        }
        if let Some(g) = p.daily_goal_min
            && !GOAL_MIN.contains(&g)
        {
            return Err(ActError::Invalid("dailyGoalMin"));
        }
        if p.app_tracking == Some(true) {
            // consent is a separate, previewed step
            return Err(ActError::Invalid("appTracking"));
        }
        if let Some(d) = p.retention_days {
            db.act_setting_set("retention_days", &d.to_string())?;
            let _ = self.prune();
        }
        if let Some(g) = p.daily_goal_min {
            db.act_setting_set("daily_goal_min", &g.to_string())?;
        }
        if p.app_tracking == Some(false) {
            db.act_setting_set("app_tracking", "0")?;
            self.stop_observer();
        }
        self.settings()
    }

    pub fn plan_app_tracking(&self) -> TrackingPlan {
        let supported = (self.source)().is_some();
        TrackingPlan {
            token: if supported {
                self.consents.issue(())
            } else {
                String::new()
            },
            collects: [
                "act.c.appId",
                "act.c.switchTime",
                "act.c.idle",
                "act.c.interval",
            ]
            .map(String::from)
            .to_vec(),
            never: [
                "act.n.keys",
                "act.n.mouse",
                "act.n.screen",
                "act.n.titles",
                "act.n.documents",
                "act.n.urls",
                "act.n.clipboard",
                "act.n.ai",
            ]
            .map(String::from)
            .to_vec(),
            supported,
        }
    }

    pub fn execute_app_tracking(&self, token: &str) -> Result<Settings, ActError> {
        self.consents.take(token).map_err(ActError::Confirm)?;
        if (self.source)().is_none() {
            return Err(ActError::Unsupported);
        }
        db_ok(&self.db)?.act_setting_set("app_tracking", "1")?;
        self.start_observer();
        self.settings()
    }

    fn start_observer(&self) {
        let mut g = self.observer.lock().unwrap_or_else(|p| p.into_inner());
        if g.is_some() {
            return;
        }
        if let (Some(db), Some(src)) = (self.db.clone(), (self.source)()) {
            *g = Observer::start(db, src, s_persistence::now_ms);
        }
    }
    fn stop_observer(&self) {
        if let Some(o) = self
            .observer
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take()
        {
            o.stop();
        }
    }

    // ── clearing and retention ──
    fn range(input: &ClearInput) -> Result<Option<(i64, i64)>, ActError> {
        match (input.from, input.to) {
            (None, None) => Ok(None),
            (Some(f), Some(t)) => {
                let (f, t) = (query::ts(f, "from")?, query::ts(t, "to")?);
                if t <= f {
                    return Err(ActError::Invalid("range"));
                }
                Ok(Some((f, t)))
            }
            _ => Err(ActError::Invalid("range")),
        }
    }

    pub fn plan_clear(&self, input: &ClearInput) -> Result<ClearPlan, ActError> {
        let db = db_ok(&self.db)?;
        let range = Self::range(input)?;
        let counts = db.act_count(input.scope.db(), range)?;
        Ok(ClearPlan {
            token: self.clears.issue((input.scope, range)),
            scope: input.scope,
            from: input.from,
            to: input.to,
            counts: counts.into(),
        })
    }

    pub fn execute_clear(&self, token: &str) -> Result<Counts, ActError> {
        let (scope, range) = self.clears.take(token).map_err(ActError::Confirm)?;
        let db = db_ok(&self.db)?;
        Ok(db.act_clear(scope.db(), range)?.into())
    }

    pub fn prune(&self) -> Result<Counts, ActError> {
        let db = db_ok(&self.db)?;
        let before = self.clock.wall_ms() - self.retention_days() as i64 * 86_400_000;
        Ok(db.act_prune(before)?.into())
    }

    // ── ingestion ──
    pub fn ingest(&self, e: Ingest) -> Result<(), Reject> {
        self.hub.ingest(e, self.clock.wall_ms())
    }

    // ── queries ──
    pub fn timeline(&self, q: &TimelineQuery) -> Result<TimelineResult, ActError> {
        let db = db_ok(&self.db)?;
        self.focus.flush();
        // the current run is covered up to now (otherwise up to the last 60 s heartbeat)
        self.heartbeat();
        Ok(query::timeline(db, q, self.app_tracking())?)
    }

    pub fn summary(&self, q: &SummaryQuery) -> Result<Vec<BucketSummary>, ActError> {
        let db = db_ok(&self.db)?;
        self.focus.flush();
        // the current run is covered up to now (otherwise up to the last 60 s heartbeat)
        self.heartbeat();
        Ok(insights::summarize(
            db,
            q,
            self.clock.wall_ms(),
            self.daily_goal(),
        )?)
    }

    pub fn sessions(&self, q: &SessionQuery) -> Result<Vec<FocusSession>, ActError> {
        let db = db_ok(&self.db)?;
        let (f, t) = (query::ts(q.from, "from")?, query::ts(q.to, "to")?);
        if t <= f || t - f > 400 * 86_400_000 {
            return Err(ActError::Invalid("range"));
        }
        if q.limit == 0 || q.limit > 500 {
            return Err(ActError::Invalid("limit"));
        }
        if let Some(p) = &q.project_id
            && !valid_ref(p, 24)
        {
            return Err(ActError::Invalid("projectId"));
        }
        self.focus.flush();
        let mut out = vec![];
        let mut rows = db.focus_range(f, t, 20_000)?;
        rows.retain(|r| {
            q.project_id
                .as_ref()
                .is_none_or(|p| r.project_id.as_ref() == Some(p))
        });
        rows.reverse(); // newest first
        for r in rows.into_iter().take(q.limit as usize) {
            if let Some(s) = self.session_of(db, &r.id)? {
                out.push(s);
            }
        }
        Ok(out)
    }

    fn session_of(&self, db: &Db, id: &str) -> Result<Option<FocusSession>, ActError> {
        let Some((r, iv)) = db.focus_get(id)? else {
            return Ok(None);
        };
        let Some(mode) = Mode::parse(&r.mode) else {
            return Ok(None);
        };
        Ok(Some(FocusSession {
            id: r.id,
            mode,
            project_id: r.project_id.filter(|p| valid_ref(p, 24)),
            workspace_id: r.workspace_id.filter(|p| valid_ref(p, 24)),
            plan_id: r.plan_id,
            planned_ms: r.planned_ms.map(|v| v as f64),
            break_planned_ms: r.break_planned_ms.map(|v| v as f64),
            started_at: r.started_at as f64,
            ended_at: r.ended_at.map(|v| v as f64),
            active_ms: r.active_ms as f64,
            break_ms: r.break_ms as f64,
            state: r.state,
            note: r.note,
            intervals: iv
                .into_iter()
                .map(|i| FocusInterval {
                    kind: i.kind,
                    start: i.start_at as f64,
                    end: i.end_at.map(|v| v as f64),
                    reason: i.reason,
                })
                .collect(),
        }))
    }

    pub fn session(&self, id: &str) -> Result<FocusSession, ActError> {
        if !(id.len() == 18 && id.starts_with("fs") && valid_ref(id, 18)) {
            return Err(ActError::Invalid("sessionId"));
        }
        let db = db_ok(&self.db)?;
        self.focus.flush();
        self.session_of(db, id)?.ok_or(ActError::NotFound)
    }

    // ── focus (plan-aware start) ──
    pub fn start_focus(&self, input: &StartInput) -> Result<FocusStatus, ActError> {
        if let Some(pid) = &input.plan_id {
            let db = db_ok(&self.db)?;
            match db.plan_get(pid)? {
                Some(p) if p.state == "planned" => {}
                Some(_) => return Err(ActError::State),
                None => return Err(ActError::NotFound),
            }
        }
        let st = self.focus.start(input)?;
        if let (Some(pid), Some(db), Some(sid)) =
            (&input.plan_id, self.db.as_deref(), st.session_id.as_ref())
            && let Ok(Some(mut p)) = db.plan_get(pid)
        {
            p.session_id = Some(sid.clone());
            let _ = db.plan_put(&p);
        }
        Ok(st)
    }

    // ── daily goal ──
    pub fn set_goal(&self, day: &str, minutes: Option<u32>) -> Result<(), ActError> {
        if !insights::valid_day(day) {
            return Err(ActError::Invalid("day"));
        }
        if let Some(m) = minutes
            && !GOAL_MIN.contains(&m)
        {
            return Err(ActError::Invalid("minutes"));
        }
        db_ok(&self.db)?.focus_goal_set(day, minutes.map(|m| m as i64))?;
        Ok(())
    }

    // ── day plans ──
    fn plan_of(r: PlanRow) -> Option<Plan> {
        Some(Plan {
            mode: Mode::parse(&r.mode)?,
            state: PlanState::parse(&r.state)?,
            id: r.id,
            day: r.day,
            title: safe_subject(&r.title).unwrap_or_default(),
            start_at: r.start_at.map(|v| v as f64),
            planned_min: r.planned_min.clamp(0, 480) as u32,
            project_id: r.project_id.filter(|p| valid_ref(p, 24)),
            workspace_id: r.workspace_id.filter(|p| valid_ref(p, 24)),
            session_id: r.session_id,
        })
    }

    pub fn plans(&self, day: &str) -> Result<Vec<Plan>, ActError> {
        if !insights::valid_day(day) {
            return Err(ActError::Invalid("day"));
        }
        Ok(db_ok(&self.db)?
            .plans_for_day(day)?
            .into_iter()
            .filter_map(Self::plan_of)
            .collect())
    }

    pub fn save_plan(&self, p: &PlanInput) -> Result<Plan, ActError> {
        let db = db_ok(&self.db)?;
        if !insights::valid_day(&p.day) {
            return Err(ActError::Invalid("day"));
        }
        let title = p.title.trim();
        if title.is_empty()
            || title.chars().count() > PLAN_TITLE_MAX
            || safe_subject(title).is_none()
        {
            return Err(ActError::Invalid("title"));
        }
        if !(5..=480).contains(&p.planned_min) {
            return Err(ActError::Invalid("plannedMin"));
        }
        for (v, f) in [
            (&p.project_id, "projectId"),
            (&p.workspace_id, "workspaceId"),
        ] {
            if let Some(v) = v
                && !valid_ref(v, 24)
            {
                return Err(ActError::Invalid(f));
            }
        }
        let start_at = match p.start_at {
            Some(v) => Some(query::ts(v, "startAt")?),
            None => None,
        };
        let existing = match &p.id {
            Some(id) => {
                if !(id.len() == 18 && id.starts_with("pl") && valid_ref(id, 18)) {
                    return Err(ActError::Invalid("id"));
                }
                Some(db.plan_get(id)?.ok_or(ActError::NotFound)?)
            }
            None => {
                if db.plan_count_for_day(&p.day)? >= PLANS_PER_DAY {
                    return Err(ActError::Invalid("tooMany"));
                }
                None
            }
        };
        let row = PlanRow {
            id: existing
                .as_ref()
                .map(|e| e.id.clone())
                .unwrap_or_else(|| format!("pl{}", s_security::confirm::random_hex(8))),
            day: p.day.clone(),
            title: title.to_owned(),
            start_at,
            planned_min: p.planned_min as i64,
            mode: p.mode.as_str().into(),
            project_id: p.project_id.clone(),
            workspace_id: p.workspace_id.clone(),
            state: existing
                .as_ref()
                .map(|e| e.state.clone())
                .unwrap_or_else(|| "planned".into()),
            session_id: existing.as_ref().and_then(|e| e.session_id.clone()),
            created_at: existing
                .as_ref()
                .map(|e| e.created_at)
                .unwrap_or_else(|| self.clock.wall_ms()),
        };
        db.plan_put(&row)?;
        Self::plan_of(row).ok_or(ActError::Storage)
    }

    pub fn set_plan_state(&self, id: &str, state: PlanState) -> Result<Plan, ActError> {
        let db = db_ok(&self.db)?;
        if !(id.len() == 18 && id.starts_with("pl") && valid_ref(id, 18)) {
            return Err(ActError::Invalid("id"));
        }
        let mut r = db.plan_get(id)?.ok_or(ActError::NotFound)?;
        r.state = state.as_str().into();
        db.plan_put(&r)?;
        Self::plan_of(r).ok_or(ActError::Storage)
    }

    pub fn delete_plan(&self, id: &str) -> Result<(), ActError> {
        if !(id.len() == 18 && id.starts_with("pl") && valid_ref(id, 18)) {
            return Err(ActError::Invalid("id"));
        }
        if db_ok(&self.db)?.plan_delete(id)? {
            Ok(())
        } else {
            Err(ActError::NotFound)
        }
    }
}
