//! The only door from the remote API into S's engines. The shell implements `Gateway`; every call is a typed `Op`
//! (no path, URL, shell text or SQL ever crosses it). Native confirmation tokens stay inside `Planned::native` and
//! are never serialised to the phone.
use crate::model::Scope;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;

/// Who is calling (already authenticated and scope-checked by `s-remote`).
#[derive(Debug, Clone)]
pub struct Caller {
    pub device_id: String,
    pub device_name: String,
    pub session_id: String,
    pub scopes: BTreeSet<Scope>,
}

impl Caller {
    pub fn has(&self, s: Scope) -> bool {
        self.scopes.contains(&s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FocusAct {
    Pause,
    Resume,
    Complete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MediaAct {
    PlayPause,
    Next,
    Previous,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VolumeIn {
    pub percent: Option<u8>,
    pub muted: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FocusStartIn {
    pub minutes: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AiDraftIn {
    pub title: String,
    pub prompt: String,
    pub provider: String,
    pub project_id: String,
    pub task_type: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AssistantIn {
    pub conversation_id: Option<String>,
    pub text: String,
    pub lang: String,
}

/// Reads and low-risk direct actions.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    Home,
    System,
    Projects,
    Project(String),
    AiTasks,
    AiTask(String),
    AiDraft(AiDraftIn),
    AiCancel(String),
    Focus,
    FocusAct(FocusAct),
    FocusStart(FocusStartIn),
    Media(MediaAct),
    Volume(VolumeIn),
    Apps,
    Workspaces,
    Automations,
    AutomationDryRun(String),
    AssistantSend(AssistantIn),
    AssistantConversation(String),
    KnowledgeSearch { query: String, sources: Vec<String> },
}

/// Actions that need an explicit remote approval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanOp {
    AiRun(String),
    AppLaunch(String),
    Workspace(String),
    AutomationRun(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ActionKind {
    AiRun,
    AppLaunch,
    Workspace,
    AutomationRun,
    AssistantPlan,
    AssistantSend,
}

/// A prepared native plan waiting for the phone's second tap.
#[derive(Debug, Clone)]
pub struct Planned {
    pub kind: ActionKind,
    /// the engine's own confirmation token (server-side only)
    pub native: String,
    /// the real target identity (task id, app id, workspace id, workflow id, plan id) the approval is bound to
    pub target: String,
    /// safe summary for the phone (exact prompt for AI runs, app name, steps…); no tokens, no full paths
    pub summary: Value,
    /// scope needed to approve
    pub scope: Scope,
    /// the engine's own expiry, if shorter than the remote one
    pub ttl_s: u64,
}

pub struct RunOut {
    pub data: Value,
    /// plans surfaced by this read (Assistant approval cards, external-send previews); registered as approvals
    pub plans: Vec<Planned>,
}

impl RunOut {
    pub fn data(v: Value) -> Self {
        Self {
            data: v,
            plans: vec![],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GwError {
    NotFound,
    Invalid(&'static str),
    Unavailable(String),
    Forbidden,
    /// the engine refused (stale target, expired native token, policy)
    Refused(String),
}

/// A notice for the desktop (S Island + Remote settings refresh). Keys only — no tokens, prompts or paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DesktopNotice {
    PairingRequest {
        name: String,
    },
    DeviceConnected {
        name: String,
    },
    ApprovalRequested {
        name: String,
    },
    CommandDone {
        name: String,
    },
    DeviceRevoked {
        name: String,
    },
    /// the settings screen should re-read status (no Island notice)
    Changed,
}

pub trait Gateway: Send + Sync + 'static {
    fn run(&self, op: Op, who: &Caller) -> Result<RunOut, GwError>;
    fn plan(&self, op: PlanOp, who: &Caller) -> Result<Planned, GwError>;
    fn execute(&self, p: &Planned, who: &Caller) -> Result<Value, GwError>;
    /// reject / expire: give the native token back to its engine (best effort)
    fn discard(&self, p: &Planned);
    /// a static file of the mobile client (allow-listed by `s-remote` before this is called)
    fn asset(&self, path: &str) -> Option<Vec<u8>>;
    /// start (true) / stop (false) the live system feed; `Remote::publish` receives the frames
    fn live(&self, on: bool);
    fn load(&self, key: &str) -> Option<String>;
    fn save(&self, key: &str, value: &str);
    fn notify(&self, n: DesktopNotice);
    /// unix ms now (injectable for tests)
    fn now_ms(&self) -> f64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as f64)
            .unwrap_or(0.0)
    }
    /// local minutes after midnight (quiet hours)
    fn local_minutes(&self) -> u16 {
        0
    }
}
