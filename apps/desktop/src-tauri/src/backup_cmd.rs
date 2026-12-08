//! Phase 21 IPC shell for S Backup (ADR-0030). Rules live in `s-backup`; this file connects it to the native dialogs,
//! the Automation coordinator (schedule), the Island, the Timeline, the audit log and the restart.
//!
//! - Paths never come from the frontend: the target folder and added files are chosen in native dialogs, everything
//!   else is addressed by backup id.
//! - A password arrives with one call, is used for that operation and is not stored, logged or returned.
//! - A restore is prepared (nothing changes), confirmed with a single-use token, and applied at the next start. The
//!   Assistant, S Command, Automation and the Island have no way to confirm one.
use crate::desktop_cmd::only;
use crate::lifecycle::MAIN;
use crate::state::AppState;
use s_automation::sched::{self, Zone};
use s_backup::model::*;
use s_backup::{BootOutcome, Engine, Fail, Host};
use s_core::{ErrorCode, SError};
use s_island::notify::NoticeKind;
use s_security::scope::ScopedPath;
use serde::Serialize;
use specta::Type;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager, State};

pub const EV_CHANGED: &str = "backup://changed";

struct Shell {
    app: AppHandle,
    zone: Box<dyn Zone>,
    pending: Arc<AtomicBool>,
    test: bool,
}

impl Host for Shell {
    fn now(&self) -> f64 {
        s_persistence::now_ms() as f64
    }
    fn stamp(&self, ms: f64) -> String {
        let l = self.zone.to_local(ms);
        format!("{:04}-{:02}-{:02}_{:02}-{:02}", l.y, l.m, l.d, l.hh, l.mm)
    }
    fn daily(&self, hour: u8, minute: u8, after: f64) -> Option<f64> {
        let at = (u32::from(hour), u32::from(minute));
        let days = s_automation::model::Days::Daily;
        sched::next_schedule(self.zone.as_ref(), at, days, None, after)
    }
    fn weekday(&self, ms: f64) -> u8 {
        self.zone.to_local(ms).weekday() as u8
    }
    fn free(&self, p: &Path) -> Option<u64> {
        // QA of the "not enough space" path without filling a disk (isolated test data only)
        if self.test && p.join(".s-test-full").exists() {
            return Some(0);
        }
        s_backup::win::free_space(p)
    }
    fn recycle(&self, p: &Path) -> bool {
        if self.test {
            // synthetic archives do not go to the user's Recycle Bin
            return std::fs::remove_file(p).is_ok();
        }
        s_backup::win::recycle(p)
    }
    /// At most one `backup://changed` per 200 ms; no data in the event.
    fn changed(&self) {
        if self.pending.swap(true, Ordering::SeqCst) {
            return;
        }
        let (app, pending) = (self.app.clone(), self.pending.clone());
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            pending.store(false, Ordering::SeqCst);
            let _ = app.emit_to(MAIN, EV_CHANGED, ());
        });
    }
    fn event(&self, e: BackupEvent) {
        if let Some(st) = self.app.try_state::<AppState>()
            && let Some(b) = &st.backup
        {
            announce(&st, &b.status().settings, e);
        }
    }
}

fn announce(st: &AppState, s: &BackupSettings, e: BackupEvent) {
    let (kind, key) = match e {
        // the safety copy before a restore is part of that flow, not news of its own
        BackupEvent::Created(BackupKind::PreRestore) => return,
        BackupEvent::Created(_) => (NoticeKind::BackupDone, "created"),
        BackupEvent::Failed => (NoticeKind::BackupFailed, "failed"),
        BackupEvent::Missed => (NoticeKind::BackupAttention, "missed"),
        BackupEvent::Restored => (NoticeKind::BackupDone, "restored"),
        BackupEvent::RecoveryRequired => (NoticeKind::BackupAttention, "recovery"),
    };
    st.audit.record("backup.result", key, "");
    if s.notify {
        st.desktop.control_notice(kind, key, "", None);
    }
    if s.timeline && matches!(e, BackupEvent::Created(_)) {
        let at = s_persistence::now_ms();
        let _ = st.activity.ingest(s_activity::model::Ingest {
            kind: s_activity::model::IngestKind::Backup,
            at,
            duration_ms: None,
            project_id: None,
            workspace_id: None,
            session_id: None,
            subject: "S Backup".into(),
            dedup: format!("backup:{at}"),
        });
    }
}

pub fn build(app: &AppHandle, data: &Path, version: &str, test: bool) -> Arc<Engine> {
    let host = Shell {
        app: app.clone(),
        zone: sched::system_zone(),
        pending: Arc::default(),
        test,
    };
    Engine::new(data, version, Arc::new(host))
}

/// After the state is managed: serve the schedule and tell the user what the start-up settled.
pub fn start(app: &AppHandle, boot: BootOutcome) {
    let st = app.state::<AppState>();
    let Some(b) = st.backup.clone() else { return };
    let s = b.status().settings;
    match boot {
        BootOutcome::Restored => announce(&st, &s, BackupEvent::Restored),
        BootOutcome::RestoreFailed | BootOutcome::Interrupted => {
            announce(&st, &s, BackupEvent::Failed)
        }
        BootOutcome::RecoveryRequired => announce(&st, &s, BackupEvent::RecoveryRequired),
        BootOutcome::Clean | BootOutcome::Expired => {}
    }
    st.automation.set_timer(Box::new(move |now| b.tick(now)));
    st.automation.wake();
}

fn map(f: Fail) -> SError {
    let code = match f {
        Fail::Busy | Fail::Pending | Fail::Database => ErrorCode::Unavailable,
        Fail::Cancelled => ErrorCode::Cancelled,
        Fail::NotFound | Fail::Missing => ErrorCode::NotFound,
        Fail::Token | Fail::Expired => ErrorCode::ConfirmationInvalid,
        Fail::Target => ErrorCode::OutOfScope,
        Fail::TimedOut => ErrorCode::Timeout,
        Fail::Io | Fail::DiskFull | Fail::Interrupted => ErrorCode::Internal,
        _ => ErrorCode::InvalidInput,
    };
    SError::new(code, f.key())
}

fn engine(st: &AppState) -> Result<Arc<Engine>, SError> {
    st.backup
        .clone()
        .ok_or_else(|| SError::unavailable("bkp.err.database"))
}

fn check_id(id: &str) -> Result<(), SError> {
    if s_security::confirm::valid_token(id) {
        Ok(())
    } else {
        Err(SError::invalid("errors.input.invalid", "id"))
    }
}

fn check_password(p: &Option<String>) -> Result<(), SError> {
    if p.as_ref().is_some_and(|p| p.len() > 1024) {
        return Err(SError::invalid("errors.input.too_long", "password"));
    }
    Ok(())
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, SError> + Send + 'static,
) -> Result<T, SError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| SError::internal("bkp.err.io"))?
}

fn dialog(app: &AppHandle, st: &AppState, tr: &str, en: &str) -> (Option<isize>, String) {
    let owner = app
        .get_webview_window(MAIN)
        .and_then(|w| w.hwnd().ok())
        .map(|h| h.0 as isize);
    let t = match crate::state::lock(&st.prefs)["lang"].as_str() {
        Some("en") => en,
        _ => tr,
    };
    (owner, t.to_owned())
}

/// "When was my last backup?" — times, counts and states; never a path, a file name or content.
pub fn assistant(
    st: &AppState,
) -> Result<s_assistant::host::ToolData, s_assistant::host::HostError> {
    use s_assistant::host::HostError;
    let b = st.backup.as_ref().ok_or(HostError::Unavailable)?;
    let s = b.status();
    let list = b.list();
    let bad = |i: &BackupItem| i.missing || i.record.integrity == BackupIntegrity::Damaged;
    let problems = list.iter().filter(|i| bad(i)).count();
    let zone = sched::system_zone();
    let when = |ms: Option<f64>| match ms {
        Some(ms) => {
            let l = zone.to_local(ms);
            format!("{:04}-{:02}-{:02} {:02}:{:02}", l.y, l.m, l.d, l.hh, l.mm)
        }
        None => "asl.v.none".into(),
    };
    let failed = s
        .last
        .as_ref()
        .is_some_and(|l| matches!(l.state, BackupOpState::Failed | BackupOpState::Interrupted));
    let row = |k: &str, v: String| crate::assistant_cmd::row(k, v);
    let mut rows = vec![
        row("asl.r.backupLast", when(s.last_backup_at)),
        row("asl.r.backupCount", s.backups.to_string()),
        row("asl.r.backupNext", when(s.next_due)),
    ];
    if problems > 0 {
        rows.push(row("asl.r.backupProblems", problems.to_string()));
    }
    if failed {
        rows.push(row("asl.r.backupFailed", String::new()));
    }
    if s.missed > 0 {
        rows.push(row("asl.r.backupMissed", s.missed.to_string()));
    }
    Ok(s_assistant::host::ToolData {
        value: serde_json::json!({"count": s.backups, "problems": problems}),
        rows,
        sources: vec![],
        category: s_assistant::model::ContextKind::Activity,
        untrusted: false,
    })
}

// ── READ_ONLY ──

#[tauri::command]
#[specta::specta]
pub fn backup_get_status(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<BackupStatus, SError> {
    only(&window, &[MAIN])?;
    Ok(engine(&state)?.status())
}

#[tauri::command]
#[specta::specta]
pub async fn backup_list(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<Vec<BackupItem>, SError> {
    only(&window, &[MAIN])?;
    let e = engine(&state)?;
    blocking(move || Ok(e.list())).await
}

#[tauri::command]
#[specta::specta]
pub fn backup_get_history(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<Vec<BackupHistoryRow>, SError> {
    only(&window, &[MAIN])?;
    Ok(engine(&state)?.history())
}

#[tauri::command]
#[specta::specta]
pub async fn backup_estimate(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<Vec<BackupEstimate>, SError> {
    only(&window, &[MAIN])?;
    let e = engine(&state)?;
    blocking(move || e.estimate().map_err(map)).await
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BackupRemovePlan {
    pub token: String,
    /// true: the file goes to the Recycle Bin; false: only the list entry is removed
    pub deletes_file: bool,
}

#[tauri::command]
#[specta::specta]
pub fn backup_plan_remove(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: String,
) -> Result<BackupRemovePlan, SError> {
    only(&window, &[MAIN])?;
    check_id(&id)?;
    let (token, deletes_file) = engine(&state)?.plan_remove(&id).map_err(map)?;
    Ok(BackupRemovePlan {
        token,
        deletes_file,
    })
}

// ── LOW_RISK ──

/// Native folder dialog; `Ok(None)` = cancelled.
#[tauri::command]
#[specta::specta]
pub async fn backup_pick_target(
    window: tauri::Window,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<String>, SError> {
    only(&window, &[MAIN])?;
    let e = engine(&state)?;
    let (tr, en) = ("Yedek klasörünü seç", "Choose the backup folder");
    let (owner, title) = dialog(&app, &state, tr, en);
    let r = blocking(move || {
        match crate::picker::pick_folder(owner, &title).map_err(|_| map(Fail::Io))? {
            Some(p) => e.set_target(&p).map(Some).map_err(map),
            None => Ok(None),
        }
    })
    .await?;
    if r.is_some() {
        state.audit.record("backup.target", "folder", "");
    }
    Ok(r)
}

/// Add a `.sbackup` file from elsewhere to the list (native dialog); returns its id.
#[tauri::command]
#[specta::specta]
pub async fn backup_add_file(
    window: tauri::Window,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<String>, SError> {
    only(&window, &[MAIN])?;
    let e = engine(&state)?;
    let (owner, title) = dialog(&app, &state, "S yedeği seç", "Choose an S backup");
    blocking(move || {
        match crate::picker::pick_backup(owner, &title).map_err(|_| map(Fail::Io))? {
            Some(p) => e.add_existing(&p).map(Some).map_err(map),
            None => Ok(None),
        }
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub fn backup_set_settings(
    window: tauri::Window,
    state: State<'_, AppState>,
    settings: BackupSettings,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    let what = if settings.schedule.enabled {
        "schedule on"
    } else {
        "schedule off"
    };
    engine(&state)?.set_settings(settings).map_err(map)?;
    state.automation.wake();
    state.audit.record("backup.settings", what, "");
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn backup_create(
    window: tauri::Window,
    state: State<'_, AppState>,
    request: BackupRequest,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    check_password(&request.password)?;
    let how = match request.protection {
        BackupProtection::None => "unprotected",
        _ => "protected",
    };
    engine(&state)?.create(request).map_err(map)?;
    state.audit.record("backup.create", how, "");
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn backup_cancel(window: tauri::Window, state: State<'_, AppState>) -> Result<bool, SError> {
    only(&window, &[MAIN])?;
    Ok(engine(&state)?.cancel())
}

#[tauri::command]
#[specta::specta]
pub fn backup_verify(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: String,
    password: Option<String>,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    check_id(&id)?;
    check_password(&password)?;
    engine(&state)?.verify(&id, password).map_err(map)
}

/// Show the file in File Explorer.
#[tauri::command]
#[specta::specta]
pub async fn backup_reveal(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    check_id(&id)?;
    let e = engine(&state)?;
    blocking(move || {
        let p: PathBuf = e.file_of(&id).map_err(map)?;
        let dir = p.parent().map(Path::to_path_buf).unwrap_or_default();
        let sp = ScopedPath::new(&p, &[dir]).map_err(|_| map(Fail::Target))?;
        if crate::datadir::test_data_dir().is_some() {
            return Ok(());
        }
        s_security::launch::reveal(&sp, false).map_err(|_| map(Fail::Io))
    })
    .await
}

/// Verify and rebuild a backup in staging and work out the differences. Changes nothing in S's data.
#[tauri::command]
#[specta::specta]
pub fn backup_prepare_restore(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: String,
    password: Option<String>,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    check_id(&id)?;
    check_password(&password)?;
    engine(&state)?.prepare_restore(&id, password).map_err(map)
}

#[tauri::command]
#[specta::specta]
pub fn backup_discard_restore(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    engine(&state)?.discard_restore().map_err(map)
}

// ── CONFIRMATION_REQUIRED ──

fn outcome<T>(r: &Result<T, SError>) -> &'static str {
    if r.is_ok() { "ok" } else { "refused" }
}

#[tauri::command]
#[specta::specta]
pub async fn backup_execute_remove(
    window: tauri::Window,
    state: State<'_, AppState>,
    token: String,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    check_id(&token)?;
    let e = engine(&state)?;
    let r = blocking(move || e.execute_remove(&token).map_err(map)).await;
    state.audit.record("backup.remove", outcome(&r), "");
    r
}

/// The user confirmed the previewed restore: safety backup, then armed for the next start.
#[tauri::command]
#[specta::specta]
pub fn backup_execute_restore(
    window: tauri::Window,
    state: State<'_, AppState>,
    token: String,
    categories: Vec<BackupCategory>,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    check_id(&token)?;
    let e = engine(&state)?;
    let r = e.confirm_restore(&token, categories).map_err(map);
    state.audit.record("backup.restore", outcome(&r), "");
    r
}

/// Restart S to apply an armed restore. `retry` re-arms an interrupted one first (the user's explicit decision).
/// Refused when nothing is armed: this is not a general restart command.
#[tauri::command]
#[specta::specta]
pub fn backup_execute_restart(
    window: tauri::Window,
    app: AppHandle,
    state: State<'_, AppState>,
    retry: bool,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    let e = engine(&state)?;
    if retry {
        e.retry_restore().map_err(map)?;
    }
    let st = e.status();
    let armed = st
        .pending
        .is_some_and(|p| p.state == BackupOpState::Planned);
    if st.op.is_some() || !armed {
        return Err(map(Fail::NotFound));
    }
    if crate::terminal_cmd::active_work(&state) > 0 {
        return Err(SError::unavailable("dev.err.workActive"));
    }
    state.audit.record("backup.restore", "restart", "");
    crate::lifecycle::restart(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_are_strict_and_errors_carry_only_keys() {
        let ok = r#"{"categories":["notes"],"chats":null,"notes":[1],"protection":"account","password":null,"plainAck":false}"#;
        assert!(serde_json::from_str::<BackupRequest>(ok).is_ok());
        for bad in [
            ok.replace("[\"notes\"]", "[\"credentials\"]"),
            ok.replace("account", "xor"),
            ok.replace("\"plainAck\"", "\"path\":\"x\",\"plainAck\""),
            ok.replace("[1]", "[-1]"),
        ] {
            assert!(
                serde_json::from_str::<BackupRequest>(&bad).is_err(),
                "{bad}"
            );
        }
        for id in ["", "../x", "C:\\x", &"G".repeat(32)] {
            assert!(check_id(id).is_err());
        }
        assert!(check_password(&Some("x".repeat(1025))).is_err());
        let e = map(Fail::WrongPassword);
        assert_eq!(e.message_key, "bkp.err.wrongPassword");
        assert!(e.details.is_empty());
    }
}
