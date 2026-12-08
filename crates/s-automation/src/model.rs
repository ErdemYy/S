//! Versioned workflow data contracts shared with the frontend (exported through tauri-specta).
//!
//! A workflow is a **finite DAG**: exactly one trigger node, typed nodes (`Spec` is a closed set — an unknown
//! node type cannot even be deserialised), typed edges with an output `Port`. Everything here is plain data;
//! the rules live in `validate`, the meaning of a node in `catalog`.
use serde::{Deserialize, Serialize};
use specta::Type;

/// Version of the stored definition format (bumped only with a migration of `definition_json`).
pub const DEF_SCHEMA: u32 = 1;

pub const MAX_WORKFLOWS: usize = 100;
pub const MAX_NODES: usize = 48;
pub const MAX_EDGES: usize = 96;
pub const MAX_NAME: usize = 60;
pub const MAX_DESC: usize = 200;
pub const MAX_TEXT: usize = 120;
pub const MAX_EXPR_DEPTH: usize = 4;
pub const MAX_EXPR_TESTS: usize = 12;
pub const MAX_ID: usize = 24;
/// canvas coordinates are clamped to this box (world units)
pub const MAX_COORD: f64 = 20_000.0;

// ── graph ──

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Node {
    /// `[a-z0-9-]{1,24}`, unique in the workflow
    pub id: String,
    pub x: f64,
    pub y: f64,
    #[serde(deserialize_with = "strict_spec")]
    #[specta(type = Spec)]
    pub spec: Spec,
}

/// Serde ignores extra keys on unit variants of internally tagged enums (`{"type":"manual","run":"…"}`, also
/// `Cmp::IsAvailable`). A node definition must round-trip: every key the caller sent has to exist in the parsed
/// value, at every depth; anything else is rejected instead of being silently dropped.
fn strict_spec<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Spec, D::Error> {
    use serde::de::Error;
    let raw = serde_json::Value::deserialize(d)?;
    let spec: Spec = serde_json::from_value(raw.clone()).map_err(D::Error::custom)?;
    let back = serde_json::to_value(&spec).map_err(D::Error::custom)?;
    if covers(&back, &raw) {
        Ok(spec)
    } else {
        Err(D::Error::custom("unknown field in node spec"))
    }
}
/// Does `parsed` contain every object key present in `sent` (recursively)?
fn covers(parsed: &serde_json::Value, sent: &serde_json::Value) -> bool {
    use serde_json::Value::{Array, Object};
    match (parsed, sent) {
        (Object(p), Object(s)) => s
            .iter()
            .all(|(k, v)| p.get(k).is_some_and(|pv| covers(pv, v))),
        (Array(p), Array(s)) => p.len() == s.len() && p.iter().zip(s).all(|(a, b)| covers(a, b)),
        _ => true,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Edge {
    pub id: String,
    pub from: String,
    pub to: String,
    pub port: Port,
}

/// Output port of the source node: `next` (trigger, delay, approval, successful action), `true`/`false`
/// (condition), `error` (failed action, denied approval).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Port {
    Next,
    True,
    False,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AuNodeKind")]
pub enum NodeKind {
    Trigger,
    Condition,
    Action,
    Delay,
    Approval,
    Success,
    Failure,
    End,
}

// ── node types (closed set) ──

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Days {
    Daily,
    Weekdays,
    Weekend,
    /// a single date (`date` required)
    Once,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum AlertRule {
    Any,
    SustainedCpu,
    Memory,
    LowDisk,
    GpuTemp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum WsOutcome {
    Any,
    Succeeded,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum AiEventKind {
    /// the provider reported that a turn finished
    Completed,
    /// the provider reported an error
    Failed,
    /// the tool waits for the user's approval
    WaitingForApproval,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum AiProvider {
    Claude,
    Codex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum FocusEventKind {
    Started,
    Completed,
    Cancelled,
}

/// Phase 15: lifecycle of a task S's orchestrator dispatched (never an observed session; see `AiEventKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AuAiTaskEvent")]
pub enum AiTaskEventKind {
    Created,
    Started,
    Completed,
    Failed,
    AwaitingApproval,
    Cancelled,
}

impl AiTaskEventKind {
    /// the orchestrator's event names
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "created" => Self::Created,
            "started" => Self::Started,
            "completed" => Self::Completed,
            "failed" => Self::Failed,
            "planned" => Self::AwaitingApproval,
            "cancelled" => Self::Cancelled,
            _ => return None,
        })
    }
}

/// Phase 14: desktop events Windows reports to S's own services (Phase 13 power / audio / display listeners).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AuDesktopEvent")]
pub enum DesktopEventKind {
    /// the battery went below Windows' own low-battery level (as S's battery service reports it)
    BatteryLow,
    AcConnected,
    AcDisconnected,
    /// the default audio output device changed
    AudioDeviceChanged,
    /// a monitor was connected / disconnected or the display layout changed
    DisplayChanged,
    /// Windows reports internet access again / no internet access any more
    NetworkConnected,
    NetworkDisconnected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum FocusPreset {
    #[serde(rename = "25/5")]
    P25,
    #[serde(rename = "50/10")]
    P50,
    Free,
}

/// IDEs / tools S can open a registered project with (Phase 04 launcher; AI CLIs are never started by automations).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Ide {
    VsCode,
    VisualStudio,
    Unity,
    JetBrains,
    Terminal,
}

/// S screens an automation may open (closed set; never a free route or URL).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Screen {
    Home,
    Projects,
    Workspaces,
    System,
    Storage,
    Ai,
    Knowledge,
    Automations,
    Timeline,
    Focus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum OnUnknown {
    /// the branch stops quietly (recorded as skipped: data unavailable)
    Skip,
    /// the run fails (follows the condition's `error` port if present)
    Fail,
}

/// Every node type S knows. Unknown types, unknown fields or wrongly typed parameters fail deserialisation;
/// ranges and references are checked by `validate`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Spec {
    // triggers
    Manual,
    #[serde(rename_all = "camelCase")]
    Schedule {
        /// local time `HH:MM`
        at: String,
        days: Days,
        /// `YYYY-MM-DD`, only with `days = once`
        date: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    Interval {
        /// 15…1440
        minutes: u32,
        /// 1…24 runs per local day
        max_per_day: u32,
    },
    #[serde(rename_all = "camelCase")]
    CpuHigh {
        pct: u32,
        minutes: u32,
    },
    #[serde(rename_all = "camelCase")]
    MemoryHigh {
        pct: u32,
        minutes: u32,
    },
    #[serde(rename_all = "camelCase")]
    DiskLow {
        free_pct: u32,
    },
    #[serde(rename_all = "camelCase")]
    SystemAlert {
        rule: AlertRule,
    },
    #[serde(rename_all = "camelCase")]
    ProjectOpened {
        project_id: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    WorkspaceActivated {
        workspace_id: Option<String>,
        outcome: WsOutcome,
    },
    #[serde(rename_all = "camelCase")]
    AiEvent {
        event: AiEventKind,
        provider: Option<AiProvider>,
    },
    #[serde(rename_all = "camelCase")]
    FocusEvent {
        event: FocusEventKind,
    },
    /// Phase 14
    #[serde(rename_all = "camelCase")]
    DesktopEvent {
        event: DesktopEventKind,
    },
    /// Phase 15: an orchestrated AI task changed state (it can only lead to S-internal actions)
    #[serde(rename_all = "camelCase")]
    AiTaskEvent {
        event: AiTaskEventKind,
        provider: Option<AiProvider>,
    },
    // condition
    #[serde(rename_all = "camelCase")]
    Condition {
        expr: Expr,
        /// 0 = decide now; otherwise re-check every 5 s until true or this many seconds passed (≤ 600)
        wait_s: u32,
        on_unknown: OnUnknown,
    },
    // flow
    #[serde(rename_all = "camelCase")]
    Delay {
        seconds: u32,
    },
    Approval,
    Success,
    Failure,
    End,
    // actions
    #[serde(rename_all = "camelCase")]
    Notify {
        text: String,
    },
    #[serde(rename_all = "camelCase")]
    ActivityLog {
        text: String,
    },
    #[serde(rename_all = "camelCase")]
    OpenScreen {
        screen: Screen,
    },
    #[serde(rename_all = "camelCase")]
    OpenProject {
        project_id: String,
    },
    #[serde(rename_all = "camelCase")]
    OpenProjectFolder {
        project_id: String,
    },
    #[serde(rename_all = "camelCase")]
    OpenIde {
        project_id: String,
        tool: Ide,
    },
    #[serde(rename_all = "camelCase")]
    OpenApp {
        /// registered application key: `k:<known app>` or `c` + 16 hex
        app_key: String,
    },
    #[serde(rename_all = "camelCase")]
    WorkspacePrepare {
        workspace_id: String,
    },
    #[serde(rename_all = "camelCase")]
    WorkspaceApply {
        workspace_id: String,
    },
    #[serde(rename_all = "camelCase")]
    FocusStart {
        preset: FocusPreset,
    },
    FocusStop,
    #[serde(rename_all = "camelCase")]
    OpenKnowledgeDoc {
        doc_id: u32,
    },
    #[serde(rename_all = "camelCase")]
    StorageScan {
        root_id: u32,
    },
    /// Phase 22: start a run profile the user has already confirmed in the Developer Hub (id only, no command)
    #[serde(rename_all = "camelCase")]
    RunProfile {
        /// `rp` + 16 hex
        profile_id: String,
    },
    SystemSummary,
    StorageSummary,
    // Phase 14 — Windows Control Engine actions (typed; Origin::Automation in s-control)
    #[serde(rename_all = "camelCase")]
    SetVolume {
        percent: u32,
    },
    PauseMedia,
    #[serde(rename_all = "camelCase")]
    SetBrightness {
        percent: u32,
    },
    /// locks the session. All four Windows-control actions change something outside S and need the run's own
    /// approval every time (ADR-0019).
    LockComputer,
}

// ── conditions ──

/// Typed fields a condition may read. Each has one value type (number / bool / text).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Field {
    CpuPct,
    MemoryUsedPct,
    MemoryAvailableGb,
    /// lowest free % of the fixed volumes
    DiskFreePct,
    /// local hour 0…23
    Hour,
    /// local weekday 1 (Monday) … 7 (Sunday)
    Weekday,
    AiWaitingSessions,
    AiWorkingSessions,
    /// text: idle | running | paused | done | unknown
    FocusState,
    /// bool, `subject` = project id
    ProjectGitDirty,
    /// text, `subject` = project id
    ProjectGitBranch,
    /// bool, `subject` = project id: S verified a running process/port of the project
    ProjectRunning,
    /// bool: a workspace activation is in progress
    WorkspaceActivating,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum FieldType {
    Number,
    Bool,
    Text,
}

impl Field {
    pub fn ty(self) -> FieldType {
        use Field::*;
        match self {
            CpuPct | MemoryUsedPct | MemoryAvailableGb | DiskFreePct | Hour | Weekday
            | AiWaitingSessions | AiWorkingSessions => FieldType::Number,
            ProjectGitDirty | ProjectRunning | WorkspaceActivating => FieldType::Bool,
            FocusState | ProjectGitBranch => FieldType::Text,
        }
    }
    pub fn needs_subject(self) -> bool {
        matches!(
            self,
            Field::ProjectGitDirty | Field::ProjectGitBranch | Field::ProjectRunning
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(untagged)]
pub enum Val {
    Bool(bool),
    Num(f64),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum Cmp {
    Eq {
        value: Val,
    },
    Ne {
        value: Val,
    },
    Gt {
        value: f64,
    },
    Lt {
        value: f64,
    },
    Between {
        lo: f64,
        hi: f64,
    },
    /// text fields only, case-insensitive
    Contains {
        text: String,
    },
    IsAvailable,
    IsUnavailable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Expr {
    And {
        items: Vec<Expr>,
    },
    Or {
        items: Vec<Expr>,
    },
    Not {
        item: Box<Expr>,
    },
    Test {
        field: Field,
        cmp: Cmp,
        subject: Option<String>,
    },
}

// ── workflow ──

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Policy {
    /// minimum time between two triggered runs (manual runs ignore it); 0…86400
    pub cooldown_s: u32,
    /// whole-run limit including waits; 10…3600
    pub timeout_s: u32,
}

impl Default for Policy {
    fn default() -> Self {
        Policy {
            cooldown_s: 300,
            timeout_s: 900,
        }
    }
}

/// Create / edit input. `base_version` must equal the stored version (optimistic concurrency).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowDraft {
    pub id: Option<String>,
    pub base_version: Option<u32>,
    pub name: String,
    pub description: String,
    pub enabled: bool,
    pub graph: Graph,
    pub policy: Policy,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Workflow {
    pub id: String,
    pub name: String,
    pub description: String,
    /// triggers fire only while enabled; an invalid workflow is never enabled
    pub enabled: bool,
    /// revision, +1 on every save
    pub version: u32,
    pub schema: u32,
    pub template: Option<String>,
    pub graph: Graph,
    pub policy: Policy,
    pub created_at: f64,
    pub updated_at: f64,
    pub last_run: Option<RunBrief>,
    /// the stored record failed re-validation (shown, cannot run)
    pub damaged: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RunBrief {
    pub id: String,
    pub status: RunStatus,
    pub at: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowSummary {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub version: u32,
    pub template: Option<String>,
    pub trigger: Option<String>,
    pub nodes: u32,
    pub max_risk: Risk,
    pub valid: bool,
    pub damaged: bool,
    pub updated_at: f64,
    pub last_run: Option<RunBrief>,
    /// next local fire time of a schedule/interval trigger (only while enabled)
    pub next_fire: Option<f64>,
    /// registered projects referenced by the workflow (Project Details integration)
    pub projects: Vec<String>,
    pub workspaces: Vec<String>,
}

// ── catalog ──

/// Risk of one node, shown as text + glyph. `Confirm` = needs a single-use approval for every run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AuRisk")]
pub enum Risk {
    Read,
    Low,
    Confirm,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SpecInfo {
    /// the `type` tag of `Spec`
    pub id: String,
    pub kind: NodeKind,
    pub risk: Risk,
    pub approval: bool,
    /// may be retried after a failure (read-only, no side effects)
    pub idempotent: bool,
    pub timeout_ms: u32,
    /// i18n key describing the side effect (or "none")
    pub effect: String,
    /// output ports this node offers
    pub ports: Vec<Port>,
    /// where the value comes from (trigger/condition) or what it uses (action)
    pub source: String,
}

// ── validation ──

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    /// i18n key suffix (`au.issue.<code>`)
    pub code: String,
    pub node: Option<String>,
    pub edge: Option<String>,
    pub severity: Severity,
}

// ── runs ──

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum RunStatus {
    Queued,
    Validating,
    Running,
    WaitingForCondition,
    WaitingForApproval,
    WaitingForDelay,
    Completed,
    PartiallyCompleted,
    Failed,
    Cancelled,
    Interrupted,
}

impl RunStatus {
    pub fn terminal(self) -> bool {
        matches!(
            self,
            RunStatus::Completed
                | RunStatus::PartiallyCompleted
                | RunStatus::Failed
                | RunStatus::Cancelled
                | RunStatus::Interrupted
        )
    }
    pub fn as_str(self) -> &'static str {
        match self {
            RunStatus::Queued => "queued",
            RunStatus::Validating => "validating",
            RunStatus::Running => "running",
            RunStatus::WaitingForCondition => "waitingForCondition",
            RunStatus::WaitingForApproval => "waitingForApproval",
            RunStatus::WaitingForDelay => "waitingForDelay",
            RunStatus::Completed => "completed",
            RunStatus::PartiallyCompleted => "partiallyCompleted",
            RunStatus::Failed => "failed",
            RunStatus::Cancelled => "cancelled",
            RunStatus::Interrupted => "interrupted",
        }
    }
    pub fn parse(s: &str) -> RunStatus {
        [
            RunStatus::Queued,
            RunStatus::Validating,
            RunStatus::Running,
            RunStatus::WaitingForCondition,
            RunStatus::WaitingForApproval,
            RunStatus::WaitingForDelay,
            RunStatus::Completed,
            RunStatus::PartiallyCompleted,
            RunStatus::Failed,
            RunStatus::Cancelled,
        ]
        .into_iter()
        .find(|x| x.as_str() == s)
        .unwrap_or(RunStatus::Interrupted)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AuStepResult")]
pub enum StepResult {
    Ok,
    True,
    False,
    /// condition data unavailable/stale, branch stopped
    Unknown,
    Skipped,
    Failed,
    Denied,
    Expired,
    Cancelled,
}

impl StepResult {
    pub fn as_str(self) -> &'static str {
        match self {
            StepResult::Ok => "ok",
            StepResult::True => "true",
            StepResult::False => "false",
            StepResult::Unknown => "unknown",
            StepResult::Skipped => "skipped",
            StepResult::Failed => "failed",
            StepResult::Denied => "denied",
            StepResult::Expired => "expired",
            StepResult::Cancelled => "cancelled",
        }
    }
    pub fn parse(s: &str) -> StepResult {
        [
            StepResult::Ok,
            StepResult::True,
            StepResult::False,
            StepResult::Unknown,
            StepResult::Skipped,
            StepResult::Failed,
            StepResult::Denied,
            StepResult::Expired,
        ]
        .into_iter()
        .find(|x| x.as_str() == s)
        .unwrap_or(StepResult::Cancelled)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ApprovalState {
    None,
    Required,
    Approved,
    Denied,
    Expired,
}

impl ApprovalState {
    pub fn as_str(self) -> &'static str {
        match self {
            ApprovalState::None => "none",
            ApprovalState::Required => "required",
            ApprovalState::Approved => "approved",
            ApprovalState::Denied => "denied",
            ApprovalState::Expired => "expired",
        }
    }
    pub fn parse(s: &str) -> ApprovalState {
        [
            ApprovalState::Required,
            ApprovalState::Approved,
            ApprovalState::Denied,
            ApprovalState::Expired,
        ]
        .into_iter()
        .find(|x| x.as_str() == s)
        .unwrap_or(ApprovalState::None)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StepRecord {
    pub node_id: String,
    pub spec: String,
    pub started_at: f64,
    pub ended_at: Option<f64>,
    pub result: Option<StepResult>,
    /// validation | unavailable | stale | timeout | denied | expired | notFound | forbidden | launchFailed |
    /// cancelled | busy | noWindow | changed | internal
    pub error: Option<String>,
    pub approval: ApprovalState,
    /// where the decision / effect came from (e.g. `system:cache`, `projects`, `user`, `hook`, `ui`)
    pub evidence: Option<String>,
    /// i18n key of a short, non-sensitive note
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    /// Run button / S Command / Home (user)
    Manual,
    Trigger,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RunRecord {
    pub id: String,
    pub workflow_id: String,
    pub workflow_version: u32,
    pub workflow_name: String,
    pub origin: Origin,
    /// trigger type that started it (e.g. `manual`, `schedule`, `aiEvent`)
    pub trigger: String,
    /// `hook` | `test` | `ui` | `system` | `user` | `schedule`
    pub evidence: String,
    pub status: RunStatus,
    pub started_at: f64,
    pub ended_at: Option<f64>,
    pub error: Option<String>,
    pub steps: Vec<StepRecord>,
    /// pending approval of a waiting run (never persisted)
    pub approval: Option<PendingApproval>,
}

/// What the user is asked to approve: the exact resolved action of one node of one run of one workflow version.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PendingApproval {
    pub token: String,
    pub run_id: String,
    pub workflow_id: String,
    pub workflow_name: String,
    pub workflow_version: u32,
    pub node_id: String,
    pub spec: String,
    pub risk: Risk,
    /// display name of the target (project / app / workspace / document), never a path
    pub target: Option<String>,
    /// i18n key of the side effect
    pub effect: String,
    /// steps of a prepared workspace plan (Apply)
    pub plan_steps: Option<u32>,
    pub warnings: Vec<String>,
    pub expires_at: f64,
}

// ── dry-run ──

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Readiness {
    Ready,
    /// the referenced project / app / document / root does not exist (or is not installed)
    Missing,
    /// exists but S may not use it (permission revoked, wrong type)
    Forbidden,
    /// cannot be checked right now (e.g. S window closed, data unavailable)
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Tri {
    True,
    False,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DryStep {
    pub node_id: String,
    pub spec: String,
    pub kind: NodeKind,
    pub risk: Risk,
    pub approval: bool,
    pub readiness: Readiness,
    /// i18n key explaining the readiness / decision
    pub note: Option<String>,
    pub target: Option<String>,
    /// condition evaluated with current data
    pub decision: Option<Tri>,
    /// would this node be reached with the current data (conditions decided now)
    pub reached: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DryRunReport {
    pub valid: bool,
    pub issues: Vec<Issue>,
    pub trigger: Option<String>,
    /// does the trigger's own condition hold right now (threshold triggers), unknown otherwise
    pub trigger_now: Tri,
    pub next_fire: Option<f64>,
    pub steps: Vec<DryStep>,
    pub max_risk: Risk,
    pub approvals: u32,
    /// always true: a simulation is not a guarantee
    pub simulated: bool,
}

// ── overview / events ──

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AutomationOverview {
    pub workflows: u32,
    pub enabled: u32,
    pub running: Vec<RunBrief>,
    pub pending: Vec<PendingApproval>,
    pub last: Option<RunRecord>,
    pub paused: bool,
    pub scheduler: SchedulerStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SchedulerStatus {
    /// time triggers armed
    pub timers: u32,
    /// system triggers watching cached telemetry
    pub watchers: u32,
    pub queued: u32,
    /// events dropped by rate limits / duplicate suppression / recursion protection since start
    pub suppressed: u32,
    pub dropped: u32,
    /// "low-frequency check" interval while system triggers are armed (ms), 0 = no periodic work
    pub tick_ms: u32,
}

/// Something the frontend must show or do (S-internal effects only; nothing on the OS).
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum UiEffect {
    #[serde(rename_all = "camelCase")]
    Notify {
        run_id: String,
        workflow: String,
        text: String,
        /// display name of a related registered project (e.g. of a verified AI event), never a path
        context: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    Activity {
        run_id: String,
        workflow: String,
        text: String,
    },
    #[serde(rename_all = "camelCase")]
    Navigate {
        route: String,
    },
    #[serde(rename_all = "camelCase")]
    FocusStart {
        preset: FocusPreset,
        goal: String,
    },
    FocusStop,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRevision {
    pub version: u32,
    pub saved_at: f64,
    pub nodes: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SaveResult {
    pub workflow: Workflow,
    /// semantic issues; with any error the workflow is stored as a disabled draft
    pub issues: Vec<Issue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TemplateInfo {
    pub id: String,
    pub trigger: String,
    pub nodes: u32,
    pub max_risk: Risk,
    /// what the user must choose before the workflow can be enabled (i18n keys), e.g. `au.need.project`
    pub needs: Vec<String>,
}

/// Something that happened in S that an event trigger may react to. Built by the shell from the owning engine
/// (never from free frontend input, except the Focus timer state which lives in the UI).
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    ProjectOpened {
        project_id: String,
    },
    WorkspaceActivated {
        workspace_id: String,
        ok: bool,
    },
    Ai {
        event: AiEventKind,
        provider: AiProvider,
        project_id: Option<String>,
        /// test-mode or user-marked "testing" session: recorded, never fires a workflow
        synthetic: bool,
    },
    Focus {
        event: FocusEventKind,
    },
    /// Phase 14
    Desktop {
        event: DesktopEventKind,
    },
    /// Phase 15
    AiTask {
        event: AiTaskEventKind,
        provider: AiProvider,
    },
}

impl Event {
    /// effect domain (recursion protection)
    pub fn domain(&self) -> &'static str {
        match self {
            Event::ProjectOpened { .. } => "project",
            Event::WorkspaceActivated { .. } => "workspace",
            Event::Ai { .. } => "ai",
            Event::Focus { .. } => "focus",
            Event::Desktop { .. } => "desktop",
            Event::AiTask { .. } => "aiTask",
        }
    }
    pub fn evidence(&self) -> &'static str {
        match self {
            Event::ProjectOpened { .. } => "projects",
            Event::WorkspaceActivated { .. } => "workspaces",
            Event::Ai { .. } => "hook",
            Event::Focus { .. } => "focus",
            Event::Desktop { .. } => "desktop",
            Event::AiTask { .. } => "orchestrator",
        }
    }
    /// duplicate-suppression key
    pub fn key(&self) -> String {
        match self {
            Event::ProjectOpened { project_id } => format!("p:{project_id}"),
            Event::WorkspaceActivated { workspace_id, ok } => format!("w:{workspace_id}:{ok}"),
            Event::Ai {
                event,
                provider,
                project_id,
                ..
            } => format!(
                "a:{event:?}:{provider:?}:{}",
                project_id.as_deref().unwrap_or("")
            ),
            Event::Focus { event } => format!("f:{event:?}"),
            Event::Desktop { event } => format!("d:{event:?}"),
            Event::AiTask { event, provider } => format!("t:{event:?}:{provider:?}"),
        }
    }
    pub fn project(&self) -> Option<&str> {
        match self {
            Event::ProjectOpened { project_id } => Some(project_id),
            Event::Ai { project_id, .. } => project_id.as_deref(),
            _ => None,
        }
    }
    /// Does this event start a workflow with trigger `t`?
    pub fn matches(&self, t: &Spec) -> bool {
        match (self, t) {
            (Event::ProjectOpened { project_id }, Spec::ProjectOpened { project_id: want }) => {
                want.as_deref().is_none_or(|w| w == project_id)
            }
            (
                Event::WorkspaceActivated { workspace_id, ok },
                Spec::WorkspaceActivated {
                    workspace_id: want,
                    outcome,
                },
            ) => {
                want.as_deref().is_none_or(|w| w == workspace_id)
                    && match outcome {
                        WsOutcome::Any => true,
                        WsOutcome::Succeeded => *ok,
                        WsOutcome::Failed => !*ok,
                    }
            }
            (
                Event::Ai {
                    event, provider, ..
                },
                Spec::AiEvent {
                    event: want,
                    provider: p,
                },
            ) => event == want && p.is_none_or(|p| p == *provider),
            (Event::Focus { event }, Spec::FocusEvent { event: want }) => event == want,
            (Event::Desktop { event }, Spec::DesktopEvent { event: want }) => event == want,
            (
                Event::AiTask { event, provider },
                Spec::AiTaskEvent {
                    event: want,
                    provider: p,
                },
            ) => event == want && p.is_none_or(|p| p == *provider),
            _ => false,
        }
    }
}

impl Screen {
    pub fn route(self) -> &'static str {
        match self {
            Screen::Home => "#/home",
            Screen::Projects => "#/projects",
            Screen::Workspaces => "#/workspaces",
            Screen::System => "#/system",
            Screen::Storage => "#/storage",
            Screen::Ai => "#/ai",
            Screen::Knowledge => "#/knowledge",
            Screen::Automations => "#/automations",
            Screen::Timeline => "#/timeline",
            Screen::Focus => "#/focus",
        }
    }
}
