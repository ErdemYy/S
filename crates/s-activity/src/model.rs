//! Activity model: a closed set of event kinds, sources, confidence levels and the IPC shapes of the Timeline,
//! Focus and summaries. Every value that leaves this crate is built here from validated data.
use serde::{Deserialize, Serialize};
use specta::Type;

/// Earliest accepted timestamp (2020-01-01T00:00:00Z) and the allowed clock skew into the future.
pub const MIN_TS: i64 = 1_577_836_800_000;
pub const FUTURE_SKEW_MS: i64 = 5 * 60_000;
pub const MAX_EVENT_DURATION_MS: i64 = 7 * 86_400_000;
pub const SUBJECT_MAX: usize = 80;

/// Timeline lanes. Each lane is measured on its own; lanes are never added together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum TlKind {
    Project,
    Workspace,
    Focus,
    Break,
    Ai,
    Automation,
    Storage,
    Knowledge,
    System,
    App,
}
impl TlKind {
    pub const ALL: [TlKind; 10] = [
        TlKind::Project,
        TlKind::Workspace,
        TlKind::Focus,
        TlKind::Break,
        TlKind::Ai,
        TlKind::Automation,
        TlKind::Storage,
        TlKind::Knowledge,
        TlKind::System,
        TlKind::App,
    ];
}

/// Which engine observed an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ActSource {
    Projects,
    Workspaces,
    Ai,
    Knowledge,
    Storage,
    Automation,
    Focus,
    System,
    Apps,
}
impl ActSource {
    pub fn as_str(self) -> &'static str {
        match self {
            ActSource::Projects => "projects",
            ActSource::Workspaces => "workspaces",
            ActSource::Ai => "ai",
            ActSource::Knowledge => "knowledge",
            ActSource::Storage => "storage",
            ActSource::Automation => "automation",
            ActSource::Focus => "focus",
            ActSource::System => "system",
            ActSource::Apps => "apps",
        }
    }
}

/// How strong the evidence is: `verified` = S performed or authenticated it itself; `observed` = S measured it
/// (sampler, foreground observer); `reported` = a third party told S (AI hooks).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ActConfidence {
    Verified,
    Observed,
    Reported,
}
impl ActConfidence {
    pub fn as_str(self) -> &'static str {
        match self {
            ActConfidence::Verified => "verified",
            ActConfidence::Observed => "observed",
            ActConfidence::Reported => "reported",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "verified" => Some(ActConfidence::Verified),
            "observed" => Some(ActConfidence::Observed),
            "reported" => Some(ActConfidence::Reported),
            _ => None,
        }
    }
}

/// Events that have no history table of their own and are therefore stored by the activity hub.
/// Source, evidence and confidence follow from the kind: a producer cannot claim stronger evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum IngestKind {
    /// the user opened a registered project from S (S launched it)
    ProjectOpened,
    /// an indexing run of a granted knowledge source finished
    KnowledgeIndexed,
    /// a verified system health warning became active (sampler rule with hold time)
    SystemWarning,
    /// Phase 14: a Windows control action S itself performed (kind + result only; only when the user opted in)
    ControlAction,
    /// Phase 15: an AI task S's orchestrator started / finished (provider + state only; opt-in)
    AiTask,
    /// Phase 16: a voice session ended (outcome + duration only — never audio or words; opt-in)
    VoiceSession,
    /// Phase 21: S Backup created a backup (time and kind only; opt-in)
    Backup,
    /// Phase 26: a work session was prepared again (time only; opt-in)
    Session,
    /// Phase 27: a note was written (time only, at most one per note and ten minutes; opt-in)
    Note,
}
impl IngestKind {
    pub fn as_str(self) -> &'static str {
        match self {
            IngestKind::ProjectOpened => "project.opened",
            IngestKind::KnowledgeIndexed => "knowledge.indexed",
            IngestKind::SystemWarning => "system.warning",
            IngestKind::ControlAction => "control.action",
            IngestKind::AiTask => "ai.task",
            IngestKind::VoiceSession => "voice.session",
            IngestKind::Backup => "backup.created",
            IngestKind::Session => "session.restored",
            IngestKind::Note => "note.saved",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "project.opened" => Some(IngestKind::ProjectOpened),
            "knowledge.indexed" => Some(IngestKind::KnowledgeIndexed),
            "system.warning" => Some(IngestKind::SystemWarning),
            "control.action" => Some(IngestKind::ControlAction),
            "ai.task" => Some(IngestKind::AiTask),
            "voice.session" => Some(IngestKind::VoiceSession),
            "backup.created" => Some(IngestKind::Backup),
            "session.restored" => Some(IngestKind::Session),
            "note.saved" => Some(IngestKind::Note),
            _ => None,
        }
    }
    pub fn source(self) -> ActSource {
        match self {
            IngestKind::ProjectOpened => ActSource::Projects,
            IngestKind::KnowledgeIndexed => ActSource::Knowledge,
            IngestKind::SystemWarning | IngestKind::ControlAction | IngestKind::Backup => {
                ActSource::System
            }
            IngestKind::Session => ActSource::System,
            IngestKind::Note => ActSource::Knowledge,
            IngestKind::AiTask | IngestKind::VoiceSession => ActSource::Ai,
        }
    }
    pub fn lane(self) -> TlKind {
        match self {
            IngestKind::ProjectOpened => TlKind::Project,
            IngestKind::KnowledgeIndexed => TlKind::Knowledge,
            IngestKind::SystemWarning | IngestKind::ControlAction | IngestKind::Backup => {
                TlKind::System
            }
            IngestKind::Session => TlKind::System,
            IngestKind::Note => TlKind::Knowledge,
            IngestKind::AiTask | IngestKind::VoiceSession => TlKind::Ai,
        }
    }
    pub fn evidence(self) -> &'static str {
        match self {
            IngestKind::ProjectOpened => "s-launch",
            IngestKind::KnowledgeIndexed => "s-index",
            IngestKind::SystemWarning => "s-sampler",
            IngestKind::ControlAction => "s-control",
            IngestKind::AiTask => "s-orchestrator",
            IngestKind::VoiceSession => "s-voice",
            IngestKind::Backup => "s-backup",
            IngestKind::Session => "s-session",
            IngestKind::Note => "s-notes",
        }
    }
    pub fn confidence(self) -> ActConfidence {
        match self {
            IngestKind::ProjectOpened
            | IngestKind::KnowledgeIndexed
            | IngestKind::ControlAction
            | IngestKind::AiTask
            | IngestKind::Backup
            | IngestKind::Session
            | IngestKind::Note
            | IngestKind::VoiceSession => ActConfidence::Verified,
            IngestKind::SystemWarning => ActConfidence::Observed,
        }
    }
}

/// An event offered to the hub (untrusted until `validate`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ingest {
    pub kind: IngestKind,
    pub at: i64,
    pub duration_ms: Option<i64>,
    pub project_id: Option<String>,
    pub workspace_id: Option<String>,
    pub session_id: Option<String>,
    /// a display value S owns (project name, rule id) — never a path, title, URL or content
    pub subject: String,
    /// idempotency key: the same logical event always yields the same key
    pub dedup: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reject {
    Time,
    Duration,
    Id,
    Subject,
    Key,
    Duplicate,
    QueueFull,
    Unavailable,
}

/// Ids S itself issues: short, ASCII alphanumeric with `-` / `_` / `:`.
pub fn valid_ref(s: &str, max: usize) -> bool {
    !s.is_empty()
        && s.len() <= max
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b':' | b'.'))
}

/// Display text: control characters, bidi overrides and markup-relevant characters never pass; length bounded.
pub fn safe_subject(s: &str) -> Option<String> {
    let bad = |c: char| {
        c.is_control()
            || matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200B}'..='\u{200F}')
    };
    if s.chars().any(bad) || s.chars().count() > SUBJECT_MAX * 2 {
        return None;
    }
    Some(s.trim().chars().take(SUBJECT_MAX).collect())
}

/// A display value made safe by dropping what `safe_subject` would refuse (for names S already holds).
pub fn subject_lossy(s: &str) -> String {
    s.chars()
        .filter(|c| {
            !c.is_control()
                && !matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200B}'..='\u{200F}')
        })
        .take(SUBJECT_MAX)
        .collect()
}

impl Ingest {
    pub fn validate(&self, now: i64) -> Result<(), Reject> {
        if self.at < MIN_TS || self.at > now + FUTURE_SKEW_MS {
            return Err(Reject::Time);
        }
        if let Some(d) = self.duration_ms
            && !(0..=MAX_EVENT_DURATION_MS).contains(&d)
        {
            return Err(Reject::Duration);
        }
        for id in [&self.project_id, &self.workspace_id] {
            if let Some(v) = id
                && !valid_ref(v, 24)
            {
                return Err(Reject::Id);
            }
        }
        if let Some(v) = &self.session_id
            && !valid_ref(v, 40)
        {
            return Err(Reject::Id);
        }
        if safe_subject(&self.subject).is_none() {
            return Err(Reject::Subject);
        }
        if !valid_ref(&self.dedup, 96) {
            return Err(Reject::Key);
        }
        Ok(())
    }
}

// ── Timeline (IPC) ──

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TimelineQuery {
    /// UTC ms, inclusive
    pub from: f64,
    /// UTC ms, exclusive
    pub to: f64,
    /// empty = all lanes
    pub kinds: Vec<TlKind>,
    pub project_id: Option<String>,
    pub workspace_id: Option<String>,
    /// case- and Turkish-diacritic-insensitive match on the subject
    pub text: Option<String>,
    pub limit: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TimelineEvent {
    /// stable across queries: `<lane prefix>:<source id>`
    pub id: String,
    pub kind: TlKind,
    /// closed i18n sub-key (`projectOpened`, `focusSession`, `aiSession` …)
    pub event: String,
    pub source: ActSource,
    pub start: f64,
    /// None = an instant
    pub end: Option<f64>,
    /// measured duration where it is known (Focus: observed work time; may be less than end − start)
    pub duration_ms: Option<f64>,
    pub project_id: Option<String>,
    pub workspace_id: Option<String>,
    pub session_id: Option<String>,
    pub evidence: String,
    pub confidence: ActConfidence,
    pub subject: String,
    pub state: Option<String>,
    /// an S route (closed set) for "open"
    pub route: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Span {
    pub start: f64,
    pub end: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TimelineResult {
    pub events: Vec<TimelineEvent>,
    pub truncated: bool,
    /// when S was running (union, clipped to the range): outside these spans nothing could be observed
    pub coverage: Vec<Span>,
    pub app_tracking: bool,
}

// ── summaries (IPC) ──

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Bucket {
    pub from: f64,
    pub to: f64,
    /// local day key (YYYY-MM-DD) when the bucket is one calendar day: enables goal and plan figures
    pub day: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SummaryQuery {
    pub buckets: Vec<Bucket>,
    pub project_id: Option<String>,
}

/// Whether S could observe anything in a bucket. `NotObserved` is not "zero activity".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Coverage {
    Observed,
    NotObserved,
    Future,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Share {
    pub id: String,
    pub ms: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BucketSummary {
    pub from: f64,
    pub to: f64,
    pub day: Option<String>,
    pub coverage: Coverage,
    /// S running time (union) — context only, never presented as work time
    pub observed_ms: f64,
    /// human Focus work time: union of observed work intervals
    pub focus_ms: f64,
    pub break_ms: f64,
    pub sessions_completed: u32,
    pub sessions_cancelled: u32,
    pub sessions_interrupted: u32,
    /// AI sessions (reported by hooks): their own union, never added to human time
    pub ai_ms: f64,
    pub ai_sessions: u32,
    pub automation_runs: u32,
    pub automation_ms: f64,
    pub workspace_activations: u32,
    pub project_opens: u32,
    /// distinct projects with any observed interaction in the bucket
    pub projects: Vec<String>,
    /// Focus work time per project (union per project)
    pub focus_by_project: Vec<Share>,
    /// Focus minutes per hour slot from `from` (heatmap)
    pub focus_by_hour: Vec<u32>,
    /// None = the optional app observer had no data for this bucket
    pub app_ms: Option<f64>,
    pub top_apps: Vec<Share>,
    pub goal_min: Option<u32>,
    pub plans_total: u32,
    pub plans_done: u32,
}

// ── Focus (IPC) ──

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Pomodoro,
    Deep,
    Extended,
    Custom,
    Open,
}
impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Pomodoro => "pomodoro",
            Mode::Deep => "deep",
            Mode::Extended => "extended",
            Mode::Custom => "custom",
            Mode::Open => "open",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "pomodoro" => Some(Mode::Pomodoro),
            "deep" => Some(Mode::Deep),
            "extended" => Some(Mode::Extended),
            "custom" => Some(Mode::Custom),
            "open" => Some(Mode::Open),
            _ => None,
        }
    }
    /// (work minutes — None = open-ended, break minutes)
    pub fn defaults(self) -> (Option<u32>, u32) {
        match self {
            Mode::Pomodoro => (Some(25), 5),
            Mode::Deep => (Some(50), 10),
            Mode::Extended => (Some(90), 15),
            Mode::Custom => (Some(40), 8),
            Mode::Open => (None, 10),
        }
    }
}

pub const WORK_MIN: std::ops::RangeInclusive<u32> = 5..=240;
pub const BREAK_MIN: std::ops::RangeInclusive<u32> = 0..=60;
pub const EXTEND_MIN: std::ops::RangeInclusive<u32> = 1..=120;
pub const MAX_PLANNED_MS: i64 = 8 * 3_600_000;
pub const NOTE_MAX: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum FocusState {
    Idle,
    Running,
    Paused,
    Break,
    Completed,
    Cancelled,
    Interrupted,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StartInput {
    pub mode: Mode,
    /// overrides the mode's work minutes (5–240); ignored for `open`
    pub work_min: Option<u32>,
    /// overrides the mode's break minutes (0–60)
    pub break_min: Option<u32>,
    pub project_id: Option<String>,
    pub workspace_id: Option<String>,
    pub plan_id: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FocusStatus {
    pub state: FocusState,
    pub session_id: Option<String>,
    pub mode: Option<Mode>,
    pub project_id: Option<String>,
    pub workspace_id: Option<String>,
    pub plan_id: Option<String>,
    /// None = open-ended
    pub planned_ms: Option<f64>,
    pub break_planned_ms: Option<f64>,
    /// observed work time so far (monotonic)
    pub active_ms: f64,
    pub break_ms: f64,
    pub started_at: Option<f64>,
    /// true while time is being counted (work or break)
    pub ticking: bool,
    pub pauses: u32,
    /// `user` | `suspend` while paused
    pub pause_reason: Option<String>,
    pub note: String,
    /// the engine's wall clock when this status was taken
    pub at: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FocusInterval {
    /// work | break | pause | gap
    pub kind: String,
    pub start: f64,
    pub end: Option<f64>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FocusSession {
    pub id: String,
    pub mode: Mode,
    pub project_id: Option<String>,
    pub workspace_id: Option<String>,
    pub plan_id: Option<String>,
    pub planned_ms: Option<f64>,
    pub break_planned_ms: Option<f64>,
    pub started_at: f64,
    pub ended_at: Option<f64>,
    pub active_ms: f64,
    pub break_ms: f64,
    /// running | paused | completed | cancelled | interrupted
    pub state: String,
    pub note: String,
    pub intervals: Vec<FocusInterval>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionQuery {
    pub from: f64,
    pub to: f64,
    pub project_id: Option<String>,
    pub limit: u32,
}

// ── day plans (IPC) ──

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum PlanState {
    Planned,
    Done,
    Cancelled,
}
impl PlanState {
    pub fn as_str(self) -> &'static str {
        match self {
            PlanState::Planned => "planned",
            PlanState::Done => "done",
            PlanState::Cancelled => "cancelled",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "planned" => Some(PlanState::Planned),
            "done" => Some(PlanState::Done),
            "cancelled" => Some(PlanState::Cancelled),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlanInput {
    /// None = new
    pub id: Option<String>,
    pub day: String,
    pub title: String,
    /// UTC ms; must fall on `day` ± 1 day (local day boundaries are the UI's)
    pub start_at: Option<f64>,
    pub planned_min: u32,
    pub mode: Mode,
    pub project_id: Option<String>,
    pub workspace_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub id: String,
    pub day: String,
    pub title: String,
    pub start_at: Option<f64>,
    pub planned_min: u32,
    pub mode: Mode,
    pub project_id: Option<String>,
    pub workspace_id: Option<String>,
    pub state: PlanState,
    pub session_id: Option<String>,
}

pub const PLANS_PER_DAY: i64 = 24;
pub const PLAN_TITLE_MAX: usize = 80;

// ── privacy / settings (IPC) ──

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ActClearScope {
    All,
    Events,
    Focus,
    Apps,
    Uptime,
}
impl ActClearScope {
    pub fn db(self) -> s_persistence::activity::ClearScope {
        use s_persistence::activity::ClearScope as C;
        match self {
            ActClearScope::All => C::All,
            ActClearScope::Events => C::Events,
            ActClearScope::Focus => C::Focus,
            ActClearScope::Apps => C::Apps,
            ActClearScope::Uptime => C::Uptime,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    pub events: u32,
    pub focus_sessions: u32,
    pub app_intervals: u32,
    pub uptime: u32,
    pub plans: u32,
}
impl From<s_persistence::activity::ActCounts> for Counts {
    fn from(c: s_persistence::activity::ActCounts) -> Self {
        let u = |v: i64| v.clamp(0, u32::MAX as i64) as u32;
        Counts {
            events: u(c.events),
            focus_sessions: u(c.focus_sessions),
            app_intervals: u(c.app_intervals),
            uptime: u(c.uptime),
            plans: u(c.plans),
        }
    }
}

pub const RETENTION_DAYS: std::ops::RangeInclusive<u32> = 7..=365;
pub const DEFAULT_RETENTION_DAYS: u32 = 180;
pub const GOAL_MIN: std::ops::RangeInclusive<u32> = 0..=960;
pub const DEFAULT_GOAL_MIN: u32 = 120;

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// opt-in foreground-application observer (off by default)
    pub app_tracking: bool,
    /// `running` | `off` | `unsupported`
    pub app_observer: String,
    pub retention_days: u32,
    pub daily_goal_min: u32,
    pub counts: Counts,
    pub oldest: Option<f64>,
    pub hub: HubStats,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SettingsPatch {
    pub retention_days: Option<u32>,
    pub daily_goal_min: Option<u32>,
    /// only `false` is accepted here; turning the observer on needs `activity_plan_app_tracking` + execute
    pub app_tracking: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClearInput {
    pub scope: ActClearScope,
    pub from: Option<f64>,
    pub to: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClearPlan {
    pub token: String,
    pub scope: ActClearScope,
    pub from: Option<f64>,
    pub to: Option<f64>,
    pub counts: Counts,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TrackingPlan {
    pub token: String,
    /// what is recorded (closed list of i18n keys)
    pub collects: Vec<String>,
    /// what is never recorded
    pub never: Vec<String>,
    pub supported: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HubStats {
    pub accepted: u32,
    pub duplicates: u32,
    pub rejected: u32,
    pub dropped: u32,
    pub queued: u32,
}
