//! What Personal Intelligence reads from the rest of S, as a trait (dependency inversion, MODULE_CATALOG §1). The
//! IPC shell implements it with the real engines and their existing boundaries (registered projects + vetted git,
//! the Timeline / Focus store, S-orchestrated AI tasks, Knowledge sources the user granted, cached system alerts).
//! Nothing here scans the disk, reads documents, the clipboard, the microphone or another app's data.
use crate::model::GitBrief;

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectInfo {
    pub id: String,
    pub name: String,
}

/// A Timeline event (Phase 10): lane, closed event key, times, project / workspace ids, subject label.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// project | workspace | focus | break | ai | automation | storage | knowledge | system | app
    pub lane: String,
    /// closed i18n sub-key
    pub event: String,
    pub start: f64,
    pub end: Option<f64>,
    pub project_id: Option<String>,
    pub workspace_id: Option<String>,
    /// record label (project / workspace / workflow name); never a path
    pub subject: String,
    pub state: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Timeline {
    pub events: Vec<Event>,
    /// spans S was running (UTC ms)
    pub coverage: Vec<(f64, f64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    pub id: String,
    pub project_id: Option<String>,
    pub started_at: f64,
    pub active_ms: f64,
    pub planned_ms: Option<f64>,
    /// running | paused | completed | cancelled | interrupted
    pub state: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DayPlan {
    pub title: String,
    pub planned_min: u32,
    /// planned | active | done | skipped …
    pub state: String,
    pub project_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AiTask {
    pub id: String,
    pub title: String,
    pub provider: String,
    pub project_id: Option<String>,
    /// draft | awaitingApproval | queued | running | completed | failed | cancelled | interrupted …
    pub state: String,
    /// pending | accepted | … (completed tasks the user has not reviewed are "pending")
    pub review: Option<String>,
    pub created_at: f64,
    pub updated_at: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Workflow {
    pub id: String,
    pub name: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefState {
    Ok,
    /// the record is gone, or the user withdrew S's permission for it
    Gone,
    /// cannot be checked right now
    Unknown,
}

pub trait IntelSource: Send + Sync {
    fn projects(&self) -> Vec<ProjectInfo>;
    /// Vetted read-only git status for one registered project (may be slow; called for few projects only).
    fn git(&self, project_id: &str) -> Option<GitBrief>;
    /// Timeline events in [from, to) (bounded by the source).
    fn timeline(&self, from: f64, to: f64) -> Option<Timeline>;
    fn sessions(&self, from: f64, to: f64) -> Vec<Session>;
    /// Today's Focus day plan (the user's own planned blocks).
    fn day_plan(&self) -> Vec<DayPlan>;
    /// Focus daily goal minutes (user setting), if any.
    fn focus_goal(&self) -> Option<u32>;
    /// Focus right now: "running" / "paused" / "break" and remaining minutes, if a session is live.
    fn focus_now(&self) -> Option<String>;
    fn ai_tasks(&self) -> Vec<AiTask>;
    fn workflows(&self) -> Vec<Workflow>;
    fn workspaces(&self) -> Vec<ProjectInfo>;
    /// Current system health alerts (i18n keys) from the cached sampler; no new reads.
    fn alerts(&self) -> Vec<String>;
    /// Does a referenced record still exist and is S still allowed to use it?
    fn ref_state(&self, kind: &str, id: &str) -> RefState;
    /// Local time offset (minutes east of UTC) for day boundaries.
    fn utc_offset_min(&self) -> i32 {
        0
    }
}
