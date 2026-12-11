//! Phase 05 workspace commands (IPC_CONTRACTS §2). Thin shell: input checks here, rules in `s-workspaces`,
//! `s-window` and `s-security`. Risk labels: `commands::COMMAND_RISK`.
//! - No command accepts an executable path, a command line, a window handle or a raw PID. Apps are a closed enum
//!   or an S-issued `c…` id; windows are S-issued temporary tokens (validated against HWND + PID + process start).
//! - Launching / arranging needs a server-side plan and its single-use token (`workspaces_plan_*` →
//!   `workspaces_execute`); the frontend cannot build or change a plan.
//! - User-selected executables come only from the native file dialog and need a second confirmation.
use crate::state::AppState;
use s_core::{ErrorCode, SError};
use s_security::apps::AppError;
use s_security::confirm::ConfirmError;
use s_window::layout::{Preset, PresetSlot};
use s_workspaces::engine::{Engine, EngineError};
use s_workspaces::model::*;
use serde::Serialize;
use specta::Type;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

pub const EV_PROGRESS: &str = "workspaces://progress";

pub fn check_id(id: &str) -> Result<(), SError> {
    if valid_workspace_id(id) {
        Ok(())
    } else {
        Err(SError::invalid("errors.input.not_allowed", "id"))
    }
}
fn check_name(name: &str) -> Result<(), SError> {
    if name.trim().is_empty() || name.len() > NAME_MAX || name.chars().any(char::is_control) {
        Err(SError::invalid("errors.workspaces.name", "name"))
    } else {
        Ok(())
    }
}

pub fn map(e: EngineError) -> SError {
    match e {
        EngineError::NotFound => SError::new(ErrorCode::NotFound, "errors.workspaces.notFound"),
        EngineError::Corrupt => SError::new(ErrorCode::Unavailable, "errors.workspaces.corrupt"),
        EngineError::Invalid(k) => SError::new(ErrorCode::InvalidInput, k),
        EngineError::Busy => SError::new(ErrorCode::Unavailable, "errors.workspaces.busy"),
        EngineError::NoDatabase => SError::unavailable("errors.workspaces.noDatabase"),
        EngineError::Db => SError::internal("errors.workspaces.db"),
        EngineError::Confirm(ConfirmError::Expired) => SError::new(
            ErrorCode::ConfirmationInvalid,
            "errors.workspaces.confirmExpired",
        ),
        EngineError::Confirm(_) => SError::new(
            ErrorCode::ConfirmationInvalid,
            "errors.workspaces.confirmInvalid",
        ),
        EngineError::Stale(k) => SError::new(ErrorCode::ConfirmationInvalid, k),
        EngineError::NoMonitor => SError::unavailable("errors.workspaces.noMonitor"),
        EngineError::Window(w) => SError::new(
            match w {
                s_window::WinError::PermissionDenied => ErrorCode::PermissionRequired,
                s_window::WinError::Gone | s_window::WinError::Reused => ErrorCode::NotFound,
                _ => ErrorCode::Unavailable,
            },
            s_workspaces::engine::win_reason(w),
        ),
        EngineError::App(a) => SError::new(
            match a {
                AppError::Forbidden | AppError::Reparse => ErrorCode::Forbidden,
                AppError::NotFound => ErrorCode::NotFound,
                _ => ErrorCode::InvalidInput,
            },
            match a {
                AppError::NotFound => "errors.workspaces.appFile.notFound",
                AppError::NotExecutable => "errors.workspaces.appFile.notExe",
                AppError::Forbidden => "errors.workspaces.appFile.forbidden",
                AppError::Reparse => "errors.workspaces.appFile.reparse",
                AppError::Changed => "errors.workspaces.appFile.changed",
            },
        ),
    }
}

fn engine(state: &State<'_, AppState>) -> Arc<Engine> {
    state.workspaces.clone()
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, SError> + Send + 'static,
) -> Result<T, SError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| SError::internal("errors.system.worker"))?
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AppCandidate {
    /// confirm with `workspaces_add_app` within 120 s
    pub token: String,
    pub name: String,
    /// shortened for display only
    pub location: String,
}

// ── READ_ONLY ──
#[tauri::command]
#[specta::specta]
pub fn workspaces_list(state: State<'_, AppState>) -> Result<Vec<Workspace>, SError> {
    engine(&state).list().map_err(map)
}

#[tauri::command]
#[specta::specta]
pub fn workspaces_get(state: State<'_, AppState>, id: String) -> Result<Workspace, SError> {
    check_id(&id)?;
    engine(&state).get(&id).map_err(map)
}

#[tauri::command]
#[specta::specta]
pub async fn workspaces_list_templates(
    state: State<'_, AppState>,
) -> Result<Vec<Template>, SError> {
    let e = engine(&state);
    blocking(move || Ok(e.templates())).await
}

/// Known apps (installed or not — never "available" unless resolved) and registered user-selected apps.
#[tauri::command]
#[specta::specta]
pub async fn workspaces_list_apps(
    state: State<'_, AppState>,
) -> Result<Vec<RegisteredApp>, SError> {
    let e = engine(&state);
    blocking(move || Ok(e.apps())).await
}

#[tauri::command]
#[specta::specta]
pub fn workspaces_get_topology(state: State<'_, AppState>) -> Topology {
    engine(&state).topology()
}

#[tauri::command]
#[specta::specta]
pub fn workspaces_preset_slots(
    state: State<'_, AppState>,
    preset: Preset,
    monitor: u32,
) -> Result<Vec<PresetSlot>, SError> {
    if monitor > 15 {
        return Err(SError::invalid("errors.input.out_of_range", "monitor"));
    }
    Ok(engine(&state).preset_slots(preset, monitor))
}

/// Visible app windows (no titles, no content), each with a temporary token. On demand only — no polling worker.
#[tauri::command]
#[specta::specta]
pub async fn workspaces_list_windows(
    state: State<'_, AppState>,
) -> Result<Vec<WindowInfo>, SError> {
    let e = engine(&state);
    blocking(move || Ok(e.windows())).await
}

#[tauri::command]
#[specta::specta]
pub fn workspaces_get_status(state: State<'_, AppState>) -> Option<ActivationStatus> {
    engine(&state).status()
}

#[tauri::command]
#[specta::specta]
pub fn workspaces_list_snapshots(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<Snapshot>, SError> {
    check_id(&id)?;
    engine(&state).snapshots(&id).map_err(map)
}

/// S's own activation history (Timeline adapter); `id = None` = all workspaces.
#[tauri::command]
#[specta::specta]
pub fn workspaces_list_history(
    state: State<'_, AppState>,
    id: Option<String>,
    limit: u32,
) -> Result<Vec<ActivationRecord>, SError> {
    if let Some(i) = &id {
        check_id(i)?;
    }
    engine(&state)
        .history(id.as_deref(), limit.clamp(1, 200))
        .map_err(map)
}

/// Build the activation plan (nothing is started or moved) and return it with a single-use confirmation token.
#[tauri::command]
#[specta::specta]
pub async fn workspaces_plan_activation(
    state: State<'_, AppState>,
    id: String,
) -> Result<ActivationPlan, SError> {
    check_id(&id)?;
    let e = engine(&state);
    blocking(move || e.plan_activation(&id).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn workspaces_plan_restore(
    state: State<'_, AppState>,
    snapshot_id: u32,
    launch_missing: bool,
) -> Result<ActivationPlan, SError> {
    if snapshot_id == 0 {
        return Err(SError::invalid("errors.input.out_of_range", "snapshotId"));
    }
    let e = engine(&state);
    blocking(move || {
        e.plan_restore(i64::from(snapshot_id), launch_missing)
            .map_err(map)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub fn workspaces_discard_plan(state: State<'_, AppState>, token: String) {
    if s_security::confirm::valid_token(&token) {
        engine(&state).discard_plan(&token);
    }
}

// ── LOW_RISK (S's own records; audited where it matters) ──
#[tauri::command]
#[specta::specta]
pub fn workspaces_save(
    state: State<'_, AppState>,
    id: Option<String>,
    input: WorkspaceInput,
    revision: Option<u32>,
) -> Result<String, SError> {
    if let Some(i) = &id {
        check_id(i)?;
    }
    engine(&state)
        .save(id.as_deref(), input, revision)
        .map_err(map)
}

#[tauri::command]
#[specta::specta]
pub fn workspaces_set_flags(
    state: State<'_, AppState>,
    id: String,
    flags: WorkspaceFlags,
) -> Result<(), SError> {
    check_id(&id)?;
    engine(&state).set_flags(&id, flags).map_err(map)
}

#[tauri::command]
#[specta::specta]
pub fn workspaces_duplicate(
    state: State<'_, AppState>,
    id: String,
    name: String,
) -> Result<String, SError> {
    check_id(&id)?;
    check_name(&name)?;
    engine(&state).duplicate(&id, &name).map_err(map)
}

/// Delete S's workspace record (with its snapshots and S's activation history). Apps, projects and files stay.
#[tauri::command]
#[specta::specta]
pub fn workspaces_delete(state: State<'_, AppState>, id: String) -> Result<(), SError> {
    check_id(&id)?;
    engine(&state).delete(&id).map_err(map)?;
    state.audit.record("workspaces.delete", &id, "record only");
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn workspaces_create_from_template(
    state: State<'_, AppState>,
    room: Room,
    name: String,
    project_id: Option<String>,
) -> Result<String, SError> {
    check_name(&name)?;
    if project_id
        .as_deref()
        .is_some_and(|p| !s_workspaces::spec::valid_project_id(p))
    {
        return Err(SError::invalid("errors.input.not_allowed", "projectId"));
    }
    let e = engine(&state);
    blocking(move || e.create_from_template(room, &name, project_id).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn workspaces_snapshot_save(
    state: State<'_, AppState>,
    id: String,
    name: String,
    picks: Vec<SnapPick>,
) -> Result<u32, SError> {
    check_id(&id)?;
    check_name(&name)?;
    if picks.len() > MAX_APPS
        || picks
            .iter()
            .any(|p| !s_workspaces::registry::valid_window_token(&p.window))
    {
        return Err(SError::invalid("errors.workspaces.window", "picks"));
    }
    let e = engine(&state);
    blocking(move || e.snapshot_save(&id, &name, picks).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub fn workspaces_snapshot_delete(
    state: State<'_, AppState>,
    snapshot_id: u32,
) -> Result<(), SError> {
    if snapshot_id == 0 {
        return Err(SError::invalid("errors.input.out_of_range", "snapshotId"));
    }
    engine(&state)
        .snapshot_delete(i64::from(snapshot_id))
        .map_err(map)
}

/// Stop the running activation after the current step (started apps are not closed).
#[tauri::command]
#[specta::specta]
pub fn workspaces_cancel(state: State<'_, AppState>) -> bool {
    engine(&state).cancel()
}

/// Open the native file dialog (executables only). Returns a candidate that must be confirmed; `None` = cancelled.
#[tauri::command]
#[specta::specta]
pub async fn workspaces_pick_app(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<AppCandidate>, SError> {
    let e = engine(&state);
    let owner = app
        .get_webview_window(crate::lifecycle::MAIN)
        .and_then(|w| w.hwnd().ok())
        .map(|h| h.0 as isize);
    let title = match crate::state::lock(&state.prefs)["lang"].as_str() {
        Some("en") => "Choose an application",
        _ => "Uygulama seç",
    }
    .to_string();
    let picked = blocking(move || {
        crate::picker::pick_exe(owner, &title)
            .map_err(|_| SError::internal("errors.projects.picker"))
    })
    .await?;
    let Some(path) = picked else { return Ok(None) };
    blocking(move || {
        let (token, name, location) = e.plan_add_app(&path).map_err(map)?;
        Ok(Some(AppCandidate {
            token,
            name,
            location,
        }))
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub fn workspaces_remove_app(state: State<'_, AppState>, id: String) -> Result<(), SError> {
    if !valid_custom_id(&id) {
        return Err(SError::invalid("errors.input.not_allowed", "id"));
    }
    engine(&state).remove_app(&id).map_err(map)
}

// ── CONFIRMATION_REQUIRED ──
/// Register the user-selected executable the user just confirmed (token from `workspaces_pick_app`).
#[tauri::command]
#[specta::specta]
pub fn workspaces_add_app(state: State<'_, AppState>, token: String) -> Result<AppRef, SError> {
    engine(&state).execute_add_app(&token).map_err(map)
}

/// Execute a confirmed plan: launch, wait for windows, arrange. Progress: `workspaces://progress`.
#[tauri::command]
#[specta::specta]
pub fn workspaces_execute(
    app: AppHandle,
    state: State<'_, AppState>,
    confirmation: Confirmation,
) -> Result<u32, SError> {
    if confirmation.choices.len() > MAX_APPS || confirmation.approved_ai.len() > MAX_APPS {
        return Err(SError::invalid("errors.input.out_of_range", "confirmation"));
    }
    let auto = state.automation.clone();
    let reported = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let notify: s_workspaces::engine::Notify = Arc::new(move |s: &ActivationStatus| {
        let _ = app.emit(EV_PROGRESS, s.clone());
        // Phase 09 trigger: the activation result, once
        let ok = match s.state {
            WsState::Active | WsState::PartiallyActive => true,
            WsState::Failed | WsState::Cancelled => false,
            _ => return,
        };
        if !reported.swap(true, std::sync::atomic::Ordering::SeqCst) {
            auto.event(s_automation::model::Event::WorkspaceActivated {
                workspace_id: s.workspace_id.clone(),
                ok,
            });
        }
    });
    engine(&state).execute(confirmation, notify).map_err(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_tokens_and_inputs_are_strict() {
        assert!(check_id("w0123456789abcdef").is_ok());
        for bad in [
            "",
            "p0123456789abcdef",
            "w0123456789ABCDEF",
            "../w",
            "w0123456789abcdef0",
        ] {
            assert!(check_id(bad).is_err(), "{bad}");
        }
        assert!(check_name("Geliştirme").is_ok());
        assert!(check_name("a\u{0}b").is_err() && check_name(" ").is_err());
        // a confirmation can only carry a token, choices by index and AI step indices — never a plan or a path
        assert!(
            serde_json::from_str::<Confirmation>(r#"{"token":"x","choices":[],"approvedAi":[]}"#)
                .is_ok()
        );
        for bad in [
            r#"{"token":"x","choices":[],"approvedAi":[],"steps":[]}"#,
            r#"{"token":"x","choices":[{"idx":0,"window":"h1","hwnd":123}],"approvedAi":[]}"#,
            r#"{"token":"x","choices":[],"approvedAi":[],"exe":"C:\\Windows\\System32\\cmd.exe"}"#,
        ] {
            assert!(serde_json::from_str::<Confirmation>(bad).is_err(), "{bad}");
        }
        // apps are a closed set or an S id; free text never deserialises into a known app
        assert!(serde_json::from_str::<AppRef>(r#"{"kind":"known","id":"vsCode"}"#).is_ok());
        for bad in [
            r#"{"kind":"known","id":"cmd"}"#,
            r#"{"kind":"path","id":"C:\\x.exe"}"#,
            r#""C:\\x.exe""#,
        ] {
            assert!(serde_json::from_str::<AppRef>(bad).is_err(), "{bad}");
        }
        assert!(
            serde_json::from_str::<SnapPick>(
                r#"{"window":"h0","app":{"kind":"known","id":"edge"},"hwnd":1}"#
            )
            .is_err()
        );
        assert!(serde_json::from_str::<WorkspaceInput>(r#"{"name":"a","description":"","category":"study","projectId":null,"spec":{"v":1,"apps":[],"preset":null,"focus":{"start":false,"minutes":25}},"command":"x"}"#).is_err());
    }
}
