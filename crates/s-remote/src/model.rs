//! Settings, scopes and the views the desktop UI reads over IPC. Everything the mobile client sends is validated
//! elsewhere (`api`); these types never carry a token in plain text.
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::BTreeSet;

pub const DEFAULT_PORT: u16 = 47615;
pub const MAX_NAME: usize = 40;
pub const MAX_HOST: usize = 190;
pub const MAX_KNOWLEDGE_SOURCES: usize = 16;
pub const AUDIT_DAYS: [u16; 4] = [1, 7, 30, 90];

/// Per-device permission groups. The backend decides which scope an endpoint needs (`api::ROUTES`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type,
)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "RmtScope")]
pub enum Scope {
    SystemRead,
    AiRead,
    ProjectRead,
    FocusRead,
    NotificationsRead,
    Media,
    AppLaunch,
    Workspace,
    Assistant,
    AiPlan,
    AiExecute,
    Automation,
    FocusControl,
    WindowsControl,
    Knowledge,
    /// listed so the UI can show it locked: power actions always need a local approval
    Power,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "RmtScopeRisk")]
pub enum ScopeRisk {
    ReadOnly,
    LowRisk,
    RemoteApproval,
    LocalOnly,
}

impl Scope {
    pub const ALL: [Scope; 16] = [
        Scope::SystemRead,
        Scope::AiRead,
        Scope::ProjectRead,
        Scope::FocusRead,
        Scope::NotificationsRead,
        Scope::Media,
        Scope::AppLaunch,
        Scope::Workspace,
        Scope::Assistant,
        Scope::AiPlan,
        Scope::AiExecute,
        Scope::Automation,
        Scope::FocusControl,
        Scope::WindowsControl,
        Scope::Knowledge,
        Scope::Power,
    ];
    /// What a newly paired device gets: low-risk read-only scopes only.
    pub fn defaults() -> BTreeSet<Scope> {
        [
            Scope::SystemRead,
            Scope::AiRead,
            Scope::FocusRead,
            Scope::NotificationsRead,
        ]
        .into_iter()
        .collect()
    }
    /// Power actions are never granted to a remote device (local approval required).
    pub fn grantable(self) -> bool {
        self != Scope::Power
    }
    pub fn risk(self) -> ScopeRisk {
        use Scope::*;
        match self {
            SystemRead | AiRead | ProjectRead | FocusRead | NotificationsRead | Knowledge => {
                ScopeRisk::ReadOnly
            }
            Media | FocusControl | WindowsControl => ScopeRisk::LowRisk,
            AppLaunch | Workspace | Assistant | AiPlan | AiExecute | Automation => {
                ScopeRisk::RemoteApproval
            }
            Power => ScopeRisk::LocalOnly,
        }
    }
    pub fn key(self) -> &'static str {
        use Scope::*;
        match self {
            SystemRead => "systemRead",
            AiRead => "aiRead",
            ProjectRead => "projectRead",
            FocusRead => "focusRead",
            NotificationsRead => "notificationsRead",
            Media => "media",
            AppLaunch => "appLaunch",
            Workspace => "workspace",
            Assistant => "assistant",
            AiPlan => "aiPlan",
            AiExecute => "aiExecute",
            Automation => "automation",
            FocusControl => "focusControl",
            WindowsControl => "windowsControl",
            Knowledge => "knowledge",
            Power => "power",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "RmtNotifyPrefs")]
pub struct NotifyPrefs {
    pub ai: bool,
    pub approvals: bool,
    pub automation: bool,
    pub focus: bool,
    pub system: bool,
    pub devices: bool,
    /// show remote events on the S Island (pairing request, device connected, approval requested…)
    pub island: bool,
    /// quiet hours, minutes after local midnight; both set or both None
    pub quiet_start: Option<u16>,
    pub quiet_end: Option<u16>,
}

impl Default for NotifyPrefs {
    fn default() -> Self {
        Self {
            ai: true,
            approvals: true,
            automation: true,
            focus: true,
            system: true,
            devices: true,
            island: true,
            quiet_start: None,
            quiet_end: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "RmtSettings")]
pub struct Settings {
    /// off by default; while off there is no listener, thread or subscription
    pub enabled: bool,
    pub port: u16,
    /// the one private-network name the phone uses (e.g. `pc.tailnet.ts.net`), reached through the user's own
    /// HTTPS reverse proxy (Tailscale Serve). None = this computer only.
    pub private_host: Option<String>,
    pub notify: NotifyPrefs,
    pub audit_days: u16,
    /// Knowledge sources the user opened to remote search (ids of granted sources; empty = none)
    pub knowledge_sources: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            port: DEFAULT_PORT,
            private_host: None,
            notify: NotifyPrefs::default(),
            audit_days: 30,
            knowledge_sources: vec![],
        }
    }
}

/// A DNS host name (no scheme, port, path, IP literal, wildcard). Lower-cased.
pub fn valid_host(h: &str) -> bool {
    if h.is_empty() || h.len() > MAX_HOST || h.starts_with('.') || h.ends_with('.') {
        return false;
    }
    let labels: Vec<&str> = h.split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    // an IP literal is not a name a certificate is issued for
    if labels.iter().all(|l| l.bytes().all(|b| b.is_ascii_digit())) {
        return false;
    }
    labels.iter().all(|l| {
        !l.is_empty()
            && l.len() <= 63
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    })
}

pub fn valid_source_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

impl Settings {
    pub fn validate(mut self) -> Result<Settings, &'static str> {
        if self.port < 1024 {
            return Err("port");
        }
        if let Some(h) = &self.private_host {
            let h = h.trim().to_ascii_lowercase();
            if h.is_empty() {
                self.private_host = None;
            } else if !valid_host(&h) {
                return Err("privateHost");
            } else {
                self.private_host = Some(h);
            }
        }
        if !AUDIT_DAYS.contains(&self.audit_days) {
            return Err("auditDays");
        }
        let q = (self.notify.quiet_start, self.notify.quiet_end);
        match q {
            (None, None) => {}
            (Some(a), Some(b)) if a < 1440 && b < 1440 && a != b => {}
            _ => return Err("quietHours"),
        }
        if self.knowledge_sources.len() > MAX_KNOWLEDGE_SOURCES
            || !self.knowledge_sources.iter().all(|s| valid_source_id(s))
        {
            return Err("knowledgeSources");
        }
        self.knowledge_sources.sort();
        self.knowledge_sources.dedup();
        Ok(self)
    }
}

/// Ids S gives paired devices: `d` + 16 lowercase hex characters.
pub fn valid_device_id(s: &str) -> bool {
    s.strip_prefix('d')
        .is_some_and(|h| crate::crypto::is_hex(h, 16))
}

/// A device name typed by the user or sent by the phone: printable, trimmed, at most 40 characters.
pub fn clean_name(s: &str) -> Option<String> {
    let t: String = s.trim().chars().filter(|c| !c.is_control()).collect();
    let n = t.chars().count();
    (n > 0 && n <= MAX_NAME && !t.contains(['<', '>'])).then_some(t)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "RmtServerState")]
pub enum ServerState {
    Off,
    Starting,
    Running,
    /// the port could not be bound (in use / not allowed); nothing is listening
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "RmtStatus")]
pub struct Status {
    pub settings: Settings,
    pub server: ServerState,
    pub reason: Option<String>,
    /// http://127.0.0.1:<port> when running
    pub local_url: Option<String>,
    /// https://<private host>/ when configured
    pub private_url: Option<String>,
    /// last time a request arrived through the private host name (proof the proxy reaches S); ms
    pub private_seen_at: Option<f64>,
    pub sessions: u32,
    pub streams: u32,
    pub devices: u32,
    pub pending_approvals: u32,
    pub api_version: u32,
    /// remote access is held off until its security verification is complete (fail-closed)
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "RmtDevice")]
pub struct DeviceView {
    pub id: String,
    pub name: String,
    /// coarse client family from the User-Agent (e.g. "iPhone · Safari"); never the raw string
    pub client: String,
    pub created_at: f64,
    pub last_seen_at: Option<f64>,
    pub scopes: Vec<Scope>,
    pub sessions: u32,
    pub streams: u32,
    pub credential_expires_at: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase", tag = "state")]
#[serde(rename = "RmtPairing")]
pub enum PairingView {
    None,
    #[serde(rename_all = "camelCase")]
    Open {
        id: String,
        expires_at: f64,
    },
    #[serde(rename_all = "camelCase")]
    Claimed {
        id: String,
        expires_at: f64,
        name: String,
        client: String,
        code: String,
    },
    #[serde(rename_all = "camelCase")]
    Approved {
        id: String,
        device_id: String,
    },
    Denied,
    Expired,
}

/// Returned once when the user starts pairing. `url` carries the one-time secret in its fragment — it is shown as a
/// QR code in the desktop window only and is never stored, logged or audited.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "RmtPairingStart")]
pub struct PairingStart {
    pub id: String,
    pub url: String,
    pub qr_svg: String,
    pub expires_at: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "RmtAuditRow")]
pub struct AuditRow {
    pub at: f64,
    /// short device id (first 8 characters) or "-" for unauthenticated events
    pub device: String,
    pub category: String,
    pub approval: Option<String>,
    pub result: String,
}
