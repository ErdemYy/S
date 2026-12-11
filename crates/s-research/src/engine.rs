//! The research engine: plans and their approvals, one run at a time on its own thread (only while it runs), the
//! source registry, evidence, reports, collections, retention. Nothing starts at S start-up; nothing polls.
use crate::contracts::ResearchEvent;
use crate::cred::Secrets;
use crate::extract::{self, Extracted};
use crate::limits;
use crate::model::*;
use crate::net::{Http, Method, NetError, Request};
use crate::plan::{self, PlanError};
use crate::prompt::AiTask;
use crate::providers::{self, Base, Hit, ProvErr};
use crate::quality;
use crate::report;
use crate::urls;
use s_persistence::Db;
use s_persistence::research::{CollectionRow, SessionFilter, SessionRow};
use s_security::confirm::{Confirmations, random_hex};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResError {
    Invalid(&'static str),
    Plan(PlanError),
    NotFound,
    /// another research is running (one at a time)
    Busy,
    /// the approval does not match the plan (changed, reused, expired)
    Confirm,
    /// the plan's model-request allowance is used up
    AiBudget,
    /// S keeps at most `limits::SESSIONS` researches / `COLLECTIONS` collections
    Full,
    Storage,
    Key,
    Running,
}

impl ResError {
    pub fn key(self) -> &'static str {
        match self {
            ResError::Invalid(_) => "res.err.invalid",
            ResError::Plan(p) => p.key(),
            ResError::NotFound => "res.err.notFound",
            ResError::Busy => "res.err.busy",
            ResError::Confirm => "res.err.confirm",
            ResError::AiBudget => "res.err.aiBudget",
            ResError::Full => "res.err.full",
            ResError::Storage => "res.err.storage",
            ResError::Key => "res.err.key",
            ResError::Running => "res.err.running",
        }
    }
}

/// What the engine needs from S (implemented by the shell).
pub trait Host: Send + Sync {
    /// Text of a downloaded document (PDF), extracted in S's isolated parser process. Err = i18n key.
    fn parse_document(
        &self,
        bytes: &[u8],
        ext: &str,
        cancel: &AtomicBool,
    ) -> Result<String, String>;
    /// A research changed (the Studio reads it again; the event carries no data).
    fn changed(&self, session_id: &str);
    /// Started / finished (Activity Center, optional Island notice).
    fn event(&self, e: ResearchEvent);
}

struct Approval {
    session: String,
    hash: String,
}

struct Live {
    session: Session,
    texts: HashMap<String, String>,
    page_text: Option<String>,
}

pub struct Research {
    db: Option<Arc<Db>>,
    http: Arc<dyn Http>,
    base: Base,
    fixtures: bool,
    secrets: Arc<dyn Secrets>,
    host: Arc<dyn Host>,
    settings: Mutex<Settings>,
    approvals: Confirmations<Approval>,
    /// sessions held in memory: the running one, and every research while history is off (and transient results)
    live: Mutex<HashMap<String, Live>>,
    active: Mutex<Option<(String, Arc<AtomicBool>)>>,
    states: Mutex<HashMap<ProviderId, (ProviderState, Option<String>)>>,
    usage: Mutex<HashMap<ProviderId, u32>>,
    last_call: Mutex<HashMap<ProviderId, Instant>>,
    retention_done: AtomicBool,
    /// stage of a research before a model request (Synthesizing while it runs)
    ai_prev: Mutex<HashMap<String, Stage>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

fn now() -> f64 {
    crate::now_ms() as f64
}

const MEMORY_SESSIONS: usize = 20;

impl Research {
    pub fn new(
        db: Option<Arc<Db>>,
        http: Arc<dyn Http>,
        base: Base,
        secrets: Arc<dyn Secrets>,
        host: Arc<dyn Host>,
    ) -> Self {
        let settings = db
            .as_ref()
            .and_then(|d| d.res_setting("settings").ok().flatten())
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .map(clean_settings)
            .unwrap_or_default();
        Self {
            db,
            http,
            fixtures: base != Base::Real,
            base,
            secrets,
            host,
            settings: Mutex::new(settings),
            approvals: Confirmations::new(Duration::from_secs(30 * 60)),
            live: Mutex::new(HashMap::new()),
            active: Mutex::new(None),
            states: Mutex::new(HashMap::new()),
            usage: Mutex::new(HashMap::new()),
            last_call: Mutex::new(HashMap::new()),
            retention_done: AtomicBool::new(false),
            ai_prev: Mutex::new(HashMap::new()),
        }
    }

    // ── settings and providers ──

    pub fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }
    pub fn set_settings(&self, s: Settings) -> Result<Settings, ResError> {
        if ![0, 30, 90, 180, 365].contains(&s.retention_days) {
            return Err(ResError::Invalid("retention"));
        }
        let s = clean_settings(s);
        if let Some(db) = &self.db {
            db.res_setting_put("settings", &serde_json::to_string(&s).unwrap_or_default())
                .map_err(|_| ResError::Storage)?;
            if !s.keep_text {
                let _ = db.res_text_clear();
            }
        }
        *lock(&self.settings) = s.clone();
        self.retention_done.store(false, Ordering::SeqCst);
        Ok(s)
    }

    pub fn providers(&self) -> Vec<ProviderInfo> {
        let set = self.settings();
        let states = lock(&self.states);
        ProviderId::ALL
            .iter()
            .map(|&p| {
                let has_key = p.takes_key() && self.secrets.has(p);
                let enabled = !set.disabled.contains(&p);
                let (st, err) = states
                    .get(&p)
                    .cloned()
                    .unwrap_or((ProviderState::Available, None));
                let state = if !enabled || (p.needs_key() && !has_key) {
                    ProviderState::NotConfigured
                } else {
                    st
                };
                ProviderInfo {
                    id: p,
                    kind: p.kind(),
                    state,
                    enabled,
                    needs_key: p.needs_key(),
                    takes_key: p.takes_key(),
                    has_key,
                    pricing: p.pricing(),
                    host: p.host().to_owned(),
                    spacing_ms: p.spacing_ms() as u32,
                    transient: p.transient_results(),
                    last_error: err,
                }
            })
            .collect()
    }
    /// Providers a plan may use now: enabled, with a key where one is needed, not refused for the key.
    pub fn usable(&self) -> Vec<ProviderId> {
        self.providers()
            .into_iter()
            .filter(|p| {
                !matches!(
                    p.state,
                    ProviderState::NotConfigured
                        | ProviderState::AuthRequired
                        | ProviderState::Unsupported
                )
            })
            .map(|p| p.id)
            .collect()
    }
    pub fn unsupported() -> Vec<Unsupported> {
        vec![
            Unsupported {
                name: "PubMed (NCBI E-utilities)".into(),
                reason_key: "res.un.docs".into(),
            },
            Unsupported {
                name: "Semantic Scholar".into(),
                reason_key: "res.un.docs".into(),
            },
            Unsupported {
                name: "AI provider web search tools".into(),
                reason_key: "res.un.aiSearch".into(),
            },
            Unsupported {
                name: "Search engine result pages (scraping)".into(),
                reason_key: "res.un.scrape".into(),
            },
        ]
    }
    pub fn set_key(&self, p: ProviderId, key: &str) -> Result<(), ResError> {
        self.secrets.set(p, key).map_err(|_| ResError::Key)?;
        lock(&self.states).remove(&p);
        Ok(())
    }
    pub fn clear_key(&self, p: ProviderId) -> Result<(), ResError> {
        self.secrets.delete(p).map_err(|_| ResError::Key)?;
        lock(&self.states).remove(&p);
        Ok(())
    }

    pub fn status(&self) -> Status {
        self.apply_retention();
        let active = lock(&self.active).as_ref().map(|a| a.0.clone());
        let active = active
            .and_then(|id| self.session(&id).ok())
            .map(|s| s.summary());
        let (sessions, collections, text_bytes) = match &self.db {
            Some(db) => (
                db.res_session_count().unwrap_or(0) as u32,
                db.res_collection_list()
                    .map(|v| v.len() as u32)
                    .unwrap_or(0),
                db.res_text_bytes().unwrap_or(0) as f64,
            ),
            None => (0, 0, 0.0),
        };
        let mut usage: Vec<(ProviderId, u32)> =
            lock(&self.usage).iter().map(|(k, v)| (*k, *v)).collect();
        usage.sort();
        Status {
            settings: self.settings(),
            providers: self.providers(),
            unsupported: Self::unsupported(),
            active,
            sessions: sessions
                + lock(&self.live)
                    .values()
                    .filter(|l| !self.stored(&l.session))
                    .count() as u32,
            collections,
            text_bytes,
            usage,
        }
    }

    fn history(&self) -> bool {
        self.db.is_some() && self.settings().history
    }
    fn stored(&self, s: &Session) -> bool {
        self.db
            .as_ref()
            .is_some_and(|d| d.res_session_get(&s.id).ok().flatten().is_some())
    }

    /// Finished research older than the retention period is removed (once per S run / settings change; cheap).
    pub fn apply_retention(&self) {
        if self.retention_done.swap(true, Ordering::SeqCst) {
            return;
        }
        let days = self.settings().retention_days;
        let Some(db) = &self.db else { return };
        if days == 0 {
            return;
        }
        let before = crate::now_ms() - i64::from(days) * 86_400_000;
        let active = lock(&self.active).as_ref().map(|a| a.0.clone());
        for id in db.res_session_ids_before(before).unwrap_or_default() {
            if Some(&id) != active.as_ref() {
                let _ = db.res_session_delete(&id);
            }
        }
    }

    // ── sessions ──

    fn new_id(prefix: &str) -> String {
        format!("{prefix}{}", random_hex(8))
    }

    pub fn session(&self, id: &str) -> Result<Session, ResError> {
        if !plan::valid_id(id, "rs") {
            return Err(ResError::Invalid("id"));
        }
        if let Some(l) = lock(&self.live).get(id) {
            return Ok(l.session.clone());
        }
        let row = self
            .db
            .as_ref()
            .and_then(|d| d.res_session_get(id).ok().flatten())
            .ok_or(ResError::NotFound)?;
        serde_json::from_str::<Session>(&row.json)
            .ok()
            .filter(|s| s.id == id)
            .map(validate_session)
            .ok_or(ResError::NotFound)
    }

    pub fn list(&self, f: SessionFilter, offset: u32, limit: u32) -> SessionPage {
        let mut items: Vec<SessionSummary> = Vec::new();
        let mut total = 0u32;
        if let Some(db) = &self.db
            && let Ok((rows, n)) = db.res_session_list(&f, offset as i64, limit as i64)
        {
            total = n as u32;
            items = rows
                .iter()
                .filter_map(|r| serde_json::from_str::<SessionSummary>(r).ok())
                .collect();
        }
        // research that is only in memory (history off, or not yet saved) comes first
        let mem: Vec<SessionSummary> = lock(&self.live)
            .values()
            .map(|l| l.session.summary())
            .filter(|s| !items.iter().any(|i| i.id == s.id))
            .filter(|s| {
                f.collection_id
                    .as_ref()
                    .is_none_or(|c| s.collection_id.as_ref() == Some(c))
            })
            .filter(|s| {
                f.project_id
                    .as_ref()
                    .is_none_or(|p| s.project_id.as_ref() == Some(p))
            })
            .collect();
        let mem: Vec<SessionSummary> = mem
            .into_iter()
            .filter(|s| {
                !self
                    .db
                    .as_ref()
                    .is_some_and(|d| d.res_session_get(&s.id).ok().flatten().is_some())
            })
            .collect();
        total += mem.len() as u32;
        if offset == 0 {
            let mut m = mem;
            m.sort_by(|a, b| b.updated_at.total_cmp(&a.updated_at));
            m.extend(items);
            items = m;
        }
        SessionPage { items, total }
    }

    fn save(&self, s: &Session, texts: Option<&HashMap<String, String>>) -> Result<(), ResError> {
        if !self.history() {
            return Ok(());
        }
        let Some(db) = &self.db else { return Ok(()) };
        // results of a provider whose terms forbid storing them stay in memory only
        let mut kept = s.clone();
        kept.sources.retain(|x| !(x.transient && !x.access.read()));
        for x in kept.sources.iter_mut() {
            if x.transient {
                x.snippet = None;
            }
        }
        if let Some(r) = kept.report.as_mut() {
            let ids: HashSet<String> = kept.sources.iter().map(|x| x.id.clone()).collect();
            r.references.retain(|i| ids.contains(i));
            for c in r.claims.iter_mut() {
                c.cites.retain(|x| ids.contains(&x.source_id));
            }
        }
        let json = serde_json::to_string(&kept).map_err(|_| ResError::Storage)?;
        if json.len() > 1_400_000 {
            return Err(ResError::Storage);
        }
        let ok = db
            .res_session_put(&SessionRow {
                id: kept.id.clone(),
                collection_id: kept.plan.collection_id.clone(),
                project_id: kept.plan.project_id.clone(),
                mode: format!("{:?}", kept.plan.mode).to_lowercase(),
                stage: format!("{:?}", kept.stage).to_lowercase(),
                created_at: kept.created_at as i64,
                updated_at: kept.updated_at as i64,
                summary: serde_json::to_string(&kept.summary()).unwrap_or_default(),
                json,
            })
            .map_err(|_| ResError::Storage)?;
        if !ok {
            return Err(ResError::Full);
        }
        if let Some(t) = texts
            && self.settings().keep_text
        {
            for (sid, text) in t {
                if kept.sources.iter().any(|x| &x.id == sid) {
                    let cut: String = text.chars().take(limits::TEXT).collect();
                    let _ = db.res_text_put(&kept.id, sid, &cut);
                }
            }
        }
        Ok(())
    }

    /// Kept text of a source: memory first (running / history off), then the database.
    pub fn text_of(&self, session: &str, source: &str) -> Option<String> {
        if let Some(l) = lock(&self.live).get(session)
            && let Some(t) = l.texts.get(source)
        {
            return Some(t.clone());
        }
        self.db
            .as_ref()
            .and_then(|d| d.res_text_get(session, source).ok().flatten())
    }

    fn put_live(&self, s: Session, texts: HashMap<String, String>, page_text: Option<String>) {
        let mut live = lock(&self.live);
        // keep memory bounded: finished, already-saved research leaves memory first
        if live.len() >= MEMORY_SESSIONS {
            let active = lock(&self.active).as_ref().map(|a| a.0.clone());
            let mut ids: Vec<(f64, String)> = live
                .values()
                .filter(|l| Some(&l.session.id) != active.as_ref() && l.session.stage.finished())
                .map(|l| (l.session.updated_at, l.session.id.clone()))
                .collect();
            ids.sort_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, id)) = ids.first() {
                live.remove(id);
            }
        }
        live.insert(
            s.id.clone(),
            Live {
                session: s,
                texts,
                page_text,
            },
        );
    }

    fn update<R>(
        &self,
        id: &str,
        f: impl FnOnce(&mut Session) -> Result<R, ResError>,
    ) -> Result<R, ResError> {
        if lock(&self.active).as_ref().is_some_and(|a| a.0 == id) {
            return Err(ResError::Running);
        }
        let mut s = self.session(id)?;
        let r = f(&mut s)?;
        s.updated_at = now();
        let texts = lock(&self.live).get(id).map(|l| l.texts.clone());
        self.save(&s, None)?;
        if let Some(l) = lock(&self.live).get_mut(id) {
            l.session = s.clone();
        } else if !self.history() {
            self.put_live(s.clone(), texts.unwrap_or_default(), None);
        }
        self.host.changed(id);
        Ok(r)
    }

    // ── planning ──

    /// Build (or rebuild) the plan of a research. Nothing is sent. Returns the research and a single-use approval
    /// token bound to the plan's hash; `draft` = no token (a draft from Assistant / Voice / Vision / S Browser).
    pub fn prepare(
        &self,
        input: &PlanInput,
        id: Option<&str>,
        draft: bool,
    ) -> Result<(Session, Option<String>), ResError> {
        if let Some(c) = &input.collection_id
            && self.collection(c).is_err()
        {
            return Err(ResError::Plan(PlanError::Field("collection")));
        }
        let secrets = self.secrets.clone();
        let p = plan::build(
            input,
            &self.usable(),
            &|p| secrets.has(p),
            self.fixtures,
            draft,
        )
        .map_err(ResError::Plan)?;
        let page_text = input.page.as_ref().map(|p| p.text.clone());
        let mut s = match id {
            Some(id) => {
                if lock(&self.active).as_ref().is_some_and(|a| a.0 == id) {
                    return Err(ResError::Running);
                }
                let mut s = self.session(id)?;
                s.plan = p;
                s
            }
            None => Session {
                id: Self::new_id("rs"),
                stage: Stage::Draft,
                plan: p,
                created_at: now(),
                updated_at: now(),
                progress: Progress::default(),
                usage: Usage::default(),
                sources: Vec::new(),
                evidence: Vec::new(),
                report: None,
                answers: Vec::new(),
                notes: String::new(),
                log: Vec::new(),
                stop_reason: None,
                note_id: None,
                done_queries: Vec::new(),
            },
        };
        s.stage = if draft {
            Stage::Draft
        } else {
            Stage::AwaitingApproval
        };
        s.updated_at = now();
        let texts = lock(&self.live)
            .get(&s.id)
            .map(|l| l.texts.clone())
            .unwrap_or_default();
        let old_page = lock(&self.live)
            .get(&s.id)
            .and_then(|l| l.page_text.clone());
        // a draft/plan is kept in memory until it runs (and saved too when history is on)
        self.put_live(s.clone(), texts, page_text.or(old_page));
        if self.history() {
            self.save(&s, None)?;
        }
        let token = (!draft).then(|| {
            self.approvals.issue(Approval {
                session: s.id.clone(),
                hash: s.plan.hash.clone(),
            })
        });
        self.host.changed(&s.id);
        Ok((s, token))
    }

    /// Sub-topic / query suggestions of a model, merged into the draft plan (the user still reviews it).
    pub fn apply_suggestions(&self, id: &str, answer: &str) -> Result<Session, ResError> {
        let (subs, qs) = crate::prompt::suggestions(answer);
        self.update(id, |s| {
            if s.stage.running() {
                return Err(ResError::Running);
            }
            for x in subs {
                if s.plan.subtopics.len() < limits::SUBTOPICS && !s.plan.subtopics.contains(&x) {
                    s.plan.subtopics.push(x);
                }
            }
            for q in qs {
                if s.plan.queries.len() < s.plan.budget.queries as usize
                    && !s.plan.queries.contains(&q)
                {
                    s.plan.queries.push(q);
                }
            }
            for sh in s.plan.sharing.iter_mut() {
                sh.queries = s.plan.queries.clone();
                sh.max_requests = s.plan.queries.len() as u32
                    + if sh.provider == ProviderId::Github {
                        3
                    } else {
                        0
                    };
            }
            s.plan.hash = plan::hash(&s.plan);
            // changed plan: any earlier approval no longer matches
            s.stage = Stage::Draft;
            Ok(s.clone())
        })
    }

    // ── running ──

    pub fn active(&self) -> Option<String> {
        lock(&self.active).as_ref().map(|a| a.0.clone())
    }

    /// Run an approved plan. The token must match the plan's current hash.
    pub fn run(self: &Arc<Self>, id: &str, token: &str) -> Result<(), ResError> {
        let a = self.approvals.take(token).map_err(|_| ResError::Confirm)?;
        let s = self.session(id)?;
        if a.session != id || a.hash != s.plan.hash || plan::hash(&s.plan) != s.plan.hash {
            return Err(ResError::Confirm);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut act = lock(&self.active);
            if act.is_some() {
                return Err(ResError::Busy);
            }
            *act = Some((id.to_owned(), cancel.clone()));
        }
        let me = self.clone();
        let sid = id.to_owned();
        let t = std::thread::Builder::new()
            .name("s-research".into())
            .stack_size(1024 * 1024)
            .spawn(move || {
                me.host.event(ResearchEvent::Started {
                    session_id: sid.clone(),
                });
                let end = me.execute(&sid, &cancel);
                *lock(&me.active) = None;
                me.host.event(end);
                me.host.changed(&sid);
            });
        if t.is_err() {
            *lock(&self.active) = None;
            return Err(ResError::Storage);
        }
        Ok(())
    }

    pub fn cancel(&self) -> bool {
        match lock(&self.active).as_ref() {
            Some((_, c)) => {
                c.store(true, Ordering::SeqCst);
                true
            }
            None => false,
        }
    }

    fn execute(&self, id: &str, cancel: &AtomicBool) -> ResearchEvent {
        let (mut s, mut texts, page_text) = {
            let live = lock(&self.live);
            match live.get(id) {
                Some(l) => (l.session.clone(), l.texts.clone(), l.page_text.clone()),
                None => match self.session(id) {
                    Ok(s) => (s, HashMap::new(), None),
                    Err(_) => {
                        return ResearchEvent::Failed {
                            session_id: id.to_owned(),
                        };
                    }
                },
            }
        };
        // texts kept in the database come back into memory for a continued run
        for x in s.sources.iter().filter(|x| x.access.read()) {
            if !texts.contains_key(&x.id)
                && let Some(t) = self.text_of(id, &x.id)
            {
                texts.insert(x.id.clone(), t);
            }
        }
        let mut run = Run {
            eng: self,
            budget: s.plan.budget,
            started: Instant::now(),
            cancel,
            requests: 0,
            bytes: 0,
            stop: None,
        };
        s.stop_reason = None;
        s.progress = Progress::default();
        let terms = quality::terms(&s.plan.question, &s.plan.subtopics);
        // ── the page the user sent from S Browser ──
        if let Some(ps) = s.plan.page.clone()
            && !s.sources.iter().any(|x| x.kind == SourceKind::Page)
        {
            // the text must still be exactly the one shown in the approved plan
            let ok = page_text.as_ref().is_some_and(|t| sha_ok(t, &ps.sha256));
            if ok {
                let text = page_text.clone().unwrap_or_default();
                let src = Source {
                    id: next_id(&s),
                    url: ps.url.clone(),
                    canonical_url: urls::canonical(&ps.url),
                    title: if ps.title.is_empty() {
                        urls::host_of(&ps.url)
                    } else {
                        ps.title.clone()
                    },
                    kind: SourceKind::Page,
                    access: Access::Provided,
                    retrieved_at: Some(now()),
                    text_chars: text.chars().count() as u32,
                    added_by_user: true,
                    ..empty_source()
                };
                texts.insert(src.id.clone(), text.chars().take(limits::TEXT).collect());
                s.sources.push(src);
            } else {
                s.log_line("res.log.pageChanged", "");
            }
        }
        self.publish(&s, &texts);
        // ── searching ──
        s.stage = Stage::Searching;
        let pairs: Vec<(ProviderId, String)> = s
            .plan
            .queries
            .iter()
            .flat_map(|q| s.plan.providers.iter().map(move |p| (*p, q.clone())))
            .filter(|(p, q)| !s.done_queries.contains(&format!("{}|{q}", p.as_str())))
            .collect();
        s.progress.queries_total = pairs.len() as u32;
        let mut failures = 0u32;
        for (p, q) in pairs {
            if run.over(&mut s) {
                break;
            }
            if s.usage.queries >= s.plan.budget.queries * s.plan.providers.len().max(1) as u32 {
                run.stop = Some("res.stop.queries");
                break;
            }
            s.progress.current_host = Some(p.host().to_owned());
            self.publish(&s, &texts);
            match run.search(&mut s, p, &q) {
                Ok(hits) => {
                    for h in hits {
                        if s.sources.len() as u32 >= s.plan.budget.sources {
                            s.log_line("res.log.sourceCap", "");
                            break;
                        }
                        add_hit(&mut s, h);
                    }
                }
                Err(e) => {
                    failures += 1;
                    s.log_line(e.key(), p.as_str());
                    if matches!(e, ProvErr::Net(NetError::Cancelled)) {
                        break;
                    }
                }
            }
            s.done_queries.push(format!("{}|{q}", p.as_str()));
            s.progress.queries_done += 1;
        }
        // developer research: the latest release of the first repositories (one request each)
        if s.plan.mode == Mode::Developer && run.stop.is_none() && !cancel.load(Ordering::SeqCst) {
            let repos: Vec<(usize, String)> = s
                .sources
                .iter()
                .enumerate()
                .filter_map(|(i, x)| {
                    x.repo
                        .as_ref()
                        .filter(|r| r.latest_release.is_none())
                        .map(|r| (i, r.full_name.clone()))
                })
                .take(3)
                .collect();
            for (i, name) in repos {
                if run.over(&mut s) {
                    break;
                }
                let key = self.secrets.get(ProviderId::Github);
                if !run.wait(ProviderId::Github) || !run.count(&mut s, 0) {
                    break;
                }
                self.count_provider(ProviderId::Github);
                if let Ok(Some((tag, date))) =
                    providers::github_release(&*self.http, self.base, key.as_deref(), &name, cancel)
                    && let Some(r) = s.sources[i].repo.as_mut()
                {
                    r.latest_release = Some(tag);
                    r.release_date = date;
                }
            }
        }
        // the user's own addresses (a `doi:` entry is looked up in Crossref's metadata instead of fetched)
        for u in s.plan.urls.clone() {
            if s.sources
                .iter()
                .any(|x| x.url == u || x.canonical_url.as_deref() == Some(&u))
            {
                continue;
            }
            if s.sources.len() as u32 >= s.plan.budget.sources {
                break;
            }
            let id = next_id(&s);
            s.sources.push(Source {
                id,
                url: u.clone(),
                canonical_url: urls::canonical(&u),
                title: urls::host_of(&u),
                kind: SourceKind::Web,
                access: Access::SnippetOnly,
                added_by_user: true,
                ..empty_source()
            });
        }
        // ── fetching and extracting ──
        if run.stop.is_none() && !cancel.load(Ordering::SeqCst) && s.plan.budget.fetches > 0 {
            s.stage = Stage::Fetching;
            let queue: Vec<(String, String)> = fetch_order(&s)
                .into_iter()
                .take(s.plan.budget.fetches as usize)
                .collect();
            s.progress.fetches_total = queue.len() as u32;
            self.publish(&s, &texts);
            let results = run.fetch_all(&queue, &mut s, &texts);
            s.stage = Stage::Extracting;
            for (sid, outcome) in results {
                let Some(ix) = s.sources.iter().position(|x| x.id == sid) else {
                    continue;
                };
                apply_fetch(&mut s.sources[ix], outcome, &mut texts);
                s.progress.fetches_done += 1;
            }
            // the rest of the candidates were not opened because of the budget
            let opened: HashSet<String> = queue.iter().map(|q| q.0.clone()).collect();
            if run.stop.is_some() {
                for x in s.sources.iter_mut().filter(|x| {
                    !opened.contains(&x.id)
                        && matches!(x.access, Access::SnippetOnly)
                        && x.added_by_user
                }) {
                    x.access = Access::Skipped;
                    x.access_reason = Some("res.reason.budget".into());
                }
            }
        }
        // ── comparing ──
        s.stage = Stage::Comparing;
        dedupe(&mut s, &mut texts);
        s.evidence.clear();
        let mut n = 0u32;
        let ids: Vec<(String, Vec<String>)> = s
            .sources
            .iter()
            .filter(|x| x.access.read())
            .map(|x| (x.id.clone(), x.headings.clone()))
            .collect();
        for (sid, heads) in ids {
            if let Some(t) = texts.get(&sid) {
                let ev = quality::evidence(&sid, t, &heads, &terms, &mut n);
                s.evidence.extend(ev);
            }
        }
        let tx = texts.clone();
        quality::criteria(&mut s.sources, &terms, &|i| tx.get(i).cloned());
        s.progress.current_host = None;
        let cancelled = cancel.load(Ordering::SeqCst);
        let nothing = s.sources.is_empty();
        s.stage = if cancelled {
            Stage::Cancelled
        } else if run.stop.is_some() {
            Stage::Partial
        } else if nothing && failures > 0 {
            Stage::Failed
        } else {
            Stage::Completed
        };
        s.stop_reason = if cancelled {
            Some("res.stop.cancelled".into())
        } else {
            run.stop.map(str::to_owned)
        };
        s.usage.bytes = run.bytes as f64;
        if !nothing {
            let keep_edit = s.report.as_ref().is_some_and(|r| r.edited);
            if !keep_edit {
                s.report = Some(report::deterministic(&s));
            }
        }
        s.updated_at = now();
        let ev = match s.stage {
            Stage::Cancelled => ResearchEvent::Cancelled {
                session_id: id.to_owned(),
            },
            Stage::Failed => ResearchEvent::Failed {
                session_id: id.to_owned(),
            },
            st => ResearchEvent::Completed {
                session_id: id.to_owned(),
                partial: st == Stage::Partial,
            },
        };
        if let Err(e) = self.save(&s, Some(&texts)) {
            s.log_line(e.key(), "");
        }
        self.put_live(s, texts, page_text);
        // a saved research no longer needs its text in memory once history keeps it
        if self.history()
            && self.settings().keep_text
            && let Some(l) = lock(&self.live).get_mut(id)
        {
            l.texts.clear();
        }
        ev
    }

    fn publish(&self, s: &Session, texts: &HashMap<String, String>) {
        {
            let mut live = lock(&self.live);
            match live.get_mut(&s.id) {
                Some(l) => {
                    l.session = s.clone();
                    l.texts = texts.clone();
                }
                None => {
                    live.insert(
                        s.id.clone(),
                        Live {
                            session: s.clone(),
                            texts: texts.clone(),
                            page_text: None,
                        },
                    );
                }
            }
        }
        self.host.changed(&s.id);
    }

    fn count_provider(&self, p: ProviderId) {
        *lock(&self.usage).entry(p).or_default() += 1;
    }
    fn set_state(&self, p: ProviderId, st: ProviderState, err: Option<&str>) {
        lock(&self.states).insert(p, (st, err.map(str::to_owned)));
    }

    // ── sources and notes (user edits) ──

    pub fn mark(&self, id: &str, source: &str, mark: Option<Mark>) -> Result<Session, ResError> {
        self.update(id, |s| {
            let x = s
                .sources
                .iter_mut()
                .find(|x| x.id == source)
                .ok_or(ResError::NotFound)?;
            x.mark = mark;
            let terms = quality::terms(&s.plan.question, &s.plan.subtopics);
            quality::criteria(&mut s.sources, &terms, &|_| None);
            Ok(s.clone())
        })
    }
    /// Adding an address widens the plan: the research goes back to "awaiting approval" with a new token.
    pub fn add_url(&self, id: &str, url: &str) -> Result<(Session, String), ResError> {
        let t = urls::target(url, self.fixtures).map_err(|_| ResError::Invalid("url"))?;
        let s = self.session(id)?;
        if s.stage.running() {
            return Err(ResError::Running);
        }
        if s.plan.urls.len() >= limits::URLS {
            return Err(ResError::Invalid("urls"));
        }
        let mut s2 = s.clone();
        let u = t.url.to_string();
        if !s2.plan.urls.contains(&u) {
            s2.plan.urls.push(u.clone());
            s2.plan.direct_hosts.push(urls::host_of(&u));
            s2.plan.direct_hosts.sort();
            s2.plan.direct_hosts.dedup();
        }
        s2.plan.hash = plan::hash(&s2.plan);
        s2.stage = Stage::AwaitingApproval;
        s2.updated_at = now();
        self.save(&s2, None)?;
        let texts = lock(&self.live)
            .get(id)
            .map(|l| l.texts.clone())
            .unwrap_or_default();
        let page = lock(&self.live).get(id).and_then(|l| l.page_text.clone());
        self.put_live(s2.clone(), texts, page);
        let token = self.approvals.issue(Approval {
            session: id.to_owned(),
            hash: s2.plan.hash.clone(),
        });
        self.host.changed(id);
        Ok((s2, token))
    }
    pub fn set_notes(&self, id: &str, notes: &str) -> Result<Session, ResError> {
        if notes.chars().count() > limits::NOTES {
            return Err(ResError::Invalid("notes"));
        }
        self.update(id, |s| {
            s.notes = notes.to_owned();
            Ok(s.clone())
        })
    }
    pub fn set_collection(&self, id: &str, collection: Option<&str>) -> Result<Session, ResError> {
        if let Some(c) = collection {
            self.collection(c)?;
        }
        self.update(id, |s| {
            s.plan.collection_id = collection.map(str::to_owned);
            // the plan hash covers what is sent; a collection does not change that, but it is part of the plan
            s.plan.hash = plan::hash(&s.plan);
            Ok(s.clone())
        })
    }
    pub fn set_note_id(&self, id: &str, note: Option<String>) -> Result<(), ResError> {
        self.update(id, |s| {
            s.note_id = note;
            Ok(())
        })
    }

    // ── reports ──

    pub fn build_report(&self, id: &str) -> Result<Report, ResError> {
        self.update(id, |s| {
            if s.sources.is_empty() {
                return Err(ResError::Invalid("sources"));
            }
            let r = report::deterministic(s);
            s.report = Some(r.clone());
            Ok(r)
        })
    }
    /// The user's own edit of the texts; citations stay as S checked them.
    pub fn edit_report(
        &self,
        id: &str,
        title: &str,
        summary: &str,
        conclusion: &str,
        claims: Vec<String>,
    ) -> Result<Report, ResError> {
        if title.chars().count() > limits::TITLE
            || summary.chars().count() > 4000
            || conclusion.chars().count() > 4000
            || claims.iter().any(|c| c.chars().count() > limits::CLAIM)
        {
            return Err(ResError::Invalid("report"));
        }
        self.update(id, |s| {
            let r = s.report.as_mut().ok_or(ResError::NotFound)?;
            if claims.len() != r.claims.len() {
                return Err(ResError::Invalid("claims"));
            }
            r.title = plan::clean_line(title, limits::TITLE);
            r.summary = summary.trim().to_owned();
            r.conclusion = conclusion.trim().to_owned();
            for (c, t) in r.claims.iter_mut().zip(claims) {
                c.text = t.trim().to_owned();
            }
            r.edited = true;
            r.updated_at = now();
            Ok(r.clone())
        })
    }
    pub fn export(&self, id: &str, f: ExportFormat) -> Result<String, ResError> {
        let s = self.session(id)?;
        let r = s.report.clone().ok_or(ResError::NotFound)?;
        Ok(report::export(&s, &r, f))
    }

    // ── model requests (through the Assistant; the shell sends, the engine prepares and checks) ──

    /// The exact texts of a model request. Counts against the plan's model allowance (except plan drafts, which
    /// carry only the question).
    pub fn ai_prompt(&self, id: &str, task: &AiTask) -> Result<(String, String), ResError> {
        let s = self.session(id)?;
        if s.stage.running() {
            return Err(ResError::Running);
        }
        if *task != AiTask::PlanDraft {
            if s.usage.ai_requests >= s.plan.budget.ai_requests {
                return Err(ResError::AiBudget);
            }
            if !s.sources.iter().any(|x| {
                x.mark != Some(Mark::Excluded)
                    && (x.access.read() || x.abstract_text.is_some() || x.snippet.is_some())
            }) {
                return Err(ResError::Invalid("sources"));
            }
            if let AiTask::Compare(a, b) = task
                && (a == b
                    || !s.sources.iter().any(|x| &x.id == a)
                    || !s.sources.iter().any(|x| &x.id == b))
            {
                return Err(ResError::Invalid("compare"));
            }
            if let AiTask::Ask(q) = task
                && (q.trim().is_empty() || q.chars().count() > limits::QUESTION)
            {
                return Err(ResError::Invalid("question"));
            }
        }
        let sid = s.id.clone();
        let text_of = |src: &str| self.text_of(&sid, src);
        Ok((
            crate::prompt::system(task, &s.plan.lang),
            crate::prompt::user(task, &s, &text_of),
        ))
    }
    /// A model request is about to be sent (approved by the user): the allowance is used now, failed or not.
    pub fn ai_begin(&self, id: &str, task: &AiTask) -> Result<(), ResError> {
        if *task == AiTask::PlanDraft {
            return Ok(());
        }
        self.update(id, |s| {
            if s.usage.ai_requests >= s.plan.budget.ai_requests {
                return Err(ResError::AiBudget);
            }
            s.usage.ai_requests += 1;
            lock(&self.ai_prev).insert(s.id.clone(), s.stage);
            s.stage = Stage::Synthesizing;
            s.log_line("res.log.ai", "");
            Ok(())
        })
    }
    /// The model answered: the result is checked and stored.
    pub fn ai_apply(
        &self,
        id: &str,
        task: &AiTask,
        answer: &str,
        provider: &str,
        model: &str,
        external: bool,
    ) -> Result<Session, ResError> {
        if *task == AiTask::PlanDraft {
            return self.apply_suggestions(id, answer);
        }
        let sid = id.to_owned();
        let texts: HashMap<String, String> = {
            let s = self.session(id)?;
            s.sources
                .iter()
                .filter(|x| x.access.read())
                .filter_map(|x| self.text_of(&sid, &x.id).map(|t| (x.id.clone(), t)))
                .collect()
        };
        let prev = lock(&self.ai_prev).remove(id);
        self.update(id, |s| {
            if let Some(p) = prev {
                s.stage = p;
            }
            let text_of = |src: &str| texts.get(src).cloned();
            match task {
                AiTask::Synthesize => {
                    s.report = Some(report::from_model(
                        s, answer, provider, model, external, &text_of,
                    ));
                }
                AiTask::Ask(q) | AiTask::Compare(q, _) => {
                    let (claims, _, _, open, _) = report::checked_claims(answer, s, &text_of);
                    let question = if let AiTask::Compare(a, b) = task {
                        format!("{a} ↔ {b}")
                    } else {
                        q.clone()
                    };
                    if s.answers.len() >= limits::ANSWERS {
                        s.answers.remove(0);
                    }
                    s.answers.push(Answer {
                        question,
                        text: open.join("\n"),
                        claims,
                        provider: provider.to_owned(),
                        model: model.to_owned(),
                        external,
                        at: now(),
                    });
                }
                AiTask::PlanDraft => {}
            }
            Ok(s.clone())
        })
    }
    pub fn ai_failed(&self, id: &str) {
        let prev = lock(&self.ai_prev).remove(id);
        let _ = self.update(id, |s| {
            if let Some(p) = prev {
                s.stage = p;
            }
            s.log_line("res.log.aiFailed", "");
            Ok(())
        });
    }

    // ── deletion (the shell asks for a confirmation token first) ──

    pub fn delete(&self, ids: &[String]) -> Result<u32, ResError> {
        let active = self.active();
        let mut n = 0;
        for id in ids {
            if !plan::valid_id(id, "rs") {
                return Err(ResError::Invalid("id"));
            }
            if Some(id) == active.as_ref() {
                return Err(ResError::Running);
            }
        }
        for id in ids {
            let a = lock(&self.live).remove(id).is_some();
            let b = self
                .db
                .as_ref()
                .is_some_and(|d| d.res_session_delete(id).unwrap_or(false));
            if a || b {
                n += 1;
            }
            self.host.changed(id);
        }
        Ok(n)
    }
    pub fn clear_texts(&self) -> u64 {
        let n = self
            .db
            .as_ref()
            .map_or(0, |d| d.res_text_clear().unwrap_or(0));
        for l in lock(&self.live).values_mut() {
            l.texts.clear();
        }
        n
    }

    // ── collections ──

    pub fn collections(&self) -> Vec<Collection> {
        self.db
            .as_ref()
            .and_then(|d| d.res_collection_list().ok())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|r| {
                serde_json::from_str::<Collection>(&r.json)
                    .ok()
                    .filter(|c| c.id == r.id)
            })
            .collect()
    }
    pub fn collection(&self, id: &str) -> Result<Collection, ResError> {
        if !plan::valid_id(id, "rc") {
            return Err(ResError::Invalid("id"));
        }
        self.db
            .as_ref()
            .and_then(|d| d.res_collection_get(id).ok().flatten())
            .and_then(|r| serde_json::from_str::<Collection>(&r.json).ok())
            .filter(|c| c.id == id)
            .ok_or(ResError::NotFound)
    }
    pub fn save_collection(
        &self,
        id: Option<&str>,
        input: &CollectionInput,
    ) -> Result<Collection, ResError> {
        let db = self.db.as_ref().ok_or(ResError::Storage)?;
        let title = plan::clean_line(&input.title, limits::COLLECTION_TITLE);
        if title.is_empty()
            || input.description.chars().count() > limits::COLLECTION_DESC
            || input.notes.chars().count() > limits::NOTES
            || input.tags.len() > limits::TAGS
            || input
                .project_id
                .as_ref()
                .is_some_and(|p| p.is_empty() || p.len() > 24)
        {
            return Err(ResError::Invalid("collection"));
        }
        let tags: Vec<String> = input
            .tags
            .iter()
            .map(|t| plan::clean_line(t, limits::TAG))
            .filter(|t| !t.is_empty())
            .collect();
        let (cid, created) = match id {
            Some(i) => (i.to_owned(), self.collection(i)?.created_at),
            None => (Self::new_id("rc"), now()),
        };
        let c = Collection {
            id: cid,
            title,
            description: input.description.trim().to_owned(),
            project_id: input.project_id.clone(),
            tags,
            notes: input.notes.clone(),
            created_at: created,
            updated_at: now(),
        };
        let ok = db
            .res_collection_put(&CollectionRow {
                id: c.id.clone(),
                project_id: c.project_id.clone(),
                updated_at: c.updated_at as i64,
                json: serde_json::to_string(&c).map_err(|_| ResError::Storage)?,
            })
            .map_err(|_| ResError::Storage)?;
        if !ok {
            return Err(ResError::Full);
        }
        Ok(c)
    }
    /// Removes a collection; its research is kept (unlinked) unless `with_sessions`. Only S's own records change.
    pub fn delete_collection(&self, id: &str, with_sessions: bool) -> Result<u32, ResError> {
        let db = self.db.as_ref().ok_or(ResError::Storage)?;
        self.collection(id)?;
        let ids = db.res_session_ids_in(id).map_err(|_| ResError::Storage)?;
        let mut n = 0;
        if with_sessions {
            n = self.delete(&ids)?;
        } else {
            for s in &ids {
                let _ = self.set_collection(s, None);
            }
        }
        db.res_collection_delete(id)
            .map_err(|_| ResError::Storage)?;
        Ok(n)
    }
}

fn sha_ok(t: &str, want: &str) -> bool {
    use sha2::Digest;
    plan::hex(&sha2::Sha256::digest(t.as_bytes())) == want
}

impl Session {
    fn log_line(&mut self, key: &str, detail: &str) {
        if self.log.len() >= limits::LOG {
            self.log.remove(0);
        }
        self.log.push(LogLine {
            at: now(),
            key: key.to_owned(),
            detail: detail.chars().take(120).collect(),
        });
    }
}

fn clean_settings(mut s: Settings) -> Settings {
    s.disabled.sort();
    s.disabled.dedup();
    if ![0, 30, 90, 180, 365].contains(&s.retention_days) {
        s.retention_days = 0;
    }
    s
}

/// Defence in depth on read: caps on lists and strings (a damaged or foreign record cannot grow the UI).
fn validate_session(mut s: Session) -> Session {
    s.sources.truncate(60);
    s.evidence.truncate(60 * limits::EVIDENCE_PER_SOURCE);
    s.log.truncate(limits::LOG);
    s.answers.truncate(limits::ANSWERS);
    for x in s.sources.iter_mut() {
        x.title = x.title.chars().take(limits::TITLE).collect();
        x.headings.truncate(limits::HEADINGS);
        x.authors.truncate(limits::AUTHORS);
        if !(x.url.starts_with("https://") || x.url.starts_with("http://")) {
            x.url = String::new();
        }
    }
    s
}

fn empty_source() -> Source {
    Source {
        id: String::new(),
        url: String::new(),
        canonical_url: None,
        doi: None,
        title: String::new(),
        publisher: None,
        authors: Vec::new(),
        published: None,
        updated: None,
        venue: None,
        year: None,
        retrieved_at: None,
        kind: SourceKind::Web,
        access: Access::SnippetOnly,
        access_reason: None,
        provider: None,
        snippet: None,
        abstract_text: None,
        open_access: None,
        oa_url: None,
        citation_count: None,
        repo: None,
        headings: Vec::new(),
        text_chars: 0,
        criteria: Vec::new(),
        mark: None,
        transient: false,
        added_by_user: false,
    }
}

fn next_id(s: &Session) -> String {
    let n = s
        .sources
        .iter()
        .filter_map(|x| x.id.strip_prefix('S').and_then(|n| n.parse::<u32>().ok()))
        .max()
        .unwrap_or(0);
    format!("S{}", n + 1)
}

/// A provider result becomes a source, unless the same work is already listed.
fn add_hit(s: &mut Session, h: Hit) {
    let canon = urls::canonical(&h.url);
    let dup = s.sources.iter_mut().find(|x| {
        (h.doi.is_some() && x.doi == h.doi)
            || (canon.is_some() && (x.canonical_url == canon || urls::canonical(&x.url) == canon))
    });
    if let Some(x) = dup {
        // fill what the earlier result did not say (never overwrite)
        if x.abstract_text.is_none() {
            x.abstract_text = h.abstract_text;
        }
        if x.doi.is_none() {
            x.doi = h.doi;
        }
        if x.open_access.is_none() {
            x.open_access = h.open_access;
        }
        if x.oa_url.is_none() {
            x.oa_url = h.oa_url;
        }
        if x.citation_count.is_none() {
            x.citation_count = h.citation_count;
        }
        return;
    }
    let academic = matches!(h.kind, Some(SourceKind::Paper | SourceKind::Preprint));
    let access = if h.abstract_text.is_some() {
        Access::AbstractOnly
    } else if academic || h.repo.is_some() {
        Access::MetadataOnly
    } else {
        Access::SnippetOnly
    };
    let transient = h.provider.is_some_and(|p| p.transient_results());
    let id = next_id(s);
    s.sources.push(Source {
        id,
        canonical_url: canon,
        url: h.url,
        doi: h.doi,
        title: h.title,
        publisher: h.publisher,
        authors: h.authors,
        published: h.published,
        venue: h.venue,
        year: h.year,
        kind: h.kind.unwrap_or(SourceKind::Web),
        access,
        provider: h.provider,
        snippet: h.snippet,
        abstract_text: h.abstract_text,
        open_access: h.open_access,
        oa_url: h.oa_url,
        citation_count: h.citation_count,
        repo: h.repo,
        transient,
        ..empty_source()
    });
}

/// What to open, in order: the user's own addresses, open-access full texts, web results. Repositories and closed
/// papers are not opened (their metadata is what the provider gave).
fn fetch_order(s: &Session) -> Vec<(String, String)> {
    let mut v: Vec<(u8, String, String)> = Vec::new();
    for x in &s.sources {
        if x.access.read()
            || x.mark == Some(Mark::Excluded)
            || !matches!(
                x.access,
                Access::SnippetOnly
                    | Access::MetadataOnly
                    | Access::AbstractOnly
                    | Access::Failed
                    | Access::Skipped
            )
        {
            continue;
        }
        if x.added_by_user {
            v.push((0, x.id.clone(), x.url.clone()));
        } else if matches!(x.kind, SourceKind::Paper | SourceKind::Preprint) {
            if x.open_access == Some(true)
                && let Some(u) = &x.oa_url
            {
                v.push((1, x.id.clone(), u.clone()));
            }
        } else if x.kind != SourceKind::Repository {
            v.push((2, x.id.clone(), x.url.clone()));
        }
    }
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| (x.1, x.2)).collect()
}

/// Outcome of opening one address.
pub enum Fetched {
    Ok {
        final_url: String,
        ex: Extracted,
        kind: Option<SourceKind>,
    },
    Dynamic {
        final_url: String,
        ex: Extracted,
    },
    Blocked(&'static str),
    Restricted(u16),
    Failed(&'static str),
    Skipped,
}

fn apply_fetch(x: &mut Source, f: Fetched, texts: &mut HashMap<String, String>) {
    match f {
        Fetched::Ok {
            final_url,
            ex,
            kind,
        } => {
            x.access = Access::Opened;
            x.access_reason = None;
            x.retrieved_at = Some(now());
            if !ex.title.is_empty() && (x.title.is_empty() || x.added_by_user) {
                x.title = ex.title.clone();
            }
            x.canonical_url = ex
                .canonical
                .as_deref()
                .filter(|c| urls::target(c, true).is_ok())
                .and_then(urls::canonical)
                .or_else(|| urls::canonical(&final_url));
            if x.published.is_none() {
                x.published = ex.published.clone();
            }
            x.updated = ex.modified.clone();
            if x.authors.is_empty() {
                x.authors = ex.authors.clone();
            }
            if x.doi.is_none() {
                x.doi = ex.doi.clone();
            }
            if x.publisher.is_none() {
                x.publisher = ex.site.clone();
            }
            if x.venue.is_none() {
                x.venue = ex.venue.clone();
            }
            if let Some(k) = kind {
                x.kind = k;
            }
            x.headings = ex.headings.clone();
            x.text_chars = ex.text.chars().count() as u32;
            texts.insert(x.id.clone(), ex.text);
        }
        Fetched::Dynamic { final_url, ex } => {
            x.access = Access::Dynamic;
            x.access_reason = Some("res.reason.dynamic".into());
            x.retrieved_at = Some(now());
            x.canonical_url = urls::canonical(&final_url);
            if !ex.title.is_empty() && x.title.is_empty() {
                x.title = ex.title;
            }
        }
        Fetched::Blocked(k) => {
            x.access = Access::Blocked;
            x.access_reason = Some(k.into());
        }
        Fetched::Restricted(code) => {
            x.access = if x.abstract_text.is_some() {
                Access::AbstractOnly
            } else {
                Access::Restricted
            };
            x.access_reason = Some(
                if code == 402 {
                    "res.reason.payment"
                } else {
                    "res.reason.login"
                }
                .into(),
            );
        }
        Fetched::Failed(k) => {
            x.access = Access::Failed;
            x.access_reason = Some(k.into());
        }
        Fetched::Skipped => {
            x.access = Access::Skipped;
            x.access_reason = Some("res.reason.budget".into());
        }
    }
}

/// Two opened sources that turn out to be the same page (canonical address or DOI): the later one goes.
fn dedupe(s: &mut Session, texts: &mut HashMap<String, String>) {
    let mut seen: HashMap<String, String> = HashMap::new();
    let mut drop: Vec<String> = Vec::new();
    for x in &s.sources {
        let k = quality::work_key(x);
        match seen.get(&k) {
            Some(_) if x.added_by_user => {}
            Some(_) => drop.push(x.id.clone()),
            None => {
                seen.insert(k, x.id.clone());
            }
        }
    }
    if !drop.is_empty() {
        s.sources.retain(|x| !drop.contains(&x.id));
        for d in &drop {
            texts.remove(d);
        }
        s.log_line("res.log.dedupe", &drop.len().to_string());
    }
}

/// Bookkeeping of one run: the budget, the clock, the cancel flag.
struct Run<'a> {
    eng: &'a Research,
    budget: Budget,
    started: Instant,
    cancel: &'a AtomicBool,
    requests: u32,
    bytes: u64,
    stop: Option<&'static str>,
}

impl Run<'_> {
    fn over(&mut self, s: &mut Session) -> bool {
        if self.cancel.load(Ordering::SeqCst) {
            return true;
        }
        if self.started.elapsed().as_secs() >= u64::from(self.budget.seconds) {
            self.stop.get_or_insert("res.stop.time");
            s.log_line("res.stop.time", "");
            return true;
        }
        if self.requests >= self.budget.requests {
            self.stop.get_or_insert("res.stop.requests");
            return true;
        }
        if self.bytes >= u64::from(self.budget.max_total) {
            self.stop.get_or_insert("res.stop.bytes");
            return true;
        }
        self.stop.is_some()
    }
    /// One more request, if the budget allows.
    fn count(&mut self, s: &mut Session, bytes: u64) -> bool {
        if self.requests >= self.budget.requests {
            self.stop.get_or_insert("res.stop.requests");
            return false;
        }
        self.requests += 1;
        self.bytes += bytes;
        s.usage.requests = self.requests;
        true
    }
    /// Keeps the provider's published spacing; returns false when cancelled while waiting.
    fn wait(&self, p: ProviderId) -> bool {
        let gap = Duration::from_millis(p.spacing_ms());
        loop {
            let left = {
                let m = lock(&self.eng.last_call);
                m.get(&p)
                    .map_or(Duration::ZERO, |t| gap.saturating_sub(t.elapsed()))
            };
            if left.is_zero() {
                lock(&self.eng.last_call).insert(p, Instant::now());
                return true;
            }
            if self.cancel.load(Ordering::SeqCst) {
                return false;
            }
            std::thread::sleep(left.min(Duration::from_millis(100)));
        }
    }
    fn search(&mut self, s: &mut Session, p: ProviderId, q: &str) -> Result<Vec<Hit>, ProvErr> {
        let key = if p.takes_key() {
            self.eng.secrets.get(p)
        } else {
            None
        };
        if p.needs_key() && key.is_none() {
            self.eng
                .set_state(p, ProviderState::NotConfigured, Some("res.err.noKey"));
            return Err(ProvErr::NoKey);
        }
        if !self.wait(p) {
            return Err(ProvErr::Net(NetError::Cancelled));
        }
        if !self.count(s, 0) {
            return Err(ProvErr::Net(NetError::TooLarge));
        }
        s.usage.queries += 1;
        match s.usage.per_provider.iter_mut().find(|x| x.0 == p) {
            Some(x) => x.1 += 1,
            None => s.usage.per_provider.push((p, 1)),
        }
        self.eng.count_provider(p);
        let n = (self.budget.sources / (s.plan.queries.len().max(1) as u32)).clamp(3, 10);
        let r = providers::search(
            &*self.eng.http,
            self.eng.base,
            p,
            key.as_deref(),
            q,
            n,
            self.cancel,
        );
        match &r {
            Ok(_) => self.eng.set_state(p, ProviderState::Available, None),
            Err(ProvErr::Auth) => {
                self.eng
                    .set_state(p, ProviderState::AuthRequired, Some("res.err.auth"))
            }
            Err(ProvErr::RateLimited(_)) => {
                self.eng
                    .set_state(p, ProviderState::RateLimited, Some("res.err.rate"))
            }
            Err(ProvErr::Net(NetError::Cancelled)) => {}
            Err(e) => self
                .eng
                .set_state(p, ProviderState::Unavailable, Some(e.key())),
        }
        r
    }

    /// Opens the queue with at most `concurrency` workers; one request at a time per host.
    fn fetch_all(
        &mut self,
        queue: &[(String, String)],
        s: &mut Session,
        _texts: &HashMap<String, String>,
    ) -> Vec<(String, Fetched)> {
        let q: Mutex<VecDeque<(String, String)>> = Mutex::new(queue.iter().cloned().collect());
        let busy: Mutex<HashSet<String>> = Mutex::new(HashSet::new());
        let out: Mutex<Vec<(String, Fetched)>> = Mutex::new(Vec::new());
        let reqs = Mutex::new((self.requests, self.bytes, self.stop));
        let budget = self.budget;
        let started = self.started;
        let cancel = self.cancel;
        let eng = self.eng;
        let workers = budget.concurrency.clamp(1, 4) as usize;
        std::thread::scope(|sc| {
            for _ in 0..workers {
                sc.spawn(|| {
                    loop {
                        if cancel.load(Ordering::SeqCst) {
                            return;
                        }
                        let next = {
                            let mut qq = lock(&q);
                            let b = lock(&busy);
                            let i = qq.iter().position(|(_, u)| !b.contains(&urls::host_of(u)));
                            match i {
                                Some(i) => qq.remove(i),
                                None if qq.is_empty() => return,
                                None => None,
                            }
                        };
                        let Some((sid, u)) = next else {
                            std::thread::sleep(Duration::from_millis(50));
                            continue;
                        };
                        let host = urls::host_of(&u);
                        lock(&busy).insert(host.clone());
                        let res = fetch_one(eng, &u, budget, started, cancel, &reqs);
                        lock(&busy).remove(&host);
                        lock(&out).push((sid, res));
                    }
                });
            }
        });
        let (r, b, st) = *lock(&reqs);
        self.requests = r;
        self.bytes = b;
        if self.stop.is_none() {
            self.stop = st;
        }
        s.usage.requests = self.requests;
        if self.started.elapsed().as_secs() >= u64::from(budget.seconds) {
            self.stop.get_or_insert("res.stop.time");
        }
        out.into_inner().unwrap_or_default()
    }
}

const ACCEPT: &str =
    "text/html,application/xhtml+xml,text/plain;q=0.9,text/markdown;q=0.9,application/pdf;q=0.8";

/// Open one address, following at most `REDIRECTS` redirects; every hop is validated as a new address.
fn fetch_one(
    eng: &Research,
    url: &str,
    budget: Budget,
    started: Instant,
    cancel: &AtomicBool,
    reqs: &Mutex<(u32, u64, Option<&'static str>)>,
) -> Fetched {
    let mut cur = url.to_owned();
    let mut was_https = cur.starts_with("https://");
    for _ in 0..=limits::REDIRECTS {
        let elapsed = started.elapsed().as_secs();
        if elapsed >= u64::from(budget.seconds) {
            lock(reqs).2.get_or_insert("res.stop.time");
            return Fetched::Skipped;
        }
        {
            let mut r = lock(reqs);
            if r.0 >= budget.requests {
                r.2.get_or_insert("res.stop.requests");
                return Fetched::Skipped;
            }
            if r.1 >= u64::from(budget.max_total) {
                r.2.get_or_insert("res.stop.bytes");
                return Fetched::Skipped;
            }
            r.0 += 1;
        }
        let t = match urls::target(&cur, eng.fixtures) {
            Ok(t) => t,
            Err(e) => return Fetched::Blocked(e.key()),
        };
        if was_https && !t.https {
            // no downgrade from https to http on a redirect
            return Fetched::Blocked("res.err.downgrade");
        }
        let left = Duration::from_secs(u64::from(budget.seconds)).saturating_sub(started.elapsed());
        let resp = eng.http.send(
            &Request {
                method: Method::Get,
                target: &t,
                headers: vec![("Accept-Language", "tr,en;q=0.8".to_owned())],
                body: None,
                accept: ACCEPT,
                max: budget.max_response as usize,
                timeout: left.min(Duration::from_secs(25)),
            },
            cancel,
        );
        let resp = match resp {
            Ok(r) => r,
            Err(e) if e.blocked() => return Fetched::Blocked(e.key()),
            Err(e) => return Fetched::Failed(e.key()),
        };
        lock(reqs).1 += resp.body.len() as u64;
        match resp.status {
            301 | 302 | 303 | 307 | 308 => {
                let Some(loc) = resp.location else {
                    return Fetched::Failed("res.err.redirect");
                };
                let Ok(next) = t.url.join(&loc) else {
                    return Fetched::Blocked("res.err.url");
                };
                was_https = was_https || t.https;
                cur = next.to_string();
                continue;
            }
            401 | 402 | 403 | 407 => return Fetched::Restricted(resp.status),
            200 => {}
            _ => return Fetched::Failed("res.err.status"),
        }
        let final_url = t.url.to_string();
        let mime = resp.mime.as_deref().unwrap_or("");
        let cs = resp.charset.as_deref();
        return match mime {
            "text/html" | "application/xhtml+xml" => {
                let ex = extract::html(&resp.body, cs, &final_url);
                if ex.dynamic {
                    Fetched::Dynamic { final_url, ex }
                } else {
                    Fetched::Ok {
                        final_url,
                        ex,
                        kind: None,
                    }
                }
            }
            "text/plain" => Fetched::Ok {
                final_url,
                ex: extract::plain(&resp.body, cs, false),
                kind: None,
            },
            "text/markdown" | "text/x-markdown" => Fetched::Ok {
                final_url,
                ex: extract::plain(&resp.body, cs, true),
                kind: None,
            },
            "application/pdf" => match eng.host.parse_document(&resp.body, "pdf", cancel) {
                Ok(text) => {
                    let ex = extract::plain(text.as_bytes(), Some("utf-8"), false);
                    Fetched::Ok {
                        final_url,
                        ex,
                        kind: Some(SourceKind::Pdf),
                    }
                }
                Err(_) => Fetched::Failed("res.err.pdf"),
            },
            _ => Fetched::Blocked("res.err.contentType"),
        };
    }
    Fetched::Failed("res.err.redirects")
}
