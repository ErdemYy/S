//! Phase 17 IPC shell for the Remote Command Center (`s-remote`, ADR-0027). Desktop window only: every command
//! checks the caller is the main window; ids and names are validated here and again in the engine. Risk labels:
//! READ_ONLY (status, devices, audit), LOW_RISK (settings, rename, end sessions, clear audit),
//! CONFIRMATION_REQUIRED (pairing approval grants scopes; revocation) — the user's click in the Remote settings
//! screen is the confirmation, a phone can never reach these commands.
use crate::desktop_cmd::only;
use crate::lifecycle::MAIN;
use crate::state::AppState;
use s_core::{ErrorCode, SError};
use s_remote::model::{AuditRow, DeviceView, PairingStart, PairingView, Scope, Settings, Status};
use tauri::State;

pub const UNLOCK_ENV: &str = "S_TEST_REMOTE_UNLOCK";

/// The ONLY rule that lifts the engine's fail-closed lock (Phase 17 is not verified on the current code): an isolated
/// test data directory AND the explicit switch of the remote QA suite. There is deliberately no product setting,
/// stored value or command behind it; final verification is Phase 33.
pub fn may_unlock(isolated_test_data: bool, switch: Option<&str>) -> bool {
    isolated_test_data && switch == Some("1")
}

fn e(k: &str) -> SError {
    match k {
        "rmt.err.noDevice" | "rmt.err.pairingGone" => SError::new(ErrorCode::NotFound, k),
        "rmt.err.off" | "rmt.err.qr" | "rmt.err.tooManyDevices" => SError::unavailable(k),
        _ => SError::invalid(k, "input"),
    }
}

fn check_id(id: &str) -> Result<(), SError> {
    if s_remote::crypto::is_hex(id, 32) {
        Ok(())
    } else {
        Err(SError::invalid("errors.input.invalid", "id"))
    }
}

/// Device ids have their own shape (pairing ids are 32 hex characters).
fn check_device(id: &str) -> Result<(), SError> {
    if s_remote::model::valid_device_id(id) {
        Ok(())
    } else {
        Err(SError::invalid("errors.input.invalid", "id"))
    }
}

fn check_scopes(scopes: &[Scope]) -> Result<(), SError> {
    if scopes.len() > Scope::ALL.len() || scopes.iter().any(|s| !s.grantable()) {
        return Err(SError::invalid("rmt.err.scope", "scopes"));
    }
    Ok(())
}

// ── READ_ONLY ──

#[tauri::command]
#[specta::specta]
pub fn remote_get_status(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<Status, SError> {
    only(&window, &[MAIN])?;
    Ok(state.remote.status())
}

#[tauri::command]
#[specta::specta]
pub fn remote_get_pairing(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<PairingView, SError> {
    only(&window, &[MAIN])?;
    Ok(state.remote.pairing_view())
}

#[tauri::command]
#[specta::specta]
pub fn remote_list_devices(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<Vec<DeviceView>, SError> {
    only(&window, &[MAIN])?;
    Ok(state.remote.devices())
}

#[tauri::command]
#[specta::specta]
pub fn remote_list_audit(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<Vec<AuditRow>, SError> {
    only(&window, &[MAIN])?;
    Ok(state.remote.audit_rows())
}

// ── LOW_RISK ──

/// Turning remote access off stops the listener before this returns (no port stays open).
#[tauri::command]
#[specta::specta]
pub async fn remote_set_settings(
    window: tauri::Window,
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<Status, SError> {
    only(&window, &[MAIN])?;
    // Knowledge stays off unless the user picks sources S already indexes (ids only, never paths)
    if !settings.knowledge_sources.is_empty() {
        let known = state
            .knowledge
            .sources()
            .map_err(|_| SError::unavailable("rmt.err.knowledge"))?;
        if !settings
            .knowledge_sources
            .iter()
            .all(|s| known.iter().any(|k| k.id.to_string() == *s))
        {
            return Err(SError::invalid("rmt.err.settings", "knowledgeSources"));
        }
    }
    let r = state.remote.clone();
    tauri::async_runtime::spawn_blocking(move || {
        r.apply_settings(settings).map_err(|f| match f {
            "verificationPending" => SError::unavailable("rmt.err.verificationPending"),
            _ => SError::invalid("rmt.err.settings", f),
        })?;
        Ok(r.status())
    })
    .await
    .map_err(|_| SError::internal("errors.system.worker"))?
}

#[tauri::command]
#[specta::specta]
pub fn remote_cancel_pairing(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    state.remote.cancel_pairing();
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn remote_deny_pairing(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    check_id(&id)?;
    state.remote.deny_pairing(&id);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn remote_rename_device(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: String,
    name: String,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    check_device(&id)?;
    if name.chars().count() > 64 {
        return Err(SError::invalid("errors.input.too_long", "name"));
    }
    state.remote.rename_device(&id, &name).map_err(e)
}

/// Ends the sessions of one device (or of all devices when `id` is null); credentials stay valid.
#[tauri::command]
#[specta::specta]
pub fn remote_end_sessions(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: Option<String>,
) -> Result<u32, SError> {
    only(&window, &[MAIN])?;
    if let Some(i) = &id {
        check_device(i)?;
    }
    Ok(state.remote.end_sessions(id.as_deref()))
}

#[tauri::command]
#[specta::specta]
pub fn remote_clear_audit(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<u32, SError> {
    only(&window, &[MAIN])?;
    Ok(state.remote.clear_audit())
}

// ── CONFIRMATION_REQUIRED (the desktop user's own click) ──

/// Shows a one-time QR code (desktop window only). The phone URL uses the private HTTPS name when set.
#[tauri::command]
#[specta::specta]
pub fn remote_start_pairing(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<PairingStart, SError> {
    only(&window, &[MAIN])?;
    let s = state.remote.status();
    let base = s
        .private_url
        .or(s.local_url)
        .ok_or_else(|| SError::unavailable("rmt.err.off"))?;
    state.remote.start_pairing(&base).map_err(e)
}

#[tauri::command]
#[specta::specta]
pub fn remote_approve_pairing(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: String,
    scopes: Vec<Scope>,
    name: Option<String>,
) -> Result<String, SError> {
    only(&window, &[MAIN])?;
    check_id(&id)?;
    check_scopes(&scopes)?;
    if name.as_ref().is_some_and(|n| n.chars().count() > 64) {
        return Err(SError::invalid("errors.input.too_long", "name"));
    }
    state
        .remote
        .approve_pairing(&id, &scopes, name.as_deref())
        .map_err(e)
}

/// Changing permissions takes effect on the device's next request; removed scopes also drop its pending approvals.
#[tauri::command]
#[specta::specta]
pub fn remote_set_scopes(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: String,
    scopes: Vec<Scope>,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    check_device(&id)?;
    check_scopes(&scopes)?;
    state.remote.set_scopes(&id, &scopes).map_err(e)
}

#[tauri::command]
#[specta::specta]
pub fn remote_revoke_device(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: String,
) -> Result<bool, SError> {
    only(&window, &[MAIN])?;
    check_device(&id)?;
    Ok(state.remote.revoke_device(&id, "revokedOnDesktop"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_normal_run_never_lifts_the_lock() {
        for sw in [None, Some(""), Some("0"), Some("1"), Some("true")] {
            assert!(!may_unlock(false, sw), "{sw:?}");
        }
        for sw in [None, Some(""), Some("0"), Some("true"), Some(" 1")] {
            assert!(!may_unlock(true, sw), "{sw:?}");
        }
        assert!(may_unlock(true, Some("1")));
    }

    /// The rule above is the only caller: a second unlock anywhere in the shell fails this test.
    #[test]
    fn the_lock_has_a_single_gated_caller() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let needle = concat!("unlock_for_", "verification");
        let hits: Vec<_> = std::fs::read_dir(src)
            .unwrap()
            .flatten()
            .filter_map(|f| {
                let n = std::fs::read_to_string(f.path())
                    .ok()?
                    .matches(needle)
                    .count();
                (n > 0).then(|| (f.file_name().to_string_lossy().into_owned(), n))
            })
            .collect();
        assert_eq!(hits, [("lib.rs".to_owned(), 1)]);
    }

    #[test]
    fn ids_and_scopes_are_validated() {
        assert!(check_id(&"a".repeat(32)).is_ok());
        assert!(check_id("../x").is_err());
        assert!(check_device(&format!("d{}", "0a".repeat(8))).is_ok());
        for bad in [
            "",
            "d",
            "../x",
            &"a".repeat(32),
            &format!("d{}", "g".repeat(16)),
        ] {
            assert!(check_device(bad).is_err(), "{bad}");
        }
        assert!(check_id(&"g".repeat(32)).is_err());
        assert!(check_scopes(&[Scope::SystemRead, Scope::Media]).is_ok());
        assert!(
            check_scopes(&[Scope::Power]).is_err(),
            "power is never grantable"
        );
        assert!(check_scopes(&[Scope::SystemRead; 17]).is_err());
    }
}
