//! Workspace data model (IPC + stored spec). Stored JSON is versioned (`v`) and validated on every read and write;
//! a record that fails validation is reported as damaged — never activated, never silently rewritten.
use s_security::apps::{AppSource, KnownApp};
use s_window::geom::{Monitor, MonitorMatch, NRect, Rect};
use s_window::layout::Preset;
use s_window::{Manage, WinState};
use serde::{Deserialize, Serialize};
use specta::Type;

pub const SPEC_VERSION: u32 = 1;
pub const MAX_APPS: usize = 12;
pub const NAME_MAX: usize = 80;
pub const DESC_MAX: usize = 500;

/// The six approved rooms; a workspace belongs to one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Room {
    Development,
    Gamedev,
    Study,
    Creative,
    Gaming,
    Personal,
}

impl Room {
    pub const ALL: [Room; 6] = [
        Room::Development,
        Room::Gamedev,
        Room::Study,
        Room::Creative,
        Room::Gaming,
        Room::Personal,
    ];
    pub fn as_str(self) -> &'static str {
        match self {
            Room::Development => "development",
            Room::Gamedev => "gamedev",
            Room::Study => "study",
            Room::Creative => "creative",
            Room::Gaming => "gaming",
            Room::Personal => "personal",
        }
    }
    pub fn parse(s: &str) -> Option<Room> {
        Room::ALL.into_iter().find(|r| r.as_str() == s)
    }
}

/// An application reference: a known app (closed set) or a user-selected executable registered by S (`c` + 16 hex).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(tag = "kind", content = "id", rename_all = "camelCase")]
pub enum AppRef {
    Known(KnownApp),
    Custom(String),
}

impl AppRef {
    pub fn key(&self) -> String {
        match self {
            AppRef::Known(k) => format!("k:{}", k.as_str()),
            AppRef::Custom(c) => c.clone(),
        }
    }
}

pub fn valid_custom_id(id: &str) -> bool {
    id.len() == 17
        && id.starts_with('c')
        && id[1..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
pub fn valid_workspace_id(id: &str) -> bool {
    id.len() == 17
        && id.starts_with('w')
        && id[1..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Where a saved slot lives: the monitor's device key plus its order and primary flag, for fallback.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MonitorRef {
    pub key: String,
    pub index: u32,
    pub primary: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Slot {
    pub monitor: MonitorRef,
    /// normalised to the monitor's work area
    pub rect: NRect,
    pub maximized: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WsApp {
    pub app: AppRef,
    /// open the bound project with this app (Phase 04 tool: folder, terminal, IDE, AI CLI)
    pub with_project: bool,
    /// start it when no window is open; false = only arrange an already open window
    pub launch: bool,
    pub slot: Option<Slot>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FocusPref {
    /// start a Focus session after a successful activation (only when the user chose it)
    pub start: bool,
    pub minutes: u16,
}

impl Default for FocusPref {
    fn default() -> Self {
        FocusPref {
            start: false,
            minutes: 25,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceSpec {
    pub v: u32,
    pub apps: Vec<WsApp>,
    /// last preset used in Layout Studio (informational)
    pub preset: Option<Preset>,
    pub focus: FocusPref,
}

impl Default for WorkspaceSpec {
    fn default() -> Self {
        WorkspaceSpec {
            v: SPEC_VERSION,
            apps: vec![],
            preset: None,
            focus: FocusPref::default(),
        }
    }
}

/// Outcome of the last activation S performed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum WsState {
    Idle,
    Preparing,
    AwaitingConfirmation,
    Launching,
    Arranging,
    Active,
    PartiallyActive,
    Failed,
    Cancelled,
    Unknown,
}

impl WsState {
    pub fn as_str(self) -> &'static str {
        match self {
            WsState::Idle => "idle",
            WsState::Preparing => "preparing",
            WsState::AwaitingConfirmation => "awaitingConfirmation",
            WsState::Launching => "launching",
            WsState::Arranging => "arranging",
            WsState::Active => "active",
            WsState::PartiallyActive => "partiallyActive",
            WsState::Failed => "failed",
            WsState::Cancelled => "cancelled",
            WsState::Unknown => "unknown",
        }
    }
    pub fn parse(s: &str) -> WsState {
        [
            WsState::Active,
            WsState::PartiallyActive,
            WsState::Failed,
            WsState::Cancelled,
        ]
        .into_iter()
        .find(|x| x.as_str() == s)
        .unwrap_or(WsState::Unknown)
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectLink {
    pub id: String,
    /// None when the project record no longer exists
    pub name: Option<String>,
    pub available: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: Room,
    pub project: Option<ProjectLink>,
    pub favorite: bool,
    pub archived: bool,
    pub revision: u32,
    pub created_at: f64,
    pub updated_at: f64,
    pub last_activated: Option<f64>,
    /// last activation outcome (`Idle` = never activated)
    pub state: WsState,
    /// `None` = the stored record is damaged (shown with an error, cannot be activated)
    pub spec: Option<WorkspaceSpec>,
    /// the workspace S activated most recently
    pub current: bool,
}

/// Create / edit input (whole editable record).
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceInput {
    pub name: String,
    pub description: String,
    pub category: Room,
    pub project_id: Option<String>,
    pub spec: WorkspaceSpec,
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceFlags {
    pub favorite: Option<bool>,
    pub archived: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum AppStatus {
    Available,
    NotInstalled,
    /// a user-selected executable changed (or moved) since it was confirmed
    Changed,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RegisteredApp {
    pub app: AppRef,
    pub label: String,
    pub status: AppStatus,
    pub source: Option<AppSource>,
    /// shortened for display (`%LOCALAPPDATA%\…`); never accepted back as input
    pub location: Option<String>,
    /// console program: launch only, its window is hosted by the terminal
    pub console: bool,
    pub ai: bool,
    /// can open a bound project (Phase 04 tool)
    pub project_tool: bool,
    /// open manageable windows right now (None = not checked)
    pub windows: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TemplateApp {
    pub app: KnownApp,
    pub label: String,
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Template {
    pub room: Room,
    pub apps: Vec<TemplateApp>,
    pub preset: Option<Preset>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WindowInfo {
    /// temporary handle issued by S for this session; validated again before every use
    pub token: String,
    pub app: Option<AppRef>,
    pub app_label: Option<String>,
    /// executable file name only (no folder)
    pub exe_name: Option<String>,
    pub pid: u32,
    pub frame: Rect,
    pub monitor: Option<u32>,
    pub state: WinState,
    pub manage: Manage,
    pub resizable: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Topology {
    pub monitors: Vec<Monitor>,
    /// physical px of the virtual desktop bounding box (for the schematic)
    pub desktop: Rect,
}

// ── plans ──
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum PlanKind {
    Activate,
    Restore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum StepAction {
    /// an open window of this app is reused (not launched again)
    Reuse,
    Launch,
    /// several open windows: the user picks one (or none)
    Choose,
    Skip,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlannedSlot {
    pub monitor: u32,
    pub matched: MonitorMatch,
    pub target: Rect,
    pub maximized: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub token: String,
    pub frame: Rect,
    pub monitor: Option<u32>,
    pub state: WinState,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanStep {
    pub idx: u32,
    pub app: AppRef,
    pub label: String,
    pub action: StepAction,
    /// opens the bound project (Phase 04 tool)
    pub with_project: bool,
    pub slot: Option<PlannedSlot>,
    pub candidates: Vec<Candidate>,
    /// i18n key explaining a skip / limitation
    pub note: Option<String>,
    /// AI CLI: runs only if the user ticks it in this confirmation
    pub ai: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ActivationPlan {
    pub token: String,
    pub kind: PlanKind,
    pub workspace_id: String,
    pub workspace_name: String,
    pub project: Option<ProjectLink>,
    pub steps: Vec<PlanStep>,
    /// i18n keys (e.g. a missing monitor fallback)
    pub warnings: Vec<String>,
    pub expires_in_ms: u32,
    pub focus: FocusPref,
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Choice {
    pub idx: u32,
    /// one of the step's candidate tokens; None = leave that app out
    pub window: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Confirmation {
    pub token: String,
    pub choices: Vec<Choice>,
    /// AI CLI step indices the user explicitly approved in this dialog
    pub approved_ai: Vec<u32>,
}

// ── progress ──
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum StepStatus {
    Pending,
    Launching,
    Waiting,
    Placing,
    /// placed exactly / reused as asked
    Done,
    /// launched, no layout requested (or console host)
    Launched,
    /// placed, but the window kept a different size (minimum size) or position
    Adjusted,
    Skipped,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StepResult {
    pub idx: u32,
    pub label: String,
    pub status: StepStatus,
    pub reason: Option<String>,
    pub target: Option<Rect>,
    pub actual: Option<Rect>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ActivationStatus {
    pub run: u32,
    pub kind: PlanKind,
    pub workspace_id: String,
    pub workspace_name: String,
    pub state: WsState,
    pub steps: Vec<StepResult>,
    pub started_at: f64,
    pub finished_at: Option<f64>,
    pub focus: FocusPref,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ActivationRecord {
    pub id: u32,
    pub workspace_id: String,
    pub kind: PlanKind,
    pub started_at: f64,
    pub finished_at: f64,
    pub state: WsState,
    pub steps: Vec<StepResult>,
}

// ── snapshots ──
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SnapItem {
    pub app: AppRef,
    pub monitor: MonitorRef,
    pub rect: NRect,
    /// physical frame at save time (used as-is when the same monitor with the same work area is connected)
    pub frame: Rect,
    pub work: Rect,
    pub maximized: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub id: u32,
    pub workspace_id: String,
    pub name: String,
    pub created_at: f64,
    /// None = damaged record
    pub items: Option<Vec<SnapItem>>,
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SnapPick {
    pub window: String,
    pub app: AppRef,
}
