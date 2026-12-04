//! Phase 10 Timeline & Focus commands (IPC_CONTRACTS §17). Risk labels: `commands::COMMAND_RISK`.
//! - Every input is typed and re-validated in `s-activity` (ranges, ids, day keys, text, bounds); no path, URL,
//!   SQL or free text reaches a query except bounded, control-character-free search text and notes.
//! - Focus timing lives in the native engine; these commands only request validated transitions.
//! - Enabling the optional app observer and clearing history are two-step (`plan_*` → single-use token →
//!   `execute_*`). Turning the observer off is always one step.
//! - Nothing here is written to logs or the audit trail beyond ids and outcomes (no notes, no subjects).
use crate::state::AppState;
use s_activity::ActError;
use s_activity::model::*;
use s_core::{ErrorCode, SError};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

pub const EV_FOCUS: &str = "focus://changed";
pub const EV_ACTIVITY: &str = "activity://changed";

pub fn map(e: ActError) -> SError {
    match e {
        ActError::Invalid(f) => SError::invalid("errors.activity.invalid", f),
        ActError::NotFound => SError::new(ErrorCode::NotFound, "errors.activity.notFound"),
        ActError::Busy => SError::new(ErrorCode::Unavailable, "errors.focus.busy"),
        ActError::State => SError::new(ErrorCode::InvalidInput, "errors.focus.state"),
        ActError::Confirm(_) => SError::new(
            ErrorCode::ConfirmationInvalid,
            "errors.activity.confirmInvalid",
        ),
        ActError::Unavailable => SError::unavailable("errors.activity.noDatabase"),
        ActError::Storage => SError::internal("errors.activity.db"),
        ActError::Unsupported => SError::unavailable("errors.activity.unsupported"),
    }
}

fn act(state: &State<'_, AppState>) -> Arc<s_activity::Activity> {
    state.activity.clone()
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, SError> + Send + 'static,
) -> Result<T, SError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| SError::internal("errors.system.worker"))?
}

/// Focus transitions are announced to the UI (status refresh) after they happen.
pub fn notify_focus(app: &AppHandle) {
    let _ = app.emit(EV_FOCUS, ());
}

// ── READ_ONLY ──

#[tauri::command]
#[specta::specta]
pub fn focus_get_status(state: State<'_, AppState>) -> FocusStatus {
    act(&state).focus.status()
}

#[tauri::command]
#[specta::specta]
pub async fn focus_list_sessions(
    state: State<'_, AppState>,
    query: SessionQuery,
) -> Result<Vec<FocusSession>, SError> {
    let a = act(&state);
    blocking(move || a.sessions(&query).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn focus_get_session(
    state: State<'_, AppState>,
    id: String,
) -> Result<FocusSession, SError> {
    let a = act(&state);
    blocking(move || a.session(&id).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn focus_list_plans(
    state: State<'_, AppState>,
    day: String,
) -> Result<Vec<Plan>, SError> {
    let a = act(&state);
    blocking(move || a.plans(&day).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn activity_get_timeline(
    state: State<'_, AppState>,
    query: TimelineQuery,
) -> Result<TimelineResult, SError> {
    let a = act(&state);
    blocking(move || a.timeline(&query).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn activity_get_summary(
    state: State<'_, AppState>,
    query: SummaryQuery,
) -> Result<Vec<BucketSummary>, SError> {
    let a = act(&state);
    blocking(move || a.summary(&query).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn activity_get_settings(state: State<'_, AppState>) -> Result<Settings, SError> {
    let a = act(&state);
    blocking(move || a.settings().map_err(map)).await
}

/// Preview of the optional app observer (what is and is never recorded) + a single-use consent token.
#[tauri::command]
#[specta::specta]
pub fn activity_plan_app_tracking(state: State<'_, AppState>) -> TrackingPlan {
    act(&state).plan_app_tracking()
}

/// Preview of a history clear (exact row counts) + a single-use token.
#[tauri::command]
#[specta::specta]
pub async fn activity_plan_clear(
    state: State<'_, AppState>,
    input: ClearInput,
) -> Result<ClearPlan, SError> {
    let a = act(&state);
    blocking(move || a.plan_clear(&input).map_err(map)).await
}

// ── LOW_RISK (S's own state only) ──

fn focus_result(app: &AppHandle, r: Result<FocusStatus, ActError>) -> Result<FocusStatus, SError> {
    let r = r.map_err(map);
    if r.is_ok() {
        notify_focus(app);
    }
    r
}

#[tauri::command]
#[specta::specta]
pub fn focus_start_session(
    app: AppHandle,
    state: State<'_, AppState>,
    input: StartInput,
) -> Result<FocusStatus, SError> {
    focus_result(&app, act(&state).start_focus(&input))
}

#[tauri::command]
#[specta::specta]
pub fn focus_pause_session(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<FocusStatus, SError> {
    focus_result(&app, act(&state).focus.pause().map_err(Into::into))
}

#[tauri::command]
#[specta::specta]
pub fn focus_resume_session(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<FocusStatus, SError> {
    focus_result(&app, act(&state).focus.resume().map_err(Into::into))
}

/// End the work block early (`cancelled`; observed time is kept).
#[tauri::command]
#[specta::specta]
pub fn focus_cancel_session(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<FocusStatus, SError> {
    focus_result(&app, act(&state).focus.stop().map_err(Into::into))
}

#[tauri::command]
#[specta::specta]
pub fn focus_complete_session(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<FocusStatus, SError> {
    focus_result(&app, act(&state).focus.complete().map_err(Into::into))
}

#[tauri::command]
#[specta::specta]
pub fn focus_extend_session(
    app: AppHandle,
    state: State<'_, AppState>,
    minutes: u32,
) -> Result<FocusStatus, SError> {
    focus_result(&app, act(&state).focus.extend(minutes).map_err(Into::into))
}

#[tauri::command]
#[specta::specta]
pub fn focus_start_break(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<FocusStatus, SError> {
    focus_result(&app, act(&state).focus.start_break().map_err(Into::into))
}

#[tauri::command]
#[specta::specta]
pub fn focus_skip_break(app: AppHandle, state: State<'_, AppState>) -> Result<FocusStatus, SError> {
    focus_result(&app, act(&state).focus.skip_break().map_err(Into::into))
}

#[tauri::command]
#[specta::specta]
pub fn focus_set_note(
    state: State<'_, AppState>,
    session_id: String,
    note: String,
) -> Result<(), SError> {
    act(&state)
        .focus
        .set_note(&session_id, &note)
        .map_err(|e| map(e.into()))
}

/// Daily Focus goal for one local day (None = back to the default goal).
#[tauri::command]
#[specta::specta]
pub async fn focus_set_goal(
    state: State<'_, AppState>,
    day: String,
    minutes: Option<u32>,
) -> Result<(), SError> {
    let a = act(&state);
    blocking(move || a.set_goal(&day, minutes).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn focus_save_plan(state: State<'_, AppState>, input: PlanInput) -> Result<Plan, SError> {
    let a = act(&state);
    blocking(move || a.save_plan(&input).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn focus_set_plan_state(
    state: State<'_, AppState>,
    id: String,
    plan_state: PlanState,
) -> Result<Plan, SError> {
    let a = act(&state);
    blocking(move || a.set_plan_state(&id, plan_state).map_err(map)).await
}

/// Removes one of S's own plan records (nothing outside S).
#[tauri::command]
#[specta::specta]
pub async fn focus_delete_plan(state: State<'_, AppState>, id: String) -> Result<(), SError> {
    let a = act(&state);
    blocking(move || a.delete_plan(&id).map_err(map)).await
}

/// Retention days, default daily goal, or turning the app observer OFF (turning it on needs consent).
#[tauri::command]
#[specta::specta]
pub async fn activity_set_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    patch: SettingsPatch,
) -> Result<Settings, SError> {
    let a = act(&state);
    let r = blocking(move || a.set_settings(&patch).map_err(map)).await;
    if r.is_ok() {
        let _ = app.emit(EV_ACTIVITY, ());
    }
    r
}

// ── CONFIRMATION_REQUIRED ──

#[tauri::command]
#[specta::specta]
pub async fn activity_execute_app_tracking(
    app: AppHandle,
    state: State<'_, AppState>,
    token: String,
) -> Result<Settings, SError> {
    let a = act(&state);
    let audit = state.audit.clone();
    let r = blocking(move || a.execute_app_tracking(&token).map_err(map)).await;
    audit.record(
        "activity.appTracking",
        "on",
        if r.is_ok() { "ok" } else { "refused" },
    );
    if r.is_ok() {
        let _ = app.emit(EV_ACTIVITY, ());
    }
    r
}

#[tauri::command]
#[specta::specta]
pub async fn activity_execute_clear(
    app: AppHandle,
    state: State<'_, AppState>,
    token: String,
) -> Result<Counts, SError> {
    let a = act(&state);
    let audit = state.audit.clone();
    let r = blocking(move || a.execute_clear(&token).map_err(map)).await;
    audit.record(
        "activity.clear",
        "history",
        if r.is_ok() { "ok" } else { "refused" },
    );
    if r.is_ok() {
        let _ = app.emit(EV_ACTIVITY, ());
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_map_to_safe_keys() {
        for e in [
            ActError::Invalid("from"),
            ActError::NotFound,
            ActError::Busy,
            ActError::State,
            ActError::Confirm(s_security::confirm::ConfirmError::Unknown),
            ActError::Unavailable,
            ActError::Storage,
            ActError::Unsupported,
        ] {
            let s = map(e);
            assert!(
                s.message_key.starts_with("errors.activity.")
                    || s.message_key.starts_with("errors.focus."),
                "{}",
                s.message_key
            );
        }
        assert_eq!(
            map(ActError::Confirm(
                s_security::confirm::ConfirmError::Expired
            ))
            .code,
            ErrorCode::ConfirmationInvalid
        );
    }
}
