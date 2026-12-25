//! Process-wide state held by the shell. Business rules live in crates; this only wires them together.
use s_core::prefs;
use s_persistence::{Db, OpenReport, WindowGeom};
use serde::Serialize;
use serde_json::Value;
use specta::Type;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum LoadStatus {
    /// nothing stored yet: defaults in use
    Fresh,
    Ok,
    /// a v1 (pre-schema) record was upgraded
    Migrated,
    /// some fields were invalid and fell back to their defaults
    Repaired,
    /// the stored record was unusable; defaults in use, the raw record was kept in app_meta
    Corrupt,
}

pub enum DbInfo {
    Ready(OpenReport),
    /// `reason` is an i18n-friendly key; never a path or raw error text
    Unavailable(&'static str),
}

pub struct AppState {
    pub db: Option<Arc<Db>>,
    /// Phase 03 native system engine (read-only telemetry, sampler threads)
    pub system: s_system::sampler::Engine,
    /// Phase 04 projects engine (records, user-started scans, Git cache, launch planning)
    pub projects: Arc<s_projects::engine::Engine>,
    /// Phase 05 workspaces engine (records, registry, confirmed activation, window layout)
    pub workspaces: Arc<s_workspaces::engine::Engine>,
    /// Phase 06 storage engine (user-granted scans, bounded trees, dry-run cleanup plans, storage history)
    pub storage: Arc<s_storage::engine::Engine>,
    /// Phase 07 AI engine (provider detection, consented hooks, accept-only event bridge, session metadata)
    pub ai: Arc<s_ai::Engine>,
    /// Phase 08 knowledge engine (granted content sources, local FTS index, notes, links, bounded graph)
    pub knowledge: Arc<s_knowledge::Engine>,
    /// Phase 09 automation engine (workflows, triggers, approvals, runs, history)
    pub automation: Arc<s_automation::Engine>,
    /// Phase 10 activity engine (native Focus, Timeline, summaries, day plans, coverage, opt-in app observer)
    pub activity: Arc<s_activity::Activity>,
    /// Phase 11 S Assistant (Local Intelligence, providers, typed tools, approvals, conversations)
    pub assistant: Arc<s_assistant::Assistant>,
    /// Phase 12: unified System Atlas (bounded graph over the engines above)
    pub atlas: Arc<s_atlas::Atlas>,
    /// Phase 13: native S Island, optional Dock, shortcuts, media / audio / power services
    pub desktop: Arc<crate::desktop_cmd::Hub>,
    /// Phase 14: Windows Control Engine (typed actions, approvals, capability registry)
    pub control: crate::control_cmd::Control,
    /// Phase 15: AI task orchestration (approved plans only; S-started provider processes)
    pub orch: std::sync::Arc<s_orchestrator::Engine>,
    /// Phase 16: S Voice (nothing is opened or loaded until the user turns voice on and starts a session)
    pub voice: Arc<crate::voice_cmd::Voice>,
    /// Phase 17: Remote Command Center (off by default; loopback listener only while the user keeps it on)
    pub remote: Arc<s_remote::Remote>,
    /// Phase 18: Personal Intelligence (profile, memories, goals; derived views on request). None without a database
    pub intel: Option<Arc<s_intelligence::Intel>>,
    /// Phase 21: S Backup (None only in unit tests)
    pub backup: Option<Arc<s_backup::Engine>>,
    /// Phase 22: Developer Hub (no thread, process or scan until something is asked for)
    pub developer: Arc<s_developer::engine::Developer>,
    /// Phase 22: S Terminal sessions (none until the user opens one)
    pub terminal: crate::terminal_cmd::Term,
    /// Phase 23: S Vision (off until the user turns it on; holds at most one image, in memory)
    pub vision: crate::vision_cmd::Vis,
    /// Phase 24: S Browser gateway counters (SBrowser.exe is a separate program; nothing of it runs inside S)
    pub browser: crate::browser_cmd::Brw,
    /// Phase 25: S Web Intelligence (idle until a user-approved plan runs; one research at a time)
    pub research: crate::research_cmd::Res,
    /// Phase 26: S Session Studio (idle until the user saves or restores a session)
    pub session: crate::session_cmd::Ses,
    /// Phase 27: S Note Studio (idle until a Note Studio view or another surface asks)
    pub notes: crate::notes_cmd::Nts,
    /// Phase 21: module registry (what exists, what is on)
    pub modules: Arc<crate::modules_cmd::Modules>,
    pub audit: s_security::audit::Audit,
    pub db_info: DbInfo,
    pub prefs: Mutex<Value>,
    pub load: Mutex<(LoadStatus, Vec<String>)>,
    pub pending_route: Mutex<Option<String>>,
    pub quitting: AtomicBool,
    /// last non-maximised, non-minimised bounds of the main window (physical px)
    pub normal_geom: Mutex<Option<WindowGeom>>,
    pub restored_from_saved: AtomicBool,
    /// time of a close request the frontend has not answered yet
    pub close_pending: Mutex<Option<Instant>>,
    pub data_dir_display: String,
    /// WebView2 profile override (test isolation only); None = Tauri default under %LOCALAPPDATA%
    pub webview_dir: Option<std::path::PathBuf>,
    pub started: Instant,
}

impl AppState {
    /// Personal Intelligence, unless its module is off. In-process readers use this, never the field.
    pub fn intel(&self) -> Option<&Arc<s_intelligence::Intel>> {
        self.intel
            .as_ref()
            .filter(|_| self.modules.usable("intelligence"))
    }
    /// Storage, unless its module is off.
    pub fn storage(&self) -> Option<&Arc<s_storage::engine::Engine>> {
        self.modules.usable("storage").then_some(&self.storage)
    }
}

/// Lock helper: a poisoned mutex only means a panic happened elsewhere; the data is still usable.
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// Read the stored preference document. Never writes, never deletes.
pub fn load_prefs(db: Option<&Db>) -> (Value, LoadStatus, Vec<String>) {
    let Some(db) = db else {
        return (prefs::default_state(), LoadStatus::Fresh, vec![]);
    };
    match db.prefs_get() {
        Ok(None) => (prefs::default_state(), LoadStatus::Fresh, vec![]),
        Ok(Some((_schema, text))) => match serde_json::from_str::<Value>(&text) {
            Ok(raw) if raw.is_object() => {
                let v = prefs::validate_state(&raw);
                let status = if v.migrated {
                    LoadStatus::Migrated
                } else if v.repaired.is_empty() {
                    LoadStatus::Ok
                } else {
                    LoadStatus::Repaired
                };
                (v.state, status, v.repaired)
            }
            _ => {
                // keep the unusable record so nothing is lost, then run with defaults
                let _ = db.meta_set("prefs.corrupt_backup", &text);
                (prefs::default_state(), LoadStatus::Corrupt, vec![])
            }
        },
        Err(_) => (prefs::default_state(), LoadStatus::Corrupt, vec![]),
    }
}
