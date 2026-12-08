//! What the Assistant needs from the rest of S, as a trait (dependency inversion, MODULE_CATALOG §1). The IPC shell
//! implements it with the real engines and their existing boundaries (Phase 03 cached telemetry, Phase 04 launch
//! plans + vetted git, Phase 05 workspace plans, Phase 06 granted roots, Phase 08 scoped documents, Phase 09 dry
//! runs + run approvals, Phase 10 Focus); tests use a fake. The Assistant itself has no filesystem, shell, SQL or
//! network access to S data — only these typed calls.
use crate::model::{ContextKind, Row, SourceRef};
use crate::tools::ToolCall;
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostError {
    NotFound,
    /// several different things match; S does not pick one
    Ambiguous,
    Forbidden,
    Unavailable,
    Busy,
    Changed,
    Failed,
    Timeout,
}

impl HostError {
    pub fn key(self) -> &'static str {
        match self {
            HostError::NotFound => "asl.err.notFound",
            HostError::Ambiguous => "asl.err.ambiguous",
            HostError::Forbidden => "asl.err.forbidden",
            HostError::Unavailable => "asl.err.unavailable",
            HostError::Busy => "asl.err.busy",
            HostError::Changed => "asl.err.changed",
            HostError::Failed => "asl.err.failed",
            HostError::Timeout => "asl.err.timeout",
        }
    }
}

/// Result of a read tool. `value` is compact, path-free JSON for a model; `rows` are what the user sees.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolData {
    pub value: Value,
    pub rows: Vec<Row>,
    pub sources: Vec<SourceRef>,
    pub category: ContextKind,
    /// contains third-party text (document passages): data, never instructions
    pub untrusted: bool,
}

/// A controlled action resolved against live state, ready to be shown on an approval card.
#[derive(Debug, Clone, PartialEq)]
pub struct Prepared {
    pub call: ToolCall,
    /// display title (record name; never a path)
    pub title: String,
    pub rows: Vec<Row>,
    pub warnings: Vec<String>,
    /// the owning engine's own single-use token (workspace plan / automation run approval), kept server-side
    pub engine_token: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    pub id: String,
    pub name: String,
}

pub trait AssistantHost: Send + Sync {
    /// Run a read tool (`call.is_read()`); never changes anything.
    fn read(&self, call: &ToolCall) -> Result<ToolData, HostError>;
    /// Resolve a controlled action against live state (record exists, inside its scope, engine plan); no effect.
    fn prepare(&self, call: &ToolCall) -> Result<Prepared, HostError>;
    /// Execute an approved, re-validated action through the owning engine. Returns result rows.
    fn apply(&self, p: &Prepared) -> Result<Vec<Row>, HostError>;
    /// Release an engine token of a plan that will not run.
    fn discard(&self, p: &Prepared);
    /// Registered projects / workspaces / workflows (id + display name) for deterministic entity matching.
    fn projects(&self) -> Vec<Named>;
    fn workspaces(&self) -> Vec<Named>;
    fn workflows(&self) -> Vec<Named>;
    /// Registered, available applications (Phase 13): id = app key, name = label or an alias (several entries may
    /// share one id). Used only for deterministic entity matching.
    fn apps(&self) -> Vec<Named> {
        Vec::new()
    }
    /// The workspace stated as belonging to a project (Phase 05 project link), if exactly one.
    fn workspace_for_project(&self, _project_id: &str) -> Option<String> {
        None
    }
    /// Phase 18: the user's approved memories matching their words (id + short excerpt), for "forget …".
    fn find_memories(&self, _query: &str) -> Vec<Named> {
        Vec::new()
    }
    /// Informational hardware facts for local-model guidance.
    fn hardware(&self) -> Option<crate::model::HardwareHint> {
        None
    }
}
