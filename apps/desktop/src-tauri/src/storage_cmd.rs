//! Phase 06 storage commands (IPC_CONTRACTS §13). Thin shell: input checks here, rules in `s-storage`.
//! Risk labels: `commands::COMMAND_RISK`.
//! - No command accepts a filesystem path. Roots come from the native folder dialog, a drive letter the user
//!   chose (validated `X:\`, local fixed/removable only) or a registered project id; everything else is addressed
//!   by S-issued scan ids and node indexes that are resolved and re-validated in Rust.
//! - Nothing is scanned at start-up; scans are user-started, one at a time, cancellable, metadata only.
//! - Cleanup is plan → single-use token (120 s) → execute, and Phase 06 executes in **dry-run** mode: items are
//!   re-verified, nothing is moved or deleted. Audit entries carry counts only (no paths).
use crate::state::AppState;
use s_core::{ErrorCode, SError};
use s_security::confirm::ConfirmError;
use s_storage::engine::{Engine, EngineError};
use s_storage::model::*;
use serde::Serialize;
use specta::Type;
use std::collections::HashSet;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

pub const EV_SCAN_DONE: &str = "storage://scan-done";

fn map(e: EngineError) -> SError {
    match e {
        EngineError::NotFound => SError::new(ErrorCode::NotFound, "errors.storage.notFound"),
        EngineError::OutOfScope => SError::new(ErrorCode::OutOfScope, "errors.storage.outOfScope"),
        EngineError::Busy => SError::new(ErrorCode::Unavailable, "errors.storage.busy"),
        EngineError::NoDatabase => SError::unavailable("errors.storage.noDatabase"),
        EngineError::NotLoaded => SError::new(ErrorCode::Unavailable, "errors.storage.notLoaded"),
        EngineError::Unsupported => SError::new(ErrorCode::Forbidden, "errors.storage.unsupported"),
        EngineError::Db(_) => SError::internal("errors.storage.db"),
        EngineError::Invalid(k) => SError::new(ErrorCode::InvalidInput, k),
        EngineError::Token(ConfirmError::Expired) => SError::new(
            ErrorCode::ConfirmationInvalid,
            "errors.storage.confirmExpired",
        ),
        EngineError::Token(_) => SError::new(
            ErrorCode::ConfirmationInvalid,
            "errors.storage.confirmInvalid",
        ),
    }
}

fn engine(state: &State<'_, AppState>) -> Arc<Engine> {
    state.storage.clone()
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, SError> + Send + 'static,
) -> Result<T, SError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| SError::internal("errors.system.worker"))?
}

fn check_scan(id: u32) -> Result<(), SError> {
    if id == 0 {
        Err(SError::invalid("errors.input.out_of_range", "scanId"))
    } else {
        Ok(())
    }
}
fn check_root(id: u32) -> Result<(), SError> {
    if id == 0 {
        Err(SError::invalid("errors.input.out_of_range", "rootId"))
    } else {
        Ok(())
    }
}
/// `X:\` only.
pub fn check_volume(v: &str) -> Result<(), SError> {
    let b = v.as_bytes();
    if b.len() == 3 && b[0].is_ascii_uppercase() && b[1] == b':' && b[2] == b'\\' {
        Ok(())
    } else {
        Err(SError::invalid("errors.input.not_allowed", "volume"))
    }
}
pub fn check_query(q: &FileQuery) -> Result<(), SError> {
    if q.limit == 0 || q.limit > 200 || q.offset > 10_000_000 {
        return Err(SError::invalid("errors.input.out_of_range", "limit"));
    }
    if q.search
        .as_ref()
        .is_some_and(|s| s.chars().count() > 120 || s.chars().any(char::is_control))
    {
        return Err(SError::invalid("errors.input.too_long", "search"));
    }
    if q.ext.as_ref().is_some_and(|e| {
        e.is_empty()
            || e.len() > 10
            || !e
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    }) {
        return Err(SError::invalid("errors.input.not_allowed", "ext"));
    }
    if q.min_size.is_some_and(|m| !m.is_finite() || m < 0.0) {
        return Err(SError::invalid("errors.input.out_of_range", "minSize"));
    }
    if q.older_than_days.is_some_and(|d| d > 36_500) {
        return Err(SError::invalid(
            "errors.input.out_of_range",
            "olderThanDays",
        ));
    }
    Ok(())
}

/// Volumes from the system engine's reader (`GetDiskFreeSpaceExW`); network/optical drives are never queried.
pub(crate) fn volumes() -> Vec<VolumeInfo> {
    s_system::win::disk::volumes(s_storage::engine::now_ms(), 0)
        .into_iter()
        .map(|v| VolumeInfo {
            scannable: matches!(v.kind.as_str(), "fixed" | "removable") && v.total.value.is_some(),
            root: v.root,
            label: v.label,
            filesystem: v.fs,
            kind: v.kind,
            total: v.total.value,
            free: v.free.value,
        })
        .collect()
}

/// Project ids with verified running processes (Phase 04 evidence); empty when unknown.
fn running(state: &State<'_, AppState>) -> HashSet<String> {
    let snap = state.system.runtime_snapshot();
    state
        .projects
        .running(&snap, &s_system::win::procs::image_path)
        .map(|rows| {
            rows.into_iter()
                .filter(|r| {
                    matches!(
                        r.state,
                        s_projects::model::RuntimeState::Running
                            | s_projects::model::RuntimeState::Partial
                    )
                })
                .map(|r| r.id)
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScanDonePayload {
    pub root_id: u32,
    pub scan_id: Option<u32>,
    pub state: DataState,
}

pub(crate) fn notify(app: &AppHandle) -> s_storage::engine::ScanDone {
    let app = app.clone();
    Arc::new(move |root_id, scan_id, st| {
        let _ = app.emit(
            EV_SCAN_DONE,
            ScanDonePayload {
                root_id,
                scan_id,
                state: st,
            },
        );
    })
}

// ── READ_ONLY ──
/// Volumes, granted roots with their latest scan, scan status, cleanup capability and limits. Also records a
/// rate-limited capacity sample per local volume in S's own history (at most one per volume every 3 h).
#[tauri::command]
#[specta::specta]
pub async fn storage_get_overview(state: State<'_, AppState>) -> Result<Overview, SError> {
    let e = engine(&state);
    blocking(move || {
        let vols = volumes();
        e.sample_volumes(
            &vols
                .iter()
                .filter(|v| v.scannable)
                .filter_map(|v| Some((v.root.clone(), v.total? as u64, v.free? as u64)))
                .collect::<Vec<_>>(),
        );
        let (scans, samples) = e.history_stats();
        Ok(Overview {
            volumes: vols,
            roots: e.roots().map_err(map)?,
            scan: e.status(),
            cleanup: s_storage::cleanup::capability(),
            history_scans: scans,
            history_samples: samples,
            limits: e.limits_info(),
        })
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub fn storage_get_status(state: State<'_, AppState>) -> StorageScanStatus {
    engine(&state).status()
}

/// Folder `node` of an in-memory scan, children to `depth` (1–3). Treemap and sunburst use the same response.
#[tauri::command]
#[specta::specta]
pub fn storage_get_view(
    state: State<'_, AppState>,
    scan_id: u32,
    node: u32,
    depth: u32,
) -> Result<TreeView, SError> {
    check_scan(scan_id)?;
    if depth == 0 || depth > 3 {
        return Err(SError::invalid("errors.input.out_of_range", "depth"));
    }
    engine(&state).view(scan_id, node, depth).map_err(map)
}

#[tauri::command]
#[specta::specta]
pub fn storage_list_files(
    state: State<'_, AppState>,
    scan_id: u32,
    query: FileQuery,
) -> Result<FilePage, SError> {
    check_scan(scan_id)?;
    check_query(&query)?;
    engine(&state).files(scan_id, &query).map_err(map)
}

#[tauri::command]
#[specta::specta]
pub fn storage_list_extensions(
    state: State<'_, AppState>,
    scan_id: u32,
) -> Result<Vec<ExtStat>, SError> {
    check_scan(scan_id)?;
    engine(&state).extensions(scan_id).map_err(map)
}

/// Cleanup candidates with reasons and risk (running projects raise the risk).
#[tauri::command]
#[specta::specta]
pub async fn storage_list_candidates(
    state: State<'_, AppState>,
    scan_id: u32,
) -> Result<Vec<CleanupCandidate>, SError> {
    check_scan(scan_id)?;
    let run = running(&state);
    let e = engine(&state);
    blocking(move || e.candidates(scan_id, &run).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub fn storage_list_projects(state: State<'_, AppState>) -> Result<Vec<ProjectStorage>, SError> {
    engine(&state).project_storage().map_err(map)
}

#[tauri::command]
#[specta::specta]
pub fn storage_get_history(
    state: State<'_, AppState>,
    root_id: Option<u32>,
) -> Result<Vec<ScanHistoryRow>, SError> {
    if let Some(r) = root_id {
        check_root(r)?;
    }
    engine(&state)
        .scan_history(root_id.map(i64::from))
        .map_err(map)
}

#[tauri::command]
#[specta::specta]
pub fn storage_compare(
    state: State<'_, AppState>,
    root_id: u32,
) -> Result<Option<Comparison>, SError> {
    check_root(root_id)?;
    engine(&state).compare(i64::from(root_id)).map_err(map)
}

#[tauri::command]
#[specta::specta]
pub fn storage_volume_history(
    state: State<'_, AppState>,
    volume: String,
) -> Result<Vec<VolumePoint>, SError> {
    check_volume(&volume)?;
    engine(&state).volume_history(&volume).map_err(map)
}

/// Start a metadata-only scan of one granted root (background thread; `storage://scan-done` when finished).
#[tauri::command]
#[specta::specta]
pub async fn storage_start_scan(
    app: AppHandle,
    state: State<'_, AppState>,
    root_id: u32,
) -> Result<(), SError> {
    check_root(root_id)?;
    let e = engine(&state);
    let done = notify(&app);
    blocking(move || {
        let root = e
            .roots()
            .map_err(map)?
            .into_iter()
            .find(|r| r.id == root_id)
            .ok_or_else(|| map(EngineError::NotFound))?;
        let vol = (root.kind == StorageRootKind::Volume)
            .then(|| {
                volumes()
                    .into_iter()
                    .find(|v| v.root.eq_ignore_ascii_case(&root.path))
            })
            .flatten()
            .and_then(|v| Some((v.total? as u64, (v.total? - v.free?).max(0.0) as u64)));
        e.start_scan(i64::from(root_id), vol, done).map_err(map)
    })
    .await
}

/// Stop the running scan or cleanup verification.
#[tauri::command]
#[specta::specta]
pub fn storage_cancel(state: State<'_, AppState>) -> bool {
    engine(&state).cancel()
}

/// Build a verified cleanup plan from selected nodes (re-reads metadata of those folders). Returns a single-use
/// token only when at least one item verified. Nothing is changed.
#[tauri::command]
#[specta::specta]
pub async fn storage_plan_cleanup(
    state: State<'_, AppState>,
    scan_id: u32,
    nodes: Vec<u32>,
) -> Result<CleanupPlan, SError> {
    check_scan(scan_id)?;
    if nodes.is_empty() || nodes.len() > s_storage::cleanup::MAX_PLAN_ITEMS {
        return Err(SError::invalid("errors.input.out_of_range", "nodes"));
    }
    let run = running(&state);
    let e = engine(&state);
    blocking(move || e.plan_cleanup(scan_id, &nodes, &run).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub fn storage_discard_plan(state: State<'_, AppState>, token: String) -> bool {
    s_security::confirm::valid_token(&token) && engine(&state).discard_plan(&token)
}

// ── LOW_RISK ──
/// Native folder dialog; the chosen folder becomes a scan root. `Ok(None)` = cancelled. Does not start a scan.
#[tauri::command]
#[specta::specta]
pub async fn storage_pick_root(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<StorageRoot>, SError> {
    let e = engine(&state);
    let owner = app
        .get_webview_window(crate::lifecycle::MAIN)
        .and_then(|w| w.hwnd().ok())
        .map(|h| h.0 as isize);
    let title = match crate::state::lock(&state.prefs)["lang"].as_str() {
        Some("en") => "Add a folder to analyse",
        _ => "Analiz edilecek klasörü ekle",
    }
    .to_string();
    let picked = blocking(move || {
        crate::picker::pick_folder(owner, &title)
            .map_err(|_| SError::internal("errors.storage.picker"))
    })
    .await?;
    let Some(path) = picked else { return Ok(None) };
    let e2 = e.clone();
    let id = blocking(move || e2.add_folder(&path).map_err(map)).await?;
    state
        .audit
        .record("storage.root.add", &format!("root:{id}"), "folder");
    Ok(e.roots()
        .map_err(map)?
        .into_iter()
        .find(|r| i64::from(r.id) == id))
}

#[tauri::command]
#[specta::specta]
pub fn storage_add_volume(
    state: State<'_, AppState>,
    volume: String,
) -> Result<StorageRoot, SError> {
    check_volume(&volume)?;
    let e = engine(&state);
    let id = e.add_volume(&volume).map_err(map)?;
    state
        .audit
        .record("storage.root.add", &format!("root:{id}"), "volume");
    e.roots()
        .map_err(map)?
        .into_iter()
        .find(|r| i64::from(r.id) == id)
        .ok_or_else(|| map(EngineError::NotFound))
}

#[tauri::command]
#[specta::specta]
pub fn storage_add_project(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<StorageRoot, SError> {
    crate::projects_cmd::check_id(&project_id)?;
    let e = engine(&state);
    let id = e.add_project(&project_id).map_err(map)?;
    state
        .audit
        .record("storage.root.add", &format!("root:{id}"), "project");
    e.roots()
        .map_err(map)?
        .into_iter()
        .find(|r| i64::from(r.id) == id)
        .ok_or_else(|| map(EngineError::NotFound))
}

/// Stop using a root: its scan stops; S's cached tree and stored summaries for it are deleted. No file is touched.
#[tauri::command]
#[specta::specta]
pub fn storage_remove_root(state: State<'_, AppState>, id: u32) -> Result<u32, SError> {
    check_root(id)?;
    let n = engine(&state).remove_root(i64::from(id)).map_err(map)?;
    state.audit.record(
        "storage.root.remove",
        &format!("root:{id}"),
        &format!("summaries:{n}"),
    );
    Ok(n as u32)
}

/// Delete S's storage history (scan summaries + volume samples). Roots stay; files are untouched.
#[tauri::command]
#[specta::specta]
pub fn storage_clear_history(state: State<'_, AppState>) -> Result<u32, SError> {
    let n = engine(&state).clear_history().map_err(map)?;
    state
        .audit
        .record("storage.history.clear", "storage", &format!("rows:{n}"));
    Ok(n as u32)
}

/// Show a scanned folder (opened) or file (selected) in File Explorer. The path is rebuilt in Rust from the scan
/// and must still resolve to the same place inside the root. Test mode validates without opening Explorer.
#[tauri::command]
#[specta::specta]
pub async fn storage_reveal(
    state: State<'_, AppState>,
    scan_id: u32,
    node: u32,
) -> Result<(), SError> {
    check_scan(scan_id)?;
    let e = engine(&state);
    let res = blocking(move || {
        let (p, is_dir) = e.node_path(scan_id, node).map_err(map)?;
        if crate::datadir::test_data_dir().is_some() {
            return Ok(());
        }
        s_security::launch::reveal(&p, is_dir)
            .map_err(|_| SError::new(ErrorCode::Forbidden, "errors.storage.revealFailed"))
    })
    .await;
    state.audit.record(
        "storage.reveal",
        &format!("scan:{scan_id}"),
        if res.is_ok() { "ok" } else { "refused" },
    );
    res
}

// ── CONFIRMATION_REQUIRED ──
/// Execute a confirmed cleanup plan. Phase 06: **dry run** — every item is verified again and reported; nothing
/// is moved, renamed or deleted. The token is consumed by the first call.
#[tauri::command]
#[specta::specta]
pub async fn storage_execute_cleanup(
    state: State<'_, AppState>,
    token: String,
) -> Result<CleanupResult, SError> {
    if !s_security::confirm::valid_token(&token) {
        return Err(map(EngineError::Token(ConfirmError::Malformed)));
    }
    let e = engine(&state);
    let res = blocking(move || e.execute_cleanup(&token).map_err(map)).await;
    let detail = match &res {
        Ok(r) => format!("dryRun verified:{} items:{}", r.verified, r.items.len()),
        Err(_) => "refused".into(),
    };
    state.audit.record("storage.cleanup", "plan", &detail);
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_and_query_inputs_are_strict() {
        assert!(check_volume("C:\\").is_ok());
        for bad in [
            "c:\\",
            "C:",
            "C:\\Windows",
            "\\\\server\\share",
            "",
            "CC:\\",
            "C:/",
            "1:\\",
        ] {
            assert!(check_volume(bad).is_err(), "{bad}");
        }
        let ok = FileQuery {
            node: 0,
            search: None,
            ext: None,
            min_size: None,
            older_than_days: None,
            folders: false,
            sort: FileSort::Size,
            offset: 0,
            limit: 50,
        };
        assert!(check_query(&ok).is_ok());
        assert!(
            check_query(&FileQuery {
                limit: 0,
                ..ok.clone()
            })
            .is_err()
        );
        assert!(
            check_query(&FileQuery {
                limit: 201,
                ..ok.clone()
            })
            .is_err()
        );
        assert!(
            check_query(&FileQuery {
                search: Some("x".repeat(121)),
                ..ok.clone()
            })
            .is_err()
        );
        assert!(
            check_query(&FileQuery {
                search: Some("a\u{0}b".into()),
                ..ok.clone()
            })
            .is_err()
        );
        for bad in ["", ".exe", "EXE", "a/b", "verylongextension", "../x"] {
            assert!(
                check_query(&FileQuery {
                    ext: Some(bad.into()),
                    ..ok.clone()
                })
                .is_err(),
                "{bad}"
            );
        }
        assert!(
            check_query(&FileQuery {
                min_size: Some(f64::NAN),
                ..ok.clone()
            })
            .is_err()
        );
        assert!(
            check_query(&FileQuery {
                min_size: Some(-1.0),
                ..ok.clone()
            })
            .is_err()
        );
    }

    #[test]
    fn query_rejects_unknown_fields_and_paths() {
        let base = r#"{"node":0,"search":null,"ext":null,"minSize":null,"olderThanDays":null,"folders":false,"sort":"size","offset":0,"limit":10"#;
        assert!(serde_json::from_str::<FileQuery>(&format!("{base}}}")).is_ok());
        assert!(
            serde_json::from_str::<FileQuery>(&format!(r#"{base},"path":"C:\\Windows"}}"#))
                .is_err(),
            "no path can be smuggled into a query"
        );
        assert!(
            serde_json::from_str::<FileQuery>(&base.replace("\"size\"", "\"random\"")).is_err()
        );
        assert!(
            serde_json::from_str::<FileQuery>(&base.replace("\"node\":0", "\"node\":-1")).is_err()
        );
    }

    #[test]
    fn ids_and_tokens() {
        assert!(check_scan(0).is_err() && check_scan(1).is_ok());
        assert!(check_root(0).is_err());
        assert!(!s_security::confirm::valid_token("../../x"));
        assert!(!s_security::confirm::valid_token(&"A".repeat(32)));
    }
}
