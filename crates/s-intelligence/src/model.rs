//! Personal Intelligence data model. Everything here is either written by the user, approved by the user, or an
//! S-made suggestion that is visibly marked as such and stays inactive until approved. Derived views (continuity,
//! analytics, briefing, recommendations) are computed on demand from the other engines and are never stored.
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::BTreeMap;

// ── limits ──
pub const MAX_MEMORIES: usize = 1000;
pub const MAX_SUGGESTED: usize = 30;
pub const MAX_CONTENT: usize = 1000;
pub const MAX_LABEL: usize = 80;
pub const MAX_LIST: usize = 12;
pub const MAX_GOALS: usize = 100;
pub const MAX_MILESTONES: usize = 20;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type, PartialOrd, Ord,
)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntCategory")]
pub enum Category {
    Preference,
    ProjectDecision,
    Convention,
    Routine,
    LearningGoal,
    Fact,
    AssistantPreference,
    Technology,
    Milestone,
    NextStep,
    Note,
}

impl Category {
    pub const ALL: [Category; 11] = [
        Category::Preference,
        Category::ProjectDecision,
        Category::Convention,
        Category::Routine,
        Category::LearningGoal,
        Category::Fact,
        Category::AssistantPreference,
        Category::Technology,
        Category::Milestone,
        Category::NextStep,
        Category::Note,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Category::Preference => "preference",
            Category::ProjectDecision => "projectDecision",
            Category::Convention => "convention",
            Category::Routine => "routine",
            Category::LearningGoal => "learningGoal",
            Category::Fact => "fact",
            Category::AssistantPreference => "assistantPreference",
            Category::Technology => "technology",
            Category::Milestone => "milestone",
            Category::NextStep => "nextStep",
            Category::Note => "note",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.key() == s)
    }
}

/// How a memory came to exist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntOrigin")]
pub enum Origin {
    /// typed in Memory Studio
    User,
    /// an explicit "remember …" request in the Assistant, approved on its card
    Assistant,
    /// proposed by S from evidence; inactive until the user approves it
    Suggestion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntMemState")]
pub enum MemState {
    Active,
    Suggested,
}

/// What a memory points at (ids and display labels only; never a path or a document body).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "IntRef")]
pub struct SourceRef {
    /// project | knowledge | aiTask | workspace | automation | focus | report
    pub kind: String,
    pub id: String,
    pub label: String,
}

pub const REF_KINDS: [&str; 7] = [
    "project",
    "knowledge",
    "aiTask",
    "workspace",
    "automation",
    "focus",
    "report",
];

/// A fact behind a suggestion or recommendation (counts and dates from S's own records).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntEvidence")]
pub struct Evidence {
    /// i18n key of what was observed
    pub key: String,
    pub params: BTreeMap<String, String>,
    pub count: u32,
    pub first_at: Option<f64>,
    pub last_at: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntRetention")]
pub enum Retention {
    Keep,
    Days30,
    Days90,
    Days365,
}

impl Retention {
    pub fn days(self) -> Option<i64> {
        match self {
            Retention::Keep => None,
            Retention::Days30 => Some(30),
            Retention::Days90 => Some(90),
            Retention::Days365 => Some(365),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntMemory")]
pub struct Memory {
    pub id: String,
    pub category: Category,
    pub content: String,
    pub origin: Origin,
    pub source_ref: Option<SourceRef>,
    pub project_id: Option<String>,
    pub state: MemState,
    /// "stated" (the user said it) or "evidence" (S observed it; see `evidence`)
    pub basis: String,
    pub evidence: Vec<Evidence>,
    pub enabled: bool,
    pub pinned: bool,
    /// the Assistant may use it as context (local answers; never sent to an external model in Phase 18)
    pub assistant_use: bool,
    pub retention: Retention,
    pub created_at: f64,
    pub updated_at: f64,
    /// guard flags: "instructionLike" (looks like an instruction to an AI — kept as data, never used as context)
    pub flags: Vec<String>,
    /// stable fingerprint of a suggestion (so a rejected one is not proposed again)
    pub fingerprint: Option<String>,
}

/// New / edited memory from the user (Memory Studio) or an approved Assistant card.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "IntMemoryInput")]
pub struct MemoryInput {
    pub category: Category,
    pub content: String,
    pub project_id: Option<String>,
    pub source_ref: Option<SourceRef>,
    pub pinned: bool,
    pub assistant_use: bool,
    pub retention: Retention,
}

/// A present field (even `null`) is `Some(..)`; only an absent field is `None` (with `#[serde(default)]`).
fn present_or_null<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<Option<String>>, D::Error> {
    Option::<String>::deserialize(d).map(Some)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "IntMemoryPatch")]
pub struct MemoryPatch {
    pub content: Option<String>,
    pub category: Option<Category>,
    /// absent = unchanged; `null` = clear the project (PI-05); a string = move to that project
    #[serde(default, deserialize_with = "present_or_null")]
    #[specta(type = Option<String>)]
    pub project_id: Option<Option<String>>,
    pub enabled: Option<bool>,
    pub pinned: Option<bool>,
    pub assistant_use: Option<bool>,
    pub retention: Option<Retention>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntHistoryRow")]
pub struct HistoryView {
    pub memory_id: String,
    /// created | edited | approved | rejected | enabled | disabled | pinned | unpinned | removed | expired | suggested
    pub action: String,
    pub at: f64,
}

/// A memory plus whether its reference still resolves (a removed / revoked source is shown, never hidden).
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntMemoryView")]
pub struct MemoryView {
    pub memory: Memory,
    /// None = no reference; Some(true) = resolves; Some(false) = the source is gone or no longer authorised
    pub ref_ok: Option<bool>,
    /// not updated for a long time (may be out of date)
    pub stale: bool,
    pub project_name: Option<String>,
}

// ── profile ──

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "IntWorkHours")]
pub struct WorkHours {
    /// minutes from local midnight
    pub start: u16,
    pub end: u16,
    /// 1 = Monday … 7 = Sunday
    pub days: Vec<u8>,
}

/// The user's own profile. Every field is optional; S never fills one in by guessing.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "IntProfile")]
pub struct Profile {
    pub name: Option<String>,
    /// "tr" | "en"
    pub language: Option<String>,
    pub work_areas: Vec<String>,
    /// project ids
    pub favorite_projects: Vec<String>,
    /// provider ids (claude, codex, ollama, …)
    pub ai_providers: Vec<String>,
    pub dev_tools: Vec<String>,
    pub work_hours: Option<WorkHours>,
    pub focus_minutes: Option<u16>,
    /// "all" | "important" | "none"
    pub notifications: Option<String>,
    /// "short" | "detailed"
    pub answer_length: Option<String>,
    /// workspace id
    pub default_workspace: Option<String>,
    pub learning_goals: Vec<String>,
    pub personal_goals: Vec<String>,
}

// ── privacy / behaviour settings ──

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "IntSettings")]
pub struct Settings {
    /// the whole Personal Intelligence layer (off: nothing is read, derived or used; stored records stay)
    pub enabled: bool,
    /// use the profile and approved memories to tailor briefings and Assistant answers
    pub personalization: bool,
    /// propose memories from S's own records (off by default)
    pub suggestions: bool,
    /// the Assistant may use approved memories (local answers)
    pub assistant_memory: bool,
    /// recommendations on Home / the Center
    pub recommendations: bool,
    /// minimal Island activities (no memory content)
    pub island: bool,
    /// personal layer in the System Atlas
    pub atlas: bool,
    /// Home cards in order; hidden ones are absent
    pub home_cards: Vec<String>,
}

pub const HOME_CARDS: [&str; 6] = ["briefing", "resume", "goals", "suggestions", "focus", "ai"];

impl Default for Settings {
    fn default() -> Self {
        Settings {
            enabled: true,
            personalization: true,
            suggestions: false,
            assistant_memory: true,
            recommendations: true,
            island: false,
            atlas: true,
            home_cards: vec![
                "briefing".into(),
                "resume".into(),
                "goals".into(),
                "suggestions".into(),
            ],
        }
    }
}

// ── goals ──

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntGoalKind")]
pub enum GoalKind {
    Project,
    WeeklyFocus,
    Learning,
    Task,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "IntMilestone")]
pub struct Milestone {
    pub title: String,
    pub done: bool,
    pub done_at: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntGoal")]
pub struct Goal {
    pub id: String,
    pub kind: GoalKind,
    pub title: String,
    pub project_id: Option<String>,
    /// weekly focus target (minutes)
    pub target_minutes: Option<u32>,
    /// YYYY-MM-DD
    pub due: Option<String>,
    pub milestones: Vec<Milestone>,
    /// set by the user only
    pub done: bool,
    pub archived: bool,
    pub created_at: f64,
    pub updated_at: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "IntGoalInput")]
pub struct GoalInput {
    pub kind: GoalKind,
    pub title: String,
    pub project_id: Option<String>,
    pub target_minutes: Option<u32>,
    pub due: Option<String>,
    pub milestones: Vec<Milestone>,
    pub done: bool,
    pub archived: bool,
}

/// Progress from real data only: measured focus minutes, or milestones the user ticked.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntGoalView")]
pub struct GoalView {
    pub goal: Goal,
    /// 0–100 when it can be measured; None = nothing measurable (S does not invent progress)
    pub percent: Option<u32>,
    /// measured value (focus minutes this week) when the goal is a focus goal
    pub measured_minutes: Option<u32>,
    pub milestones_done: u32,
    /// "onTrack" | "due" | "overdue" | "done" | "open"
    pub status: String,
    pub project_name: Option<String>,
}

// ── derived views ──

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntRow")]
pub struct Row {
    /// i18n key
    pub k: String,
    pub v: String,
    /// `v` is data (a user / record text), not an i18n key
    pub literal: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntStep")]
pub struct Step {
    /// i18n key of the step kind (int.step.*)
    pub key: String,
    /// record text shown as data
    pub text: String,
    /// where it comes from (never invented)
    pub source: SourceRef,
    /// an S route to open (closed set)
    pub route: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntGit")]
pub struct GitBrief {
    pub branch: Option<String>,
    pub changed: u32,
    pub ahead: Option<u32>,
    pub behind: Option<u32>,
    /// when S read it
    pub at: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntContinuity")]
pub struct Continuity {
    pub project_id: String,
    pub project_name: String,
    /// "running" | "awaitingApproval" | "openItems" | "idle" | "noData"
    pub status: String,
    pub git: Option<GitBrief>,
    /// i18n sub-key of the last S timeline event for the project, with its time
    pub last_event: Option<(String, f64)>,
    pub last_focus: Option<FocusBrief>,
    pub ai_active: Vec<AiBrief>,
    pub ai_review: Vec<AiBrief>,
    pub decisions: Vec<Memory>,
    pub next_steps: Vec<Memory>,
    pub open_tasks: Vec<Step>,
    pub related: Vec<SourceRef>,
    pub last_note: Option<Memory>,
    /// ordered, each step from a real record; empty when there is nothing to continue
    pub plan: Vec<Step>,
    /// the most recent activity time S knows for this project (None = never observed)
    pub last_at: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntFocusBrief")]
pub struct FocusBrief {
    pub at: f64,
    pub minutes: u32,
    pub state: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntAiBrief")]
pub struct AiBrief {
    pub id: String,
    pub title: String,
    pub provider: String,
    pub state: String,
    pub updated_at: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntRange")]
pub enum Range {
    Day,
    Week,
    Month,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntProjectMinutes")]
pub struct ProjectMinutes {
    pub project_id: Option<String>,
    pub name: Option<String>,
    pub minutes: u32,
    pub sessions: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntAnalytics")]
pub struct Analytics {
    pub range: Range,
    pub from: f64,
    pub to: f64,
    /// hours S was running in the range (outside them nothing could be observed)
    pub observed_hours: f64,
    /// too little observation to describe the period
    pub insufficient: bool,
    /// human focus time (measured active minutes of focus sessions) — AI runtime is never added
    pub focus_minutes: u32,
    pub focus_sessions: u32,
    pub focus_completed: u32,
    pub by_project: Vec<ProjectMinutes>,
    pub ai_created: u32,
    pub ai_completed: u32,
    pub ai_failed: u32,
    pub ai_open: u32,
    pub automation_runs: u32,
    pub workspace_activations: u32,
    pub apps_launched: u32,
    /// days of the range with any S observation
    pub observed_days: u32,
    pub goals: Vec<GoalView>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntRecommendation")]
pub struct Recommendation {
    /// stable key (dismiss / mute)
    pub key: String,
    /// i18n key (int.rec.*)
    pub kind: String,
    pub params: BTreeMap<String, String>,
    pub evidence: Vec<Evidence>,
    /// an S route the user may open (never executed by S)
    pub route: Option<String>,
    pub priority: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntAutomationProposal")]
pub struct AutomationProposal {
    pub key: String,
    /// i18n key (int.auto.*)
    pub kind: String,
    pub params: BTreeMap<String, String>,
    pub evidence: Vec<Evidence>,
    /// trigger + steps described with ids and labels; created only by the user in Automations
    pub trigger: String,
    pub steps: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntPlanItem")]
pub struct PlanItem {
    pub title: String,
    pub planned_min: u32,
    pub state: String,
    pub project_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntBriefing")]
pub struct Briefing {
    pub generated_at: f64,
    pub name: Option<String>,
    /// today's planned blocks (Focus day plan) — the user's own priorities
    pub priorities: Vec<PlanItem>,
    pub personal_goals: Vec<String>,
    pub projects: Vec<Continuity>,
    pub ai_pending: Vec<AiBrief>,
    pub ai_awaiting: Vec<AiBrief>,
    pub ai_done: Vec<AiBrief>,
    pub focus_minutes_today: Option<u32>,
    pub focus_goal_minutes: Option<u32>,
    pub focus_now: Option<String>,
    pub open_items: u32,
    pub alerts: Vec<String>,
    pub goals: Vec<GoalView>,
    pub next: Vec<Recommendation>,
    /// nothing to report yet (fresh install / everything off)
    pub empty: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntContextItem")]
pub struct ContextItem {
    /// userPreference | projectMemory | projectDecision | profile | focusHistory | aiTask | liveSystem | knowledge
    pub kind: String,
    pub text: String,
    pub source: Option<SourceRef>,
    pub memory_id: Option<String>,
    pub stale: bool,
    pub score: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntContext")]
pub struct ContextPack {
    pub items: Vec<ContextItem>,
    pub chars: u32,
    pub budget: u32,
    /// memories that matched but were left out (budget, instruction-like, disabled for the Assistant)
    pub withheld: u32,
    /// whether anything here may go to an external model (always false in Phase 18)
    pub external_allowed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntPrivacy")]
pub struct PrivacyReport {
    pub settings: Settings,
    pub profile_fields: u32,
    pub memories_active: u32,
    pub memories_disabled: u32,
    pub memories_suggested: u32,
    pub by_category: Vec<(Category, u32)>,
    pub goals: u32,
    pub history_rows: u32,
    pub bytes: f64,
    /// the data sources Personal Intelligence reads (i18n keys)
    pub sources: Vec<String>,
    /// SQLite is not encrypted; deleting a record does not guarantee physical erasure on disk
    pub encrypted: bool,
    pub secure_erase: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntOverview")]
pub struct Overview {
    pub settings: Settings,
    pub profile: Profile,
    pub memories: u32,
    pub suggested: u32,
    pub goals: u32,
    pub recommendations: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntExport")]
pub struct Export {
    pub format: String,
    pub exported_at: f64,
    pub profile: Profile,
    pub memories: Vec<Memory>,
    pub goals: Vec<Goal>,
    pub settings: Settings,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "IntClearPlan")]
pub struct ClearPlan {
    pub token: String,
    /// what would be removed
    pub memories: u32,
    pub suggested: u32,
    pub goals: u32,
    pub history: u32,
    pub profile: bool,
    pub scope: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "IntClearInput")]
pub struct ClearInput {
    /// "all" | "category" | "suggested" | "history" | "profile"
    pub scope: String,
    pub category: Option<Category>,
}
