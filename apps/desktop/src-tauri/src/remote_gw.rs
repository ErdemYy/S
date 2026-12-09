//! Phase 17 (ADR-0027): the shell side of the Remote Command Center — `s_remote::gateway::Gateway` over S's own
//! engines. Every remote call arrives here already authenticated, rate limited and scope-checked by `s-remote`;
//! this file only maps typed operations onto the engines the desktop UI uses, with these rules:
//! - no Tauri command is invoked (window-bound caller checks stay intact); engines are called directly;
//! - native confirmation tokens never leave this process (they ride in `Planned::native`);
//! - answers are reduced to what a phone needs: no full paths, worktree folders, remotes, argv or raw events;
//! - in test mode (`S_TEST_DATA_DIR`) every side effect on the computer (media, volume, app launch) is simulated
//!   on the synthetic control adapter; reads stay real.
use crate::state::AppState;
use s_assistant::model::{ContextInput, Lang, SendInput, SendOutcome};
use s_assistant::tools::ToolId;
use s_island::notify::NoticeKind;
use s_persistence::Db;
use s_remote::Remote;
use s_remote::gateway::{
    ActionKind, Caller, DesktopNotice, FocusAct, Gateway, GwError, MediaAct, Op, PlanOp, Planned,
    RunOut,
};
use s_remote::model::Scope;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use tauri::{AppHandle, Emitter, Manager};

/// Event for the desktop Remote settings screen (status / pairing / devices changed). No payload.
pub const EV_CHANGED: &str = "remote://changed";

pub struct ShellGateway {
    app: AppHandle,
    /// opened before `AppState` exists (settings are read when `Remote` is built)
    db: Option<Arc<Db>>,
    remote: OnceLock<Weak<Remote>>,
    /// assistant conversations started from a phone → owning device id (a phone reads only its own)
    convs: Mutex<HashMap<String, String>>,
    live: Mutex<Option<u32>>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

fn refused(key: &str) -> GwError {
    GwError::Refused(key.to_owned())
}

/// Plain value of a metric plus its status (the phone shows "not sampled" / "unavailable", never a made-up 0).
fn m(x: &s_core::Metric) -> Value {
    json!({ "v": x.value, "s": x.status })
}

fn om(x: &Option<s_core::Metric>) -> Value {
    x.as_ref().map(m).unwrap_or(Value::Null)
}

pub fn build(app: &AppHandle, db: Option<Arc<Db>>) -> Arc<Remote> {
    let gw = Arc::new(ShellGateway {
        app: app.clone(),
        db,
        remote: OnceLock::new(),
        convs: Mutex::new(HashMap::new()),
        live: Mutex::new(None),
    });
    let r = Remote::new(gw.clone());
    let _ = gw.remote.set(Arc::downgrade(&r));
    r
}

/// Test-only state: a `Remote` whose gateway reaches nothing (it is never started).
#[cfg(test)]
pub fn inert() -> Arc<Remote> {
    struct Inert;
    impl Gateway for Inert {
        fn run(&self, _: Op, _: &Caller) -> Result<RunOut, GwError> {
            Err(GwError::Unavailable("test".into()))
        }
        fn plan(&self, _: PlanOp, _: &Caller) -> Result<Planned, GwError> {
            Err(GwError::Unavailable("test".into()))
        }
        fn execute(&self, _: &Planned, _: &Caller) -> Result<Value, GwError> {
            Err(GwError::Unavailable("test".into()))
        }
        fn discard(&self, _: &Planned) {}
        fn asset(&self, _: &str) -> Option<Vec<u8>> {
            None
        }
        fn live(&self, _: bool) {}
        fn load(&self, _: &str) -> Option<String> {
            None
        }
        fn save(&self, _: &str, _: &str) {}
        fn notify(&self, _: DesktopNotice) {}
    }
    Remote::new(Arc::new(Inert))
}

/// Tools a phone's Assistant conversation may use, derived from the device's scopes. Never: power, radios,
/// clipboard, screenshots, file search/open, document excerpts, storage scans, window arrangement, navigation.
pub fn assistant_tools(who: &Caller) -> HashSet<ToolId> {
    use ToolId as T;
    let mut t = HashSet::new();
    let mut add = |s: Scope, ids: &[ToolId]| {
        if who.has(s) {
            t.extend(ids.iter().copied());
        }
    };
    add(
        Scope::SystemRead,
        &[
            T::GetSystemSummary,
            T::GetResourceUsage,
            T::GetStorageSummary,
            T::GetVerifiedRuntime,
        ],
    );
    add(
        Scope::ProjectRead,
        &[
            T::ListRegisteredProjects,
            T::GetProjectSummary,
            T::GetProjectGitStatus,
        ],
    );
    add(Scope::AiRead, &[T::GetAiSessions, T::GetAiTasks]);
    add(Scope::AiPlan, &[T::DraftAiTask]);
    add(Scope::AiExecute, &[T::CancelAiTask]);
    add(Scope::FocusRead, &[T::GetFocusState, T::GetActivitySummary]);
    add(
        Scope::FocusControl,
        &[T::StartFocus, T::PauseFocus, T::ResumeFocus, T::StopFocus],
    );
    add(
        Scope::Workspace,
        &[
            T::GetWorkspaceSummary,
            T::PrepareWorkspacePlan,
            T::ApplyApprovedWorkspacePlan,
        ],
    );
    add(
        Scope::Automation,
        &[
            T::GetAutomationSummary,
            T::PrepareAutomationRun,
            T::ExecuteApprovedAutomation,
        ],
    );
    add(Scope::Media, &[T::ControlMedia, T::SetSystemVolume]);
    add(Scope::AppLaunch, &[T::LaunchApplication]);
    add(Scope::WindowsControl, &[T::GetWindowsStatus]);
    t
}

/// Phase 17: forward a desktop notice (already produced for the Island) to paired phones as an in-app notification.
pub fn forward(app: &AppHandle, kind: NoticeKind, detail: &str) {
    let Some(st) = app.try_state::<AppState>() else {
        return;
    };
    let (k, scope, key) = match kind {
        NoticeKind::AiDone => ("aiDone", Scope::AiRead, "rmt.n.aiDone"),
        NoticeKind::AiFailed => ("aiFailed", Scope::AiRead, "rmt.n.aiFailed"),
        NoticeKind::AiWaiting => ("aiWaiting", Scope::AiRead, "rmt.n.aiWaiting"),
        NoticeKind::Approval => ("approval", Scope::NotificationsRead, "rmt.n.approval"),
        NoticeKind::AutomationDone => (
            "automationDone",
            Scope::NotificationsRead,
            "rmt.n.automationDone",
        ),
        NoticeKind::AutomationFailed => (
            "automationFailed",
            Scope::NotificationsRead,
            "rmt.n.automationFailed",
        ),
        NoticeKind::FocusDone => ("focusDone", Scope::FocusRead, "rmt.n.focusDone"),
        NoticeKind::SystemAlert => ("systemAlert", Scope::SystemRead, "rmt.n.systemAlert"),
        _ => return,
    };
    st.remote.notify(k, scope, key, detail);
    let topic = match scope {
        Scope::AiRead => "ai",
        Scope::FocusRead => "focus",
        _ => "home",
    };
    st.remote.publish_changed(topic, scope);
}

impl ShellGateway {
    fn st(&self) -> Result<tauri::State<'_, AppState>, GwError> {
        self.app
            .try_state::<AppState>()
            .ok_or_else(|| GwError::Unavailable("rmt.err.starting".into()))
    }

    fn system(&self, st: &AppState) -> Value {
        let v = st.system.cached_vitals();
        let f = st.system.cached_frames();
        let volumes: Vec<Value> = f
            .disk
            .as_ref()
            .map(|d| {
                d.volumes
                    .iter()
                    .filter(|x| x.kind == "fixed")
                    .map(|x| {
                        json!({
                            "root": x.root, "label": x.label,
                            "usedPct": m(&x.used_pct), "free": m(&x.free), "total": m(&x.total),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let b = st.desktop.desk.battery();
        json!({
            "cpu": om(&v.cpu),
            "memUsedPct": om(&v.mem_used_pct),
            "memAvailable": om(&v.mem_available),
            "volumes": volumes,
            "alerts": v.alerts.map(|a| a.into_iter().map(|(_, rule)| rule).collect::<Vec<_>>()),
            "battery": if b.present {
                json!({ "percent": b.percent, "ac": b.ac, "charging": b.charging, "saver": b.saver })
            } else {
                Value::Null
            },
            "sampledAt": f.disk_at,
        })
    }

    fn focus(&self, st: &AppState) -> Value {
        let f = st.activity.focus.status();
        json!({
            "state": f.state, "mode": f.mode, "plannedMs": f.planned_ms, "breakPlannedMs": f.break_planned_ms,
            "activeMs": f.active_ms, "breakMs": f.break_ms, "startedAt": f.started_at, "ticking": f.ticking,
            "pauses": f.pauses,
        })
    }

    fn task_brief(t: &s_orchestrator::Task, project: Option<String>) -> Value {
        json!({
            "id": t.id, "title": t.title, "provider": t.provider, "state": t.state, "approval": t.approval,
            "taskType": t.task_type, "project": project, "createdAt": t.created_at, "startedAt": t.started_at,
            "endedAt": t.ended_at, "waiting": t.waiting, "error": t.error, "cancelRequested": t.cancel_requested,
        })
    }

    fn project_name(st: &AppState, id: &Option<String>) -> Option<String> {
        let id = id.as_deref()?;
        st.projects.get(id).ok().map(|d| d.summary.name)
    }

    fn ai_tasks(&self, st: &AppState) -> Value {
        let ov = st.orch.overview();
        let mut tasks = ov.tasks;
        tasks.sort_by(|a, b| b.updated_at.total_cmp(&a.updated_at));
        tasks.truncate(50);
        json!({
            "active": ov.active, "awaitingApproval": ov.awaiting_approval, "waitingUser": ov.waiting_user,
            "memoryOnly": ov.memory_only,
            "tasks": tasks.iter().map(|t| Self::task_brief(t, Self::project_name(st, &t.project_id))).collect::<Vec<_>>(),
        })
    }

    fn media(&self, st: &AppState) -> Value {
        let ms = st.desktop.desk.media();
        let cur = ms
            .selected
            .as_ref()
            .and_then(|s| ms.sessions.iter().find(|x| &x.token == s));
        let a = st.desktop.desk.audio();
        json!({
            "availability": ms.availability,
            // null = S has not read it (never a made-up level)
            "volume": a.volume, "muted": a.muted,
            "current": cur.map(|c| json!({ "app": c.app, "status": c.status, "title": c.title, "artist": c.artist })),
        })
    }

    fn knowledge(&self, st: &AppState, q: &str, sources: &[String]) -> Result<Value, GwError> {
        let mut hits = vec![];
        let mut took = 0.0;
        for s in sources {
            let Ok(id) = s.parse::<u32>() else { continue };
            let query = s_knowledge::model::SearchQuery {
                text: q.to_owned(),
                scope: s_knowledge::model::SearchScope::All,
                project_id: None,
                kind: None,
                tag: None,
                source_id: Some(id),
                from: None,
                to: None,
                offset: 0,
                limit: 10,
            };
            match st.knowledge.search(&query) {
                Ok(p) => {
                    took += p.took_ms;
                    hits.extend(p.hits);
                }
                Err(s_knowledge::EngineError::Invalid(k)) => return Err(GwError::Invalid(k)),
                Err(_) => return Err(GwError::Unavailable("rmt.err.knowledge".into())),
            }
        }
        hits.sort_by(|a, b| b.score.total_cmp(&a.score));
        hits.truncate(20);
        Ok(json!({
            "tookMs": took,
            "hits": hits.iter().map(|h| json!({
                "title": h.title, "kind": h.kind, "docKind": h.doc_kind, "mtime": h.mtime,
                "snippet": h.snippet.iter().map(|s| json!({ "t": s.text, "h": s.hit })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        }))
    }

    /// Strip the Assistant's approval tokens from a conversation; proposed plans become remote approvals.
    fn conversation(
        &self,
        st: &AppState,
        id: &str,
        who: &Caller,
    ) -> Result<(Value, Vec<Planned>), GwError> {
        if lock(&self.convs).get(id) != Some(&who.device_id) {
            return Err(GwError::NotFound);
        }
        let mut c = st
            .assistant
            .conversation(id)
            .map_err(|_| GwError::NotFound)?;
        let now = s_persistence::now_ms() as f64;
        let mut plans = vec![];
        for msg in &mut c.messages {
            if let Some(p) = &mut msg.meta.plan
                && let Some(tok) = p.token.take()
                && p.status == s_assistant::model::PlanStatus::Proposed
            {
                plans.push(Planned {
                    kind: ActionKind::AssistantPlan,
                    native: tok,
                    target: p.id.clone(),
                    summary: json!({
                        "title": p.title, "titleKey": p.title_key, "risk": p.risk, "steps": p.steps,
                        "warnings": p.warnings, "tainted": p.tainted,
                    }),
                    scope: Scope::Assistant,
                    ttl_s: ((p.expires_at - now) / 1000.0).max(0.0) as u64,
                });
            }
        }
        let v = serde_json::to_value(&c).unwrap_or(Value::Null);
        Ok((v, plans))
    }

    fn reduce_frame(f: &s_system::model::Frame) -> Value {
        let gpu = f.gpu.as_ref().map(|g| {
            g.gpus
                .iter()
                .map(|x| json!({ "name": x.name, "util": m(&x.util), "temp": m(&x.temp) }))
                .collect::<Vec<_>>()
        });
        let net = f.network.as_ref().map(|n| {
            let (mut rx, mut tx, mut ok) = (0.0, 0.0, false);
            for a in n.adapters.iter().filter(|a| a.connected) {
                if let (Some(r), Some(t)) = (a.rx.value, a.tx.value) {
                    rx += r;
                    tx += t;
                    ok = true;
                }
            }
            json!({ "rx": ok.then_some(rx), "tx": ok.then_some(tx) })
        });
        json!({
            "at": f.at,
            "disabled": f.disabled,
            "cpu": f.cpu.as_ref().map(|c| json!({ "total": m(&c.total), "temp": m(&c.temp) })),
            "memory": f.memory.as_ref().map(|x| json!({ "usedPct": m(&x.used_pct), "used": m(&x.used), "total": m(&x.total) })),
            "gpu": gpu,
            "disk": f.disk.as_ref().map(|d| d.volumes.iter().filter(|x| x.kind == "fixed").map(|x| json!({ "root": x.root, "usedPct": m(&x.used_pct) })).collect::<Vec<_>>()),
            "network": net,
        })
    }
}

impl Gateway for ShellGateway {
    fn run(&self, op: Op, who: &Caller) -> Result<RunOut, GwError> {
        let st = self.st()?;
        let st: &AppState = &st;
        let out = match op {
            Op::Home => {
                let mut v = serde_json::Map::new();
                if who.has(Scope::SystemRead) {
                    v.insert("system".into(), self.system(st));
                }
                if who.has(Scope::AiRead) {
                    let ov = st.orch.overview();
                    v.insert(
                        "ai".into(),
                        json!({ "active": ov.active, "awaitingApproval": ov.awaiting_approval, "waitingUser": ov.waiting_user }),
                    );
                }
                if who.has(Scope::FocusRead) {
                    v.insert("focus".into(), self.focus(st));
                }
                if who.has(Scope::Media) {
                    v.insert("media".into(), self.media(st));
                }
                Value::Object(v)
            }
            Op::System => self.system(st),
            Op::Projects => {
                let list = st
                    .projects
                    .list()
                    .map_err(|_| GwError::Unavailable("rmt.err.projects".into()))?;
                json!(
                    list.iter()
                        .filter(|p| !p.hidden && !p.archived)
                        .map(|p| json!({
                            "id": p.id, "name": p.name, "status": p.status, "techs": p.techs, "languages": p.languages,
                            "description": p.description, "hasGit": p.has_git, "git": p.git, "favorite": p.favorite,
                            "category": p.category, "lastInteraction": p.last_interaction,
                        }))
                        .collect::<Vec<_>>()
                )
            }
            Op::Project(id) => {
                let d = st.projects.get(&id).map_err(|_| GwError::NotFound)?;
                let p = d.summary;
                if p.hidden {
                    return Err(GwError::NotFound);
                }
                let git = if p.has_git {
                    st.projects.git(&id, false).ok().map(|g| {
                        json!({
                            "availability": g.availability, "branch": g.branch, "detached": g.detached,
                            "commitTime": g.commit_time, "commitSubject": g.commit_subject, "staged": g.staged,
                            "unstaged": g.unstaged, "untracked": g.untracked, "conflicted": g.conflicted,
                            "operation": g.operation, "ahead": g.ahead, "behind": g.behind, "at": g.at,
                        })
                    })
                } else {
                    None
                };
                json!({
                    "id": p.id, "name": p.name, "status": p.status, "techs": p.techs, "languages": p.languages,
                    "description": p.description, "favorite": p.favorite, "category": p.category,
                    "lastInteraction": p.last_interaction, "lastScan": p.last_scan, "git": git,
                })
            }
            Op::AiTasks => self.ai_tasks(st),
            Op::AiTask(id) => {
                let d = st.orch.detail(&id).map_err(|_| GwError::NotFound)?;
                let t = &d.task;
                let mut v = Self::task_brief(t, d.project.clone());
                v["objective"] = json!(t.objective);
                v["instructions"] = json!(t.instructions);
                v["scope"] = json!(t.scope);
                v["canStop"] = json!(d.can_stop);
                v["usage"] = json!(t.usage);
                v["result"] = match &d.result {
                    Some(r) => json!({
                        "summary": r.summary, "summaryTruncated": r.summary_truncated,
                        "providerSuccess": r.provider_success, "exitCode": r.exit_code,
                        "changedFiles": r.changed_files.len(), "permissionDenials": r.permission_denials.len(),
                        "verifiedTests": r.verified_tests.len(),
                    }),
                    None => Value::Null,
                };
                v
            }
            Op::AiDraft(d) => {
                let provider = match d.provider.as_str() {
                    "claude" => s_ai::model::ProviderId::Claude,
                    "codex" => s_ai::model::ProviderId::Codex,
                    _ => return Err(GwError::Invalid("provider")),
                };
                let task_type: s_orchestrator::TaskType = serde_json::from_value(json!(d.task_type))
                    .map_err(|_| GwError::Invalid("taskType"))?;
                st.projects
                    .get(&d.project_id)
                    .map_err(|_| GwError::Invalid("projectId"))?;
                let draft = s_orchestrator::Draft {
                    id: None,
                    title: d.title,
                    objective: String::new(),
                    instructions: d.prompt,
                    provider,
                    agent_id: None,
                    model: None,
                    project_id: Some(d.project_id),
                    dept: None,
                    task_type,
                    scope: s_orchestrator::Scope::ReadOnly,
                    deps: Vec::new(),
                    gate: s_orchestrator::Gate::Auto,
                    max_minutes: 0,
                };
                let t = st
                    .orch
                    .save_draft(draft, s_orchestrator::Origin::User)
                    .map_err(|_| refused("rmt.err.aiDraft"))?;
                st.audit.record("remote.action", "aiDraft", "ok");
                Self::task_brief(&t, None)
            }
            Op::AiCancel(id) => {
                let t = st
                    .orch
                    .cancel(&id)
                    .map_err(|_| refused("rmt.err.aiCancel"))?;
                Self::task_brief(&t, None)
            }
            Op::Focus => self.focus(st),
            Op::FocusAct(a) => {
                let f = &st.activity.focus;
                let r = match a {
                    FocusAct::Pause => f.pause(),
                    FocusAct::Resume => f.resume(),
                    FocusAct::Complete => f.complete(),
                };
                r.map_err(|_| refused("rmt.err.focus"))?;
                crate::activity_cmd::notify_focus(&self.app);
                self.focus(st)
            }
            Op::FocusStart(x) => {
                let input = s_activity::model::StartInput {
                    mode: s_activity::model::Mode::Custom,
                    work_min: Some(u32::from(x.minutes)),
                    break_min: None,
                    project_id: None,
                    workspace_id: None,
                    plan_id: None,
                    note: None,
                };
                st.activity
                    .start_focus(&input)
                    .map_err(|_| refused("rmt.err.focus"))?;
                crate::activity_cmd::notify_focus(&self.app);
                self.focus(st)
            }
            Op::Media(a) => {
                let name = match a {
                    MediaAct::PlayPause => "playPause",
                    MediaAct::Next => "next",
                    MediaAct::Previous => "previous",
                };
                if !st.control.simulate(format!("remote media {name} (simulated)")) {
                    let ms = st.desktop.desk.media();
                    let token = ms.selected.ok_or_else(|| refused("rmt.err.noMedia"))?;
                    let act = match a {
                        MediaAct::PlayPause => s_desk::MediaAction::TogglePlay,
                        MediaAct::Next => s_desk::MediaAction::Next,
                        MediaAct::Previous => s_desk::MediaAction::Previous,
                    };
                    st.desktop
                        .desk
                        .media_control(&token, act)
                        .map_err(|_| refused("rmt.err.media"))?;
                }
                json!({ "ok": true })
            }
            Op::Volume(v) => {
                // the engine decides risk; in test mode its shell host simulates the change
                let a = match (v.percent, v.muted) {
                    (Some(p), _) => s_control::Action::SetMasterVolume { percent: p },
                    (None, Some(m)) => s_control::Action::SetMasterMute { muted: m },
                    _ => return Err(GwError::Invalid("volume")),
                };
                let o = st
                    .control
                    .engine
                    .direct(a, s_control::Origin::User)
                    .map_err(|_| refused("rmt.err.volume"))?;
                json!({ "result": o.result, "verified": o.verified })
            }
            Op::Apps => json!(
                st.workspaces
                    .apps()
                    .into_iter()
                    .filter(|a| a.status == s_workspaces::model::AppStatus::Available && !a.console)
                    .map(|a| json!({ "id": a.app.key(), "label": a.label, "ai": a.ai }))
                    .collect::<Vec<_>>()
            ),
            Op::Workspaces => {
                let list = st
                    .workspaces
                    .list()
                    .map_err(|_| GwError::Unavailable("rmt.err.workspaces".into()))?;
                json!(
                    list.iter()
                        .filter(|w| !w.archived)
                        .map(|w| json!({
                            "id": w.id, "name": w.name, "description": w.description, "category": w.category,
                            "favorite": w.favorite, "lastActivated": w.last_activated,
                        }))
                        .collect::<Vec<_>>()
                )
            }
            Op::Automations => json!(
                st.automation
                    .list()
                    .into_iter()
                    .filter(|w| !w.damaged)
                    .map(|w| json!({
                        "id": w.id, "name": w.name, "enabled": w.enabled, "maxRisk": w.max_risk, "valid": w.valid,
                        "nodes": w.nodes, "lastRun": w.last_run, "nextFire": w.next_fire,
                    }))
                    .collect::<Vec<_>>()
            ),
            Op::AutomationDryRun(id) => {
                let wf = st.automation.get(&id).map_err(|_| GwError::NotFound)?;
                let r = st
                    .automation
                    .dry_run(&wf.graph, &wf.policy)
                    .map_err(|_| refused("rmt.err.automation"))?;
                json!({
                    "name": wf.name, "valid": r.valid, "issues": r.issues.len(), "steps": r.steps.len(),
                    "maxRisk": r.max_risk, "approvals": r.approvals, "nextFire": r.next_fire, "simulated": r.simulated,
                })
            }
            Op::AssistantSend(x) => {
                let input = SendInput {
                    conversation_id: x.conversation_id.clone(),
                    text: x.text,
                    context: ContextInput {
                        project_id: None,
                        documents: vec![],
                        kinds: vec![],
                    },
                    lang: if x.lang == "tr" { Lang::Tr } else { Lang::En },
                    ephemeral: false,
                };
                if let Some(c) = &x.conversation_id
                    && lock(&self.convs).get(c) != Some(&who.device_id)
                {
                    return Err(GwError::NotFound);
                }
                match st
                    .assistant
                    .send_scoped(input, assistant_tools(who))
                    .map_err(|e| match e {
                        s_assistant::AsstError::Busy => refused("rmt.err.busy"),
                        s_assistant::AsstError::NoKey | s_assistant::AsstError::NoModel => {
                            GwError::Unavailable("rmt.err.assistantSetup".into())
                        }
                        _ => refused("rmt.err.assistant"),
                    })? {
                    SendOutcome::Started {
                        conversation_id,
                        turn_id,
                    } => {
                        lock(&self.convs).insert(conversation_id.clone(), who.device_id.clone());
                        json!({ "state": "started", "conversationId": conversation_id, "turnId": turn_id })
                    }
                    SendOutcome::NeedsConsent { token, preview } => {
                        let target = s_remote::crypto::ident();
                        return Ok(RunOut {
                            data: json!({ "state": "needsConsent", "consent": target }),
                            plans: vec![Planned {
                                kind: ActionKind::AssistantSend,
                                native: token,
                                target,
                                summary: json!({
                                    "provider": preview.provider, "model": preview.model, "chars": preview.chars,
                                    "context": preview.context.len(),
                                }),
                                scope: Scope::Assistant,
                                ttl_s: 120,
                            }],
                        });
                    }
                }
            }
            Op::AssistantConversation(id) => {
                let (v, plans) = self.conversation(st, &id, who)?;
                return Ok(RunOut { data: v, plans });
            }
            Op::KnowledgeSearch { query, sources } => self.knowledge(st, &query, &sources)?,
        };
        Ok(RunOut::data(out))
    }

    fn plan(&self, op: PlanOp, _who: &Caller) -> Result<Planned, GwError> {
        let st = self.st()?;
        let st: &AppState = &st;
        match op {
            PlanOp::AiRun(id) => {
                let p = st
                    .orch
                    .plan(std::slice::from_ref(&id), s_orchestrator::Origin::User)
                    .map_err(|e| match e {
                        s_orchestrator::OrchError::NotFound => GwError::NotFound,
                        _ => refused("rmt.err.aiPlan"),
                    })?;
                let now = s_persistence::now_ms() as f64;
                Ok(Planned {
                    kind: ActionKind::AiRun,
                    native: p.token,
                    target: id,
                    summary: json!({
                        "tasks": p.tasks.iter().map(|t| json!({
                            "title": t.title, "provider": t.provider_name, "model": t.model, "project": t.project,
                            "prompt": t.prompt, "scope": t.scope, "access": t.access, "timeoutMin": t.timeout_min,
                        })).collect::<Vec<_>>(),
                        "notes": p.notes,
                    }),
                    scope: Scope::AiExecute,
                    ttl_s: ((p.expires_at - now) / 1000.0).max(0.0) as u64,
                })
            }
            PlanOp::AppLaunch(app) => {
                let a = st
                    .workspaces
                    .apps()
                    .into_iter()
                    .find(|a| a.app.key() == app)
                    .filter(|a| a.status == s_workspaces::model::AppStatus::Available && !a.console)
                    .ok_or(GwError::NotFound)?;
                let p = st
                    .control
                    .engine
                    .plan(
                        s_control::Action::LaunchApp { app: app.clone() },
                        s_control::Origin::User,
                    )
                    .map_err(|_| refused("rmt.err.appPlan"))?;
                Ok(Planned {
                    kind: ActionKind::AppLaunch,
                    native: p.token,
                    target: app,
                    summary: json!({ "label": a.label, "warnings": p.warnings, "risk": p.risk }),
                    scope: Scope::AppLaunch,
                    ttl_s: 120,
                })
            }
            PlanOp::Workspace(id) => {
                let p = st.workspaces.plan_activation(&id).map_err(|e| match e {
                    s_workspaces::engine::EngineError::NotFound => GwError::NotFound,
                    _ => refused("rmt.err.workspacePlan"),
                })?;
                Ok(Planned {
                    kind: ActionKind::Workspace,
                    native: p.token,
                    target: id,
                    summary: json!({
                        "name": p.workspace_name,
                        "steps": p.steps.iter().map(|s| json!({
                            "label": s.label, "action": s.action,
                            // AI CLIs and window choices are never decided from a phone: they are left out
                            "skipped": s.ai || s.action == s_workspaces::model::StepAction::Choose,
                        })).collect::<Vec<_>>(),
                        "warnings": p.warnings,
                    }),
                    scope: Scope::Workspace,
                    ttl_s: u64::from(p.expires_in_ms / 1000),
                })
            }
            PlanOp::AutomationRun(id) => {
                let wf = st.automation.get(&id).map_err(|_| GwError::NotFound)?;
                let r = st
                    .automation
                    .dry_run(&wf.graph, &wf.policy)
                    .map_err(|_| refused("rmt.err.automation"))?;
                if !r.valid {
                    return Err(refused("rmt.err.automationInvalid"));
                }
                Ok(Planned {
                    kind: ActionKind::AutomationRun,
                    native: String::new(),
                    target: id,
                    summary: json!({
                        "name": wf.name, "steps": r.steps.len(), "maxRisk": r.max_risk, "approvals": r.approvals,
                        "version": wf.version,
                    }),
                    scope: Scope::Automation,
                    ttl_s: 120,
                })
            }
        }
    }

    fn execute(&self, p: &Planned, who: &Caller) -> Result<Value, GwError> {
        let st = self.st()?;
        let st: &AppState = &st;
        match p.kind {
            ActionKind::AiRun => {
                let tasks = st.orch.execute(&p.native).map_err(|e| match e {
                    s_orchestrator::OrchError::Expired | s_orchestrator::OrchError::Token => {
                        refused("rmt.err.expired")
                    }
                    s_orchestrator::OrchError::Stale => refused("rmt.err.stale"),
                    _ => refused("rmt.err.aiRun"),
                })?;
                st.audit.record("remote.action", "aiRun", "ok");
                Ok(
                    json!({ "tasks": tasks.iter().map(|t| Self::task_brief(t, None)).collect::<Vec<_>>() }),
                )
            }
            ActionKind::AppLaunch => {
                let o = st
                    .control
                    .engine
                    .execute(&p.native)
                    .map_err(|_| refused("rmt.err.appLaunch"))?;
                st.audit.record("remote.action", "appLaunch", "ok");
                Ok(json!({ "result": o.result }))
            }
            ActionKind::Workspace => {
                let app = self.app.clone();
                let notify: s_workspaces::engine::Notify = Arc::new(move |s| {
                    let _ = app.emit(crate::workspaces_cmd::EV_PROGRESS, s.clone());
                });
                let c = s_workspaces::model::Confirmation {
                    token: p.native.clone(),
                    choices: vec![],
                    approved_ai: vec![],
                };
                let run = st
                    .workspaces
                    .execute(c, notify)
                    .map_err(|_| refused("rmt.err.workspace"))?;
                st.audit.record("remote.action", "workspace", "ok");
                Ok(json!({ "run": run }))
            }
            ActionKind::AutomationRun => {
                // the workflow must still be the revision the phone approved
                let wf = st
                    .automation
                    .get(&p.target)
                    .map_err(|_| GwError::NotFound)?;
                if p.summary.get("version").and_then(Value::as_u64) != Some(u64::from(wf.version)) {
                    return Err(refused("rmt.err.stale"));
                }
                let r = st
                    .automation
                    .run(&p.target)
                    .map_err(|_| refused("rmt.err.automation"))?;
                st.audit.record("automation.run", &p.target, &r);
                Ok(json!({ "result": r }))
            }
            ActionKind::AssistantPlan => {
                let conv = st
                    .assistant
                    .plan_conversation(&p.native)
                    .ok_or_else(|| refused("rmt.err.expired"))?;
                if lock(&self.convs).get(&conv) != Some(&who.device_id) {
                    return Err(GwError::Forbidden);
                }
                let mut v = st.assistant.approve(&p.native).map_err(|e| match e {
                    s_assistant::AsstError::Expired | s_assistant::AsstError::Confirm => {
                        refused("rmt.err.expired")
                    }
                    _ => refused("rmt.err.assistant"),
                })?;
                v.token = None;
                Ok(serde_json::to_value(&v).unwrap_or(Value::Null))
            }
            ActionKind::AssistantSend => match st.assistant.confirm_send(&p.native) {
                Ok(SendOutcome::Started {
                    conversation_id,
                    turn_id,
                }) => {
                    lock(&self.convs).insert(conversation_id.clone(), who.device_id.clone());
                    Ok(
                        json!({ "state": "started", "conversationId": conversation_id, "turnId": turn_id }),
                    )
                }
                Ok(SendOutcome::NeedsConsent { .. }) => Err(refused("rmt.err.changed")),
                Err(s_assistant::AsstError::Changed) => Err(refused("rmt.err.changed")),
                Err(_) => Err(refused("rmt.err.expired")),
            },
        }
    }

    fn discard(&self, p: &Planned) {
        let Ok(st) = self.st() else { return };
        match p.kind {
            ActionKind::AiRun => {
                st.orch.reject(&p.native);
                st.orch.reject_stop(&p.native);
            }
            ActionKind::AppLaunch => st.control.engine.reject(&p.native),
            ActionKind::Workspace => st.workspaces.discard_plan(&p.native),
            ActionKind::AssistantPlan => {
                let _ = st.assistant.reject(&p.native);
            }
            ActionKind::AutomationRun | ActionKind::AssistantSend => {}
        }
    }

    fn asset(&self, path: &str) -> Option<Vec<u8>> {
        let a = self.app.asset_resolver().get(format!("/{path}"))?;
        // Tauri falls back to index.html for unknown paths: only the remote client's own files are served
        if path.ends_with(".html") {
            let marker = b"data-s-remote";
            if !a.bytes.windows(marker.len()).any(|w| w == marker) {
                return None;
            }
        } else if a
            .bytes
            .get(..9)
            .is_some_and(|b| b.eq_ignore_ascii_case(b"<!doctype"))
        {
            // recognised by content: the fallback page keeps the requested file's MIME type, and Tauri calls types it
            // does not know (the web app manifest) "text/html"
            return None;
        }
        Some(a.bytes)
    }

    fn live(&self, on: bool) {
        let Ok(st) = self.st() else { return };
        let mut cur = lock(&self.live);
        if on && cur.is_none() {
            let weak = self.remote.get().cloned().unwrap_or_default();
            let sink: s_system::sampler::Sink = Arc::new(move |f| match weak.upgrade() {
                Some(r) => {
                    r.publish_system(Self::reduce_frame(&f));
                    true
                }
                None => false,
            });
            *cur = st
                .system
                .subscribe(
                    s_system::model::Client::Remote,
                    vec![
                        s_system::model::Topic::Cpu,
                        s_system::model::Topic::Memory,
                        s_system::model::Topic::Gpu,
                        s_system::model::Topic::Disk,
                        s_system::model::Topic::Network,
                    ],
                    s_system::model::Rate::Normal,
                    sink,
                )
                .ok();
        } else if !on && let Some(id) = cur.take() {
            st.system.unsubscribe(id);
        }
    }

    fn load(&self, key: &str) -> Option<String> {
        self.db.as_ref()?.meta_get(key).ok().flatten()
    }

    fn save(&self, key: &str, value: &str) {
        if let Some(db) = &self.db
            && db.meta_set(key, value).is_err()
        {
            eprintln!("[S] remote state could not be saved");
        }
    }

    fn notify(&self, n: DesktopNotice) {
        if let Some(w) = self.app.get_webview_window(crate::lifecycle::MAIN) {
            let _ = w.emit(EV_CHANGED, ());
        }
        let island = self
            .remote
            .get()
            .and_then(Weak::upgrade)
            .is_some_and(|r| r.settings().notify.island);
        let Some(st) = self.app.try_state::<AppState>() else {
            return;
        };
        if !island {
            return;
        }
        let (kind, who): (NoticeKind, String) = match n {
            DesktopNotice::PairingRequest { name } => (NoticeKind::RemotePairing, name),
            DesktopNotice::DeviceConnected { name } => (NoticeKind::RemoteConnected, name),
            DesktopNotice::ApprovalRequested { name } => (NoticeKind::RemoteApproval, name),
            DesktopNotice::CommandDone { name } => (NoticeKind::RemoteDone, name),
            DesktopNotice::DeviceRevoked { name } => (NoticeKind::RemoteRevoked, name),
            DesktopNotice::Changed => return,
        };
        st.desktop
            .control_notice(kind, &format!("remote:{kind:?}:{who}"), &who, None);
    }

    fn local_minutes(&self) -> u16 {
        crate::desktop_cmd::minute_of_day(s_persistence::now_ms() as f64) as u16
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Phase 22: a paired device with every scope still has no way to a terminal, a run profile or the approval that an
    /// automation step waits for on this computer.
    #[test]
    fn no_scope_reaches_terminals_or_run_profiles() {
        let who = Caller {
            device_id: "d".into(),
            device_name: "d".into(),
            session_id: "s".into(),
            scopes: Scope::ALL.into_iter().collect(),
        };
        let t = assistant_tools(&who);
        assert!(t.contains(&ToolId::GetProjectGitStatus));
        for id in [
            ToolId::GetDeveloperStatus,
            ToolId::OpenTerminal,
            ToolId::RunDevProfile,
        ] {
            assert!(!t.contains(&id), "{id:?}");
        }
        let src = include_str!("remote_gw.rs");
        for part in ["terminal", "developer", "vision", "capture", "automation"] {
            let call = match part {
                "automation" => concat!(".automation", ".approve("),
                "terminal" => concat!("st.", "terminal"),
                "vision" => concat!("st.", "vision"),
                "capture" => concat!("capture", "_frame"),
                _ => concat!("st.", "developer"),
            };
            assert!(!src.contains(call), "{call}");
        }
    }
}
