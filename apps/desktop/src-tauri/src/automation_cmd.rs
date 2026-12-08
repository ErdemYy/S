//! Phase 09 automation commands (IPC_CONTRACTS §16) and the shell's `Host` for `s-automation`.
//! Risk labels: `commands::COMMAND_RISK`.
//! - No command accepts a path, an executable, a command line, a URL or SQL. Workflows are typed data (closed node
//!   set) that Rust re-validates on every save, every read from SQLite and right before every run.
//! - A run only does S-internal things (notification, activity, navigation, Focus) on its own; every action that
//!   changes something outside S waits for a single-use approval S issues for that run, node, workflow version and
//!   exact parameters (`automation_approve`). The frontend cannot create or extend an approval.
//! - The host reuses the owning engines' existing boundaries: Phase 04 launch plans, Phase 05 workspace plans +
//!   execution, Phase 06 user-granted storage roots, Phase 08 scoped document paths, Phase 03 **cached** telemetry.
//! - Audit entries carry ids and outcomes only.
use crate::state::AppState;
use s_automation::Engine;
use s_automation::cond::{Fact, FactKey, FactState, FactVal, Facts};
use s_automation::engine::{EngineError, TokenError, now_ms};
use s_automation::host::{ActError, Host, PreparedPlan, Probe};
use s_automation::model::*;
use s_core::{ErrorCode, SError};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager, State};

pub const EV_CHANGED: &str = "automation://changed";
pub const EV_EFFECT: &str = "automation://effect";

pub fn map(e: EngineError) -> SError {
    match e {
        EngineError::NotFound => SError::new(ErrorCode::NotFound, "errors.automation.notFound"),
        EngineError::Invalid(k) => SError::new(ErrorCode::InvalidInput, k),
        EngineError::Busy => SError::new(ErrorCode::Unavailable, "errors.automation.busy"),
        EngineError::Conflict => SError::new(ErrorCode::Unavailable, "errors.automation.conflict"),
        EngineError::Limit => SError::new(ErrorCode::InvalidInput, "errors.automation.limit"),
        EngineError::NoDatabase => SError::unavailable("errors.automation.noDatabase"),
        EngineError::Db => SError::internal("errors.automation.db"),
        EngineError::Token(TokenError::Expired) => SError::new(
            ErrorCode::ConfirmationInvalid,
            "errors.automation.approvalExpired",
        ),
        EngineError::Token(TokenError::Changed) => SError::new(
            ErrorCode::ConfirmationInvalid,
            "errors.automation.approvalChanged",
        ),
        EngineError::Token(_) => SError::new(
            ErrorCode::ConfirmationInvalid,
            "errors.automation.approvalInvalid",
        ),
    }
}

fn engine(state: &State<'_, AppState>) -> Arc<Engine> {
    state.automation.clone()
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, SError> + Send + 'static,
) -> Result<T, SError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| SError::internal("errors.system.worker"))?
}

fn check_wf(id: &str) -> Result<(), SError> {
    if s_automation::validate::valid_workflow_id(id) {
        Ok(())
    } else {
        Err(SError::invalid("errors.input.not_allowed", "id"))
    }
}
fn check_run(id: &str) -> Result<(), SError> {
    if s_automation::validate::valid_run_id(id) {
        Ok(())
    } else {
        Err(SError::invalid("errors.input.not_allowed", "runId"))
    }
}
fn check_token(t: &str) -> Result<(), SError> {
    if s_security::confirm::valid_token(t) {
        Ok(())
    } else {
        Err(SError::new(
            ErrorCode::ConfirmationInvalid,
            "errors.automation.approvalInvalid",
        ))
    }
}
/// Cheap size bound before the engine's full validation.
pub fn check_graph(g: &Graph) -> Result<(), SError> {
    if g.nodes.len() > MAX_NODES || g.edges.len() > MAX_EDGES {
        return Err(SError::invalid("errors.automation.tooLarge", "graph"));
    }
    Ok(())
}

// ── Focus (Phase 10: the native engine in `s-activity` is the only timer; its signals become trigger events) ──

/// Which automation Focus event a native Focus signal means (None = no trigger event).
pub fn focus_event(sig: s_activity::focus::Signal) -> Option<FocusEventKind> {
    use s_activity::focus::Signal as S;
    match sig {
        S::Started => Some(FocusEventKind::Started),
        S::Completed => Some(FocusEventKind::Completed),
        S::Cancelled => Some(FocusEventKind::Cancelled),
        // closing S / a crash never fires workflows; pauses, breaks and edits are not trigger events
        _ => None,
    }
}

/// The automation vocabulary of the Focus state (condition field `focusState`).
fn focus_word(s: s_activity::model::FocusState) -> &'static str {
    use s_activity::model::FocusState as F;
    match s {
        F::Running => "running",
        F::Paused => "paused",
        F::Break => "break",
        F::Completed => "done",
        F::Idle | F::Cancelled | F::Interrupted => "idle",
    }
}

// ── host ──

pub struct ShellHost {
    app: AppHandle,
    test: bool,
    pending: Arc<AtomicBool>,
    /// audit event name of performed actions (`automation.action` | `assistant.action`)
    tag: &'static str,
}

impl ShellHost {
    pub fn new(app: AppHandle, test: bool) -> Self {
        Self {
            app,
            test,
            pending: Arc::new(AtomicBool::new(false)),
            tag: "automation.action",
        }
    }
    /// The same action paths (launch plans, scoped documents, granted roots, workspace plans) for an approved
    /// Assistant card (Phase 11); audited as `assistant.action`.
    pub fn for_assistant(app: AppHandle, test: bool) -> Self {
        Self {
            tag: "assistant.action",
            ..Self::new(app, test)
        }
    }
}

fn metric(m: Option<&s_core::Metric>, f: impl Fn(f64) -> f64, now: f64) -> Fact {
    match m {
        Some(m) if m.value.is_some() => {
            let limit = (m.interval_ms as f64 * 3.0).max(15_000.0);
            if m.status != s_core::MetricStatus::Available || now - m.at > limit {
                Fact::none(FactState::Stale, "system:cache")
            } else {
                Fact::ok(FactVal::Num(f(m.value.unwrap_or_default())), "system:cache")
            }
        }
        _ => Fact::none(FactState::Unavailable, "system:cache"),
    }
}

fn app_ref(key: &str) -> Option<s_workspaces::model::AppRef> {
    if let Some(k) = key.strip_prefix("k:") {
        s_security::apps::KnownApp::parse(k).map(s_workspaces::model::AppRef::Known)
    } else {
        s_automation::validate::valid_app_key(key)
            .then(|| s_workspaces::model::AppRef::Custom(key.to_owned()))
    }
}

fn tool_of(t: Ide) -> s_security::launch::ToolId {
    use s_security::launch::ToolId;
    match t {
        Ide::VsCode => ToolId::VsCode,
        Ide::VisualStudio => ToolId::VisualStudio,
        Ide::Unity => ToolId::Unity,
        Ide::JetBrains => ToolId::JetBrains,
        Ide::Terminal => ToolId::Terminal,
    }
}

fn gb(b: f64) -> String {
    format!("{:.1} GB", b / 1_073_741_824.0)
}

impl Probe for ShellHost {
    fn facts(&self, keys: &[FactKey]) -> Facts {
        let mut out = Facts::default();
        let Some(st) = self.app.try_state::<AppState>() else {
            return out;
        };
        let now = now_ms();
        let needs_vitals = keys.iter().any(|(f, _)| {
            matches!(
                f,
                Field::CpuPct
                    | Field::MemoryUsedPct
                    | Field::MemoryAvailableGb
                    | Field::DiskFreePct
            )
        });
        let vit = needs_vitals.then(|| st.system.cached_vitals());
        let ai_rows = keys
            .iter()
            .any(|(f, _)| matches!(f, Field::AiWaitingSessions | Field::AiWorkingSessions))
            .then(|| st.db.as_ref().and_then(|d| d.ai_sessions(200).ok()))
            .flatten();
        for k in keys {
            let fact = match k.0 {
                Field::CpuPct => metric(vit.as_ref().and_then(|v| v.cpu.as_ref()), |x| x, now),
                Field::MemoryUsedPct => metric(
                    vit.as_ref().and_then(|v| v.mem_used_pct.as_ref()),
                    |x| x,
                    now,
                ),
                Field::MemoryAvailableGb => metric(
                    vit.as_ref().and_then(|v| v.mem_available.as_ref()),
                    |b| b / 1_073_741_824.0,
                    now,
                ),
                Field::DiskFreePct => {
                    let facts: Vec<Fact> = vit
                        .as_ref()
                        .map(|v| {
                            v.volumes
                                .iter()
                                .map(|m| metric(Some(m), |u| 100.0 - u, now))
                                .collect()
                        })
                        .unwrap_or_default();
                    let min = facts
                        .iter()
                        .filter_map(|f| match f.value {
                            Some(FactVal::Num(x)) => Some(x),
                            _ => None,
                        })
                        .reduce(f64::min);
                    match min {
                        // a value only when every fixed volume is fresh (the lowest one might be the stale one)
                        Some(x) if facts.iter().all(|f| f.state == FactState::Available) => {
                            Fact::ok(FactVal::Num(x), "system:cache")
                        }
                        Some(_) => Fact::none(FactState::Stale, "system:cache"),
                        None if facts.is_empty() => {
                            Fact::none(FactState::Unavailable, "system:cache")
                        }
                        None => Fact::none(FactState::Stale, "system:cache"),
                    }
                }
                Field::Hour | Field::Weekday => {
                    let l = s_automation::sched::system_zone().to_local(now);
                    let v = if k.0 == Field::Hour {
                        l.hh as f64
                    } else {
                        l.weekday() as f64
                    };
                    Fact::ok(FactVal::Num(v), "clock")
                }
                Field::AiWaitingSessions | Field::AiWorkingSessions => match &ai_rows {
                    Some(rows) => {
                        let want = if k.0 == Field::AiWaitingSessions {
                            "waitingForUser"
                        } else {
                            "working"
                        };
                        let n = rows
                            .iter()
                            .filter(|r| {
                                r.state == want && now - (r.last_event as f64) < 1_800_000.0
                            })
                            .count();
                        Fact::ok(FactVal::Num(n as f64), "ai:hook")
                    }
                    None => Fact::none(FactState::Unavailable, "ai:hook"),
                },
                Field::FocusState => Fact::ok(
                    FactVal::Text(focus_word(st.activity.focus.status().state).into()),
                    "focus:engine",
                ),
                Field::ProjectGitDirty | Field::ProjectGitBranch => {
                    let g =
                        k.1.as_deref()
                            .and_then(|id| st.projects.git(id, false).ok());
                    match g {
                        Some(g)
                            if g.availability == s_projects::model::GitAvailability::Available =>
                        {
                            if k.0 == Field::ProjectGitDirty {
                                match (g.staged, g.unstaged, g.untracked) {
                                    (Some(a), Some(b), Some(c)) => {
                                        Fact::ok(FactVal::Bool(a + b + c > 0), "projects:git")
                                    }
                                    _ => Fact::none(FactState::Unavailable, "projects:git"),
                                }
                            } else {
                                match g.branch {
                                    Some(b) => Fact::ok(FactVal::Text(b), "projects:git"),
                                    None => Fact::none(FactState::Unavailable, "projects:git"),
                                }
                            }
                        }
                        _ => Fact::none(FactState::Unavailable, "projects:git"),
                    }
                }
                Field::ProjectRunning => {
                    let snap = st.system.runtime_snapshot();
                    let r = k.1.as_deref().and_then(|id| {
                        st.projects
                            .runtime(id, &snap, &s_system::win::procs::image_path)
                            .ok()
                    });
                    use s_projects::model::RuntimeState as R;
                    match r.map(|x| x.state) {
                        Some(R::Running | R::Partial) => {
                            Fact::ok(FactVal::Bool(true), "projects:runtime")
                        }
                        // "nothing verified": the field means *verified* running
                        Some(R::NoVerified) => Fact::ok(FactVal::Bool(false), "projects:runtime"),
                        _ => Fact::none(FactState::Unavailable, "projects:runtime"),
                    }
                }
                Field::WorkspaceActivating => {
                    use s_workspaces::model::WsState as W;
                    let busy = st.workspaces.status().is_some_and(|s| {
                        matches!(s.state, W::Preparing | W::Launching | W::Arranging)
                    });
                    Fact::ok(FactVal::Bool(busy), "workspaces")
                }
            };
            out.0.insert(k.clone(), fact);
        }
        out
    }

    fn alerts(&self) -> Option<Vec<(String, String)>> {
        self.app
            .try_state::<AppState>()
            .and_then(|st| st.system.cached_vitals().alerts)
    }

    fn check(&self, spec: &Spec) -> (Readiness, Option<String>, Option<&'static str>) {
        let Some(st) = self.app.try_state::<AppState>() else {
            return (Readiness::Unknown, None, None);
        };
        let ui = || {
            if self.ui_attached() {
                (Readiness::Ready, None, None)
            } else {
                (Readiness::Unknown, None, Some("au.note.noWindow"))
            }
        };
        use s_projects::engine::EngineError as P;
        match spec {
            Spec::OpenProject { project_id } | Spec::OpenProjectFolder { project_id } => {
                match st.projects.get(project_id) {
                    Ok(d) => (Readiness::Ready, Some(d.summary.name), None),
                    Err(P::NotFound) => (Readiness::Missing, None, Some("au.note.missing")),
                    Err(P::OutOfScope) => (Readiness::Forbidden, None, Some("au.note.forbidden")),
                    Err(_) => (Readiness::Unknown, None, None),
                }
            }
            Spec::OpenIde { project_id, tool } => match st.projects.get(project_id) {
                Ok(d) => {
                    if st.projects.launch_plan(project_id, tool_of(*tool)).is_ok() {
                        (Readiness::Ready, Some(d.summary.name), None)
                    } else {
                        (
                            Readiness::Missing,
                            Some(d.summary.name),
                            Some("au.note.toolMissing"),
                        )
                    }
                }
                Err(P::NotFound) => (Readiness::Missing, None, Some("au.note.missing")),
                Err(_) => (Readiness::Unknown, None, None),
            },
            Spec::OpenApp { app_key } => {
                let reg = st.workspaces.registry();
                match app_ref(app_key).and_then(|r| reg.get(&r).cloned()) {
                    Some(a) if a.ai() => {
                        (Readiness::Forbidden, Some(a.label), Some("au.note.aiApp"))
                    }
                    Some(a) if a.res.is_some() => (Readiness::Ready, Some(a.label), None),
                    Some(a) => (
                        Readiness::Missing,
                        Some(a.label),
                        Some("au.note.notInstalled"),
                    ),
                    None => (Readiness::Missing, None, Some("au.note.missing")),
                }
            }
            Spec::WorkspacePrepare { workspace_id } | Spec::WorkspaceApply { workspace_id } => {
                match st.workspaces.get(workspace_id) {
                    Ok(w) => (Readiness::Ready, Some(w.name), None),
                    Err(s_workspaces::engine::EngineError::NotFound) => {
                        (Readiness::Missing, None, Some("au.note.missing"))
                    }
                    Err(_) => (Readiness::Unknown, None, None),
                }
            }
            Spec::OpenKnowledgeDoc { doc_id } => match st.knowledge.document(i64::from(*doc_id)) {
                Ok(d) => (Readiness::Ready, Some(d.doc.name), None),
                Err(s_knowledge::engine::EngineError::NotFound) => {
                    (Readiness::Missing, None, Some("au.note.missing"))
                }
                Err(s_knowledge::engine::EngineError::OutOfScope) => {
                    (Readiness::Forbidden, None, Some("au.note.forbidden"))
                }
                Err(_) => (Readiness::Unknown, None, None),
            },
            Spec::StorageScan { root_id } => match st.storage().map(|s| s.roots()) {
                None => (Readiness::Missing, None, Some("au.note.unavailable")),
                Some(Ok(roots)) => match roots.into_iter().find(|r| r.id == *root_id) {
                    Some(r) if r.available => (Readiness::Ready, Some(r.label), None),
                    Some(r) => (
                        Readiness::Missing,
                        Some(r.label),
                        Some("au.note.unavailable"),
                    ),
                    None => (Readiness::Missing, None, Some("au.note.missing")),
                },
                Some(Err(_)) => (Readiness::Unknown, None, None),
            },
            Spec::RunProfile { .. } if !st.modules.usable("developer") => {
                (Readiness::Missing, None, Some("au.note.unavailable"))
            }
            Spec::RunProfile { profile_id } => match st.developer.profile(profile_id) {
                Err(_) => (Readiness::Missing, None, Some("au.note.missing")),
                Ok(p) if st.developer.ready(profile_id).is_ok() => {
                    (Readiness::Ready, Some(p.input.name), None)
                }
                Ok(p) => (
                    Readiness::Forbidden,
                    Some(p.input.name),
                    Some("au.note.notConfirmed"),
                ),
            },
            Spec::Notify { .. }
            | Spec::OpenScreen { .. }
            | Spec::SystemSummary
            | Spec::StorageSummary => ui(),
            _ => (Readiness::Ready, None, None),
        }
    }

    fn ui_attached(&self) -> bool {
        self.app
            .get_webview_window(crate::lifecycle::MAIN)
            .is_some()
    }

    fn project_name(&self, project_id: &str) -> Option<String> {
        let st = self.app.try_state::<AppState>()?;
        st.projects.get(project_id).ok().map(|d| d.summary.name)
    }
}

impl Host for ShellHost {
    fn perform(&self, spec: &Spec) -> Result<&'static str, ActError> {
        let st = self
            .app
            .try_state::<AppState>()
            .ok_or(ActError::Unavailable)?;
        let res: Result<&'static str, ActError> = (|| match spec {
            Spec::OpenProjectFolder { project_id } | Spec::OpenIde { project_id, .. } => {
                let tool = match spec {
                    Spec::OpenIde { tool, .. } => tool_of(*tool),
                    _ => s_security::launch::ToolId::Folder,
                };
                let plan = st
                    .projects
                    .launch_plan(project_id, tool)
                    .map_err(|e| match e {
                        s_projects::engine::EngineError::NotFound => ActError::NotFound,
                        s_projects::engine::EngineError::OutOfScope => ActError::Forbidden,
                        _ => ActError::LaunchFailed,
                    })?;
                if self.test {
                    return Ok("test");
                }
                plan.spawn().map_err(|_| ActError::LaunchFailed)?;
                let _ = st.projects.touch(project_id);
                Ok("projects")
            }
            Spec::OpenApp { app_key } => {
                let r = app_ref(app_key).ok_or(ActError::NotFound)?;
                let reg = st.workspaces.registry();
                let a = reg.get(&r).ok_or(ActError::NotFound)?;
                if a.ai() {
                    return Err(ActError::Forbidden);
                }
                let res = a.res.as_ref().ok_or(ActError::NotFound)?;
                if let Some(c) = &a.custom {
                    s_security::apps::recheck(c).map_err(|_| ActError::Changed)?;
                }
                if self.test {
                    return Ok("test");
                }
                s_security::apps::spawn_app(&res.exe, a.console())
                    .map_err(|_| ActError::LaunchFailed)?;
                Ok("apps")
            }
            Spec::OpenKnowledgeDoc { doc_id } => {
                let p = st
                    .knowledge
                    .doc_path(i64::from(*doc_id))
                    .map_err(|_| ActError::NotFound)?;
                if !s_security::launch::openable_document(p.as_path()) {
                    return Err(ActError::Forbidden);
                }
                if self.test {
                    return Ok("test");
                }
                s_security::launch::open_document(&p).map_err(|_| ActError::LaunchFailed)?;
                Ok("knowledge")
            }
            Spec::StorageScan { root_id } => {
                let storage = st.storage().ok_or(ActError::Unavailable)?;
                let root = storage
                    .roots()
                    .map_err(|_| ActError::Unavailable)?
                    .into_iter()
                    .find(|r| r.id == *root_id)
                    .ok_or(ActError::NotFound)?;
                let vol = (root.kind == s_storage::model::StorageRootKind::Volume)
                    .then(|| {
                        crate::storage_cmd::volumes()
                            .into_iter()
                            .find(|v| v.root.eq_ignore_ascii_case(&root.path))
                    })
                    .flatten()
                    .and_then(|v| Some((v.total? as u64, (v.total? - v.free?).max(0.0) as u64)));
                storage
                    .start_scan(
                        i64::from(*root_id),
                        vol,
                        crate::storage_cmd::notify(&self.app),
                    )
                    .map_err(|e| match e {
                        s_storage::engine::EngineError::Busy => ActError::Busy,
                        s_storage::engine::EngineError::NotFound => ActError::NotFound,
                        _ => ActError::Unavailable,
                    })?;
                Ok("storage")
            }
            // Phase 22: the engine checks again that this exact start was confirmed by the user
            Spec::RunProfile { profile_id } => {
                if !st.modules.usable("developer") {
                    return Err(ActError::Unavailable);
                }
                st.developer
                    .run_approved(profile_id, s_developer::runs::Origin::Automation)
                    .map_err(|e| match e.code {
                        s_core::ErrorCode::NotFound => ActError::NotFound,
                        s_core::ErrorCode::Forbidden => ActError::Changed,
                        _ => ActError::Unavailable,
                    })?;
                Ok("developer")
            }
            // Phase 14: Windows control through the engine (Origin::Automation: it refuses power-off, restart,
            // sleep, disconnects, file moves and display changes for workflows outright)
            Spec::SetVolume { .. }
            | Spec::PauseMedia
            | Spec::SetBrightness { .. }
            | Spec::LockComputer => crate::control_cmd::automation_step(&self.app, spec, self.test),
            _ => Err(ActError::Internal),
        })();
        st.audit.record(
            self.tag,
            spec.type_id(),
            match &res {
                Ok(_) => "ok",
                Err(e) => e.category(),
            },
        );
        res
    }

    fn summary(&self, spec: &Spec) -> Result<String, ActError> {
        let st = self
            .app
            .try_state::<AppState>()
            .ok_or(ActError::Unavailable)?;
        match spec {
            Spec::SystemSummary => {
                let now = now_ms();
                let v = st.system.cached_vitals();
                let pct = |m: Option<&s_core::Metric>| match metric(m, |x| x, now) {
                    Fact {
                        value: Some(FactVal::Num(x)),
                        state: FactState::Available,
                        ..
                    } => format!("{x:.0} %"),
                    _ => "—".into(),
                };
                let mut s = format!(
                    "CPU {} · RAM {}",
                    pct(v.cpu.as_ref()),
                    pct(v.mem_used_pct.as_ref())
                );
                if let Some(top) = v.top_memory.filter(|t| !t.is_empty()) {
                    let list: Vec<String> = top
                        .iter()
                        .map(|(n, b)| {
                            format!("{} {}", n.chars().take(24).collect::<String>(), gb(*b))
                        })
                        .collect();
                    s.push_str(" · ");
                    s.push_str(&list.join(", "));
                }
                Ok(s)
            }
            Spec::StorageSummary => {
                let parts: Vec<String> = crate::storage_cmd::volumes()
                    .into_iter()
                    .filter(|v| v.kind == "fixed")
                    .filter_map(|v| {
                        let (t, f) = (v.total?, v.free?);
                        (t > 0.0).then(|| format!("{} {:.0} % ({})", v.root, f / t * 100.0, gb(f)))
                    })
                    .collect();
                if parts.is_empty() {
                    Err(ActError::Unavailable)
                } else {
                    Ok(parts.join(" · "))
                }
            }
            _ => Err(ActError::Internal),
        }
    }

    fn workspace_plan(&self, workspace_id: &str) -> Result<PreparedPlan, ActError> {
        let st = self
            .app
            .try_state::<AppState>()
            .ok_or(ActError::Unavailable)?;
        use s_workspaces::engine::EngineError as W;
        let p = st
            .workspaces
            .plan_activation(workspace_id)
            .map_err(|e| match e {
                W::NotFound => ActError::NotFound,
                W::Busy => ActError::Busy,
                _ => ActError::Unavailable,
            })?;
        Ok(PreparedPlan {
            token: p.token,
            steps: p.steps.len() as u32,
            warnings: p.warnings,
            target: Some(p.workspace_name),
        })
    }

    fn workspace_apply(&self, token: &str) -> Result<(), ActError> {
        let st = self
            .app
            .try_state::<AppState>()
            .ok_or(ActError::Unavailable)?;
        let app = self.app.clone();
        let notify: s_workspaces::engine::Notify = Arc::new(move |s| {
            let _ = app.emit(crate::workspaces_cmd::EV_PROGRESS, s.clone());
        });
        // no window choices and no AI CLI approvals: an automation never starts an AI tool
        let r = st
            .workspaces
            .execute(
                s_workspaces::model::Confirmation {
                    token: token.to_owned(),
                    choices: vec![],
                    approved_ai: vec![],
                },
                notify,
            )
            .map(|_| ())
            .map_err(|e| match e {
                s_workspaces::engine::EngineError::Busy => ActError::Busy,
                s_workspaces::engine::EngineError::Stale(_) => ActError::Changed,
                _ => ActError::Unavailable,
            });
        st.audit.record(
            self.tag,
            "workspaceApply",
            if r.is_ok() { "ok" } else { "refused" },
        );
        r
    }

    fn workspace_discard(&self, token: &str) {
        if let Some(st) = self.app.try_state::<AppState>() {
            st.workspaces.discard_plan(token);
        }
    }

    fn ui(&self, effect: UiEffect) {
        let _ = self.app.emit(EV_EFFECT, effect);
    }

    fn changed(&self) {
        if self.pending.swap(true, Ordering::SeqCst) {
            return;
        }
        let app = self.app.clone();
        let pending = self.pending.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
            pending.store(false, Ordering::SeqCst);
            let _ = app.emit(EV_CHANGED, ());
        });
    }

    /// Native Focus (Phase 10): never interrupts a running or paused session.
    fn focus_start(
        &self,
        preset: FocusPreset,
        goal: &str,
    ) -> Option<Result<&'static str, ActError>> {
        let st = self.app.try_state::<AppState>()?;
        use s_activity::model::{FocusState as F, Mode, StartInput};
        if matches!(st.activity.focus.status().state, F::Running | F::Paused) {
            return Some(Ok("focus"));
        }
        let mode = match preset {
            FocusPreset::P25 => Mode::Pomodoro,
            FocusPreset::P50 => Mode::Deep,
            FocusPreset::Free => Mode::Open,
        };
        let input = StartInput {
            mode,
            work_min: None,
            break_min: None,
            project_id: None,
            workspace_id: None,
            plan_id: None,
            note: Some(goal.chars().filter(|c| !c.is_control()).take(120).collect()),
        };
        Some(match st.activity.start_focus(&input) {
            Ok(_) => {
                crate::activity_cmd::notify_focus(&self.app);
                Ok("focus")
            }
            Err(s_activity::ActError::Busy) => Ok("focus"),
            Err(_) => Err(ActError::Unavailable),
        })
    }

    fn focus_stop(&self) -> Option<Result<&'static str, ActError>> {
        let st = self.app.try_state::<AppState>()?;
        use s_activity::model::FocusState as F;
        if !matches!(st.activity.focus.status().state, F::Running | F::Paused) {
            return Some(Ok("focus"));
        }
        Some(match st.activity.focus.stop() {
            Ok(_) => {
                crate::activity_cmd::notify_focus(&self.app);
                Ok("focus")
            }
            Err(_) => Err(ActError::Unavailable),
        })
    }
}

// ── READ_ONLY ──

#[tauri::command]
#[specta::specta]
pub async fn automation_get_overview(
    state: State<'_, AppState>,
) -> Result<AutomationOverview, SError> {
    let e = engine(&state);
    blocking(move || Ok(e.overview())).await
}

#[tauri::command]
#[specta::specta]
pub async fn automation_list(state: State<'_, AppState>) -> Result<Vec<WorkflowSummary>, SError> {
    let e = engine(&state);
    blocking(move || Ok(e.list())).await
}

#[tauri::command]
#[specta::specta]
pub async fn automation_get(state: State<'_, AppState>, id: String) -> Result<Workflow, SError> {
    check_wf(&id)?;
    let e = engine(&state);
    blocking(move || e.get(&id).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub fn automation_get_catalog(state: State<'_, AppState>) -> Vec<SpecInfo> {
    engine(&state).catalog()
}

#[tauri::command]
#[specta::specta]
pub fn automation_list_templates(state: State<'_, AppState>) -> Vec<TemplateInfo> {
    engine(&state).templates()
}

/// Live validation for the editor (nothing is stored).
#[tauri::command]
#[specta::specta]
pub fn automation_validate(
    state: State<'_, AppState>,
    graph: Graph,
    policy: Policy,
) -> Result<Vec<Issue>, SError> {
    check_graph(&graph)?;
    Ok(engine(&state).issues(&graph, &policy))
}

/// Simulation with current cached data. Never opens, moves, starts or changes anything.
#[tauri::command]
#[specta::specta]
pub async fn automation_dry_run(
    state: State<'_, AppState>,
    graph: Graph,
    policy: Policy,
) -> Result<DryRunReport, SError> {
    check_graph(&graph)?;
    let e = engine(&state);
    blocking(move || e.dry_run(&graph, &policy).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn automation_list_runs(
    state: State<'_, AppState>,
    workflow_id: Option<String>,
    limit: u32,
) -> Result<Vec<RunRecord>, SError> {
    if let Some(w) = &workflow_id {
        check_wf(w)?;
    }
    if limit == 0 || limit > 200 {
        return Err(SError::invalid("errors.input.out_of_range", "limit"));
    }
    let e = engine(&state);
    blocking(move || e.runs(workflow_id.as_deref(), limit).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn automation_get_run(
    state: State<'_, AppState>,
    id: String,
) -> Result<RunRecord, SError> {
    check_run(&id)?;
    let e = engine(&state);
    blocking(move || e.run_get(&id).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn automation_list_revisions(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<WorkflowRevision>, SError> {
    check_wf(&id)?;
    let e = engine(&state);
    blocking(move || e.revisions(&id).map_err(map)).await
}

// ── LOW_RISK (S's own records and S-internal effects) ──

#[tauri::command]
#[specta::specta]
pub async fn automation_save(
    state: State<'_, AppState>,
    draft: WorkflowDraft,
) -> Result<SaveResult, SError> {
    check_graph(&draft.graph)?;
    let e = engine(&state);
    let audit = state.audit.clone();
    blocking(move || {
        let r = e.save(draft).map_err(map)?;
        audit.record(
            "automation.save",
            &r.workflow.id,
            &format!(
                "v{}:{}",
                r.workflow.version,
                if r.workflow.enabled { "on" } else { "off" }
            ),
        );
        Ok(r)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn automation_set_enabled(
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<(), SError> {
    check_wf(&id)?;
    let e = engine(&state);
    let audit = state.audit.clone();
    blocking(move || {
        e.set_enabled(&id, enabled).map_err(map)?;
        audit.record("automation.enable", &id, if enabled { "on" } else { "off" });
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn automation_duplicate(
    state: State<'_, AppState>,
    id: String,
) -> Result<Workflow, SError> {
    check_wf(&id)?;
    let e = engine(&state);
    blocking(move || e.duplicate(&id).map_err(map)).await
}

/// Deletes S's own workflow record with its revisions and history (confirmed in the UI first).
#[tauri::command]
#[specta::specta]
pub async fn automation_delete(state: State<'_, AppState>, id: String) -> Result<(), SError> {
    check_wf(&id)?;
    let e = engine(&state);
    let audit = state.audit.clone();
    blocking(move || {
        e.delete(&id).map_err(map)?;
        audit.record("automation.delete", &id, "ok");
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn automation_create_from_template(
    state: State<'_, AppState>,
    template: String,
    lang: String,
) -> Result<Workflow, SError> {
    if !s_automation::templates::IDS.contains(&template.as_str()) {
        return Err(SError::invalid("errors.input.not_allowed", "template"));
    }
    let lang = if lang == "tr" { "tr" } else { "en" };
    let e = engine(&state);
    blocking(move || e.create_from_template(&template, lang).map_err(map)).await
}

/// Pause / resume all triggers (manual runs stay possible).
#[tauri::command]
#[specta::specta]
pub async fn automation_set_paused(state: State<'_, AppState>, paused: bool) -> Result<(), SError> {
    let e = engine(&state);
    blocking(move || e.set_paused(paused).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn automation_clear_history(
    state: State<'_, AppState>,
    workflow_id: Option<String>,
) -> Result<u32, SError> {
    if let Some(w) = &workflow_id {
        check_wf(w)?;
    }
    let e = engine(&state);
    blocking(move || e.clear_history(workflow_id.as_deref()).map_err(map)).await
}

/// Start a run (user action). Steps that change something outside S still wait for their own approval.
#[tauri::command]
#[specta::specta]
pub async fn automation_run(state: State<'_, AppState>, id: String) -> Result<String, SError> {
    check_wf(&id)?;
    let e = engine(&state);
    let audit = state.audit.clone();
    blocking(move || {
        let r = e.run(&id).map_err(map)?;
        audit.record("automation.run", &id, &r);
        Ok(r)
    })
    .await
}

/// Cancel a run. Nothing already opened is closed; nothing is rolled back.
#[tauri::command]
#[specta::specta]
pub fn automation_cancel(state: State<'_, AppState>, run_id: String) -> Result<(), SError> {
    check_run(&run_id)?;
    engine(&state).cancel(&run_id).map_err(map)
}

#[tauri::command]
#[specta::specta]
pub fn automation_deny(state: State<'_, AppState>, token: String) -> Result<(), SError> {
    check_token(&token)?;
    let r = engine(&state).deny(&token).map_err(map);
    state.audit.record(
        "automation.approval",
        "deny",
        if r.is_ok() { "ok" } else { "refused" },
    );
    r
}

// ── CONFIRMATION_REQUIRED ──

/// Approve exactly one pending step with the single-use token S issued for it.
#[tauri::command]
#[specta::specta]
pub fn automation_approve(state: State<'_, AppState>, token: String) -> Result<(), SError> {
    check_token(&token)?;
    let r = engine(&state).approve(&token).map_err(map);
    state.audit.record(
        "automation.approval",
        "approve",
        if r.is_ok() { "ok" } else { "refused" },
    );
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inputs_are_strict() {
        assert!(check_wf("wf0123456789abcdef").is_ok());
        for bad in [
            "",
            "wf0123456789ABCDEF",
            "../wf",
            "wf0123456789abcdef0",
            "p0123456789abcdef",
        ] {
            assert!(check_wf(bad).is_err(), "{bad}");
        }
        assert!(check_run("run0123456789abcdef").is_ok());
        assert!(check_run("run0123").is_err());
        assert!(check_token(&"a".repeat(32)).is_ok());
        for bad in ["", "x", &"A".repeat(32), &"a".repeat(33)] {
            assert!(check_token(bad).is_err());
        }
        let big = Graph {
            nodes: (0..=MAX_NODES)
                .map(|i| Node {
                    id: format!("n{i}"),
                    x: 0.0,
                    y: 0.0,
                    spec: Spec::End,
                })
                .collect(),
            edges: vec![],
        };
        assert!(check_graph(&big).is_err());
        // the editor can never send a free command / path / URL: such nodes do not deserialise
        assert!(serde_json::from_str::<WorkflowDraft>(
            r#"{"id":null,"baseVersion":null,"name":"x","description":"","enabled":true,"graph":{"nodes":[{"id":"a","x":0,"y":0,"spec":{"type":"runCommand","cmd":"powershell"}}],"edges":[]},"policy":{"cooldownS":0,"timeoutS":60}}"#
        )
        .is_err());
        assert!(app_ref("k:../../x").is_none());
        assert!(app_ref("C:\\Windows\\notepad.exe").is_none());
    }

    #[test]
    fn only_start_complete_cancel_are_trigger_events() {
        use s_activity::focus::Signal as S;
        assert_eq!(focus_event(S::Started), Some(FocusEventKind::Started));
        assert_eq!(focus_event(S::Completed), Some(FocusEventKind::Completed));
        assert_eq!(focus_event(S::Cancelled), Some(FocusEventKind::Cancelled));
        for s in [
            S::Interrupted,
            S::Paused,
            S::Resumed,
            S::BreakStarted,
            S::BreakEnded,
            S::Changed,
        ] {
            assert_eq!(focus_event(s), None, "{s:?}");
        }
    }

    #[test]
    fn errors_map_to_safe_keys() {
        for e in [
            EngineError::NotFound,
            EngineError::Busy,
            EngineError::Conflict,
            EngineError::Db,
            EngineError::Token(TokenError::Changed),
        ] {
            assert!(map(e).message_key.starts_with("errors."));
        }
    }
}
