//! Phase 15 IPC shell for AI task orchestration (`s-orchestrator`, ADR-0025). No business logic here: commands
//! check the calling window, hand typed input to the engine and translate its errors. The shell supplies the
//! registered project folders (Phase 04 `task_repo`: validated folder + vetted repository proof), S's own work folder
//! and — in test mode only — the synthetic AI CLI fixture. Engine events go to the UI, the Island (live activity +
//! notices), the audit log and, when the user opted in, the Timeline. Events never carry prompts or results.
use crate::desktop_cmd::{ISLAND, only};
use crate::lifecycle::MAIN;
use crate::state::AppState;
use s_ai::model::ProviderId;
use s_core::{ErrorCode, SError};
use s_island::notify::NoticeKind;
use s_orchestrator::engine::{
    Detail, Diff, Event, ExecPlan, Overview, ReviewCenter, StopPlan, WorkspacePlan, team_templates,
};
use s_orchestrator::*;
use serde::Serialize;
use specta::Type;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

pub const EV_ORCH: &str = "orch://event";

fn err(e: OrchError) -> SError {
    let k = e.key();
    match e {
        OrchError::Invalid(f) => SError::invalid(&k, &f),
        OrchError::NotFound => SError::new(ErrorCode::NotFound, &k),
        OrchError::NotAllowed(_) => SError::new(ErrorCode::Forbidden, &k),
        OrchError::Unsupported(_) | OrchError::Failed(_) | OrchError::Limit(_) => {
            SError::new(ErrorCode::Unavailable, &k)
        }
        OrchError::Stale | OrchError::Token | OrchError::Expired => {
            SError::new(ErrorCode::ConfirmationInvalid, &k)
        }
    }
}

struct ShellHost {
    app: AppHandle,
    work: PathBuf,
    fixture: Option<PathBuf>,
}

impl Host for ShellHost {
    fn project(&self, id: &str) -> Result<ProjectRepo, String> {
        let st = self.app.state::<AppState>();
        let r = st
            .projects
            .task_repo(id)
            .map_err(|_| "project".to_string())?;
        Ok(ProjectRepo {
            name: r.name,
            dir: r.dir,
            git: r.git,
        })
    }
    fn work_dir(&self) -> PathBuf {
        self.work.clone()
    }
    fn fixture(&self) -> Option<PathBuf> {
        self.fixture.clone()
    }
}

/// `data_dir`: S's data folder (test data folder in test mode). The fixture is honoured only in test mode and only
/// as an absolute `.exe` path (the engine vets it like any executable).
pub fn build(
    app: &AppHandle,
    db: Option<Arc<s_persistence::Db>>,
    data_dir: &std::path::Path,
    test_mode: bool,
) -> Arc<Engine> {
    let fixture = if test_mode {
        std::env::var_os("S_TEST_AI_FIXTURE")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    } else {
        None
    };
    let host = Arc::new(ShellHost {
        app: app.clone(),
        work: data_dir.join("ai-tasks"),
        fixture,
    });
    let a = app.clone();
    Engine::new(
        db,
        host,
        Arc::new(s_orchestrator::proc::Real),
        Arc::new(move |e: Event| on_event(&a, e)),
    )
}

fn on_event(app: &AppHandle, e: Event) {
    let Some(st) = app.try_state::<AppState>() else {
        return;
    };
    if e.kind != "activity" {
        st.audit.record("ai.task", &e.kind, e.state.as_str());
    }
    // S is exiting: the windows, Island and automation are going away; the record is already persisted and
    // audited, nothing else is delivered from the task's monitor thread.
    if st.quitting.load(std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    // the user's own cancel needs no notice; the notice policy (Island AI toggle, quiet hours, fullscreen) applies
    let notice = match e.kind.as_str() {
        "completed" => Some(NoticeKind::AiDone),
        "failed" | "interrupted" => Some(NoticeKind::AiFailed),
        "planned" => Some(NoticeKind::AiWaiting),
        _ => None,
    };
    if let Some(kind) = notice {
        // provider name only — never the task title, prompt or result on the compact Island
        st.desktop.control_notice(
            kind,
            &format!("orch:{}:{}", e.task, e.kind),
            e.provider.as_str(),
            None,
        );
        crate::remote_gw::forward(app, kind, e.provider.as_str());
    }
    if matches!(
        e.kind.as_str(),
        "created"
            | "started"
            | "completed"
            | "failed"
            | "cancelled"
            | "interrupted"
            | "queued"
            | "planned"
            | "waiting"
    ) {
        st.desktop.refresh();
        // Automation (Phase 09): typed orchestration events only; they can never start a task themselves
        let provider = match e.provider {
            ProviderId::Claude => Some(s_automation::model::AiProvider::Claude),
            ProviderId::Codex => Some(s_automation::model::AiProvider::Codex),
            _ => None,
        };
        if let (Some(event), Some(provider)) = (
            s_automation::model::AiTaskEventKind::parse(&e.kind),
            provider,
        ) {
            st.automation
                .event(s_automation::model::Event::AiTask { event, provider });
        }
    }
    if matches!(e.kind.as_str(), "started" | "completed" | "failed") && timeline_on(&st) {
        let at = s_persistence::now_ms();
        let _ = st.activity.ingest(s_activity::model::Ingest {
            kind: s_activity::model::IngestKind::AiTask,
            at,
            duration_ms: None,
            project_id: e.project_id.clone(),
            workspace_id: None,
            session_id: None,
            subject: format!("{}.{}", e.provider.as_str(), e.kind),
            dedup: format!("orch:{}:{}", e.task, e.kind),
        });
    }
    let _ = app.emit_to(MAIN, EV_ORCH, &e);
    let _ = app.emit_to(ISLAND, EV_ORCH, &e);
}

const KEY_TIMELINE: &str = "orch.timeline";

fn timeline_on(st: &AppState) -> bool {
    st.db
        .as_ref()
        .and_then(|d| d.meta_get(KEY_TIMELINE).ok().flatten())
        .is_some_and(|v| v == "true")
}

fn orch(state: &tauri::State<'_, AppState>) -> Arc<Engine> {
    state.orch.clone()
}

async fn blocking<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> Result<R, SError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| SError::internal("errors.system.worker"))
}

fn valid_task_id(id: &str) -> Result<(), SError> {
    if valid_id(id, "tk") {
        Ok(())
    } else {
        Err(SError::invalid("errors.orch.invalid", "id"))
    }
}

// ── READ_ONLY ──

#[tauri::command]
#[specta::specta]
pub async fn orch_get_overview(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<Overview, SError> {
    only(&window, &[MAIN])?;
    let e = orch(&state);
    blocking(move || e.overview()).await
}

/// The Island's compact view: counts and states only (no titles, prompts or results).
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiTaskBrief")]
pub struct Brief {
    pub id: String,
    pub provider: ProviderId,
    pub state: TaskState,
    pub dept: Option<s_ai::model::AiDept>,
    pub started_at: Option<f64>,
    pub waiting: Option<String>,
    pub cancel_requested: bool,
}

#[tauri::command]
#[specta::specta]
pub fn orch_get_briefs(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<Vec<Brief>, SError> {
    only(&window, &[MAIN, ISLAND])?;
    Ok(briefs(&state))
}

pub fn briefs(st: &AppState) -> Vec<Brief> {
    let mut v: Vec<Brief> = st
        .orch
        .open_tasks()
        .into_iter()
        .filter(|t| {
            t.state.live() || t.state.pending_run() || t.state == TaskState::AwaitingApproval
        })
        .map(|t| Brief {
            id: t.id,
            provider: t.provider,
            state: t.state,
            dept: t.dept,
            started_at: t.started_at,
            waiting: t.waiting,
            cancel_requested: t.cancel_requested,
        })
        .collect();
    v.truncate(8);
    v
}

#[tauri::command]
#[specta::specta]
pub async fn orch_get_task(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<Detail, SError> {
    only(&window, &[MAIN])?;
    valid_task_id(&id)?;
    let e = orch(&state);
    blocking(move || e.detail(&id)).await?.map_err(err)
}

#[tauri::command]
#[specta::specta]
pub async fn orch_get_review(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<ReviewCenter, SError> {
    only(&window, &[MAIN])?;
    let e = orch(&state);
    blocking(move || e.review_center()).await
}

#[tauri::command]
#[specta::specta]
pub async fn orch_get_diff(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<Diff, SError> {
    only(&window, &[MAIN])?;
    valid_task_id(&id)?;
    let e = orch(&state);
    blocking(move || e.diff(&id)).await?.map_err(err)
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiRegistry")]
pub struct Registry {
    pub agents: Vec<Agent>,
    pub teams: Vec<Team>,
    pub templates: Vec<Team>,
    pub timeline: bool,
}

#[tauri::command]
#[specta::specta]
pub fn orch_list_registry(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<Registry, SError> {
    only(&window, &[MAIN])?;
    Ok(Registry {
        agents: state.orch.agents(),
        teams: state.orch.teams(),
        templates: team_templates(),
        timeline: timeline_on(&state),
    })
}

// ── LOW_RISK: S's own records (nothing is sent to any provider) ──

#[tauri::command]
#[specta::specta]
pub async fn orch_set_draft(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    draft: Draft,
) -> Result<Task, SError> {
    only(&window, &[MAIN])?;
    let e = orch(&state);
    blocking(move || e.save_draft(draft, Origin::User))
        .await?
        .map_err(err)
}

#[tauri::command]
#[specta::specta]
pub fn orch_delete_task(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    valid_task_id(&id)?;
    state.orch.delete_draft(&id).map_err(err)
}

#[tauri::command]
#[specta::specta]
pub fn orch_create_copy(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    id: String,
    resume: bool,
) -> Result<Task, SError> {
    only(&window, &[MAIN])?;
    valid_task_id(&id)?;
    state.orch.recreate(&id, resume).map_err(err)
}

#[tauri::command]
#[specta::specta]
pub fn orch_set_agent(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    agent: Agent,
) -> Result<Agent, SError> {
    only(&window, &[MAIN])?;
    state.orch.save_agent(agent).map_err(err)
}

#[tauri::command]
#[specta::specta]
pub fn orch_delete_agent(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    if !valid_id(&id, "ag") {
        return Err(SError::invalid("errors.orch.invalid", "id"));
    }
    state.orch.remove_agent(&id).map_err(err)
}

#[tauri::command]
#[specta::specta]
pub fn orch_set_team(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    team: Team,
) -> Result<Team, SError> {
    only(&window, &[MAIN])?;
    state.orch.save_team(team).map_err(err)
}

#[tauri::command]
#[specta::specta]
pub fn orch_delete_team(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    if !valid_id(&id, "tm") {
        return Err(SError::invalid("errors.orch.invalid", "id"));
    }
    state.orch.remove_team(&id).map_err(err)
}

/// Drafts for a team's roles (read-only, nothing runs until a plan is approved).
#[tauri::command]
#[specta::specta]
pub async fn orch_create_team_drafts(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    team: String,
    objective: String,
    project: Option<String>,
    sequential: bool,
) -> Result<Vec<Task>, SError> {
    only(&window, &[MAIN])?;
    if !valid_id(&team, "tm") {
        return Err(SError::invalid("errors.orch.invalid", "team"));
    }
    let e = orch(&state);
    blocking(move || e.team_drafts(&team, &objective, project, sequential, Origin::User))
        .await?
        .map_err(err)
}

#[tauri::command]
#[specta::specta]
pub fn orch_set_review(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    id: String,
    review: ReviewState,
) -> Result<Task, SError> {
    only(&window, &[MAIN])?;
    valid_task_id(&id)?;
    state.orch.set_review(&id, review).map_err(err)
}

/// The user's Start on a manual gate (the task was already approved inside its plan).
#[tauri::command]
#[specta::specta]
pub fn orch_start_gated(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<Task, SError> {
    only(&window, &[MAIN])?;
    valid_task_id(&id)?;
    state.orch.release(&id).map_err(err)
}

#[tauri::command]
#[specta::specta]
pub fn orch_set_settings(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    settings: Settings,
    timeline: bool,
) -> Result<Settings, SError> {
    only(&window, &[MAIN])?;
    let s = state.orch.set_settings(settings).map_err(err)?;
    if let Some(db) = &state.db {
        let _ = db.meta_set(KEY_TIMELINE, if timeline { "true" } else { "false" });
    }
    Ok(s)
}

/// Resume dispatching to a provider that was paused after a real rate-limit / sign-in error.
#[tauri::command]
#[specta::specta]
pub fn orch_resume_provider(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    provider: ProviderId,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    state.orch.unpause(provider);
    Ok(())
}

/// Graceful cancel (safe direction): a queued task never starts; a running one gets Ctrl+C.
#[tauri::command]
#[specta::specta]
pub fn orch_cancel_task(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<Task, SError> {
    only(&window, &[MAIN, ISLAND])?;
    valid_task_id(&id)?;
    state.orch.cancel(&id).map_err(err)
}

/// Select a changed file of a finished task in File Explorer (index into S's verified list; the path is resolved
/// and scoped to the task worktree by the engine, then opened with the existing safe `reveal`).
#[tauri::command]
#[specta::specta]
pub async fn orch_open_file(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    id: String,
    index: u32,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    valid_task_id(&id)?;
    let e = orch(&state);
    blocking(move || {
        let p = e.changed_file_path(&id, index as usize).map_err(err)?;
        let parent = p
            .parent()
            .map(|x| x.to_path_buf())
            .ok_or_else(|| SError::new(ErrorCode::NotFound, "orch.e.notFound"))?;
        let sp = s_security::scope::ScopedPath::new(&p, &[parent])
            .map_err(|_| SError::new(ErrorCode::NotFound, "orch.e.notFound"))?;
        s_security::launch::reveal(&sp, false).map_err(|_| SError::unavailable("orch.e.openFailed"))
    })
    .await?
}

// ── CONFIRMATION_REQUIRED (plan → token → execute) ──

#[tauri::command]
#[specta::specta]
pub async fn orch_plan_tasks(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
) -> Result<ExecPlan, SError> {
    only(&window, &[MAIN])?;
    if ids.is_empty() || ids.len() > s_orchestrator::dag::PLAN_MAX {
        return Err(SError::invalid("errors.orch.invalid", "ids"));
    }
    for id in &ids {
        valid_task_id(id)?;
    }
    let e = orch(&state);
    blocking(move || e.plan(&ids, Origin::User))
        .await?
        .map_err(err)
}

/// Redeem a plan token (single use) — the user's own click on the plan preview.
#[tauri::command]
#[specta::specta]
pub async fn orch_execute_tasks(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    token: String,
) -> Result<Vec<Task>, SError> {
    only(&window, &[MAIN])?;
    let e = orch(&state);
    blocking(move || e.execute(&token)).await?.map_err(err)
}

#[tauri::command]
#[specta::specta]
pub fn orch_reject_plan(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    token: String,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    state.orch.reject(&token);
    state.orch.reject_stop(&token);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn orch_plan_workspace(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<WorkspacePlan, SError> {
    only(&window, &[MAIN])?;
    valid_task_id(&id)?;
    let e = orch(&state);
    blocking(move || e.plan_workspace(&id)).await?.map_err(err)
}

#[tauri::command]
#[specta::specta]
pub async fn orch_execute_workspace(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    token: String,
) -> Result<Task, SError> {
    only(&window, &[MAIN])?;
    let e = orch(&state);
    blocking(move || e.prepare_workspace(&token))
        .await?
        .map_err(err)
}

#[tauri::command]
#[specta::specta]
pub fn orch_plan_stop(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<StopPlan, SError> {
    only(&window, &[MAIN])?;
    valid_task_id(&id)?;
    state.orch.plan_stop(&id).map_err(err)
}

#[tauri::command]
#[specta::specta]
pub fn orch_execute_stop(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    token: String,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    state.orch.stop(&token).map_err(err)
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiClearPlan")]
pub struct ClearPlan {
    pub token: String,
    pub count: u32,
}

#[tauri::command]
#[specta::specta]
pub fn orch_plan_clear(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<ClearPlan, SError> {
    only(&window, &[MAIN])?;
    let (token, n) = state.orch.plan_clear();
    Ok(ClearPlan {
        token,
        count: n as u32,
    })
}

#[tauri::command]
#[specta::specta]
pub fn orch_execute_clear(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    token: String,
) -> Result<u32, SError> {
    only(&window, &[MAIN])?;
    state
        .orch
        .execute_clear(&token)
        .map(|n| n as u32)
        .map_err(err)
}

/// Unit tests of other shell modules: an engine with no projects, no database and nothing to run.
#[cfg(test)]
pub fn inert() -> Arc<Engine> {
    struct NoHost;
    impl Host for NoHost {
        fn project(&self, _: &str) -> Result<ProjectRepo, String> {
            Err("project".into())
        }
        fn work_dir(&self) -> PathBuf {
            std::env::temp_dir().join("s-test-orch-inert")
        }
        fn fixture(&self) -> Option<PathBuf> {
            None
        }
    }
    Engine::new(
        None,
        Arc::new(NoHost),
        Arc::new(s_orchestrator::proc::Real),
        Arc::new(|_| {}),
    )
}
