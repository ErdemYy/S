//! Phase 19 IPC shell for the Unified Experience (ADR-0029). It only gathers what the engines already hold, through
//! their existing readers and boundaries, and hands it to the pure rules in `s_intelligence::unified`. Nothing here
//! starts, scans, samples, contacts, approves or stores anything except the Activity Center read mark (one time
//! stamp in S's own `app_meta`).
//!
//! - Context: one shared work context (the single active project rule, workspace, Focus, AI tasks, approvals,
//!   personal counts, alerts, recent activity). Counts only for personal data — never memory content.
//! - Activity Center: derived from the Timeline (no second copy), pending approvals and cached alerts.
//! - Approval Center: a read-only index of what waits for the user. It never carries an engine token: decisions
//!   are made on the owning screen, where each engine re-validates its own single-use plan. No bulk approve.
//! - Privacy Center: the live state of each data category, linking to the control that changes it.
//! - Personal search (S Command) and the Island's personal summary: on request, bounded, gated by the user's
//!   Personal Intelligence settings.
//!
//! Risk labels (`commands::COMMAND_RISK`): every command is READ_ONLY except `unified_mark_activity_seen`
//! (LOW_RISK: S's own read mark).
use crate::desktop_cmd::only;
use crate::lifecycle::MAIN;
use crate::state::AppState;
use s_core::SError;
use s_intelligence::unified::{self as u, Approval, ApprovalSource, RawActivity};
use serde::Serialize;
use specta::Type;
use tauri::State;

const SEEN_KEY: &str = "unified.activity_seen";
const DAY: f64 = 86_400_000.0;

fn now() -> f64 {
    s_persistence::now_ms() as f64
}

fn sval<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn seen_until(st: &AppState) -> f64 {
    st.db
        .as_ref()
        .and_then(|d| d.meta_get(SEEN_KEY).ok().flatten())
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(0.0)
}

// ── context ───────────────────────────────────────────────────────────────

/// The single active project (focus → workspace → recent), shared by Home, S Command, the Island and the Assistant.
pub fn active_project(st: &AppState) -> Option<u::ActiveProject> {
    let projects = st.projects.list().unwrap_or_default();
    let known: Vec<u::Ref> = projects
        .iter()
        .filter(|p| !p.hidden && !p.archived)
        .map(|p| u::Ref {
            id: p.id.clone(),
            name: p.name.clone(),
        })
        .collect();
    let f = st.activity.focus.status();
    let live = matches!(sval(&f.state).as_str(), "running" | "paused" | "break");
    let focus = live.then_some(f.project_id).flatten();
    let ws = st.workspaces.current_project_id();
    let recent = projects
        .iter()
        .filter(|p| !p.hidden && !p.archived && p.last_interaction.is_some())
        .max_by(|a, b| a.last_interaction.total_cmp(&b.last_interaction))
        .map(|p| p.id.clone());
    u::active_project(focus.as_deref(), ws.as_deref(), recent.as_deref(), &known)
}

trait TotalCmp {
    fn total_cmp(&self, o: &Self) -> std::cmp::Ordering;
}
impl TotalCmp for Option<f64> {
    fn total_cmp(&self, o: &Self) -> std::cmp::Ordering {
        self.unwrap_or(0.0).total_cmp(&o.unwrap_or(0.0))
    }
}

fn tasks(st: &AppState) -> Vec<(u::TaskBrief, Option<String>, f64)> {
    st.orch
        .overview()
        .tasks
        .into_iter()
        .map(|t| {
            (
                u::TaskBrief {
                    id: t.id,
                    title: t.title,
                    state: t.state.as_str().into(),
                    project_id: t.project_id,
                },
                t.review.as_ref().map(sval),
                t.updated_at,
            )
        })
        .collect()
}

fn build_context(st: &AppState) -> u::Context {
    let ws = st
        .workspaces
        .list()
        .unwrap_or_default()
        .into_iter()
        .find(|w| w.current && !w.archived)
        .map(|w| u::Ref {
            id: w.id,
            name: w.name,
        });
    let f = st.activity.focus.status();
    let focus =
        Some(sval(&f.state)).filter(|s| matches!(s.as_str(), "running" | "paused" | "break"));
    let (ai_running, ai_awaiting, ai_review, ai_tasks) = u::ai_counts(&tasks(st));
    let approvals = approvals(st);
    let personal = match st.intel() {
        Some(i) => i.personal_ctx(),
        None => u::PersonalCtx {
            enabled: false,
            memories: 0,
            goals_open: 0,
            assistant_memory: false,
            island: false,
            atlas: false,
        },
    };
    let seen = seen_until(st);
    let recent_raw = raw_activity(st, now() - 3.0 * DAY, &approvals.items);
    let unread = u::feed(recent_raw.clone(), seen, None, u::FEED_MAX)
        .iter()
        .filter(|a| a.unread)
        .count() as u32;
    u::Context {
        generated_at: now(),
        active_project: active_project(st),
        workspace: ws,
        focus,
        ai_running,
        ai_awaiting,
        ai_review,
        ai_tasks,
        approvals: approvals.items.len() as u32,
        personal,
        knowledge_sources: st.knowledge.sources().ok().map(|v| v.len() as u32),
        control_profile: None,
        alerts: st
            .system
            .active_alerts()
            .unwrap_or_default()
            .into_iter()
            .map(|(_, r)| r)
            .take(5)
            .collect(),
        recent: u::feed(recent_raw, seen, None, 5),
        unread,
        remote_locked: st.remote.is_locked(),
    }
}

/// One S Backup result → a feed line: outcome and time only (never a path, a name or content).
fn backup_line(h: &s_backup::model::BackupHistoryRow) -> Option<RawActivity> {
    use s_backup::model::{BackupOpKind as K, BackupOpState as S};
    let (event, view) = match (h.kind, h.state) {
        (K::Create, S::Completed) => ("created", "library"),
        (K::Create | K::Schedule, S::Failed | S::Interrupted) => ("failed", "history"),
        (K::Schedule, S::Missed) => ("missed", "schedule"),
        (K::Restore, S::Completed) => ("restored", "history"),
        (K::Restore, S::RecoveryRequired) => ("recovery", "restore"),
        (K::Restore, S::Failed | S::Interrupted) => ("restoreFailed", "history"),
        _ => return None,
    };
    Some(RawActivity {
        category: "system".into(),
        event: format!("uni.ev.backup.{event}"),
        subject: String::new(),
        at: h.at,
        state: None,
        href: format!("#/backup/{view}"),
        project_id: None,
        id: format!("backup-{event}-{}", h.at as i64),
    })
}

/// One ended Developer Hub run → a feed line: profile name and outcome (never output, an argument or a path).
fn run_line(r: &s_developer::runs::RunInfo) -> Option<RawActivity> {
    use s_developer::runs::{RunKind as K, RunState as S};
    let event = match (r.kind, r.state) {
        (K::Service, _) => "serviceEnded",
        (K::Test, S::Passed) => "testPassed",
        (K::Test, S::Failed | S::TimedOut) => "testFailed",
        (K::Build, S::Passed | S::Finished) => "buildDone",
        (K::Build, S::Failed | S::TimedOut) => "buildFailed",
        _ => "runEnded",
    };
    Some(RawActivity {
        category: "system".into(),
        event: format!("uni.ev.dev.{event}"),
        subject: r.name.clone(),
        at: r.ended_at?,
        state: None,
        href: "#/developer/tests".into(),
        project_id: Some(r.project_id.clone()),
        id: r.id.clone(),
    })
}

// ── activity ──────────────────────────────────────────────────────────────

/// Timeline events (S's own records) + pending approvals + cached alerts → raw feed lines. App observation stays
/// on the Timeline; nothing is copied or stored.
fn raw_activity(st: &AppState, from: f64, pending: &[Approval]) -> Vec<RawActivity> {
    let mut out = Vec::new();
    if let Ok(r) = st.activity.timeline(&s_activity::model::TimelineQuery {
        from,
        to: now() + 60_000.0,
        kinds: vec![],
        project_id: None,
        workspace_id: None,
        text: None,
        limit: 2000,
    }) {
        for e in r.events {
            let lane = sval(&e.kind);
            let Some((mut cat, mut href)) = u::lane(&lane, e.project_id.as_deref()) else {
                continue;
            };
            match e.event.as_str() {
                "controlAction" => {
                    cat = "control";
                    href = "#/control".into();
                }
                // S Backup's own history below has the same backup and its failures too
                "backupCreated" => continue,
                "voiceSession" => {
                    cat = "voice";
                    href = "#/assistant".into();
                }
                "aiTask" => href = "#/ai/tasks".into(),
                _ => {}
            }
            out.push(RawActivity {
                category: cat.into(),
                event: format!("tlv.ev.{}", e.event),
                subject: e.subject,
                at: e.end.unwrap_or(e.start),
                state: e.state,
                href,
                project_id: e.project_id,
                id: e.id,
            });
        }
    }
    if let Some(b) = &st.backup {
        out.extend(
            b.history()
                .iter()
                .filter(|h| h.at >= from)
                .filter_map(backup_line),
        );
    }
    if st.modules.usable("developer") {
        let l = st.developer.runs(None);
        out.extend(
            l.results
                .iter()
                .filter_map(run_line)
                .filter(|r| r.at >= from),
        );
    }
    if st.modules.usable("vision") {
        // kind, time and where it ran; never a picture, text, question or answer
        out.extend(
            st.vision
                .events()
                .into_iter()
                .filter(|e| e.at >= from)
                .map(|e| RawActivity {
                    category: "ai".into(),
                    event: format!("uni.ev.vision.{}", e.kind),
                    subject: e.by,
                    at: e.at,
                    state: None,
                    href: "#/vision".into(),
                    project_id: None,
                    id: format!("vision-{}", e.at as i64),
                }),
        );
    }
    if st.modules.usable("research") {
        // kind and time only; never the question, a source or an address
        out.extend(
            st.research
                .events()
                .into_iter()
                .filter(|e| e.0 >= from)
                .map(|(at, kind)| RawActivity {
                    category: "ai".into(),
                    event: format!("uni.ev.research.{kind}"),
                    subject: String::new(),
                    at,
                    state: None,
                    href: "#/research".into(),
                    project_id: None,
                    id: format!("research-{kind}-{}", at as i64),
                }),
        );
    }
    if st.modules.usable("sessions") {
        // kind and time only; never a session's name, an address or a note
        out.extend(
            st.session
                .events()
                .into_iter()
                .filter(|e| e.0 >= from)
                .map(|(at, kind)| RawActivity {
                    category: "system".into(),
                    event: format!("uni.ev.session.{kind}"),
                    subject: String::new(),
                    at,
                    state: None,
                    href: "#/sessions/history".into(),
                    project_id: None,
                    id: format!("session-{kind}-{}", at as i64),
                }),
        );
    }
    if st.modules.usable("notes") {
        // kind and time only; never a title or a word of a note
        out.extend(
            st.notes
                .events()
                .into_iter()
                .filter(|e| e.0 >= from)
                .map(|(at, kind)| RawActivity {
                    category: "system".into(),
                    event: format!("uni.ev.notes.{kind}"),
                    subject: String::new(),
                    at,
                    state: None,
                    href: "#/notes".into(),
                    project_id: None,
                    id: format!("notes-{kind}-{}", at as i64),
                }),
        );
    }
    for a in pending {
        out.push(RawActivity {
            category: "approval".into(),
            event: a.purpose.clone(),
            subject: a.target.clone().unwrap_or_default(),
            at: a.created_at.unwrap_or_else(now),
            state: Some("pending".into()),
            href: a.href.clone(),
            project_id: None,
            id: a.key.clone(),
        });
    }
    if let Some(alerts) = st.system.active_alerts() {
        for (id, rule) in alerts.into_iter().take(5) {
            out.push(RawActivity {
                category: "system".into(),
                event: "uni.ev.alert".into(),
                // the closed rule id (cpu / ram / disk …), never a value or a path
                subject: rule,
                at: now(),
                state: Some("active".into()),
                href: "#/system".into(),
                project_id: None,
                id,
            });
        }
    }
    if let Some(i) = st.intel() {
        let s = i.settings();
        if s.enabled && s.recommendations {
            for r in i.recommendations().into_iter().take(5) {
                out.push(RawActivity {
                    category: "personal".into(),
                    event: "uni.ev.suggestion".into(),
                    subject: String::new(),
                    at: now() - 1.0,
                    state: None,
                    href: "#/intelligence/suggestions".into(),
                    project_id: None,
                    id: r.key,
                });
            }
        }
    }
    out
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "UniActivityPage")]
pub struct ActivityPage {
    pub items: Vec<u::ActivityItem>,
    pub seen_until: f64,
    pub unread: u32,
    /// sources that are not recorded at all (privacy): the UI says so instead of showing nothing
    pub not_recorded: Vec<String>,
}

// ── approvals ─────────────────────────────────────────────────────────────

fn approvals(st: &AppState) -> u::Approvals {
    let mut items: Vec<Approval> = Vec::new();
    let asst = st.assistant.pending_plans();
    for p in &asst {
        items.push(Approval {
            key: format!("asst:{}", p.id),
            source: "assistant".into(),
            purpose: format!("asl.plan.{}", p.tool),
            target: Some(p.title.clone()).filter(|t| !t.is_empty()),
            scope: "uni.scope.assistant".into(),
            risk: u::risk_level(&sval(&p.risk)).into(),
            created_at: Some(p.created_at),
            expires_at: Some(p.expires_at),
            effect: "uni.eff.assistant".into(),
            href: format!("#/assistant/c/{}", p.conversation_id),
        });
    }
    let mut ai_wait = 0;
    let mut ai_review = 0;
    for t in st.orch.overview().tasks {
        let state = t.state.as_str();
        if state == "awaitingApproval" {
            ai_wait += 1;
            items.push(Approval {
                key: format!("ait:{}", t.id),
                source: "aiTask".into(),
                purpose: "uni.p.aiTask".into(),
                target: Some(t.title.clone()),
                scope: "uni.scope.aiTask".into(),
                risk: "high".into(),
                created_at: Some(t.created_at),
                expires_at: None,
                effect: "uni.eff.aiTask".into(),
                href: format!("#/ai/tasks/{}", t.id),
            });
        } else if state == "completed" && t.review.as_ref().map(sval).as_deref() == Some("pending")
        {
            ai_review += 1;
            items.push(Approval {
                key: format!("air:{}", t.id),
                source: "aiTask".into(),
                purpose: "uni.p.aiReview".into(),
                target: Some(t.title.clone()),
                scope: "uni.scope.aiReview".into(),
                risk: "medium".into(),
                created_at: Some(t.updated_at),
                expires_at: None,
                effect: "uni.eff.aiReview".into(),
                href: format!("#/ai/review/{}", t.id),
            });
        }
    }
    let auto = st.automation.overview();
    for p in &auto.pending {
        items.push(Approval {
            key: format!("au:{}:{}", p.run_id, p.node_id),
            source: "automation".into(),
            purpose: "uni.p.automation".into(),
            target: Some(match &p.target {
                Some(t) => format!("{} · {t}", p.workflow_name),
                None => p.workflow_name.clone(),
            }),
            scope: "uni.scope.automation".into(),
            risk: u::risk_level(&sval(&p.risk)).into(),
            created_at: None,
            expires_at: Some(p.expires_at),
            effect: p.effect.clone(),
            href: format!("#/automations/editor/{}", p.workflow_id),
        });
    }
    let power = st.control.engine.power().pending;
    if let Some(pp) = &power {
        items.push(Approval {
            key: "ctl:power".into(),
            source: "control".into(),
            purpose: "uni.p.powerPending".into(),
            target: Some(sval(&pp.kind)).filter(|s| !s.is_empty()),
            scope: "uni.scope.control".into(),
            risk: "high".into(),
            created_at: None,
            expires_at: Some(pp.at),
            effect: "uni.eff.power".into(),
            href: "#/control/power".into(),
        });
    }
    let src = |s: &str, mode: &str, n: u32| ApprovalSource {
        source: s.into(),
        mode: mode.into(),
        pending: n,
    };
    u::Approvals {
        items: u::order_approvals(items),
        sources: vec![
            src("assistant", "queued", asst.len() as u32),
            src("aiTask", "queued", ai_wait + ai_review),
            src("automation", "queued", auto.pending.len() as u32),
            src("control", "inline", power.is_some() as u32),
            src("workspace", "inline", 0),
            src("modelDownload", "inline", 0),
            src("externalShare", "inline", 0),
            // Phase 17 is not verified: remote approvals stay off (fail-closed)
            src("remote", "disabled", 0),
        ],
    }
}

// ── privacy ───────────────────────────────────────────────────────────────

fn privacy(st: &AppState) -> Vec<u::PrivacyState> {
    let p = |id: &str, state: &str, count: Option<u32>, days: Option<u32>, href: &str| {
        u::PrivacyState {
            id: id.into(),
            state: state.into(),
            count,
            retention_days: days,
            href: href.into(),
        }
    };
    let mut out = Vec::new();
    match st.intel() {
        Some(i) => {
            let s = i.settings();
            let ov = i.overview();
            out.push(p(
                "memory",
                u::privacy_state(Some(s.enabled)),
                Some(ov.memories),
                None,
                "#/intelligence/privacy",
            ));
        }
        None => out.push(p(
            "memory",
            "unavailable",
            None,
            None,
            "#/intelligence/privacy",
        )),
    }
    match st.knowledge.sources() {
        Ok(v) => out.push(p(
            "knowledge",
            u::privacy_state(Some(!v.is_empty())),
            Some(v.len() as u32),
            None,
            "#/knowledge/sources",
        )),
        Err(_) => out.push(p(
            "knowledge",
            "unavailable",
            None,
            None,
            "#/knowledge/sources",
        )),
    }
    match st.activity.settings() {
        Ok(a) => {
            out.push(p(
                "appObservation",
                u::privacy_state(Some(a.app_tracking)),
                Some(a.counts.app_intervals),
                Some(a.retention_days),
                "#/settings/privacy",
            ));
            out.push(p(
                "timeline",
                "on",
                Some(a.counts.events),
                Some(a.retention_days),
                "#/settings/privacy",
            ));
        }
        Err(_) => {
            out.push(p(
                "appObservation",
                "unavailable",
                None,
                None,
                "#/settings/privacy",
            ));
            out.push(p(
                "timeline",
                "unavailable",
                None,
                None,
                "#/settings/privacy",
            ));
        }
    }
    let a = st.assistant.settings();
    let external = a
        .providers
        .iter()
        .filter(|x| x.external && x.key_stored)
        .count();
    out.push(p(
        "aiSharing",
        if external > 0 { "partial" } else { "off" },
        Some(external as u32),
        None,
        "#/assistant",
    ));
    let o = st.orch.settings().privacy;
    out.push(p(
        "aiResults",
        if o.keep_content { "on" } else { "partial" },
        Some(st.orch.overview().tasks.len() as u32),
        Some(o.retention_days as u32),
        "#/ai/tasks",
    ));
    let v = st.voice.svc.settings();
    out.push(p(
        "microphone",
        u::privacy_state(Some(v.enabled)),
        None,
        None,
        "#/settings/voice",
    ));
    out.push(p(
        "voiceExternal",
        u::privacy_state(Some(v.enabled && v.cloud_stt)),
        None,
        None,
        "#/settings/voice",
    ));
    out.push(p(
        "voiceTranscripts",
        if v.enabled && a.save_history {
            "partial"
        } else {
            "off"
        },
        None,
        a.save_history.then_some(a.retention_days),
        "#/settings/voice",
    ));
    out.push(p(
        "remote",
        if st.remote.is_locked() {
            "locked"
        } else {
            "off"
        },
        Some(st.remote.devices().len() as u32),
        None,
        "#/settings/remote",
    ));
    let d = st.desktop.settings();
    out.push(p(
        "notifications",
        u::privacy_state(Some(d.island.enabled)),
        None,
        None,
        "#/settings/island",
    ));
    out.push(p("audit", "on", None, None, "#/settings/privacy"));
    out
}

// ── island personal summary ───────────────────────────────────────────────

/// What the Island may show of Personal Intelligence (only when the user turned the Island layer on): counts and
/// the project to resume — never memory content, goal titles or the briefing text.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "UniIslandPersonal")]
pub struct IslandPersonal {
    pub enabled: bool,
    pub priorities_open: u32,
    pub resume_project: Option<String>,
    pub resume_status: Option<String>,
    pub goals_open: u32,
    /// average of the measurable goals (None = nothing measurable)
    pub goals_percent: Option<u32>,
    /// None = the user did not enable recommendations
    pub suggestions: Option<u32>,
    pub ai_awaiting: u32,
}

pub fn island_personal(st: &AppState) -> IslandPersonal {
    let off = IslandPersonal {
        enabled: false,
        priorities_open: 0,
        resume_project: None,
        resume_status: None,
        goals_open: 0,
        goals_percent: None,
        suggestions: None,
        ai_awaiting: 0,
    };
    let Some(i) = st.intel() else { return off };
    let s = i.settings();
    if !s.enabled || !s.island {
        return off;
    }
    let b = i.briefing();
    let measured: Vec<u32> = b
        .goals
        .iter()
        .filter(|g| !g.goal.done)
        .filter_map(|g| g.percent)
        .collect();
    let resume = b.projects.first();
    IslandPersonal {
        enabled: true,
        priorities_open: b.priorities.iter().filter(|p| p.state == "planned").count() as u32,
        resume_project: resume.map(|c| c.project_name.clone()),
        resume_status: resume.map(|c| c.status.clone()),
        goals_open: b.goals.iter().filter(|g| !g.goal.done).count() as u32,
        goals_percent: (!measured.is_empty())
            .then(|| measured.iter().sum::<u32>() / measured.len() as u32),
        suggestions: s.recommendations.then_some(b.next.len() as u32),
        ai_awaiting: b.ai_awaiting.len() as u32,
    }
}

// ── commands ──────────────────────────────────────────────────────────────

async fn blocking<T: Send + 'static>(
    app: tauri::AppHandle,
    f: impl FnOnce(&AppState) -> Result<T, SError> + Send + 'static,
) -> Result<T, SError> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;
        let st = app.state::<AppState>();
        f(&st)
    })
    .await
    .map_err(|_| SError::internal("errors.internal"))?
}

// ── input validation (frontend input is untrusted; pure, so it is unit-tested) ──

fn check_activity(category: Option<&str>, days: u32, limit: u32) -> Result<(), SError> {
    if let Some(c) = category
        && !u::CATEGORIES.contains(&c)
    {
        return Err(SError::invalid("errors.input.invalid", "category"));
    }
    if !(1..=30).contains(&days) {
        return Err(SError::invalid("errors.input.out_of_range", "days"));
    }
    if !(1..=200).contains(&limit) {
        return Err(SError::invalid("errors.input.out_of_range", "limit"));
    }
    Ok(())
}

fn check_seen(until: f64, now: f64) -> Result<(), SError> {
    if !until.is_finite() || until <= 0.0 || until > now + 60_000.0 {
        return Err(SError::invalid("errors.input.out_of_range", "until"));
    }
    Ok(())
}

fn check_search(query: &str, limit: u32) -> Result<String, SError> {
    let q = query.trim();
    let n = q.chars().count();
    if !(2..=200).contains(&n) {
        return Err(SError::invalid("errors.input.out_of_range", "query"));
    }
    if q.chars().any(char::is_control) {
        return Err(SError::invalid("errors.input.not_allowed", "query"));
    }
    if !(1..=10).contains(&limit) {
        return Err(SError::invalid("errors.input.out_of_range", "limit"));
    }
    Ok(q.to_owned())
}

#[tauri::command]
#[specta::specta]
pub async fn unified_get_context(
    window: tauri::Window,
    app: tauri::AppHandle,
) -> Result<u::Context, SError> {
    only(&window, &[MAIN])?;
    blocking(app, |st| Ok(build_context(st))).await
}

#[tauri::command]
#[specta::specta]
pub async fn unified_list_activity(
    window: tauri::Window,
    app: tauri::AppHandle,
    category: Option<String>,
    days: u32,
    limit: u32,
) -> Result<ActivityPage, SError> {
    only(&window, &[MAIN])?;
    check_activity(category.as_deref(), days, limit)?;
    blocking(app, move |st| {
        let pending = approvals(st).items;
        let raw = raw_activity(st, now() - days as f64 * DAY, &pending);
        let seen = seen_until(st);
        let unread = u::feed(raw.clone(), seen, None, u::FEED_MAX)
            .iter()
            .filter(|a| a.unread)
            .count() as u32;
        Ok(ActivityPage {
            items: u::feed(raw, seen, category.as_deref(), limit as usize),
            seen_until: seen,
            unread,
            not_recorded: vec![
                "voiceAudio".into(),
                "assistantText".into(),
                "appTitles".into(),
            ],
        })
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn unified_mark_activity_seen(
    window: tauri::Window,
    app: tauri::AppHandle,
    until: f64,
) -> Result<f64, SError> {
    only(&window, &[MAIN])?;
    check_seen(until, now())?;
    blocking(app, move |st| {
        let db = st
            .db
            .as_ref()
            .ok_or_else(|| SError::unavailable("errors.persistence.unavailable"))?;
        // the mark only moves forward
        let v = until.max(seen_until(st));
        db.meta_set(SEEN_KEY, &format!("{v}"))
            .map_err(|_| SError::internal("errors.internal"))?;
        Ok(v)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn unified_list_approvals(
    window: tauri::Window,
    app: tauri::AppHandle,
) -> Result<u::Approvals, SError> {
    only(&window, &[MAIN])?;
    blocking(app, |st| Ok(approvals(st))).await
}

#[tauri::command]
#[specta::specta]
pub async fn unified_get_privacy(
    window: tauri::Window,
    app: tauri::AppHandle,
) -> Result<Vec<u::PrivacyState>, SError> {
    only(&window, &[MAIN])?;
    blocking(app, |st| Ok(privacy(st))).await
}

#[tauri::command]
#[specta::specta]
pub async fn unified_search_personal(
    window: tauri::Window,
    state: State<'_, AppState>,
    query: String,
    limit: u32,
) -> Result<Vec<u::SearchHit>, SError> {
    only(&window, &[MAIN])?;
    let q = check_search(&query, limit)?;
    let Some(i) = state.intel().cloned() else {
        return Ok(vec![]);
    };
    tauri::async_runtime::spawn_blocking(move || i.search_personal(&q, limit as usize))
        .await
        .map_err(|_| SError::internal("errors.internal"))
}

/// The Island window's personal summary (Island capability; counts only).
#[tauri::command]
#[specta::specta]
pub async fn unified_island_personal(
    window: tauri::Window,
    app: tauri::AppHandle,
) -> Result<IslandPersonal, SError> {
    only(&window, &[crate::desktop_cmd::ISLAND])?;
    blocking(app, |st| Ok(island_personal(st))).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untrusted_inputs_are_refused() {
        // activity: closed category set, bounded range / page
        assert!(check_activity(None, 7, 200).is_ok());
        assert!(check_activity(Some("ai"), 1, 1).is_ok());
        for (c, d, l) in [
            (Some("app"), 7, 50),
            (Some("../x"), 7, 50),
            (Some(""), 7, 50),
            (None, 0, 50),
            (None, 31, 50),
            (None, 7, 0),
            (None, 7, 201),
        ] {
            assert!(check_activity(c, d, l).is_err(), "{c:?} {d} {l}");
        }
        // seen mark: finite, positive, not in the future
        let n = 1_800_000_000_000.0;
        assert!(check_seen(n, n).is_ok());
        for v in [f64::NAN, f64::INFINITY, -1.0, 0.0, n + 3_600_000.0] {
            assert!(check_seen(v, n).is_err(), "{v}");
        }
        // personal search: 2..200 chars, no control characters, 1..10 hits
        assert_eq!(check_search("  karar  ", 5).unwrap(), "karar");
        let nul = format!("ab{}c", char::from(0u8));
        let nl = format!("ab{}cd", char::from(10u8));
        for (q, l) in [
            ("a", 5),
            ("   ", 5),
            (nul.as_str(), 5),
            (nl.as_str(), 5),
            ("ok", 0),
            ("ok", 11),
        ] {
            assert!(check_search(q, l).is_err(), "{q:?} {l}");
        }
        assert!(check_search(&"x".repeat(201), 5).is_err());
    }

    #[test]
    fn known_routes_used_here_are_valid_deep_links() {
        for h in [
            "#/assistant/c/cv0123456789abcdef",
            "#/ai/tasks/t_0123",
            "#/ai/review/t_0123",
            "#/automations/editor/wf_1",
            "#/control/power",
            "#/intelligence/privacy",
            "#/knowledge/sources",
            "#/settings/privacy",
            "#/settings/voice",
            "#/settings/remote",
            "#/settings/island",
            "#/intelligence/suggestions",
        ] {
            assert!(u::valid_href(h), "{h}");
        }
    }
}
