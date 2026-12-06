//! IPC-facing orchestration types. Every document that comes back from SQLite or the frontend is validated
//! (`validate_*`) before the engine uses it.
use s_ai::model::{AiDept, ProviderId};
use serde::{Deserialize, Serialize};
use specta::Type;

pub const TITLE_MAX: usize = 120;
pub const OBJECTIVE_MAX: usize = 2_000;
pub const INSTRUCTIONS_MAX: usize = 16_000;
pub const SUMMARY_MAX: usize = 16_000;
pub const NAME_MAX: usize = 60;
pub const MODEL_MAX: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiTaskType")]
pub enum TaskType {
    CodeReview,
    Research,
    Documentation,
    Frontend,
    Backend,
    Testing,
    SecurityReview,
    GameDev,
    Design,
    General,
}

impl TaskType {
    pub const ALL: [TaskType; 10] = [
        TaskType::CodeReview,
        TaskType::Research,
        TaskType::Documentation,
        TaskType::Frontend,
        TaskType::Backend,
        TaskType::Testing,
        TaskType::SecurityReview,
        TaskType::GameDev,
        TaskType::Design,
        TaskType::General,
    ];
    /// The Intelligence Office department a task of this type belongs to when the user picked none.
    pub fn default_dept(self) -> AiDept {
        match self {
            TaskType::CodeReview | TaskType::Testing => AiDept::Qa,
            TaskType::Research | TaskType::Documentation | TaskType::General => AiDept::Research,
            TaskType::Frontend => AiDept::Frontend,
            TaskType::Backend => AiDept::Backend,
            TaskType::SecurityReview => AiDept::Security,
            TaskType::GameDev => AiDept::Game3d,
            TaskType::Design => AiDept::Design,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiTaskState")]
pub enum TaskState {
    Draft,
    AwaitingApproval,
    Queued,
    PreparingWorkspace,
    Starting,
    Running,
    WaitingForUser,
    WaitingForDependency,
    Completed,
    Failed,
    Cancelled,
    Interrupted,
    Unknown,
}

impl TaskState {
    pub fn as_str(self) -> &'static str {
        match self {
            TaskState::Draft => "draft",
            TaskState::AwaitingApproval => "awaitingApproval",
            TaskState::Queued => "queued",
            TaskState::PreparingWorkspace => "preparingWorkspace",
            TaskState::Starting => "starting",
            TaskState::Running => "running",
            TaskState::WaitingForUser => "waitingForUser",
            TaskState::WaitingForDependency => "waitingForDependency",
            TaskState::Completed => "completed",
            TaskState::Failed => "failed",
            TaskState::Cancelled => "cancelled",
            TaskState::Interrupted => "interrupted",
            TaskState::Unknown => "unknown",
        }
    }
    pub fn finished(self) -> bool {
        matches!(
            self,
            TaskState::Completed
                | TaskState::Failed
                | TaskState::Cancelled
                | TaskState::Interrupted
                | TaskState::Unknown
        )
    }
    /// A process S started may be alive.
    pub fn live(self) -> bool {
        matches!(self, TaskState::Starting | TaskState::Running)
    }
    /// Approved and waiting inside the plan (no process yet).
    pub fn pending_run(self) -> bool {
        matches!(
            self,
            TaskState::Queued | TaskState::WaitingForDependency | TaskState::WaitingForUser
        )
    }
    /// The draft may still be edited (an edit invalidates any approval).
    pub fn editable(self) -> bool {
        matches!(
            self,
            TaskState::Draft
                | TaskState::AwaitingApproval
                | TaskState::Failed
                | TaskState::Cancelled
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiApprovalState")]
pub enum ApprovalState {
    NotRequested,
    Pending,
    Approved,
    Rejected,
    Expired,
    /// the task, its prompt, provider, workspace, scope or executable changed after approval
    Invalidated,
}

/// What the agent may do. Only scopes the provider itself enforces are offered (see `provider::caps`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiTaskScope")]
pub enum Scope {
    /// read authorised project files, analyse, report â€” no file changes
    ReadOnly,
    /// edit inside an isolated task worktree S prepared (separate approval); never the user's own working tree
    WorkspaceWrite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiDepKind")]
pub enum DepKind {
    /// run after the dependency completed successfully (default)
    AfterSuccess,
    /// run only if the dependency failed â€” the user configured this explicitly
    AfterFailure,
}

impl DepKind {
    pub fn as_str(self) -> &'static str {
        match self {
            DepKind::AfterSuccess => "afterSuccess",
            DepKind::AfterFailure => "afterFailure",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "afterSuccess" => Some(DepKind::AfterSuccess),
            "afterFailure" => Some(DepKind::AfterFailure),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiTaskDep")]
pub struct Dep {
    pub task: String,
    pub kind: DepKind,
}

/// What must happen before a task whose dependencies are met may start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiTaskGate")]
pub enum Gate {
    /// start as soon as the dependencies are met (inside the approved plan)
    Auto,
    /// the user must accept every dependency's result first (Review Center)
    Review,
    /// the user must press Start (manual approval gate)
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiTaskError")]
pub enum ErrorCategory {
    NotInstalled,
    UpdateRequired,
    AuthRequired,
    RateLimited,
    PermissionDenied,
    Timeout,
    ProviderError,
    ExitNonZero,
    SpawnFailed,
    ExecutableChanged,
    WorkspaceUnavailable,
    DependencyNotMet,
    OutputInvalid,
    Interrupted,
    LimitReached,
    /// the provider client reported (or used) access other than the approved one, or could not be verified
    PolicyViolation,
}

impl ErrorCategory {
    pub fn key(self) -> String {
        let s = serde_json::to_value(self)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        format!("orch.err.{s}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiTaskOrigin")]
pub enum Origin {
    User,
    Assistant,
    Automation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiReviewState")]
pub enum ReviewState {
    Pending,
    Accepted,
    Rejected,
}

/// Token counts the provider itself reported (never estimated by S). `costUsd` is Claude Code's own client-side
/// estimate and is labelled as such in the UI.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiTaskUsage")]
pub struct Usage {
    pub input_tokens: Option<f64>,
    pub output_tokens: Option<f64>,
    pub cached_input_tokens: Option<f64>,
    pub reasoning_tokens: Option<f64>,
    pub provider_cost_estimate_usd: Option<f64>,
    pub turns: Option<f64>,
}

/// Where the task runs. Paths are not sent to the UI for project folders (the project name is); the task worktree
/// folder name and branch are shown because the user approved creating them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[serde(rename = "AiTaskWorkspace")]
pub enum Workspace {
    /// the registered project folder itself (read-only tasks only)
    Project,
    /// an isolated worktree on its own branch, created by S with the user's approval
    Worktree {
        branch: String,
        base: String,
        folder: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiTask")]
pub struct Task {
    pub id: String,
    pub title: String,
    /// what the user wants (shown; part of the prompt)
    pub objective: String,
    /// the exact instructions S sends (after approval, never changed without a new approval)
    pub instructions: String,
    pub provider: ProviderId,
    pub agent_id: Option<String>,
    pub model: Option<String>,
    pub project_id: Option<String>,
    pub dept: Option<AiDept>,
    pub task_type: TaskType,
    pub scope: Scope,
    pub deps: Vec<Dep>,
    pub gate: Gate,
    pub max_minutes: u32,
    pub state: TaskState,
    pub approval: ApprovalState,
    /// increases on every edit; part of the approval digest
    pub version: u32,
    pub origin: Origin,
    pub workspace: Option<Workspace>,
    /// a provider session to continue (official resume only)
    pub resume_session: Option<String>,
    pub created_at: f64,
    pub updated_at: f64,
    pub started_at: Option<f64>,
    pub ended_at: Option<f64>,
    pub session_id: Option<String>,
    pub exit_code: Option<i32>,
    pub error: Option<ErrorCategory>,
    pub usage: Option<Usage>,
    pub review: Option<ReviewState>,
    /// the user pressed Start on a manual gate
    pub released: bool,
    pub cancel_requested: bool,
    /// i18n key of what the task waits for (dependency, review, manual start, provider limit)
    pub waiting: Option<String>,
    /// last normalised provider event (bounded, sanitised)
    pub last_event: Option<String>,
    pub last_event_at: Option<f64>,
    /// the content of the prompt / result was not kept (privacy switch off): only metadata remains
    pub content_dropped: bool,
}

/// What the user edits in the Task Studio (validated in Rust).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "AiTaskDraft")]
pub struct Draft {
    pub id: Option<String>,
    pub title: String,
    pub objective: String,
    pub instructions: String,
    pub provider: ProviderId,
    pub agent_id: Option<String>,
    pub model: Option<String>,
    pub project_id: Option<String>,
    pub dept: Option<AiDept>,
    pub task_type: TaskType,
    pub scope: Scope,
    pub deps: Vec<Dep>,
    pub gate: Gate,
    pub max_minutes: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "AiAgentProfile")]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub provider: ProviderId,
    pub dept: AiDept,
    pub preferred_types: Vec<TaskType>,
    /// default for new drafts only â€” never widens an approved task
    pub default_scope: Scope,
    pub model: Option<String>,
    pub max_concurrent: u8,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "AiTeamRole")]
pub struct Role {
    pub role: String,
    pub agent_id: Option<String>,
    pub task_type: TaskType,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "AiTeam")]
pub struct Team {
    pub id: String,
    pub name: String,
    pub roles: Vec<Role>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiChangedFile")]
pub struct ChangedFile {
    /// path relative to the task worktree (from git, never from the model)
    pub path: String,
    /// `A` added Â· `M` modified Â· `D` deleted Â· `R` renamed Â· `?` new untracked
    pub status: String,
    pub added: Option<u32>,
    pub removed: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiTaskResult")]
pub struct TaskResult {
    /// the provider's final text (AI-generated, not verified by S)
    pub summary: String,
    pub summary_truncated: bool,
    /// the provider's own success flag from its result event
    pub provider_success: Option<bool>,
    /// process exit code observed by S
    pub exit_code: Option<i32>,
    /// files changed in the task worktree, read by S from git (verified)
    pub changed_files: Vec<ChangedFile>,
    /// files the provider *said* it changed (Codex `file_change` items) â€” a claim
    pub claimed_files: Vec<String>,
    /// tool names the provider refused because S did not allow them
    pub permission_denials: Vec<String>,
    /// tests S itself observed passing â€” always empty in this phase (S runs no test command); a provider saying
    /// "all tests passed" is never counted here
    pub verified_tests: Vec<String>,
    /// optional bounded normalised event log (only with the user's opt-in)
    pub events: Vec<LiveEvent>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiLiveEvent")]
pub struct LiveEvent {
    pub at: f64,
    /// `init` Â· `text` Â· `tool` Â· `toolResult` Â· `denied` Â· `usage` Â· `result` Â· `error` Â· `retry` Â· `status`
    pub kind: String,
    /// sanitised, bounded text (never tool input/output contents)
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "AiTaskLimits")]
pub struct Limits {
    pub max_concurrent: u8,
    pub per_provider: u8,
    pub daily_tasks: u16,
    pub max_minutes: u32,
    pub max_chain_depth: u8,
    pub max_turns: u16,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_concurrent: 2,
            per_provider: 1,
            daily_tasks: 20,
            max_minutes: 30,
            max_chain_depth: 5,
            max_turns: 40,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "AiTaskPrivacy")]
pub struct Privacy {
    /// keep task instructions and result text in S's database (off: metadata only)
    pub keep_content: bool,
    /// keep a bounded normalised event log with each result (default off; never raw tool I/O)
    pub keep_events: bool,
    pub retention_days: u16,
}

impl Default for Privacy {
    fn default() -> Self {
        Privacy {
            keep_content: true,
            keep_events: false,
            retention_days: 30,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AiTaskSettings")]
pub struct Settings {
    pub limits: Limits,
    pub privacy: Privacy,
}

pub fn valid_id(s: &str, prefix: &str) -> bool {
    s.len() == 18
        && s.starts_with(prefix)
        && s[2..]
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// Model names are passed as one argv element: letters, digits and `.-_:/[]` only, never a leading `-`.
pub fn valid_model(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= MODEL_MAX
        && !s.starts_with('-')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-:/[]".contains(&b))
}

/// A provider session id S may pass back for an official resume: UUID-like or Codex thread names.
pub fn valid_session(s: &str) -> bool {
    (8..=80).contains(&s.len())
        && !s.starts_with('-')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
