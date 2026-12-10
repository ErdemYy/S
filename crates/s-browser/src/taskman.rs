//! Browser task manager rows. Only processes the engine reports for this browser (`GetProcessExtendedInfos`) and
//! SBrowser.exe itself are listed — never other programs. A renderer shared by several tabs is shown as shared: its
//! memory is not divided between them, because Windows gives no per-tab figure.
use crate::tabs::TabId;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ProcKind {
    /// SBrowser.exe (window, chrome logic, store)
    Host,
    /// the engine's browser process
    Browser,
    Renderer,
    Gpu,
    Utility,
    SandboxHelper,
    Other,
}
impl ProcKind {
    /// `COREWEBVIEW2_PROCESS_KIND`
    pub fn from_engine(k: i32) -> ProcKind {
        match k {
            0 => ProcKind::Browser,
            1 => ProcKind::Renderer,
            2 => ProcKind::Utility,
            3 => ProcKind::SandboxHelper,
            4 => ProcKind::Gpu,
            _ => ProcKind::Other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind", content = "tabs")]
pub enum Owner {
    /// one tab's main frame lives here and no other tab's
    Tab(Vec<TabId>),
    /// main frames of several tabs share this renderer
    Shared(Vec<TabId>),
    /// a renderer with frames S cannot map to a tab (e.g. a cross-site iframe of some tab)
    Unknown,
    /// browser-wide service process
    Browser,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub pid: u32,
    pub kind: ProcKind,
    pub owner: Owner,
    /// private bytes (commit charge) — the comparable figure; `None` when Windows refused the query
    pub private_bytes: Option<u64>,
    pub working_set: Option<u64>,
    /// percent of one core since the previous sample; `None` on the first sample
    pub cpu: Option<f64>,
}

/// Maps a renderer's main-frame ids to tabs. `frames` = frame ids reported for the process; `main` = (tab, main
/// frame id) of every tab with an engine view.
pub fn owner(kind: ProcKind, frames: &[u32], main: &[(TabId, u32)]) -> Owner {
    if kind != ProcKind::Renderer {
        return Owner::Browser;
    }
    let mut tabs: Vec<TabId> = main
        .iter()
        .filter(|(_, f)| frames.contains(f))
        .map(|(t, _)| *t)
        .collect();
    tabs.sort_unstable();
    tabs.dedup();
    match tabs.len() {
        0 => Owner::Unknown,
        1 => Owner::Tab(tabs),
        _ => Owner::Shared(tabs),
    }
}

/// CPU percent of one core between two samples of total process time (100 ns units).
pub fn cpu_percent(prev_100ns: u64, now_100ns: u64, wall_ms: u64) -> Option<f64> {
    if wall_ms == 0 || now_100ns < prev_100ns {
        return None;
    }
    let busy_ms = (now_100ns - prev_100ns) as f64 / 10_000.0;
    Some((busy_ms / wall_ms as f64 * 1000.0).round() / 10.0)
}
