//! What the automation engine needs from the rest of S, as traits (dependency inversion, MODULE_CATALOG §1):
//! the IPC shell implements them with the real engines (projects, workspaces, storage, knowledge, system, AI)
//! and their existing security boundaries; tests use a fake.
//!
//! The split is deliberate: **dry-run only ever receives a `&dyn Probe`** (read-only by type), so a simulation
//! cannot reach a side-effecting method.
use crate::cond::{FactKey, Facts};
use crate::model::{FocusPreset, Readiness, Spec, UiEffect};

/// Read-only access (facts, readiness, display names).
pub trait Probe: Send + Sync {
    /// Current values of the requested facts from cached / cheap sources (never starts a scan or new sampling).
    fn facts(&self, keys: &[FactKey]) -> Facts;
    /// Active verified system alerts as `(alert id, rule)` (None = health data unavailable).
    fn alerts(&self) -> Option<Vec<(String, String)>>;
    /// Can this action's target be used right now? Returns readiness, a safe display name (never a path) and an
    /// optional i18n note.
    fn check(&self, spec: &Spec) -> (Readiness, Option<String>, Option<&'static str>);
    /// The main window exists (UI-only effects can be shown).
    fn ui_attached(&self) -> bool;
    /// Display name of a registered project (never a path).
    fn project_name(&self, project_id: &str) -> Option<String>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActError {
    NotFound,
    Forbidden,
    Busy,
    LaunchFailed,
    NoWindow,
    Unavailable,
    Changed,
    Timeout,
    Internal,
}

impl ActError {
    pub fn category(self) -> &'static str {
        match self {
            ActError::NotFound => "notFound",
            ActError::Forbidden => "forbidden",
            ActError::Busy => "busy",
            ActError::LaunchFailed => "launchFailed",
            ActError::NoWindow => "noWindow",
            ActError::Unavailable => "unavailable",
            ActError::Changed => "changed",
            ActError::Timeout => "timeout",
            ActError::Internal => "internal",
        }
    }
    /// worth a bounded retry for an idempotent step
    pub fn transient(self) -> bool {
        matches!(self, ActError::Busy | ActError::Unavailable)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedPlan {
    /// the workspaces engine's own single-use plan token (stays server-side)
    pub token: String,
    pub steps: u32,
    pub warnings: Vec<String>,
    pub target: Option<String>,
}

/// Side effects. Every method goes through the owning engine's existing validation and security boundary.
pub trait Host: Probe {
    /// Open folder / IDE / registered app / knowledge document, start a storage scan.
    fn perform(&self, spec: &Spec) -> Result<&'static str, ActError>;
    /// Short, non-persisted summary text (system / storage) for a notification.
    fn summary(&self, spec: &Spec) -> Result<String, ActError>;
    fn workspace_plan(&self, workspace_id: &str) -> Result<PreparedPlan, ActError>;
    fn workspace_apply(&self, token: &str) -> Result<(), ActError>;
    fn workspace_discard(&self, token: &str);
    /// Deliver an S-internal effect to the frontend.
    fn ui(&self, effect: UiEffect);
    /// Runs / approvals / overview changed (coalesced by the shell).
    fn changed(&self);
    /// Phase 10 native Focus engine: start a session unless one is running or paused (never interrupts one).
    /// `None` = this host has no native engine and the UI timer handles the action.
    fn focus_start(
        &self,
        _preset: FocusPreset,
        _goal: &str,
    ) -> Option<Result<&'static str, ActError>> {
        None
    }
    /// Stop a running or paused Focus session (`None` as above).
    fn focus_stop(&self) -> Option<Result<&'static str, ActError>> {
        None
    }
}
