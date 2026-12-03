//! Phase 07 AI Center commands (IPC_CONTRACTS §14). Thin shell: input checks here, rules in `s-ai`.
//! Risk labels: `commands::COMMAND_RISK`.
//! - No command accepts a path, a command line, a prompt or a URL. Providers, departments and actions are closed
//!   enums; sessions are S's own `ais-…` ids; hook changes are plan → single-use token (120 s) → execute.
//! - Events arrive only through the accept-only bridge (`s_ai::bridge`); nothing here starts a tool, sends a
//!   prompt or answers an approval. Launching a tool in a project reuses the audited `projects_open`.
use crate::state::AppState;
use s_ai::detect::ProcSample;
use s_ai::model::*;
use s_ai::{AiError, Engine};
use s_core::{ErrorCode, SError};
use s_security::confirm::ConfirmError;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, State};

pub const EV_CHANGED: &str = "ai://changed";

fn map(e: AiError) -> SError {
    match e {
        AiError::NotFound => SError::new(ErrorCode::NotFound, "errors.ai.notFound"),
        AiError::NoDatabase => SError::unavailable("errors.ai.noDatabase"),
        AiError::Invalid(k) => SError::new(ErrorCode::InvalidInput, k),
        AiError::HookFile => SError::new(ErrorCode::Unavailable, "errors.ai.hookFile"),
        AiError::Helper => SError::new(ErrorCode::Unavailable, "errors.ai.helper"),
        AiError::Changed => SError::new(ErrorCode::ConfirmationInvalid, "errors.ai.changed"),
        AiError::Io => SError::internal("errors.ai.io"),
        AiError::Db(_) => SError::internal("errors.ai.db"),
        AiError::Token(ConfirmError::Expired) => {
            SError::new(ErrorCode::ConfirmationInvalid, "errors.ai.confirmExpired")
        }
        AiError::Token(_) => {
            SError::new(ErrorCode::ConfirmationInvalid, "errors.ai.confirmInvalid")
        }
    }
}

fn engine(state: &State<'_, AppState>) -> Arc<Engine> {
    state.ai.clone()
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, SError> + Send + 'static,
) -> Result<T, SError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| SError::internal("errors.system.worker"))?
}

/// `ais-` + 16 lowercase hex.
pub fn check_session(id: &str) -> Result<(), SError> {
    let ok = id.len() == 20
        && id.starts_with("ais-")
        && id[4..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    if ok {
        Ok(())
    } else {
        Err(SError::invalid("errors.input.not_allowed", "session"))
    }
}

fn procs(state: &State<'_, AppState>) -> Option<Vec<ProcSample>> {
    state.system.runtime_snapshot().procs.map(|v| {
        v.into_iter()
            .map(|p| ProcSample {
                pid: p.pid,
                name: p.name,
                cpu: p.cpu,
                memory: p.private_ws,
            })
            .collect()
    })
}

/// Coalesce engine change notifications into at most one `ai://changed` event per 250 ms.
pub fn notifier(app: AppHandle) -> Box<dyn Fn() + Send + Sync> {
    let pending = Arc::new(AtomicBool::new(false));
    Box::new(move || {
        if pending.swap(true, Ordering::SeqCst) {
            return;
        }
        let app = app.clone();
        let pending = pending.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            pending.store(false, Ordering::SeqCst);
            let _ = app.emit(EV_CHANGED, ());
        });
    })
}

/// Providers, observed sessions, bridge and privacy status. Process figures appear only while the System
/// Engine samples processes (the AI Center subscribes while visible); otherwise they are unknown, never 0.
#[tauri::command]
#[specta::specta]
pub async fn ai_get_overview(state: State<'_, AppState>) -> Result<AiOverview, SError> {
    let e = engine(&state);
    let p = procs(&state);
    blocking(move || e.overview(p.as_deref()).map_err(map)).await
}

/// Re-check installations, hook files and (if connected) Ollama's fixed loopback endpoints.
#[tauri::command]
#[specta::specta]
pub async fn ai_refresh(state: State<'_, AppState>) -> Result<AiOverview, SError> {
    let e = engine(&state);
    let p = procs(&state);
    blocking(move || {
        e.refresh();
        e.ollama_refresh();
        e.overview(p.as_deref()).map_err(map)
    })
    .await
}

/// Activity stream, newest first (metadata only). `before` pages by event id; `session` filters.
#[tauri::command]
#[specta::specta]
pub async fn ai_list_events(
    state: State<'_, AppState>,
    before: Option<f64>,
    limit: u32,
    session: Option<String>,
) -> Result<Vec<AiEvent>, SError> {
    if !(1..=200).contains(&limit) {
        return Err(SError::invalid("errors.input.out_of_range", "limit"));
    }
    let before = match before {
        Some(b) if (1.0..=9.0e15).contains(&b) && b.fract() == 0.0 => Some(b as i64),
        Some(_) => return Err(SError::invalid("errors.input.out_of_range", "before")),
        None => None,
    };
    if let Some(s) = &session {
        check_session(s)?;
    }
    let e = engine(&state);
    blocking(move || e.events(before, limit, session.as_deref()).map_err(map)).await
}

/// Pause / resume accepting a provider's events (hooks stay as they are).
#[tauri::command]
#[specta::specta]
pub async fn ai_set_observe(
    state: State<'_, AppState>,
    provider: ProviderId,
    observe: bool,
) -> Result<(), SError> {
    let e = engine(&state);
    blocking(move || e.set_observe(provider, observe).map_err(map)).await
}

/// Connect / disconnect a local-API provider (Ollama only; loopback, fixed endpoints).
#[tauri::command]
#[specta::specta]
pub async fn ai_set_connect(
    state: State<'_, AppState>,
    provider: ProviderId,
    connect: bool,
) -> Result<(), SError> {
    let e = engine(&state);
    blocking(move || e.set_connect(provider, connect).map_err(map)).await
}

/// The user's department for a session (`None` = Unassigned). S never assigns one by itself.
#[tauri::command]
#[specta::specta]
pub async fn ai_set_department(
    state: State<'_, AppState>,
    session: String,
    dept: Option<AiDept>,
) -> Result<(), SError> {
    check_session(&session)?;
    let e = engine(&state);
    blocking(move || e.set_dept(&session, dept).map_err(map)).await
}

/// The user's explicit "testing" mark for an open session.
#[tauri::command]
#[specta::specta]
pub async fn ai_set_testing(
    state: State<'_, AppState>,
    session: String,
    testing: bool,
) -> Result<(), SError> {
    check_session(&session)?;
    let e = engine(&state);
    blocking(move || e.set_testing(&session, testing).map_err(map)).await
}

/// History retention in days (1..=90); older records are removed immediately.
#[tauri::command]
#[specta::specta]
pub async fn ai_set_retention(state: State<'_, AppState>, days: u32) -> Result<(), SError> {
    let e = engine(&state);
    blocking(move || e.set_retention(days).map_err(map)).await
}

/// Delete S's AI history (sessions + events) for one provider or all. Preferences and hooks are unchanged.
#[tauri::command]
#[specta::specta]
pub async fn ai_clear_history(
    state: State<'_, AppState>,
    provider: Option<ProviderId>,
) -> Result<AiClearResult, SError> {
    let e = engine(&state);
    blocking(move || e.clear(provider).map_err(map)).await
}

/// Preview a hook change (file, events, the user's hooks that stay, the exact command) and issue a token.
#[tauri::command]
#[specta::specta]
pub async fn ai_plan_hooks(
    state: State<'_, AppState>,
    provider: ProviderId,
    action: HookAction,
) -> Result<HookPlan, SError> {
    let e = engine(&state);
    blocking(move || e.plan_hooks(provider, action).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub fn ai_discard_plan(state: State<'_, AppState>, token: String) -> Result<(), SError> {
    if !s_security::confirm::valid_token(&token) {
        return Err(SError::invalid("errors.input.not_allowed", "token"));
    }
    state.ai.discard_plan(&token);
    Ok(())
}

/// Apply a previewed hook change: re-reads the file, refuses if it changed, backs it up, writes atomically.
#[tauri::command]
#[specta::specta]
pub async fn ai_execute_hooks(
    state: State<'_, AppState>,
    token: String,
) -> Result<HookResult, SError> {
    if !s_security::confirm::valid_token(&token) {
        return Err(SError::new(
            ErrorCode::ConfirmationInvalid,
            "errors.ai.confirmInvalid",
        ));
    }
    let e = engine(&state);
    blocking(move || e.execute_hooks(&token).map_err(map)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_ids_are_s_ids_only() {
        assert!(check_session("ais-0123456789abcdef").is_ok());
        for bad in [
            "",
            "ais-",
            "ais-0123456789ABCDEF",
            "abc-0123456789abcdef",
            "ais-0123456789abcdef0",
            "ais-../../x123456",
            "s1",
        ] {
            assert!(check_session(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn errors_map_to_safe_keys() {
        assert_eq!(map(AiError::Changed).code, ErrorCode::ConfirmationInvalid);
        assert_eq!(
            map(AiError::Token(ConfirmError::Expired)).message_key,
            "errors.ai.confirmExpired"
        );
        assert_eq!(
            map(AiError::Db("C:/secret/path".into())).message_key,
            "errors.ai.db",
            "no detail leaks"
        );
    }
}
