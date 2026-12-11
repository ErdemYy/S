//! Session records, revisions, and the restore executor.
//!
//! Restore rules (docs/SESSION_SECURITY_MODEL.md):
//! - Nothing runs without a plan the user saw. A plan is kept here behind a single-use token together with a digest of
//!   what was shown; a new preview, an edited session or an expired token voids it.
//! - Services and AI command-line terminals never start with the plan: their steps wait for their own approval.
//! - AI tasks, knowledge, research and focus are only presented; nothing is continued, searched or started.
//! - Every step's state is journalled. After an unexpected end S shows the run as interrupted and repeats nothing.
//! - Cancelling stops what has not started. Nothing that is open is closed.
use crate::compare::compare;
use crate::contracts::{Environment, SessionEvent};
use crate::model::*;
use crate::now_ms;
use s_persistence::Db;
use s_persistence::sessions::{RestoreRow, RevisionRow, SessionRow};
use s_security::audit::Audit;
use s_security::confirm::{Confirmations, random_hex};
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const PLAN_TTL: Duration = Duration::from_secs(120);
const KEEP_RUNS: i64 = 50;
/// above this share of memory in use S waits, then leaves a starting step out
const MEMORY_LIMIT: u32 = 95;
const CHANGES_MAX: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SesError {
    NotFound,
    /// the stored record cannot be read
    Damaged,
    Invalid(&'static str),
    Limit,
    /// somebody saved it meanwhile
    Conflict,
    /// another restore is running
    Busy,
    Confirm,
    /// what the user approved is not what would run now
    Stale,
    Storage,
    Host(&'static str),
}
impl SesError {
    pub fn key(&self) -> &'static str {
        match self {
            SesError::NotFound => "ses.err.notFound",
            SesError::Damaged => "ses.err.damaged",
            SesError::Invalid(_) => "ses.err.invalid",
            SesError::Limit => "ses.err.limit",
            SesError::Conflict => "ses.err.conflict",
            SesError::Busy => "ses.err.busy",
            SesError::Confirm => "ses.err.confirm",
            SesError::Stale => "ses.err.stale",
            SesError::Storage => "ses.err.storage",
            SesError::Host(k) => k,
        }
    }
}
impl From<s_persistence::PersistError> for SesError {
    fn from(_: s_persistence::PersistError) -> Self {
        SesError::Storage
    }
}

/// What the engines behind a session say about restoring it now.
#[derive(Debug, Default)]
pub struct Preview {
    pub steps: Vec<PlanStep>,
    /// the window engine's own single-use plan for the selected apps
    pub apps: Option<String>,
    pub warnings: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub state: StepState,
    pub reason: Option<String>,
}
impl Outcome {
    pub fn new(state: StepState, reason: Option<&str>) -> Outcome {
        Outcome {
            state,
            reason: reason.map(str::to_owned),
        }
    }
    pub fn done() -> Outcome {
        Outcome::new(StepState::Completed, None)
    }
}
/// Details of one step that needs its own approval, and the owning engine's token for it.
#[derive(Debug, Clone, Default)]
pub struct Ask {
    pub details: Vec<Detail>,
    pub warnings: Vec<String>,
    pub token: Option<String>,
}

/// The engines S already has. Every method checks the reference again; none of them takes a program or a command.
pub trait Host: Send + Sync {
    /// Read-only. `exclude`: keys the user left out.
    fn preview(&self, doc: &Doc, exclude: &[String]) -> Preview;
    fn drop_apps(&self, token: &str);
    /// Runs the approved app plan; returns when it ended or was cancelled.
    fn run_apps(
        &self,
        token: &str,
        steps: &[PlanStep],
        choices: &[Choice],
        ai: &[String],
        cancel: &AtomicBool,
        report: &dyn Fn(&str, Outcome),
    ) -> Result<(), &'static str>;
    /// Browser tabs or one terminal.
    fn run_step(&self, doc: &Doc, step: &PlanStep, cancel: &AtomicBool) -> Outcome;
    fn ask(&self, doc: &Doc, key: &str) -> Result<Ask, &'static str>;
    fn approve(&self, doc: &Doc, key: &str, token: Option<&str>) -> Outcome;
    /// percent of physical memory in use, when known
    fn memory_load(&self) -> Option<u32>;
    fn changed(&self);
    fn event(&self, e: SessionEvent);
}

struct Stored {
    session_id: String,
    revision: i64,
    of_revision: Option<u32>,
    resume_of: Option<String>,
    doc: Doc,
    steps: Vec<PlanStep>,
    apps: Option<String>,
    digest: String,
}

struct Current {
    run: Run,
    doc: Doc,
}

pub struct Sessions {
    db: Option<Arc<Db>>,
    host: Arc<dyn Host>,
    audit: Audit,
    plans: Confirmations<Stored>,
    asks: Confirmations<(String, String, Option<String>)>,
    deletes: Confirmations<String>,
    /// the token of the newest preview: a new one voids it
    last_plan: Mutex<Option<String>>,
    run: Mutex<Option<Current>>,
    running: AtomicBool,
    cancel: AtomicBool,
    /// (session, prepared here but not saved since)
    used: Mutex<Option<(String, bool)>>,
    settings: Mutex<Settings>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}
pub fn valid_id(id: &str, prefix: &str) -> bool {
    id.len() == 18
        && id.starts_with(prefix)
        && id[2..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn parse(json: &str) -> Option<Doc> {
    serde_json::from_str::<Doc>(json)
        .ok()
        .filter(|d| check(d).is_ok())
}

fn summary(r: &SessionRow) -> Summary {
    let doc = parse(&r.json);
    let d = doc.clone().unwrap_or_else(|| Doc::new("", Kind::Custom));
    Summary {
        id: r.id.clone(),
        name: d.name.clone(),
        description: d.description.clone(),
        kind: d.kind,
        icon: d.icon,
        color: d.color,
        tags: d.tags.clone(),
        project_id: d.project_id.clone(),
        favorite: r.favorite,
        archived: r.archived,
        template: r.template,
        revision: r.revision as u32,
        resources: d.resources(),
        next_steps: d.notes.next_steps.chars().take(200).collect(),
        created_at: r.created_at as f64,
        updated_at: r.updated_at as f64,
        last_restored: r.last_restored.map(|x| x as f64),
        last_result: r.last_result.as_deref().and_then(RunState::parse),
        damaged: doc.is_none(),
    }
}

/// SHA-256 over what the user sees, without temporary window handles.
fn digest(session: &str, revision: i64, of: Option<u32>, steps: &[PlanStep]) -> String {
    let mut h = Sha256::new();
    h.update(format!("{session}\n{revision}\n{of:?}\n"));
    for s in steps {
        let mut s = s.clone();
        s.candidates.clear();
        h.update(serde_json::to_vec(&s).unwrap_or_default());
        h.update(b"\n");
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn verdict(steps: &[RunStep], cancelled: bool) -> RunState {
    use StepState as S;
    if steps
        .iter()
        .any(|s| matches!(s.state, S::Pending | S::Running))
    {
        return RunState::Running;
    }
    if cancelled {
        return RunState::Cancelled;
    }
    if steps.iter().any(|s| s.state == S::AwaitingApproval) {
        return RunState::AwaitingApproval;
    }
    let ok = steps.iter().any(|s| s.state == S::Completed);
    let bad = steps.iter().any(|s| {
        matches!(
            s.state,
            S::Failed | S::Unavailable | S::Cancelled | S::Unknown
        )
    });
    match (ok, bad) {
        (_, false) => RunState::Completed,
        (true, true) => RunState::Partial,
        (false, true) => RunState::Failed,
    }
}

impl Sessions {
    /// Idle: one small settings read, and restores S did not finish last time become `interrupted`. No thread.
    pub fn new(db: Option<Arc<Db>>, host: Arc<dyn Host>, audit: Audit) -> Self {
        let settings = db
            .as_deref()
            .and_then(|d| d.ses_setting("settings").ok().flatten())
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .filter(Settings::valid)
            .unwrap_or_default();
        let me = Sessions {
            db,
            host,
            audit,
            plans: Confirmations::new(PLAN_TTL),
            asks: Confirmations::new(PLAN_TTL),
            deletes: Confirmations::new(PLAN_TTL),
            last_plan: Mutex::new(None),
            run: Mutex::new(None),
            running: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
            used: Mutex::new(None),
            settings: Mutex::new(settings),
        };
        me.settle();
        me
    }

    fn db(&self) -> Result<&Db, SesError> {
        self.db.as_deref().ok_or(SesError::Storage)
    }

    fn settle(&self) {
        let Ok(db) = self.db() else { return };
        for r in db.ses_restores(50).unwrap_or_default() {
            let Ok(mut run) = serde_json::from_str::<Run>(&r.json) else {
                continue;
            };
            if !run.state.open() {
                continue;
            }
            for s in &mut run.steps {
                if s.state == StepState::Running {
                    s.state = StepState::Unknown;
                }
            }
            run.state = RunState::Interrupted;
            run.finished_at = Some(now_ms() as f64);
            let _ = self.journal(&run);
        }
    }

    // ── records ──

    pub fn list(&self) -> Result<Vec<Summary>, SesError> {
        Ok(self.db()?.ses_list()?.iter().map(summary).collect())
    }
    fn row(&self, id: &str) -> Result<SessionRow, SesError> {
        self.db()?.ses_get(id)?.ok_or(SesError::NotFound)
    }
    pub fn get(&self, id: &str) -> Result<Full, SesError> {
        let r = self.row(id)?;
        Ok(Full {
            summary: summary(&r),
            doc: parse(&r.json),
        })
    }
    pub fn doc(&self, p: &Point) -> Result<Doc, SesError> {
        match p.revision {
            None => parse(&self.row(&p.id)?.json).ok_or(SesError::Damaged),
            Some(n) => {
                let r = self
                    .db()?
                    .ses_revision(&p.id, n as i64)?
                    .ok_or(SesError::NotFound)?;
                parse(&r.json).ok_or(SesError::Damaged)
            }
        }
    }

    /// Create (`id` = None) or replace. `revision` must be the one the editor opened.
    pub fn save(
        &self,
        id: Option<&str>,
        doc: Doc,
        revision: Option<u32>,
        template: bool,
    ) -> Result<String, SesError> {
        check(&doc).map_err(SesError::Invalid)?;
        let json = serde_json::to_string(&doc).map_err(|_| SesError::Storage)?;
        let now = now_ms();
        let row = match id {
            None => SessionRow {
                id: format!("se{}", random_hex(8)),
                project_id: doc.project_id.clone(),
                favorite: false,
                archived: false,
                template,
                revision: 1,
                created_at: now,
                updated_at: now,
                last_restored: None,
                last_result: None,
                json,
            },
            Some(id) => {
                let cur = self.row(id)?;
                if revision.is_some_and(|r| r as i64 != cur.revision) {
                    return Err(SesError::Conflict);
                }
                SessionRow {
                    project_id: doc.project_id.clone(),
                    revision: cur.revision + 1,
                    updated_at: now,
                    json,
                    ..cur
                }
            }
        };
        if !self.db()?.ses_put(&row)? {
            return Err(SesError::Limit);
        }
        {
            let mut u = lock(&self.used);
            match u.as_mut() {
                Some((s, dirty)) if *s == row.id => *dirty = false,
                _ if !template => *u = Some((row.id.clone(), false)),
                _ => {}
            }
        }
        self.audit.record("sessions.save", &row.id, "");
        self.host.changed();
        Ok(row.id)
    }
    pub fn flags(&self, id: &str, f: Flags) -> Result<(), SesError> {
        let cur = self.row(id)?;
        self.db()?.ses_put(&SessionRow {
            favorite: f.favorite.unwrap_or(cur.favorite),
            archived: f.archived.unwrap_or(cur.archived),
            ..cur
        })?;
        self.host.changed();
        Ok(())
    }
    /// A copy (`template`: kept as a reusable template instead).
    pub fn duplicate(&self, id: &str, name: &str, template: bool) -> Result<String, SesError> {
        let mut d = parse(&self.row(id)?.json).ok_or(SesError::Damaged)?;
        d.name = name.trim().to_owned();
        if template {
            // a template carries structure, not what one day looked like
            d.notes = Notes::default();
            d.ai.clear();
            d.auto_update.clear();
        }
        self.save(None, d, None, template)
    }
    pub fn plan_delete(&self, id: &str) -> Result<String, SesError> {
        self.row(id)?;
        Ok(self.deletes.issue(id.to_owned()))
    }
    /// S's own record and its revisions; nothing a session points to is touched.
    pub fn delete(&self, token: &str) -> Result<(), SesError> {
        let id = self.deletes.take(token).map_err(|_| SesError::Confirm)?;
        if lock(&self.run)
            .as_ref()
            .is_some_and(|c| c.run.session_id == id && c.run.state.open())
        {
            return Err(SesError::Busy);
        }
        self.db()?.ses_delete(&id)?;
        let mut u = lock(&self.used);
        if u.as_ref().is_some_and(|x| x.0 == id) {
            *u = None;
        }
        drop(u);
        self.audit.record("sessions.delete", &id, "record only");
        self.host.changed();
        Ok(())
    }

    // ── revisions ──

    /// Keep the session as it is now as a numbered revision.
    pub fn snapshot(&self, id: &str, note: &str) -> Result<u32, SesError> {
        if note.chars().count() > 200 || note.chars().any(char::is_control) {
            return Err(SesError::Invalid("note"));
        }
        let d = parse(&self.row(id)?.json).ok_or(SesError::Damaged)?;
        let db = self.db()?;
        let last = db.ses_revisions(id)?.into_iter().next();
        let mut ch = last
            .as_ref()
            .and_then(|l| db.ses_revision(id, l.number).ok().flatten())
            .and_then(|l| parse(&l.json))
            .map(|l| compare(&l, &d))
            .unwrap_or_default();
        ch.truncate(CHANGES_MAX);
        let n = last.map_or(1, |l| l.number + 1);
        db.ses_revision_put(
            &RevisionRow {
                session_id: id.into(),
                number: n,
                created_at: now_ms(),
                note: note.trim().into(),
                changes: serde_json::to_string(&ch).map_err(|_| SesError::Storage)?,
                json: serde_json::to_string(&d).map_err(|_| SesError::Storage)?,
            },
            lock(&self.settings).keep_revisions as i64,
        )?;
        self.host.changed();
        Ok(n as u32)
    }
    pub fn revisions(&self, id: &str) -> Result<Vec<Revision>, SesError> {
        self.row(id)?;
        Ok(self
            .db()?
            .ses_revisions(id)?
            .into_iter()
            .map(|r| Revision {
                number: r.number as u32,
                created_at: r.created_at as f64,
                note: r.note,
                resources: parse(&r.json).map_or(0, |d| d.resources()),
                changes: serde_json::from_str(&r.changes).unwrap_or_default(),
            })
            .collect())
    }
    /// Make a revision the current content again; what was there is kept as a revision first.
    pub fn revert(&self, id: &str, number: u32) -> Result<(), SesError> {
        let d = self.doc(&Point {
            id: id.into(),
            revision: Some(number),
        })?;
        self.snapshot(id, "")?;
        self.save(Some(id), d, None, false)?;
        Ok(())
    }

    pub fn compare(&self, a: &Point, b: &Point) -> Result<Comparison, SesError> {
        let (x, y) = (self.doc(a)?, self.doc(b)?);
        let missing = self
            .host_preview(&y, &[])
            .steps
            .into_iter()
            .filter(|s| s.ready == Ready::Unavailable)
            .map(|s| Diff {
                what: serde_json::to_value(s.category)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .unwrap_or_default(),
                change: Change::Removed,
                label: s.label,
            })
            .collect();
        Ok(Comparison {
            left: x.name.clone(),
            right: y.name.clone(),
            diffs: compare(&x, &y),
            missing,
        })
    }
    /// A look only: the window engine's plan is dropped at once.
    fn host_preview(&self, d: &Doc, exclude: &[String]) -> Preview {
        let mut p = self.host.preview(d, exclude);
        if let Some(t) = p.apps.take() {
            self.host.drop_apps(&t);
        }
        p
    }

    // ── restore: plan ──

    /// What a restore would do now. Nothing is started. Any earlier preview loses its approval.
    /// `resume`: an interrupted run — everything it finished is left out.
    pub fn plan(
        &self,
        p: &Point,
        exclude: &[String],
        resume: Option<&str>,
    ) -> Result<Plan, SesError> {
        self.drop_plan();
        let row = self.row(&p.id)?;
        let doc = self.doc(p)?;
        let mut exclude: Vec<String> = exclude.iter().take(200).cloned().collect();
        if let Some(r) = resume {
            let run = self.run_of(r)?;
            if run.session_id != p.id || run.state != RunState::Interrupted {
                return Err(SesError::NotFound);
            }
            // what the user left out of that run stays out
            exclude.extend(
                self.host_preview(&doc, &[])
                    .steps
                    .into_iter()
                    .map(|s| s.key)
                    .filter(|k| !run.steps.iter().any(|s| s.key == *k)),
            );
            exclude.extend(
                run.steps
                    .iter()
                    .filter(|s| matches!(s.state, StepState::Completed | StepState::Skipped))
                    .map(|s| s.key.clone()),
            );
        }
        let mut v = self.host.preview(&doc, &exclude);
        for s in &mut v.steps {
            s.selected = !exclude.contains(&s.key);
        }
        let load = self.host.memory_load();
        if load.is_some_and(|l| l >= 85) {
            v.warnings.push("ses.w.memory".into());
        }
        let digest = digest(&row.id, row.revision, p.revision, &v.steps);
        let plan = Plan {
            token: String::new(),
            digest: digest.clone(),
            session_id: row.id.clone(),
            revision: row.revision as u32,
            of_revision: p.revision,
            name: doc.name.clone(),
            steps: v.steps.clone(),
            warnings: v.warnings,
            notes: doc.notes.clone(),
            memory_load: load,
            expires_in_ms: PLAN_TTL.as_millis() as u32,
        };
        let token = self.plans.issue(Stored {
            session_id: row.id,
            revision: row.revision,
            of_revision: p.revision,
            resume_of: resume.map(str::to_owned),
            doc,
            steps: v.steps,
            apps: v.apps,
            digest,
        });
        *lock(&self.last_plan) = Some(token.clone());
        Ok(Plan { token, ..plan })
    }
    pub fn drop_plan(&self) {
        if let Some(t) = lock(&self.last_plan).take()
            && let Ok(s) = self.plans.take(&t)
            && let Some(a) = s.apps
        {
            self.host.drop_apps(&a);
        }
    }

    // ── restore: run ──

    pub fn execute(self: &Arc<Self>, a: &Approval) -> Result<Run, SesError> {
        if self.running.load(Ordering::SeqCst)
            || lock(&self.run).as_ref().is_some_and(|c| c.run.state.open())
        {
            return Err(SesError::Busy);
        }
        let p = self.plans.take(&a.token).map_err(|_| SesError::Confirm)?;
        *lock(&self.last_plan) = None;
        let refuse = |e: SesError| {
            if let Some(t) = &p.apps {
                self.host.drop_apps(t);
            }
            Err(e)
        };
        if a.digest != p.digest {
            return refuse(SesError::Stale);
        }
        match self.row(&p.session_id) {
            Ok(r) if r.revision == p.revision => {}
            _ => return refuse(SesError::Stale),
        }
        let of_app = |k: &str| {
            p.steps
                .iter()
                .find(|s| s.selected && s.category == Category::Apps && s.key == k)
        };
        for c in &a.choices {
            if !of_app(&c.key).is_some_and(|s| {
                s.action == Action::Choose && s.candidates.iter().any(|x| x.token == c.window)
            }) {
                return refuse(SesError::Invalid("choices"));
            }
        }
        if a.ai.iter().any(|k| !of_app(k).is_some_and(|s| s.ai)) {
            return refuse(SesError::Invalid("ai"));
        }
        let chosen: Vec<PlanStep> = p.steps.iter().filter(|s| s.selected).cloned().collect();
        if chosen.is_empty() {
            return refuse(SesError::Invalid("empty"));
        }
        if self.running.swap(true, Ordering::SeqCst) {
            return refuse(SesError::Busy);
        }
        self.cancel.store(false, Ordering::SeqCst);
        let run = Run {
            id: format!("sr{}", random_hex(8)),
            session_id: p.session_id.clone(),
            name: p.doc.name.clone(),
            of_revision: p.of_revision,
            state: RunState::Running,
            steps: chosen
                .iter()
                .map(|s| RunStep {
                    key: s.key.clone(),
                    category: s.category,
                    label: s.label.clone(),
                    state: match s.ready {
                        Ready::Unavailable | Ready::Conflict => StepState::Unavailable,
                        Ready::Already => StepState::Skipped,
                        _ => StepState::Pending,
                    },
                    reason: s.reason.clone(),
                    href: s.href.clone(),
                })
                .collect(),
            started_at: now_ms() as f64,
            finished_at: None,
        };
        // the journal is written before anything starts; without it nothing runs
        if let Err(e) = self.journal(&run) {
            self.running.store(false, Ordering::SeqCst);
            return refuse(e);
        }
        if let Some(old) = &p.resume_of {
            let _ = self.dismiss(old);
        }
        *lock(&self.run) = Some(Current {
            run: run.clone(),
            doc: p.doc.clone(),
        });
        *lock(&self.used) = Some((p.session_id.clone(), true));
        self.audit.record(
            "sessions.restore",
            &p.session_id,
            &format!("steps:{}", chosen.len()),
        );
        self.host.changed();
        let me = self.clone();
        let (doc, apps, approval) = (p.doc, p.apps, a.clone());
        let spawned = std::thread::Builder::new()
            .name("s-session-restore".into())
            .spawn(move || {
                me.work(&doc, &chosen, apps.as_deref(), &approval);
                me.running.store(false, Ordering::SeqCst);
                me.conclude();
            });
        if spawned.is_err() {
            self.running.store(false, Ordering::SeqCst);
            self.update(|r| {
                for s in &mut r.steps {
                    if s.state == StepState::Pending {
                        s.state = StepState::Failed;
                    }
                }
            });
            self.conclude();
            return Err(SesError::Busy);
        }
        Ok(run)
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    /// Waits a little when the computer is out of memory; `false` = still out of memory.
    fn room(&self) -> bool {
        let end = Instant::now() + Duration::from_secs(8);
        loop {
            match self.host.memory_load() {
                Some(l) if l >= MEMORY_LIMIT => {
                    if Instant::now() >= end || self.cancelled() {
                        return false;
                    }
                    std::thread::sleep(Duration::from_millis(250));
                }
                _ => return true,
            }
        }
    }

    fn work(&self, doc: &Doc, steps: &[PlanStep], apps: Option<&str>, a: &Approval) {
        let low = Outcome::new(StepState::Failed, Some("ses.r.lowMemory"));
        // 1 — apps and their window places, by the window engine (one after another)
        if let Some(t) = apps {
            let mine: Vec<PlanStep> = steps
                .iter()
                .filter(|s| s.category == Category::Apps)
                .cloned()
                .collect();
            let todo: Vec<&PlanStep> = mine
                .iter()
                .filter(|s| !matches!(s.ready, Ready::Unavailable | Ready::Already))
                .collect();
            if todo.is_empty() || self.cancelled() {
                self.host.drop_apps(t);
            } else if !self.room() {
                self.host.drop_apps(t);
                for s in &todo {
                    self.set(&s.key, low.clone());
                }
            } else {
                for s in &todo {
                    self.set(&s.key, Outcome::new(StepState::Running, None));
                }
                let r = self
                    .host
                    .run_apps(t, &mine, &a.choices, &a.ai, &self.cancel, &|k, o| {
                        self.set(k, o)
                    });
                for s in &todo {
                    if self.state_of(&s.key) == Some(StepState::Running) {
                        self.set(
                            &s.key,
                            match r {
                                _ if self.cancelled() => Outcome::new(StepState::Cancelled, None),
                                Err(k) => Outcome::new(StepState::Failed, Some(k)),
                                Ok(()) => Outcome::new(StepState::Failed, Some("ses.r.noResult")),
                            },
                        );
                    }
                }
            }
        }
        // an app the window engine gave no plan for
        for s in steps.iter().filter(|s| s.category == Category::Apps) {
            if self.state_of(&s.key) == Some(StepState::Pending) && !self.cancelled() {
                self.set(
                    &s.key,
                    Outcome::new(StepState::Failed, Some("ses.r.noResult")),
                );
            }
        }
        // 2 — browser, terminals; 3 — what waits for its own approval or is only shown
        for s in steps.iter().filter(|s| s.category != Category::Apps) {
            if self.cancelled() {
                break;
            }
            match (s.category, s.ready) {
                (_, Ready::Unavailable | Ready::Already | Ready::Conflict) => {}
                (_, Ready::NeedsApproval) => {
                    self.set(&s.key, Outcome::new(StepState::AwaitingApproval, None))
                }
                (Category::Browser | Category::Terminals, _) => {
                    if !self.room() {
                        self.set(&s.key, low.clone());
                        continue;
                    }
                    self.set(&s.key, Outcome::new(StepState::Running, None));
                    let o = self.host.run_step(doc, s, &self.cancel);
                    self.set(&s.key, o);
                }
                // a service never starts with the plan, whatever the preview said
                (Category::Services, _) => {
                    self.set(&s.key, Outcome::new(StepState::AwaitingApproval, None))
                }
                _ => self.set(
                    &s.key,
                    Outcome::new(StepState::Completed, Some("ses.r.shown")),
                ),
            }
        }
        if self.cancelled() {
            self.update(cancel_rest);
        }
    }

    fn state_of(&self, key: &str) -> Option<StepState> {
        lock(&self.run)
            .as_ref()?
            .run
            .steps
            .iter()
            .find(|s| s.key == key)
            .map(|s| s.state)
    }
    fn set(&self, key: &str, o: Outcome) {
        self.update(|r| {
            if let Some(s) = r.steps.iter_mut().find(|s| s.key == key) {
                s.state = o.state;
                s.reason = o.reason;
            }
        });
    }
    fn update(&self, f: impl FnOnce(&mut Run)) {
        let run = {
            let mut g = lock(&self.run);
            let Some(c) = g.as_mut() else { return };
            f(&mut c.run);
            c.run.clone()
        };
        let _ = self.journal(&run);
        self.host.changed();
    }
    fn journal(&self, r: &Run) -> Result<(), SesError> {
        self.db()?.ses_restore_put(
            &RestoreRow {
                id: r.id.clone(),
                session_id: r.session_id.clone(),
                started_at: r.started_at as i64,
                state: r.state.as_str().into(),
                json: serde_json::to_string(r).map_err(|_| SesError::Storage)?,
            },
            KEEP_RUNS,
        )?;
        Ok(())
    }

    /// Settle the run's state after its thread ended or a waiting step was answered.
    fn conclude(&self) {
        let mut ended = None;
        self.update(|r| {
            let cancelled = self.cancelled();
            r.state = verdict(&r.steps, cancelled);
            if !r.state.open() && r.finished_at.is_none() {
                r.finished_at = Some(now_ms() as f64);
                ended = Some((r.session_id.clone(), r.state));
            }
        });
        let Some((id, state)) = ended else { return };
        if let Ok(db) = self.db() {
            let _ = db.ses_result(
                &id,
                (state == RunState::Completed).then(now_ms),
                state.as_str(),
            );
        }
        self.host.changed();
        self.host.event(match state {
            RunState::Completed | RunState::Partial => SessionEvent::RestoreCompleted {
                session_id: id,
                partial: state == RunState::Partial,
            },
            RunState::Cancelled => return,
            _ => SessionEvent::RestoreFailed { session_id: id },
        });
    }

    pub fn status_run(&self) -> Option<Run> {
        lock(&self.run).as_ref().map(|c| c.run.clone())
    }

    /// Stops what has not started. Nothing that is already open or running is closed.
    pub fn cancel(&self) -> bool {
        let open = self.status_run().is_some_and(|r| r.state.open());
        if !open {
            return false;
        }
        self.cancel.store(true, Ordering::SeqCst);
        if !self.running.load(Ordering::SeqCst) {
            self.update(cancel_rest);
            self.conclude();
        }
        true
    }

    /// The session document of the open run, if `key` is a step of it that waits for approval.
    fn waiting(&self, run: &str, key: &str) -> Result<(Doc, String), SesError> {
        let g = lock(&self.run);
        let c = g
            .as_ref()
            .filter(|c| c.run.id == run)
            .ok_or(SesError::NotFound)?;
        let s = c
            .run
            .steps
            .iter()
            .find(|s| s.key == key && s.state == StepState::AwaitingApproval)
            .ok_or(SesError::NotFound)?;
        Ok((c.doc.clone(), s.label.clone()))
    }
    /// Exactly what a waiting step would start now.
    pub fn step_plan(&self, run: &str, key: &str) -> Result<StepPlan, SesError> {
        let (doc, label) = self.waiting(run, key)?;
        let a = self.host.ask(&doc, key).map_err(SesError::Host)?;
        Ok(StepPlan {
            token: self.asks.issue((run.into(), key.into(), a.token)),
            key: key.into(),
            label,
            details: a.details,
            warnings: a.warnings,
        })
    }
    pub fn step_approve(&self, token: &str) -> Result<Run, SesError> {
        let (run, key, inner) = self.asks.take(token).map_err(|_| SesError::Confirm)?;
        let (doc, _) = self.waiting(&run, &key)?;
        // taken before it runs: a second click finds nothing waiting
        self.set(&key, Outcome::new(StepState::Running, None));
        let o = self.host.approve(&doc, &key, inner.as_deref());
        self.audit.record(
            "sessions.step",
            &key,
            if o.state == StepState::Completed {
                "ok"
            } else {
                "refused"
            },
        );
        self.set(&key, o);
        self.conclude();
        self.status_run().ok_or(SesError::NotFound)
    }
    pub fn step_skip(&self, run: &str, key: &str) -> Result<Run, SesError> {
        self.waiting(run, key)?;
        self.set(key, Outcome::new(StepState::Skipped, None));
        self.conclude();
        self.status_run().ok_or(SesError::NotFound)
    }

    // ── history and recovery ──

    pub fn runs(&self, session: Option<&str>) -> Result<Vec<Run>, SesError> {
        Ok(self
            .db()?
            .ses_restores(KEEP_RUNS)?
            .iter()
            .filter_map(|r| serde_json::from_str::<Run>(&r.json).ok())
            .filter(|r| session.is_none_or(|s| r.session_id == s))
            .collect())
    }
    fn run_of(&self, id: &str) -> Result<Run, SesError> {
        self.runs(None)?
            .into_iter()
            .find(|r| r.id == id)
            .ok_or(SesError::NotFound)
    }
    /// The user has seen an interrupted restore; it becomes history (partial or failed), nothing runs.
    pub fn dismiss(&self, id: &str) -> Result<(), SesError> {
        let mut r = self.run_of(id)?;
        if r.state != RunState::Interrupted {
            return Err(SesError::NotFound);
        }
        for s in &mut r.steps {
            if matches!(s.state, StepState::Pending | StepState::AwaitingApproval) {
                s.state = StepState::Cancelled;
            }
        }
        r.state = match verdict(&r.steps, false) {
            RunState::Completed => RunState::Partial,
            x => x,
        };
        self.journal(&r)?;
        self.host.changed();
        Ok(())
    }

    // ── status, settings, contracts ──

    pub fn status(&self) -> Status {
        let list = self.list().unwrap_or_default();
        let used = lock(&self.used).clone();
        let settings = lock(&self.settings).clone();
        let usable = |s: &&Summary| !s.archived && !s.template && !s.damaged;
        Status {
            available: self.db.is_some(),
            sessions: list.iter().filter(usable).count() as u32,
            last: list
                .iter()
                .filter(usable)
                .max_by(|a, b| {
                    let at = |s: &Summary| s.updated_at.max(s.last_restored.unwrap_or(0.0));
                    at(a).total_cmp(&at(b))
                })
                .cloned(),
            active: self.status_run().filter(|r| r.state.open()),
            interrupted: self
                .runs(None)
                .unwrap_or_default()
                .into_iter()
                .filter(|r| r.state == RunState::Interrupted)
                .take(5)
                .collect(),
            remind: settings.remind && used.as_ref().is_some_and(|u| u.1),
            current: used.map(|u| u.0),
            settings,
        }
    }
    pub fn active(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
    pub fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }
    pub fn set_settings(&self, s: Settings) -> Result<(), SesError> {
        if !s.valid() {
            return Err(SesError::Invalid("settings"));
        }
        let j = serde_json::to_string(&s).map_err(|_| SesError::Storage)?;
        self.db()?.ses_setting_put("settings", &j)?;
        *lock(&self.settings) = s;
        self.host.changed();
        Ok(())
    }

    /// S quits: the session in use may take over S's own open terminals and services, if the user asked for it.
    /// Best effort; the content before it is kept as a revision.
    pub fn auto_update(&self, terminals: Vec<Terminal>, services: Vec<Ref>) {
        let Some((id, _)) = lock(&self.used).clone() else {
            return;
        };
        let Ok(Some(mut d)) = self.get(&id).map(|f| f.doc) else {
            return;
        };
        let before = d.clone();
        for c in d.auto_update.clone() {
            match c {
                Category::Terminals if !terminals.is_empty() => {
                    d.terminals = terminals.iter().take(TERMINALS_MAX).cloned().collect()
                }
                Category::Services if !services.is_empty() => {
                    d.services = services.iter().take(SERVICES_MAX).cloned().collect()
                }
                _ => {}
            }
        }
        if d != before && check(&d).is_ok() && self.snapshot(&id, "").is_ok() {
            let _ = self.save(Some(&id), d, None, false);
        }
    }
    /// Stop a running restore (module off, S closing).
    pub fn stop(&self) {
        self.drop_plan();
        self.cancel();
    }

    /// For later phases (contracts.rs): counts and links of the sessions the user keeps.
    pub fn environments(&self) -> Vec<Environment> {
        let Ok(rows) = self.db().and_then(|d| Ok(d.ses_list()?)) else {
            return vec![];
        };
        rows.iter()
            .filter(|r| !r.archived && !r.template)
            .filter_map(|r| parse(&r.json).map(|d| (r, d)))
            .take(100)
            .map(|(r, d)| Environment {
                session_id: r.id.clone(),
                name: d.name.clone(),
                project_id: d.project_id.clone(),
                workspace_id: d.workspace_id.clone(),
                apps: d.apps.len() as u32,
                tabs: d.browser.as_ref().map_or(0, |b| b.tabs.len() as u32),
                terminals: d.terminals.len() as u32,
                services: d.services.len() as u32,
                references: (d.ai.len() + d.knowledge.len() + d.research.len()) as u32,
            })
            .collect()
    }
}

fn cancel_rest(r: &mut Run) {
    for s in &mut r.steps {
        if matches!(s.state, StepState::Pending | StepState::AwaitingApproval) {
            s.state = StepState::Cancelled;
            s.reason = None;
        }
    }
}
