//! Contracts for later phases. Data only: nothing here starts, schedules or suggests anything by itself.
//! - Phase 27 (S Note Studio) can adopt [`crate::model::Notes`] as a note kind.
//! - Phase 29 (S Proactive) can read [`SessionEvent`]s; `Continuity` exists only after the user approved it there.
//! - Phase 32 (S 3D World) can read [`Environment`] summaries.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum SessionEvent {
    Available { session_id: String },
    Interrupted { session_id: String, run_id: String },
    RestoreCompleted { session_id: String, partial: bool },
    RestoreFailed { session_id: String },
    Continuity { session_id: String },
}

/// Counts and links only: no addresses, notes, titles or window places.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Environment {
    pub session_id: String,
    pub name: String,
    pub project_id: Option<String>,
    pub workspace_id: Option<String>,
    pub apps: u32,
    pub tabs: u32,
    pub terminals: u32,
    pub services: u32,
    pub references: u32,
}
