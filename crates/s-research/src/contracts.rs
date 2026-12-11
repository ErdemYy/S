//! Typed contracts for later phases. **Types only**: nothing here runs, schedules or monitors anything.
//!
//! - Phase 27 S Note Studio: a research note it may import (title, body, cited sources) — built only on an explicit
//!   user action.
//! - Phase 29 S Proactive: a research topic the user approved for watching, the events it would raise and the plan
//!   it would have to show again. No monitoring exists in Phase 25: no scheduler, no crawler, no automatic paid call.
//! - Phase 30 S Plugin Studio: the research capabilities a plugin could ask for; every one of them still goes
//!   through the same plan → approval → run path and the same network policy.
use crate::model::{Mode, ProviderId};
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResNoteDraft")]
pub struct NoteDraft {
    pub session_id: String,
    pub title: String,
    pub body: String,
    /// `S1` ids with their addresses, as cited in the body
    pub sources: Vec<(String, String)>,
    pub project_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResTopicRef")]
pub struct TopicRef {
    pub collection_id: Option<String>,
    pub question: String,
    pub mode: Mode,
}

/// What a future watcher would need the user to approve: every run still shows its plan; nothing is paid silently.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResMonitoringPlan")]
pub struct MonitoringPlan {
    pub topic: TopicRef,
    pub providers: Vec<ProviderId>,
    /// days between checks the user would allow (not used in Phase 25)
    pub every_days: u32,
    /// a paid provider is never used without a new approval
    pub paid_allowed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[serde(rename = "ResEvent")]
pub enum ResearchEvent {
    Started {
        session_id: String,
    },
    Completed {
        session_id: String,
        partial: bool,
    },
    Cancelled {
        session_id: String,
    },
    Failed {
        session_id: String,
    },
    /// a source of a watched topic changed (Phase 29; never raised in Phase 25)
    SourceUpdated {
        session_id: String,
        source_id: String,
    },
}

/// Capabilities a plugin could request (Phase 30). Read-only ones first; `plan` and `run` keep the user's approval.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResCapability")]
pub enum Capability {
    ReadSessions,
    ReadReports,
    DraftPlan,
    /// still needs the user's approval in the Studio
    RunApprovedPlan,
}
