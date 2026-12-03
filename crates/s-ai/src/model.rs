//! IPC-facing AI Center types and the session state machine.
use crate::wire::EventKind;
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ProviderId {
    Claude,
    Codex,
    Antigravity,
    Gemini,
    Ollama,
}

impl ProviderId {
    pub const ALL: [ProviderId; 5] = [
        ProviderId::Claude,
        ProviderId::Codex,
        ProviderId::Antigravity,
        ProviderId::Gemini,
        ProviderId::Ollama,
    ];
    pub fn as_str(self) -> &'static str {
        match self {
            ProviderId::Claude => "claude",
            ProviderId::Codex => "codex",
            ProviderId::Antigravity => "antigravity",
            ProviderId::Gemini => "gemini",
            ProviderId::Ollama => "ollama",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == s)
    }
    pub fn name(self) -> &'static str {
        match self {
            ProviderId::Claude => "Claude Code",
            ProviderId::Codex => "OpenAI Codex",
            ProviderId::Antigravity => "Google Antigravity",
            ProviderId::Gemini => "Gemini CLI",
            ProviderId::Ollama => "Ollama",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum AiInstallState {
    Installed,
    NotInstalled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum AiConnection {
    /// an official integration is set up and S accepts its events / reaches its local API
    Connected,
    /// the user has not connected it (or paused it)
    NotConnected,
    /// installed; an official integration exists but needs the user's setup (e.g. hooks)
    SetupRequired,
    /// only a running process is seen — this is not evidence of AI activity
    ProcessDetected,
    /// S has no official integration for it in this version
    Unsupported,
    /// not installed, or the integration cannot work right now (reason given)
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum AiIntegration {
    Hooks,
    LocalApi,
    ProcessOnly,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum AiCapability {
    Detect,
    Launch,
    SessionEvents,
    ToolEvents,
    ApprovalEvents,
    ProcessDetect,
    LocalModels,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum AiHookState {
    Installed,
    Partial,
    NotInstalled,
    /// the configuration file could not be read as JSON (S never overwrites it)
    Unreadable,
    NotApplicable,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AiProcessUse {
    /// distinct processes (each PID counted once)
    pub count: u32,
    /// summed CPU share; `None` while the sampler warms up
    pub cpu: Option<f64>,
    /// summed private working set, bytes
    pub memory: f64,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct OllamaModel {
    pub name: String,
    /// bytes on disk (from `/api/tags`) or in memory (from `/api/ps`)
    pub size: f64,
    pub vram: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct OllamaInfo {
    pub version: Option<String>,
    pub installed: Vec<OllamaModel>,
    pub loaded: Vec<OllamaModel>,
    pub at: f64,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProviderInfo {
    pub id: ProviderId,
    pub name: String,
    /// read only from an official source (e.g. Ollama `/api/version`); S never runs a tool to ask
    pub version: Option<String>,
    pub install: AiInstallState,
    /// `native` · `npm` · `cli` · `storeApp` · `app`
    pub install_kind: Option<String>,
    pub connection: AiConnection,
    pub integration: AiIntegration,
    pub capabilities: Vec<AiCapability>,
    /// i18n key explaining the connection state
    pub reason: Option<String>,
    /// when S last checked the installation (unix ms)
    pub verified_at: f64,
    pub observe: bool,
    pub connect: bool,
    pub hooks: AiHookState,
    pub processes: Option<AiProcessUse>,
    pub ollama: Option<OllamaInfo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum AiDept {
    Design,
    Frontend,
    Backend,
    Game3d,
    Qa,
    Security,
    Research,
    Devops,
}

impl AiDept {
    pub const ALL: [AiDept; 8] = [
        AiDept::Design,
        AiDept::Frontend,
        AiDept::Backend,
        AiDept::Game3d,
        AiDept::Qa,
        AiDept::Security,
        AiDept::Research,
        AiDept::Devops,
    ];
    pub fn as_str(self) -> &'static str {
        match self {
            AiDept::Design => "design",
            AiDept::Frontend => "frontend",
            AiDept::Backend => "backend",
            AiDept::Game3d => "game3d",
            AiDept::Qa => "qa",
            AiDept::Security => "security",
            AiDept::Research => "research",
            AiDept::Devops => "devops",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.as_str() == s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum AiSessionState {
    Detected,
    Ready,
    Working,
    WaitingForUser,
    Testing,
    Completed,
    Failed,
    Disconnected,
    Stale,
    Unknown,
}

impl AiSessionState {
    pub fn as_str(self) -> &'static str {
        match self {
            AiSessionState::Detected => "detected",
            AiSessionState::Ready => "ready",
            AiSessionState::Working => "working",
            AiSessionState::WaitingForUser => "waitingForUser",
            AiSessionState::Testing => "testing",
            AiSessionState::Completed => "completed",
            AiSessionState::Failed => "failed",
            AiSessionState::Disconnected => "disconnected",
            AiSessionState::Stale => "stale",
            AiSessionState::Unknown => "unknown",
        }
    }
    pub fn parse(s: &str) -> AiSessionState {
        [
            AiSessionState::Detected,
            AiSessionState::Ready,
            AiSessionState::Working,
            AiSessionState::WaitingForUser,
            AiSessionState::Testing,
            AiSessionState::Completed,
            AiSessionState::Failed,
            AiSessionState::Disconnected,
            AiSessionState::Stale,
        ]
        .into_iter()
        .find(|x| x.as_str() == s)
        .unwrap_or(AiSessionState::Unknown)
    }
}

/// The stored state after an observed event. Working comes only from a prompt or tool event — never from a
/// running process. An ended session stays ended until the provider reports a new start (resume).
pub fn next_state(cur: AiSessionState, ev: EventKind) -> AiSessionState {
    use AiSessionState as S;
    use EventKind as E;
    match (cur, ev) {
        (_, E::SessionStart) => S::Ready,
        (S::Disconnected, _) => S::Disconnected,
        (_, E::SessionEnd) => S::Disconnected,
        (_, E::Prompt | E::Tool) => S::Working,
        (_, E::Permission) => S::WaitingForUser,
        (_, E::Idle) => S::Ready,
        (_, E::Stop) => S::Completed,
        (_, E::Failure) => S::Failed,
    }
}

/// No event for this long → an open session is shown as Stale (it may have been closed without an end event).
pub const STALE_AFTER_MS: f64 = 30.0 * 60.0 * 1000.0;

/// What the user sees: the user's explicit Testing assignment wins while the session is open; an open session
/// without events for `STALE_AFTER_MS` is Stale.
pub fn display_state(
    stored: AiSessionState,
    user_testing: bool,
    last_event: f64,
    now: f64,
) -> AiSessionState {
    match stored {
        AiSessionState::Disconnected | AiSessionState::Unknown => stored,
        _ if now - last_event > STALE_AFTER_MS => AiSessionState::Stale,
        _ if user_testing => AiSessionState::Testing,
        _ => stored,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum AiEvidence {
    /// events from the provider's official hooks, delivered by S's verified helper
    Hook,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AiSession {
    /// S's local id — not the provider's session id
    pub id: String,
    pub provider: ProviderId,
    /// the provider's own session id (opaque), as given by its hook input
    pub provider_session: Option<String>,
    pub project_id: Option<String>,
    pub dept: Option<AiDept>,
    pub state: AiSessionState,
    pub user_testing: bool,
    pub evidence: AiEvidence,
    /// when S first saw the session — not when it started
    pub first_seen: f64,
    /// only when the provider reported the start
    pub started_at: Option<f64>,
    pub last_event: f64,
    pub ended_at: Option<f64>,
    pub events: u32,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AiEvent {
    pub id: f64,
    pub session_id: String,
    pub at: f64,
    pub kind: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum AiBridgeState {
    Listening,
    Unavailable,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AiBridgeStatus {
    pub state: AiBridgeState,
    pub reason: Option<String>,
    pub accepted: f64,
    pub rejected: f64,
    pub dropped: f64,
    pub last_event: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AiPrivacy {
    pub retention_days: u32,
    pub sessions: u32,
    pub events: u32,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AiOverview {
    pub providers: Vec<ProviderInfo>,
    pub sessions: Vec<AiSession>,
    pub bridge: AiBridgeStatus,
    pub privacy: AiPrivacy,
    pub at: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum HookAction {
    Install,
    Remove,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HookPlan {
    pub token: String,
    pub provider: ProviderId,
    pub action: HookAction,
    /// display path relative to the user's home, e.g. `~/.claude/settings.json`
    pub file: String,
    pub file_exists: bool,
    /// hook events S adds (install) or removes its own entries from (remove)
    pub events: Vec<String>,
    /// the user's own hook handlers in the file — kept unchanged
    pub user_hooks: u32,
    /// S's own handlers currently in the file
    pub s_hooks: u32,
    /// the exact command S writes (helper path + provider name; no secrets)
    pub command: String,
    pub backup: bool,
    /// Codex runs new hooks only after the user reviews and trusts them in Codex (`/hooks`)
    pub needs_provider_trust: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HookResult {
    pub provider: ProviderId,
    pub action: HookAction,
    pub changed: u32,
    pub backup_file: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AiClearResult {
    pub sessions: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use AiSessionState as S;
    use EventKind as E;

    #[test]
    fn transitions_follow_events_only() {
        assert_eq!(next_state(S::Unknown, E::SessionStart), S::Ready);
        assert_eq!(next_state(S::Ready, E::Prompt), S::Working);
        assert_eq!(next_state(S::Working, E::Permission), S::WaitingForUser);
        assert_eq!(next_state(S::WaitingForUser, E::Tool), S::Working);
        assert_eq!(next_state(S::Working, E::Stop), S::Completed);
        assert_eq!(next_state(S::Completed, E::Idle), S::Ready);
        assert_eq!(next_state(S::Working, E::Failure), S::Failed);
        assert_eq!(next_state(S::Working, E::SessionEnd), S::Disconnected);
        assert_eq!(
            next_state(S::Disconnected, E::Tool),
            S::Disconnected,
            "ended stays ended"
        );
        assert_eq!(
            next_state(S::Disconnected, E::SessionStart),
            S::Ready,
            "resume reopens"
        );
        // no event ever yields Testing: only the user can mark it
        for cur in [S::Ready, S::Working, S::Completed, S::Unknown] {
            for e in [
                E::SessionStart,
                E::SessionEnd,
                E::Prompt,
                E::Tool,
                E::Permission,
                E::Idle,
                E::Stop,
                E::Failure,
            ] {
                assert_ne!(next_state(cur, e), S::Testing);
            }
        }
    }

    #[test]
    fn display_state_stale_and_testing() {
        let now = 10.0 * STALE_AFTER_MS;
        assert_eq!(
            display_state(S::Working, false, now - 1000.0, now),
            S::Working
        );
        assert_eq!(
            display_state(S::Working, true, now - 1000.0, now),
            S::Testing
        );
        assert_eq!(
            display_state(S::Working, true, now - STALE_AFTER_MS - 1.0, now),
            S::Stale
        );
        assert_eq!(
            display_state(S::Disconnected, true, 0.0, now),
            S::Disconnected
        );
        assert_eq!(AiSessionState::parse("bogus"), S::Unknown);
        assert_eq!(AiSessionState::parse("waitingForUser"), S::WaitingForUser);
    }
}
