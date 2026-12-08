//! The Personal Intelligence engine: storage-backed records (profile, memories, goals, settings, dismissals) and
//! the rules for changing them. Derived views live in `derive`. There is no background work: every call is made
//! by the user (or the Assistant on the user's behalf) and runs to completion.
use crate::guard::{self, Sensitive};
use crate::model::*;
use crate::source::{IntelSource, RefState};
use s_persistence::Db;
use s_persistence::intel::MemoryRow;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrKind {
    Invalid,
    NotFound,
    Limit,
    Off,
    Refused,
    Storage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntError {
    pub kind: ErrKind,
    /// i18n key (int.err.*)
    pub key: &'static str,
}

impl IntError {
    pub fn new(kind: ErrKind, key: &'static str) -> Self {
        IntError { kind, key }
    }
}
fn inv(key: &'static str) -> IntError {
    IntError::new(ErrKind::Invalid, key)
}
fn st<E>(_: E) -> IntError {
    IntError::new(ErrKind::Storage, "int.err.storage")
}

pub type R<T> = Result<T, IntError>;

const KEY_SETTINGS: &str = "settings";
const KEY_PROFILE: &str = "profile";
/// a memory not touched for this long is shown as possibly out of date
pub const STALE_DAYS: f64 = 180.0;
const DAY_MS: f64 = 86_400_000.0;
const CLEAR_TTL_MS: f64 = 120_000.0;

pub struct Intel {
    pub(crate) db: Arc<Db>,
    pub(crate) src: Arc<dyn IntelSource>,
    pub(crate) now: fn() -> f64,
    clears: Mutex<HashMap<String, (ClearInput, f64)>>,
}

fn wall() -> f64 {
    s_persistence::now_ms() as f64
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

pub(crate) fn new_id(prefix: &str) -> String {
    format!("{prefix}{}", s_security::confirm::random_hex(8))
}

impl Intel {
    pub fn new(db: Arc<Db>, src: Arc<dyn IntelSource>) -> Self {
        Self::with_clock(db, src, wall)
    }
    pub fn with_clock(db: Arc<Db>, src: Arc<dyn IntelSource>, now: fn() -> f64) -> Self {
        Intel {
            db,
            src,
            now,
            clears: Mutex::new(HashMap::new()),
        }
    }

    // ── settings ──
    pub fn settings(&self) -> Settings {
        self.db
            .intel_set_get(KEY_SETTINGS)
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .and_then(|s| validate_settings(s).ok())
            .unwrap_or_default()
    }
    pub fn set_settings(&self, s: Settings) -> R<Settings> {
        let s = validate_settings(s)?;
        self.db
            .intel_set_put(KEY_SETTINGS, &serde_json::to_string(&s).map_err(st)?)
            .map_err(st)?;
        Ok(s)
    }
    /// Personal Intelligence may derive / use data (master switch).
    pub fn active(&self) -> bool {
        self.settings().enabled
    }

    // ── profile ──
    pub fn profile(&self) -> Profile {
        self.db
            .intel_set_get(KEY_PROFILE)
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str::<Profile>(&s).ok())
            .unwrap_or_default()
    }
    pub fn set_profile(&self, p: Profile) -> R<Profile> {
        let p = self.validate_profile(p)?;
        if p == Profile::default() {
            self.db.intel_set_delete(KEY_PROFILE).map_err(st)?;
        } else {
            self.db
                .intel_set_put(KEY_PROFILE, &serde_json::to_string(&p).map_err(st)?)
                .map_err(st)?;
        }
        Ok(p)
    }

    fn validate_profile(&self, p: Profile) -> R<Profile> {
        let text = |v: Option<String>| -> R<Option<String>> {
            match v {
                None => Ok(None),
                Some(s) if s.trim().is_empty() => Ok(None),
                Some(s) => {
                    let s = guard::clean(&s, MAX_LABEL).ok_or(inv("int.err.text"))?;
                    if s.contains('\n') {
                        return Err(inv("int.err.text"));
                    }
                    if let Some(k) = guard::sensitive(&s) {
                        return Err(IntError::new(ErrKind::Refused, k.key()));
                    }
                    Ok(Some(s))
                }
            }
        };
        let list = |v: Vec<String>| -> R<Vec<String>> {
            if v.len() > MAX_LIST {
                return Err(inv("int.err.tooMany"));
            }
            let mut out: Vec<String> = vec![];
            for s in v {
                if let Some(s) = text(Some(s))?
                    && !out.iter().any(|o| guard::fold(o) == guard::fold(&s))
                {
                    out.push(s);
                }
            }
            Ok(out)
        };
        let closed = |v: Option<String>, set: &[&str]| -> R<Option<String>> {
            match v {
                None => Ok(None),
                Some(s) if set.contains(&s.as_str()) => Ok(Some(s)),
                Some(_) => Err(inv("int.err.value")),
            }
        };
        let projects = self.src.projects();
        if p.favorite_projects.len() > MAX_LIST
            || !p
                .favorite_projects
                .iter()
                .all(|id| projects.iter().any(|x| &x.id == id))
        {
            return Err(inv("int.err.project"));
        }
        if let Some(w) = &p.default_workspace
            && !self.src.workspaces().iter().any(|x| &x.id == w)
        {
            return Err(inv("int.err.workspace"));
        }
        if let Some(h) = &p.work_hours
            && (h.start >= 1440
                || h.end > 1440
                || h.start >= h.end
                || h.days.len() > 7
                || h.days.iter().any(|d| !(1..=7).contains(d)))
        {
            return Err(inv("int.err.hours"));
        }
        if let Some(m) = p.focus_minutes
            && !(5..=240).contains(&m)
        {
            return Err(inv("int.err.minutes"));
        }
        const PROVIDERS: [&str; 8] = [
            "claude",
            "codex",
            "gemini",
            "antigravity",
            "ollama",
            "openai",
            "anthropic",
            "local",
        ];
        if p.ai_providers.len() > PROVIDERS.len()
            || !p
                .ai_providers
                .iter()
                .all(|x| PROVIDERS.contains(&x.as_str()))
        {
            return Err(inv("int.err.provider"));
        }
        let mut providers = p.ai_providers.clone();
        providers.dedup();
        let mut favs = p.favorite_projects.clone();
        favs.dedup();
        Ok(Profile {
            name: text(p.name)?,
            language: closed(p.language, &["tr", "en"])?,
            work_areas: list(p.work_areas)?,
            favorite_projects: favs,
            ai_providers: providers,
            dev_tools: list(p.dev_tools)?,
            work_hours: p.work_hours.map(|mut h| {
                h.days.sort();
                h.days.dedup();
                h
            }),
            focus_minutes: p.focus_minutes,
            notifications: closed(p.notifications, &["all", "important", "none"])?,
            answer_length: closed(p.answer_length, &["short", "detailed"])?,
            default_workspace: p.default_workspace,
            learning_goals: list(p.learning_goals)?,
            personal_goals: list(p.personal_goals)?,
        })
    }

    // ── memories: storage ──
    pub(crate) fn load_all(&self) -> Vec<Memory> {
        let rows = self.db.intel_mem_list().unwrap_or_default();
        rows.into_iter()
            .filter_map(|r| {
                serde_json::from_str::<Memory>(&r.json)
                    .ok()
                    .filter(|m| m.id == r.id && valid_stored(m))
            })
            .collect()
    }
    fn get(&self, id: &str) -> R<Memory> {
        if !guard::valid_id(id, "mm") {
            return Err(inv("int.err.id"));
        }
        self.db
            .intel_mem_get(id)
            .map_err(st)?
            .and_then(|r| serde_json::from_str::<Memory>(&r.json).ok())
            .filter(valid_stored)
            .ok_or(IntError::new(ErrKind::NotFound, "int.err.notFound"))
    }
    fn put(&self, m: &Memory) -> R<()> {
        let json = serde_json::to_string(m).map_err(st)?;
        self.db
            .intel_mem_put(&MemoryRow {
                id: m.id.clone(),
                category: m.category.key().into(),
                state: match m.state {
                    MemState::Active => "active".into(),
                    MemState::Suggested => "suggested".into(),
                },
                project_id: m.project_id.clone(),
                updated_at: m.updated_at as i64,
                json,
            })
            .map_err(st)
    }
    fn hist(&self, id: &str, action: &str) {
        let _ = self.db.intel_hist_add(id, action, (self.now)() as i64);
    }

    /// Remove memories whose retention period has passed (lazy; runs before reads).
    pub fn sweep(&self) -> u32 {
        let now = (self.now)();
        let mut n = 0;
        for m in self.load_all() {
            if let Some(d) = m.retention.days()
                && now - m.updated_at > d as f64 * DAY_MS
                && self.db.intel_mem_delete(&m.id).unwrap_or(0) > 0
            {
                self.hist(&m.id, "expired");
                n += 1;
            }
        }
        n
    }

    fn check_project(&self, id: &Option<String>) -> R<()> {
        if let Some(p) = id
            && (!guard::valid_ref_id(p) || !self.src.projects().iter().any(|x| &x.id == p))
        {
            return Err(inv("int.err.project"));
        }
        Ok(())
    }
    fn check_ref(&self, r: &Option<SourceRef>) -> R<Option<SourceRef>> {
        let Some(r) = r else { return Ok(None) };
        if !REF_KINDS.contains(&r.kind.as_str()) || !guard::valid_ref_id(&r.id) {
            return Err(inv("int.err.ref"));
        }
        let label = guard::clean(&r.label, MAX_LABEL).ok_or(inv("int.err.ref"))?;
        if self.src.ref_state(&r.kind, &r.id) == RefState::Gone {
            return Err(inv("int.err.refGone"));
        }
        Ok(Some(SourceRef {
            kind: r.kind.clone(),
            id: r.id.clone(),
            label,
        }))
    }
    fn check_content(
        &self,
        content: &str,
        origin: Origin,
        sensitive_ack: bool,
    ) -> R<(String, Vec<String>)> {
        let c = guard::clean(content, MAX_CONTENT).ok_or(inv("int.err.content"))?;
        match guard::sensitive(&c) {
            Some(Sensitive::Credential) => {
                return Err(IntError::new(ErrKind::Refused, Sensitive::Credential.key()));
            }
            Some(k) if origin != Origin::User || !sensitive_ack => {
                return Err(IntError::new(ErrKind::Refused, k.key()));
            }
            _ => {}
        }
        let flags = if guard::instruction_like(&c) {
            vec!["instructionLike".to_owned()]
        } else {
            vec![]
        };
        Ok((c, flags))
    }

    // ── memories: user operations ──

    /// Create an active memory from an explicit user action (Studio) or an approved Assistant card.
    pub fn create(&self, input: MemoryInput, origin: Origin, sensitive_ack: bool) -> R<Memory> {
        if origin == Origin::Suggestion {
            return Err(inv("int.err.origin"));
        }
        let (content, flags) = self.check_content(&input.content, origin, sensitive_ack)?;
        self.check_project(&input.project_id)?;
        let source_ref = self.check_ref(&input.source_ref)?;
        let all = self.load_all();
        if all.iter().filter(|m| m.state == MemState::Active).count() >= MAX_MEMORIES {
            return Err(IntError::new(ErrKind::Limit, "int.err.full"));
        }
        let f = guard::fold(&content);
        if all.iter().any(|m| {
            m.state == MemState::Active
                && m.category == input.category
                && m.project_id == input.project_id
                && guard::fold(&m.content) == f
        }) {
            return Err(inv("int.err.duplicate"));
        }
        let now = (self.now)();
        let m = Memory {
            id: new_id("mm"),
            category: input.category,
            content,
            origin,
            source_ref,
            project_id: input.project_id,
            state: MemState::Active,
            basis: "stated".into(),
            evidence: vec![],
            enabled: true,
            pinned: input.pinned,
            assistant_use: input.assistant_use,
            retention: input.retention,
            created_at: now,
            updated_at: now,
            flags,
            fingerprint: None,
        };
        self.put(&m)?;
        self.hist(&m.id, "created");
        Ok(m)
    }

    pub fn update(&self, id: &str, p: MemoryPatch, sensitive_ack: bool) -> R<Memory> {
        let mut m = self.get(id)?;
        let mut action = "edited";
        if let Some(c) = &p.content {
            let (c, flags) = self.check_content(c, Origin::User, sensitive_ack)?;
            m.content = c;
            m.flags = flags;
            // the user rewrote it: it is now their statement
            m.basis = "stated".into();
        }
        if let Some(c) = p.category {
            m.category = c;
        }
        if let Some(pid) = p.project_id {
            self.check_project(&pid)?;
            m.project_id = pid;
        }
        if let Some(e) = p.enabled {
            if m.state == MemState::Suggested && e {
                return Err(inv("int.err.notApproved"));
            }
            if e != m.enabled {
                action = if e { "enabled" } else { "disabled" };
            }
            m.enabled = e;
        }
        if let Some(pin) = p.pinned {
            if pin != m.pinned && p.content.is_none() {
                action = if pin { "pinned" } else { "unpinned" };
            }
            m.pinned = pin;
        }
        if let Some(a) = p.assistant_use {
            m.assistant_use = a;
        }
        if let Some(r) = p.retention {
            m.retention = r;
        }
        m.updated_at = (self.now)();
        self.put(&m)?;
        self.hist(&m.id, action);
        Ok(m)
    }

    /// Approve a suggestion (optionally edited) → an active memory the user owns.
    pub fn approve(&self, id: &str, content: Option<String>) -> R<Memory> {
        let mut m = self.get(id)?;
        if m.state != MemState::Suggested {
            return Err(inv("int.err.notSuggested"));
        }
        if let Some(c) = content {
            let (c, flags) = self.check_content(&c, Origin::User, false)?;
            m.content = c;
            m.flags = flags;
            m.basis = "stated".into();
        }
        if self
            .load_all()
            .iter()
            .filter(|x| x.state == MemState::Active)
            .count()
            >= MAX_MEMORIES
        {
            return Err(IntError::new(ErrKind::Limit, "int.err.full"));
        }
        m.state = MemState::Active;
        m.enabled = true;
        m.updated_at = (self.now)();
        self.put(&m)?;
        self.hist(&m.id, "approved");
        Ok(m)
    }

    /// Reject a suggestion: removed, and the same suggestion is not proposed again.
    pub fn reject(&self, id: &str) -> R<()> {
        let m = self.get(id)?;
        if m.state != MemState::Suggested {
            return Err(inv("int.err.notSuggested"));
        }
        if let Some(fp) = &m.fingerprint {
            self.db
                .intel_dismiss_put(&format!("sugg:{fp}"), i64::MAX)
                .map_err(st)?;
        }
        self.db.intel_mem_delete(id).map_err(st)?;
        self.hist(id, "rejected");
        Ok(())
    }

    /// Remove a memory (S's own record only; the source it points at is never touched).
    pub fn remove(&self, id: &str) -> R<()> {
        self.get(id)?;
        self.db.intel_mem_delete(id).map_err(st)?;
        self.hist(id, "removed");
        Ok(())
    }

    pub fn history(&self, limit: u32) -> Vec<HistoryView> {
        self.db
            .intel_hist_list(limit)
            .unwrap_or_default()
            .into_iter()
            .map(|h| HistoryView {
                memory_id: h.memory_id,
                action: h.action,
                at: h.at as f64,
            })
            .collect()
    }

    /// Memories for Studio / the Assistant: filter + deterministic ranking (pinned, relevance, recency).
    pub fn list(&self, f: &MemFilter) -> Vec<MemoryView> {
        self.sweep();
        let projects = self.src.projects();
        let now = (self.now)();
        let toks = f.query.as_deref().map(guard::tokens).unwrap_or_default();
        let mut out: Vec<(u32, MemoryView)> = self
            .load_all()
            .into_iter()
            .filter(|m| f.state.is_none_or(|s| m.state == s))
            .filter(|m| f.category.is_none_or(|c| m.category == c))
            .filter(|m| {
                f.project_id
                    .as_ref()
                    .is_none_or(|p| m.project_id.as_deref() == Some(p.as_str()))
            })
            .filter(|m| f.include_disabled || m.enabled)
            .filter_map(|m| {
                let score = if toks.is_empty() {
                    1
                } else if f.match_all && !matches_all(&m, &toks) {
                    0
                } else {
                    relevance(&m, &toks)
                };
                (score > 0).then_some((score, m))
            })
            .map(|(score, m)| {
                let ref_ok = m
                    .source_ref
                    .as_ref()
                    .map(|r| self.src.ref_state(&r.kind, &r.id) != RefState::Gone);
                let stale = now - m.updated_at > STALE_DAYS * DAY_MS;
                let project_name = m
                    .project_id
                    .as_ref()
                    .and_then(|p| projects.iter().find(|x| &x.id == p).map(|x| x.name.clone()));
                (
                    score,
                    MemoryView {
                        memory: m,
                        ref_ok,
                        stale,
                        project_name,
                    },
                )
            })
            .collect();
        out.sort_by(|a, b| {
            b.1.memory
                .pinned
                .cmp(&a.1.memory.pinned)
                .then(b.0.cmp(&a.0))
                .then(b.1.memory.updated_at.total_cmp(&a.1.memory.updated_at))
        });
        out.into_iter()
            .take(f.limit.clamp(1, 500) as usize)
            .map(|x| x.1)
            .collect()
    }

    /// Suggestions are inserted only through `derive::refresh_suggestions`.
    pub(crate) fn insert_suggestion(&self, m: &Memory) -> R<()> {
        self.put(m)?;
        self.hist(&m.id, "suggested");
        Ok(())
    }

    // ── goals ──
    pub(crate) fn goals_raw(&self) -> Vec<Goal> {
        self.db
            .intel_goal_list()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(id, j)| serde_json::from_str::<Goal>(&j).ok().filter(|g| g.id == id))
            .collect()
    }
    fn check_goal(&self, g: GoalInput) -> R<GoalInput> {
        let title = guard::clean(&g.title, MAX_LABEL).ok_or(inv("int.err.title"))?;
        if let Some(k) = guard::sensitive(&title) {
            return Err(IntError::new(ErrKind::Refused, k.key()));
        }
        self.check_project(&g.project_id)?;
        if g.kind == GoalKind::Project && g.project_id.is_none() {
            return Err(inv("int.err.project"));
        }
        match (g.kind, g.target_minutes) {
            (GoalKind::WeeklyFocus, Some(m)) if (15..=6000).contains(&m) => {}
            (GoalKind::WeeklyFocus, _) => return Err(inv("int.err.minutes")),
            (_, Some(_)) => return Err(inv("int.err.minutes")),
            _ => {}
        }
        if let Some(d) = &g.due
            && !valid_day(d)
        {
            return Err(inv("int.err.date"));
        }
        if g.milestones.len() > MAX_MILESTONES {
            return Err(inv("int.err.tooMany"));
        }
        let now = (self.now)();
        let mut ms = vec![];
        for m in g.milestones {
            let t = guard::clean(&m.title, MAX_LABEL).ok_or(inv("int.err.title"))?;
            ms.push(Milestone {
                title: t,
                done: m.done,
                done_at: if m.done {
                    m.done_at.or(Some(now))
                } else {
                    None
                },
            });
        }
        Ok(GoalInput {
            title,
            milestones: ms,
            ..g
        })
    }
    pub fn create_goal(&self, g: GoalInput) -> R<Goal> {
        let g = self.check_goal(g)?;
        if self.db.intel_goal_count().map_err(st)? as usize >= MAX_GOALS {
            return Err(IntError::new(ErrKind::Limit, "int.err.full"));
        }
        let now = (self.now)();
        let goal = Goal {
            id: new_id("gl"),
            kind: g.kind,
            title: g.title,
            project_id: g.project_id,
            target_minutes: g.target_minutes,
            due: g.due,
            milestones: g.milestones,
            done: g.done,
            archived: g.archived,
            created_at: now,
            updated_at: now,
        };
        self.db
            .intel_goal_put(
                &goal.id,
                &serde_json::to_string(&goal).map_err(st)?,
                now as i64,
            )
            .map_err(st)?;
        Ok(goal)
    }
    pub fn update_goal(&self, id: &str, g: GoalInput) -> R<Goal> {
        if !guard::valid_id(id, "gl") {
            return Err(inv("int.err.id"));
        }
        let old = self
            .goals_raw()
            .into_iter()
            .find(|x| x.id == id)
            .ok_or(IntError::new(ErrKind::NotFound, "int.err.notFound"))?;
        let g = self.check_goal(g)?;
        let now = (self.now)();
        let goal = Goal {
            kind: g.kind,
            title: g.title,
            project_id: g.project_id,
            target_minutes: g.target_minutes,
            due: g.due,
            milestones: g.milestones,
            done: g.done,
            archived: g.archived,
            updated_at: now,
            ..old
        };
        self.db
            .intel_goal_put(
                &goal.id,
                &serde_json::to_string(&goal).map_err(st)?,
                now as i64,
            )
            .map_err(st)?;
        Ok(goal)
    }
    pub fn delete_goal(&self, id: &str) -> R<()> {
        if !guard::valid_id(id, "gl") {
            return Err(inv("int.err.id"));
        }
        if self.db.intel_goal_delete(id).map_err(st)? == 0 {
            return Err(IntError::new(ErrKind::NotFound, "int.err.notFound"));
        }
        Ok(())
    }

    // ── dismissals ──
    /// Hide a recommendation / proposal: for `days`, or for good (None).
    pub fn dismiss(&self, key: &str, days: Option<u32>) -> R<()> {
        if key.is_empty()
            || key.len() > 120
            || !key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b":-_.".contains(&b))
        {
            return Err(inv("int.err.key"));
        }
        let until = match days {
            None => i64::MAX,
            Some(d) if (1..=365).contains(&d) => ((self.now)() + d as f64 * DAY_MS) as i64,
            Some(_) => return Err(inv("int.err.value")),
        };
        self.db.intel_dismiss_put(key, until).map_err(st)
    }
    pub(crate) fn dismissed(&self) -> Vec<String> {
        let now = (self.now)() as i64;
        self.db
            .intel_dismiss_list()
            .unwrap_or_default()
            .into_iter()
            .filter(|(_, u)| *u > now)
            .map(|(k, _)| k)
            .collect()
    }

    // ── privacy ──
    pub fn privacy(&self) -> PrivacyReport {
        let all = self.load_all();
        let p = self.profile();
        let fields = [
            p.name.is_some(),
            p.language.is_some(),
            !p.work_areas.is_empty(),
            !p.favorite_projects.is_empty(),
            !p.ai_providers.is_empty(),
            !p.dev_tools.is_empty(),
            p.work_hours.is_some(),
            p.focus_minutes.is_some(),
            p.notifications.is_some(),
            p.answer_length.is_some(),
            p.default_workspace.is_some(),
            !p.learning_goals.is_empty(),
            !p.personal_goals.is_empty(),
        ]
        .iter()
        .filter(|x| **x)
        .count() as u32;
        let mut by: Vec<(Category, u32)> = Category::ALL
            .iter()
            .map(|c| {
                (
                    *c,
                    all.iter()
                        .filter(|m| m.category == *c && m.state == MemState::Active)
                        .count() as u32,
                )
            })
            .filter(|x| x.1 > 0)
            .collect();
        by.sort_by_key(|x| x.0);
        PrivacyReport {
            settings: self.settings(),
            profile_fields: fields,
            memories_active: all
                .iter()
                .filter(|m| m.state == MemState::Active && m.enabled)
                .count() as u32,
            memories_disabled: all
                .iter()
                .filter(|m| m.state == MemState::Active && !m.enabled)
                .count() as u32,
            memories_suggested: all
                .iter()
                .filter(|m| m.state == MemState::Suggested)
                .count() as u32,
            by_category: by,
            goals: self.goals_raw().len() as u32,
            history_rows: self
                .db
                .intel_hist_list(u32::MAX)
                .map(|v| v.len() as u32)
                .unwrap_or(0),
            bytes: self.db.intel_bytes().unwrap_or(0).max(0) as f64,
            sources: vec![
                "int.src.projects".into(),
                "int.src.timeline".into(),
                "int.src.focus".into(),
                "int.src.ai".into(),
                "int.src.automation".into(),
                "int.src.system".into(),
            ],
            encrypted: false,
            secure_erase: false,
        }
    }

    pub fn plan_clear(&self, input: ClearInput) -> R<ClearPlan> {
        let all = self.load_all();
        let scope = input.scope.as_str();
        let (mem, sugg, goals, hist, profile) = match scope {
            "all" => (
                all.iter().filter(|m| m.state == MemState::Active).count(),
                all.iter()
                    .filter(|m| m.state == MemState::Suggested)
                    .count(),
                self.goals_raw().len(),
                self.history(u32::MAX).len(),
                self.profile() != Profile::default(),
            ),
            "category" => {
                let c = input.category.ok_or(inv("int.err.value"))?;
                (
                    all.iter()
                        .filter(|m| m.category == c && m.state == MemState::Active)
                        .count(),
                    0,
                    0,
                    0,
                    false,
                )
            }
            "suggested" => (
                0,
                all.iter()
                    .filter(|m| m.state == MemState::Suggested)
                    .count(),
                0,
                0,
                false,
            ),
            "history" => (0, 0, 0, self.history(u32::MAX).len(), false),
            "profile" => (0, 0, 0, 0, self.profile() != Profile::default()),
            _ => return Err(inv("int.err.value")),
        };
        if scope != "category" && input.category.is_some() {
            return Err(inv("int.err.value"));
        }
        let token = s_security::confirm::random_hex(16);
        let now = (self.now)();
        let mut c = lock(&self.clears);
        c.retain(|_, (_, t)| now - *t < CLEAR_TTL_MS);
        c.insert(token.clone(), (input.clone(), now));
        Ok(ClearPlan {
            token,
            memories: mem as u32,
            suggested: sugg as u32,
            goals: goals as u32,
            history: hist as u32,
            profile,
            scope: input.scope,
        })
    }

    /// Execute a previewed clear (single use, 2 minutes). Returns records removed.
    pub fn execute_clear(&self, token: &str) -> R<u32> {
        let (input, at) = lock(&self.clears)
            .remove(token)
            .ok_or(inv("int.err.token"))?;
        if (self.now)() - at >= CLEAR_TTL_MS {
            return Err(inv("int.err.token"));
        }
        let mut n = 0u32;
        match input.scope.as_str() {
            "all" => n = self.db.intel_wipe().map_err(st)? as u32,
            "category" => {
                let c = input.category.ok_or(inv("int.err.value"))?;
                for m in self
                    .load_all()
                    .into_iter()
                    .filter(|m| m.category == c && m.state == MemState::Active)
                {
                    n += self.db.intel_mem_delete(&m.id).map_err(st)? as u32;
                    self.hist(&m.id, "removed");
                }
            }
            "suggested" => {
                for m in self
                    .load_all()
                    .into_iter()
                    .filter(|m| m.state == MemState::Suggested)
                {
                    n += self.db.intel_mem_delete(&m.id).map_err(st)? as u32;
                }
            }
            "history" => n = self.db.intel_hist_clear().map_err(st)? as u32,
            "profile" => n = self.db.intel_set_delete(KEY_PROFILE).map_err(st)? as u32,
            _ => return Err(inv("int.err.value")),
        }
        Ok(n)
    }

    /// User-initiated local export (the shell writes it where the user chooses).
    pub fn export(&self) -> Export {
        Export {
            format: "s-personal-intelligence/1".into(),
            exported_at: (self.now)(),
            profile: self.profile(),
            memories: self
                .load_all()
                .into_iter()
                .filter(|m| m.state == MemState::Active)
                .collect(),
            goals: self.goals_raw(),
            settings: self.settings(),
        }
    }

    pub fn overview(&self) -> Overview {
        let all = self.load_all();
        Overview {
            settings: self.settings(),
            profile: self.profile(),
            memories: all.iter().filter(|m| m.state == MemState::Active).count() as u32,
            suggested: all
                .iter()
                .filter(|m| m.state == MemState::Suggested)
                .count() as u32,
            goals: self.goals_raw().iter().filter(|g| !g.archived).count() as u32,
            recommendations: if self.active() {
                self.recommendations().len() as u32
            } else {
                0
            },
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, serde::Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "IntMemFilter")]
pub struct MemFilter {
    pub query: Option<String>,
    /// only records that contain every word of the query (default: any word, ranked)
    #[serde(default)]
    pub match_all: bool,
    pub category: Option<Category>,
    pub project_id: Option<String>,
    pub state: Option<MemState>,
    pub include_disabled: bool,
    pub limit: u32,
}

/// Every word of the query occurs in the record.
fn matches_all(m: &Memory, toks: &[String]) -> bool {
    let f = guard::fold(&m.content);
    toks.iter()
        .all(|t| f.split(' ').any(|w| guard::word_match(w, t)))
}

/// Token overlap score (0 = no match). Category / project names are not matched — only the user's text.
pub(crate) fn relevance(m: &Memory, toks: &[String]) -> u32 {
    let f = guard::fold(&m.content);
    let words: Vec<&str> = f.split(' ').collect();
    let mut score = 0;
    for t in toks {
        if words.iter().any(|w| guard::word_match(w, t)) {
            score += 10;
        }
    }
    if score > 0 && m.pinned {
        score += 3;
    }
    score
}

fn valid_stored(m: &Memory) -> bool {
    guard::valid_id(&m.id, "mm")
        && !m.content.is_empty()
        && m.content.chars().count() <= MAX_CONTENT
}

pub(crate) fn valid_day(d: &str) -> bool {
    let b = d.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let num = |s: &str| s.parse::<u32>().ok();
    matches!((num(&d[0..4]), num(&d[5..7]), num(&d[8..10])), (Some(y), Some(m), Some(dd)) if (2000..=2200).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&dd))
}

fn validate_settings(mut s: Settings) -> R<Settings> {
    if s.home_cards.len() > HOME_CARDS.len()
        || !s
            .home_cards
            .iter()
            .all(|c| HOME_CARDS.contains(&c.as_str()))
    {
        return Err(inv("int.err.value"));
    }
    let mut seen = vec![];
    s.home_cards.retain(|c| {
        let new = !seen.contains(c);
        seen.push(c.clone());
        new
    });
    Ok(s)
}
