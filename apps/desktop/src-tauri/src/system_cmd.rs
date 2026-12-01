//! Phase 03 system & security commands (IPC_CONTRACTS §9). Thin shell: validation here, logic in `s-system` /
//! `s-security`. Every command is READ_ONLY except `system_clear_history` (S's own data, LOW_RISK).
//! Handlers never block on system I/O: subscribe/unsubscribe/refresh only touch the sampler's state; reads come
//! from caches; the one on-demand OS query (`system_get_process`) runs on a blocking worker thread.
use crate::state::AppState;
use s_core::SError;
use s_security::policy::SourceInfo;
use s_system::model::{
    Client, EngineStatus, Frame, HistoryRange, HistorySeries, HistoryStats, ProcessDetail, Rate,
    Topic,
};
use serde::Serialize;
use specta::Type;
use std::sync::Arc;
use tauri::State;
use tauri::ipc::Channel;

pub const MAX_TOPICS: usize = 12;

/// Validated topic list: non-empty, ≤ 12, duplicates removed.
pub fn check_topics(mut topics: Vec<Topic>) -> Result<Vec<Topic>, SError> {
    if topics.is_empty() {
        return Err(SError::invalid("errors.input.empty", "topics"));
    }
    if topics.len() > MAX_TOPICS * 2 {
        return Err(SError::invalid("errors.input.too_long", "topics"));
    }
    topics.sort();
    topics.dedup();
    Ok(topics)
}

/// History metric allowlist: `cpu`, `mem`, `disk.read|write`, `net.rx|tx`, `gpu0..3`, `gpu0..3.temp`.
pub fn check_metric(m: &str) -> Result<(), SError> {
    let ok = matches!(
        m,
        "cpu" | "mem" | "disk.read" | "disk.write" | "net.rx" | "net.tx"
    ) || m.strip_prefix("gpu").is_some_and(|r| {
        matches!(
            r,
            "0" | "1" | "2" | "3" | "0.temp" | "1.temp" | "2.temp" | "3.temp"
        )
    });
    if ok {
        Ok(())
    } else {
        Err(SError::invalid("errors.input.not_allowed", "metric"))
    }
}

pub fn check_process_identity(pid: u32, start: f64) -> Result<(), SError> {
    if pid == 0 || pid > 0x7FFF_FFFF {
        return Err(SError::invalid("errors.input.out_of_range", "pid"));
    }
    if !start.is_finite() || start <= 0.0 {
        return Err(SError::invalid("errors.input.out_of_range", "start"));
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn system_subscribe(
    state: State<'_, AppState>,
    client: Client,
    topics: Vec<Topic>,
    rate: Rate,
    channel: Channel<Frame>,
) -> Result<u32, SError> {
    let topics = check_topics(topics)?;
    // a send error means the WebView/channel is gone → the sampler drops the subscription
    let sink: s_system::sampler::Sink = Arc::new(move |f: Frame| channel.send(f).is_ok());
    state
        .system
        .subscribe(client, topics, rate, sink)
        .map_err(|k| SError::invalid(k, "topics"))
}

#[tauri::command]
#[specta::specta]
pub fn system_unsubscribe(state: State<'_, AppState>, id: u32) -> Result<bool, SError> {
    Ok(state.system.unsubscribe(id))
}

/// Re-read a slow source now (inventory, services, Docker, WSL, ports). Never changes the system.
#[tauri::command]
#[specta::specta]
pub fn system_refresh(state: State<'_, AppState>, topic: Topic) -> Result<(), SError> {
    state.system.refresh(topic);
    Ok(())
}

/// Details of one process. `start` (creation time from the list) guards against PID reuse: a different
/// process with the same PID yields NOT_FOUND, never someone else's data.
#[tauri::command]
#[specta::specta]
pub async fn system_get_process(
    state: State<'_, AppState>,
    pid: u32,
    start: f64,
) -> Result<ProcessDetail, SError> {
    check_process_identity(pid, start)?;
    let current = state.system.process_start(pid);
    tauri::async_runtime::spawn_blocking(move || s_system::win::procs::detail(pid, start, current))
        .await
        .map_err(|_| SError::internal("errors.system.worker"))?
        .ok_or_else(|| SError::new(s_core::ErrorCode::NotFound, "errors.system.process_gone"))
}

#[tauri::command]
#[specta::specta]
pub fn system_get_history(
    state: State<'_, AppState>,
    metric: String,
    range: HistoryRange,
) -> Result<HistorySeries, SError> {
    check_metric(&metric)?;
    Ok(state.system.history(&metric, range))
}

#[tauri::command]
#[specta::specta]
pub fn system_get_history_stats(state: State<'_, AppState>) -> Result<HistoryStats, SError> {
    Ok(state.system.history_stats())
}

#[tauri::command]
#[specta::specta]
pub fn system_clear_history(state: State<'_, AppState>) -> Result<u32, SError> {
    Ok(state.system.history_clear() as u32)
}

#[tauri::command]
#[specta::specta]
pub fn system_get_status(state: State<'_, AppState>) -> Result<EngineStatus, SError> {
    Ok(state.system.status())
}

#[tauri::command]
#[specta::specta]
pub fn security_list_sources(state: State<'_, AppState>) -> Result<Vec<SourceInfo>, SError> {
    let p = s_core::prefs::system(&crate::state::lock(&state.prefs));
    Ok(s_security::policy::sources(&p))
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AuditEntry {
    pub at: f64,
    pub kind: String,
    pub subject: String,
    pub detail: String,
}

#[tauri::command]
#[specta::specta]
pub fn security_list_audit(
    state: State<'_, AppState>,
    limit: u32,
) -> Result<Vec<AuditEntry>, SError> {
    if limit == 0 || limit > 200 {
        return Err(SError::invalid("errors.input.out_of_range", "limit"));
    }
    let Some(db) = &state.db else {
        return Ok(vec![]);
    };
    let rows = db
        .audit_list(limit)
        .map_err(|_| SError::internal("errors.persistence.read_failed"))?;
    Ok(rows
        .into_iter()
        .map(|r| AuditEntry {
            at: r.at as f64,
            kind: r.kind,
            subject: r.subject,
            detail: r.detail,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn topics_are_validated() {
        assert!(check_topics(vec![]).is_err());
        assert_eq!(
            check_topics(vec![Topic::Cpu, Topic::Cpu, Topic::Memory]).unwrap(),
            vec![Topic::Cpu, Topic::Memory]
        );
        assert!(check_topics(vec![Topic::Cpu; 30]).is_err());
        // unknown topic / rate / client strings are rejected by serde before the handler runs
        assert!(serde_json::from_value::<Topic>(json!("registry")).is_err());
        assert!(serde_json::from_value::<Rate>(json!("turbo")).is_err());
        assert!(serde_json::from_value::<Client>(json!("anything")).is_err());
        assert!(serde_json::from_value::<HistoryRange>(json!("forever")).is_err());
    }

    #[test]
    fn history_metric_allowlist() {
        for ok in ["cpu", "mem", "disk.read", "net.tx", "gpu0", "gpu3.temp"] {
            assert!(check_metric(ok).is_ok(), "{ok}");
        }
        for bad in [
            "",
            "gpu4",
            "gpu0.power",
            "cpu; DROP TABLE x",
            "../mem",
            "proc",
        ] {
            assert!(check_metric(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn process_identity_is_validated() {
        assert!(check_process_identity(0, 1.0).is_err());
        assert!(check_process_identity(4, f64::NAN).is_err());
        assert!(check_process_identity(4, -1.0).is_err());
        assert!(check_process_identity(1234, 1.7e12).is_ok());
    }
}
