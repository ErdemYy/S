//! IPC-visible types of the Assistant (IPC_CONTRACTS §18). Nothing here ever carries an API key, an authorization
//! header, a filesystem path or a raw provider error text.
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::BTreeMap;

// ── providers ──

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type,
)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstProviderId")]
pub enum ProviderId {
    /// deterministic Local Intelligence (no model)
    Local,
    Ollama,
    Openai,
    Anthropic,
    Gemini,
    OpenaiCompatible,
}

impl ProviderId {
    pub const ALL: [ProviderId; 6] = [
        ProviderId::Local,
        ProviderId::Ollama,
        ProviderId::Openai,
        ProviderId::Anthropic,
        ProviderId::Gemini,
        ProviderId::OpenaiCompatible,
    ];
    pub fn as_str(self) -> &'static str {
        match self {
            ProviderId::Local => "local",
            ProviderId::Ollama => "ollama",
            ProviderId::Openai => "openai",
            ProviderId::Anthropic => "anthropic",
            ProviderId::Gemini => "gemini",
            ProviderId::OpenaiCompatible => "openaiCompatible",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == s)
    }
    /// Data sent to this provider leaves the computer (the external-sharing boundary applies).
    pub fn external(self) -> bool {
        matches!(
            self,
            ProviderId::Openai
                | ProviderId::Anthropic
                | ProviderId::Gemini
                | ProviderId::OpenaiCompatible
        )
    }
    pub fn needs_key(self) -> bool {
        self.external()
    }
}

/// How far a capability is implemented and verified in S (not what the vendor advertises).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstCapStatus")]
pub enum CapStatus {
    /// implemented and verified against the real thing in automated tests
    Real,
    /// implemented; verified only against a synthetic server / transport — the real service is MANUAL
    Synthetic,
    /// implemented from the vendor documentation; not verified at all
    Unverified,
    /// the provider offers it, S does not use it
    NotUsed,
    Unsupported,
    NotApplicable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstCapabilities")]
pub struct Capabilities {
    pub auth: CapStatus,
    pub models: CapStatus,
    pub streaming: CapStatus,
    pub tools: CapStatus,
    pub structured: CapStatus,
    pub usage: CapStatus,
    pub cancel: CapStatus,
    pub timeout: CapStatus,
    pub errors: CapStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstConnState")]
pub enum ConnState {
    Ready,
    /// an API key / endpoint is missing
    NotConfigured,
    /// not checked yet in this session
    Unknown,
    Unreachable,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstProviderInfo")]
pub struct ProviderInfo {
    pub id: ProviderId,
    pub external: bool,
    /// calls may cost money on the user's account
    pub paid: bool,
    pub caps: Capabilities,
    /// a key exists in Windows Credential Manager (the key itself is never returned)
    pub key_stored: bool,
    pub state: ConnState,
    /// i18n key explaining the state
    pub reason: Option<String>,
    pub models: Vec<String>,
    pub model: Option<String>,
    /// OpenAI-compatible only: the configured base URL (https, validated; no credentials in it)
    pub endpoint: Option<String>,
}

// ── settings ──

/// What may be sent to an **external** provider. Reading a source for a local answer is a separate decision
/// (the user selects context); both must allow it before anything leaves the computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstSharePolicy")]
pub struct SharePolicy {
    pub system: bool,
    pub projects: bool,
    pub knowledge: bool,
    pub activity: bool,
    pub ai: bool,
    pub storage: bool,
    pub automation: bool,
    pub workspaces: bool,
}

impl SharePolicy {
    /// Only what both policies allow (the consented snapshot narrowed by the live setting).
    pub fn intersect(&self, o: &SharePolicy) -> SharePolicy {
        SharePolicy {
            system: self.system && o.system,
            projects: self.projects && o.projects,
            knowledge: self.knowledge && o.knowledge,
            activity: self.activity && o.activity,
            ai: self.ai && o.ai,
            storage: self.storage && o.storage,
            automation: self.automation && o.automation,
            workspaces: self.workspaces && o.workspaces,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AssistantSettings {
    pub provider: ProviderId,
    pub save_history: bool,
    pub retention_days: u32,
    pub timeout_s: u32,
    pub context_chars: u32,
    pub response_tokens: u32,
    pub share: SharePolicy,
    pub providers: Vec<ProviderInfo>,
    /// what the local machine has (informational; never a performance promise)
    pub hardware: Option<HardwareHint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstHardwareHint")]
pub struct HardwareHint {
    pub ram_gb: Option<f64>,
    pub gpu: Option<String>,
    pub vram_gb: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "AsstSettingsPatch")]
pub struct SettingsPatch {
    pub provider: Option<ProviderId>,
    pub model: Option<ModelChoice>,
    pub save_history: Option<bool>,
    pub retention_days: Option<u32>,
    pub timeout_s: Option<u32>,
    pub context_chars: Option<u32>,
    pub response_tokens: Option<u32>,
    pub share: Option<SharePolicy>,
    pub endpoint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "AsstModelChoice")]
pub struct ModelChoice {
    pub provider: ProviderId,
    pub model: String,
}

// ── context ──

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type,
)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstContextKind")]
pub enum ContextKind {
    System,
    Projects,
    Knowledge,
    Activity,
    Ai,
    Storage,
    Automation,
    Workspaces,
}

impl ContextKind {
    pub fn shared(self, p: &SharePolicy) -> bool {
        match self {
            ContextKind::System => p.system,
            ContextKind::Projects => p.projects,
            ContextKind::Knowledge => p.knowledge,
            ContextKind::Activity => p.activity,
            ContextKind::Ai => p.ai,
            ContextKind::Storage => p.storage,
            ContextKind::Automation => p.automation,
            ContextKind::Workspaces => p.workspaces,
        }
    }
}

/// What the user explicitly selected for this message.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "AsstContextInput")]
pub struct ContextInput {
    pub project_id: Option<String>,
    /// knowledge document ids (≤ 5)
    pub documents: Vec<u32>,
    pub kinds: Vec<ContextKind>,
}

/// One item of the context actually built for a message (shown in the UI).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstContextItemView")]
pub struct ContextItemView {
    pub kind: ContextKind,
    pub label: String,
    pub chars: u32,
    /// part of what was sent to the model (false: local only, or withheld by the sharing policy)
    pub sent: bool,
    /// withheld from an external provider by the sharing policy
    pub withheld: bool,
}

// ── conversation ──

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstLang")]
pub enum Lang {
    Tr,
    En,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "AsstSendInput")]
pub struct SendInput {
    pub conversation_id: Option<String>,
    pub text: String,
    pub context: ContextInput,
    pub lang: Lang,
    /// new conversation only: do not store it even if history is on
    pub ephemeral: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstSendPreview")]
pub struct SendPreview {
    pub provider: ProviderId,
    pub model: String,
    pub context: Vec<ContextItemView>,
    pub chars: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[serde(rename = "AsstSendOutcome")]
pub enum SendOutcome {
    #[serde(rename_all = "camelCase")]
    Started {
        conversation_id: String,
        turn_id: String,
    },
    /// an external provider: show what would be sent; `assistant_confirm_send(token)` starts it
    #[serde(rename_all = "camelCase")]
    NeedsConsent { token: String, preview: SendPreview },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstRole")]
pub enum Role {
    User,
    Assistant,
    Tool,
    Notice,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::User => "user",
            Role::Assistant => "assistant",
            Role::Tool => "tool",
            Role::Notice => "notice",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "user" => Some(Role::User),
            "assistant" => Some(Role::Assistant),
            "tool" => Some(Role::Tool),
            "notice" => Some(Role::Notice),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstTurnState")]
pub enum TurnState {
    Running,
    Done,
    Stopped,
    Failed,
    Timeout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstRisk")]
pub enum Risk {
    Read,
    Low,
    Confirm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstToolStatus")]
pub enum ToolStatus {
    Ok,
    Error,
    Rejected,
    /// a controlled action became an approval card; nothing ran
    NeedsApproval,
    /// not sent to the external model by the sharing policy (the user still sees the local result)
    Withheld,
    Duplicate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstToolActivity")]
pub struct ToolActivity {
    pub tool: String,
    pub risk: Risk,
    pub status: ToolStatus,
    /// i18n key of the error / rejection reason
    pub reason: Option<String>,
    pub ms: u32,
    /// short, local-only summary rows for the user (never sent anywhere by themselves)
    pub rows: Vec<Row>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstRow")]
pub struct Row {
    /// i18n key unless `literal`
    pub k: String,
    pub v: String,
    pub literal: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstLink")]
pub struct Link {
    /// i18n key
    pub key: String,
    /// S-internal hash route only (`#/…`, validated)
    pub href: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstSourceRef")]
pub struct SourceRef {
    pub kind: String,
    pub id: String,
    pub title: String,
    pub href: Option<String>,
}

/// A deterministic Local Intelligence answer: rendered by the UI from i18n keys.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstLocalAnswer")]
pub struct LocalAnswer {
    pub intent: String,
    pub key: String,
    pub params: BTreeMap<String, String>,
    pub rows: Vec<Row>,
    pub links: Vec<Link>,
    /// unknown request: suggestions (i18n keys of example questions)
    pub suggestions: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstPlanStatus")]
pub enum PlanStatus {
    Proposed,
    Running,
    Done,
    Failed,
    Cancelled,
    Expired,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstPlanStepView")]
pub struct PlanStepView {
    pub tool: String,
    pub risk: Risk,
    pub rows: Vec<Row>,
}

/// Phase 19: a plan waiting for approval, as an index entry (never the token).
#[derive(Debug, Clone, PartialEq)]
pub struct PendingPlan {
    pub id: String,
    pub conversation_id: String,
    pub tool: String,
    /// record display name (never a path)
    pub title: String,
    pub risk: Risk,
    pub created_at: f64,
    pub expires_at: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstPlanView")]
pub struct PlanView {
    pub id: String,
    /// single-use approval token while `proposed` (bound to this plan's exact parameters)
    pub token: Option<String>,
    pub title_key: String,
    pub title: String,
    pub risk: Risk,
    pub steps: Vec<PlanStepView>,
    pub warnings: Vec<String>,
    pub status: PlanStatus,
    /// backend result rows (only after a real execution)
    pub result: Vec<Row>,
    pub error: Option<String>,
    /// proposed in a turn whose context contained untrusted document content
    pub tainted: bool,
    pub expires_at: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstUsage")]
pub struct Usage {
    pub input_tokens: Option<u32>,
    pub output_tokens: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstMessageMeta")]
pub struct MessageMeta {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local: Option<LocalAnswer>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<ToolActivity>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<SourceRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub context: Vec<ContextItemView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<PlanView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<ProviderId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<TurnState>,
    /// i18n key of a turn error
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tainted: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstMessageView")]
pub struct MessageView {
    pub seq: u32,
    pub role: Role,
    pub text: String,
    pub at: f64,
    pub meta: MessageMeta,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstConversationSummary")]
pub struct ConversationSummary {
    pub id: String,
    pub title: String,
    pub provider: ProviderId,
    pub project_id: Option<String>,
    pub updated_at: f64,
    /// not stored (chat without saving, or history off)
    pub ephemeral: bool,
    pub running: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstConversation")]
pub struct Conversation {
    pub summary: ConversationSummary,
    pub messages: Vec<MessageView>,
}

/// Pushed to the UI (`assistant://event`).
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum AssistantEvent {
    #[serde(rename_all = "camelCase")]
    Turn {
        conversation_id: String,
        turn_id: String,
        state: TurnState,
        error: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    Delta {
        conversation_id: String,
        turn_id: String,
        text: String,
    },
    #[serde(rename_all = "camelCase")]
    Message {
        conversation_id: String,
        message: Box<MessageView>,
    },
    /// conversation list / pending approvals changed
    Changed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AssistantStatus {
    pub provider: ProviderId,
    pub running: u32,
    /// approval cards waiting for the user (S Island indicator)
    pub pending_approvals: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstToolInfo")]
pub struct ToolInfo {
    pub name: String,
    pub risk: Risk,
    /// the model may request it (user-only tools are run only from an approval card)
    pub model_callable: bool,
    pub approval: bool,
    pub permission: String,
    pub category: ContextKind,
    pub max_ms: u32,
    pub side_effects: String,
    pub errors: String,
    /// JSON Schema of the input (as text; validated again in Rust)
    pub input_schema: String,
    pub output: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstClearPreview")]
pub struct ClearPreview {
    pub token: String,
    pub conversations: u32,
    pub messages: u32,
}
