//! Typed control actions. The frontend, the Assistant and the Automation engine can only express these variants;
//! every field is validated here and the risk is decided here (never taken from the caller). There is no variant
//! that carries a command line, an executable path, a URI, a registry path or a PowerShell snippet.
use crate::model::*;
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlWinOp")]
pub enum WinOp {
    Focus,
    Minimize,
    Maximize,
    Restore,
    SnapLeft,
    SnapRight,
    SnapTop,
    SnapBottom,
    Center,
    /// move to the next monitor (keeps the relative position)
    NextMonitor,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind",
    deny_unknown_fields
)]
#[serde(rename = "CtlAction")]
pub enum Action {
    // ── audio (Phase 13 engine) ──
    SetMasterVolume {
        percent: u8,
    },
    StepMasterVolume {
        delta: i8,
    },
    SetMasterMute {
        muted: bool,
    },
    SetAppVolume {
        session: String,
        percent: u8,
    },
    SetAppMute {
        session: String,
        muted: bool,
    },
    // ── display ──
    SetBrightness {
        display: String,
        percent: u8,
    },
    StepBrightness {
        display: String,
        delta: i8,
    },
    SetDisplayMode {
        display: String,
        width: u32,
        height: u32,
        hz: u32,
    },
    SetOrientation {
        display: String,
        orientation: Orientation,
    },
    SetTopology {
        topology: Topology,
    },
    /// keep a display change before the revert timer fires
    KeepDisplay,
    /// revert the pending display change now
    RevertDisplay,
    // ── network / devices ──
    SetRadio {
        radio: RadioKind,
        on: bool,
    },
    WifiConnect {
        ssid: String,
    },
    WifiDisconnect,
    // ── power ──
    SetPowerPlan {
        plan: String,
    },
    Lock,
    Sleep,
    Hibernate,
    /// `delay_s` 0 = Windows' shortest grace period (S uses 30 s); at most 24 h
    Shutdown {
        delay_s: u32,
    },
    Restart {
        delay_s: u32,
    },
    CancelPower,
    // ── apps / windows ──
    LaunchApp {
        app: String,
    },
    Window {
        window: String,
        op: WinOp,
    },
    CloseWindow {
        window: String,
    },
    // ── files (authorised roots only; the shell resolves the opaque ids) ──
    OpenItem {
        item: String,
    },
    RevealItem {
        item: String,
    },
    CopyItem {
        item: String,
        dest: String,
    },
    MoveItem {
        item: String,
        dest: String,
    },
    RenameItem {
        item: String,
        name: String,
    },
    NewFolder {
        parent: String,
        name: String,
    },
    // ── clipboard / capture / settings ──
    ClipboardWrite {
        text: String,
    },
    Screenshot {
        target: CaptureTarget,
        to: CaptureTo,
    },
    OpenSettings {
        page: SettingsPage,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind",
    deny_unknown_fields
)]
#[serde(rename = "CtlCaptureTarget")]
pub enum CaptureTarget {
    Display { display: String },
    Window { window: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlCaptureTo")]
pub enum CaptureTo {
    Clipboard,
    /// the user picks the file in Windows' own save dialog
    File,
}

pub const MAX_DELAY_S: u32 = 24 * 3600;
pub const MIN_GRACE_S: u32 = 30;
pub const MAX_CLIP: usize = 16 * 1024;
const MAX_ID: usize = 140;
const MAX_NAME: usize = 120;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invalid(pub &'static str);

fn id_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= MAX_ID
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.' | '{' | '}'))
}

/// `\\.\DISPLAY<n>` only.
pub fn display_ok(s: &str) -> bool {
    s.strip_prefix(r"\\.\DISPLAY")
        .is_some_and(|n| !n.is_empty() && n.len() <= 3 && n.bytes().all(|b| b.is_ascii_digit()))
}

/// A file or folder name typed by the user: no separators, no device names, no trailing dot/space, no control chars.
pub fn file_name_ok(s: &str) -> bool {
    const RESERVED: [&str; 22] = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
    !s.is_empty()
        && s.chars().count() <= MAX_NAME
        && s != "."
        && s != ".."
        && !s.ends_with('.')
        && !s.ends_with(' ')
        && !s.chars().any(|c| {
            c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        })
        && !RESERVED.contains(&stem.as_str())
}

/// SSIDs are up to 32 bytes; S only accepts printable text (it connects through a saved profile of that name).
pub fn ssid_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 32 && !s.chars().any(|c| c.is_control())
}

fn guid_ok(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                *c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

impl Action {
    /// Field validation (Rust side; the frontend is never trusted).
    pub fn validate(&self) -> Result<(), Invalid> {
        use Action::*;
        match self {
            SetMasterVolume { percent }
            | SetAppVolume { percent, .. }
            | SetBrightness { percent, .. }
                if *percent > 100 =>
            {
                Err(Invalid("percent"))
            }
            StepMasterVolume { delta } | StepBrightness { delta, .. }
                if *delta == 0 || delta.unsigned_abs() > 50 =>
            {
                Err(Invalid("delta"))
            }
            SetAppVolume { session, .. } | SetAppMute { session, .. } if !id_ok(session) => {
                Err(Invalid("session"))
            }
            SetBrightness { display, .. }
            | StepBrightness { display, .. }
            | SetOrientation { display, .. }
                if !display_ok(display) =>
            {
                Err(Invalid("display"))
            }
            SetDisplayMode {
                display,
                width,
                height,
                hz,
            } => {
                if !display_ok(display) {
                    Err(Invalid("display"))
                } else if !(640..=16384).contains(width)
                    || !(480..=16384).contains(height)
                    || !(24..=1000).contains(hz)
                {
                    Err(Invalid("mode"))
                } else {
                    Ok(())
                }
            }
            WifiConnect { ssid } if !ssid_ok(ssid) => Err(Invalid("ssid")),
            SetPowerPlan { plan } if !guid_ok(plan) => Err(Invalid("plan")),
            Shutdown { delay_s } | Restart { delay_s } if *delay_s > MAX_DELAY_S => {
                Err(Invalid("delay"))
            }
            LaunchApp { app } if !id_ok(app) => Err(Invalid("app")),
            OpenItem { item } | RevealItem { item } if !id_ok(item) => Err(Invalid("item")),
            CopyItem { item, dest } | MoveItem { item, dest } if !id_ok(item) || !id_ok(dest) => {
                Err(Invalid("item"))
            }
            RenameItem { item, name } => {
                if !id_ok(item) {
                    Err(Invalid("item"))
                } else if !file_name_ok(name) {
                    Err(Invalid("name"))
                } else {
                    Ok(())
                }
            }
            NewFolder { parent, name } => {
                if !id_ok(parent) {
                    Err(Invalid("item"))
                } else if !file_name_ok(name) {
                    Err(Invalid("name"))
                } else {
                    Ok(())
                }
            }
            ClipboardWrite { text } if text.is_empty() || text.len() > MAX_CLIP => {
                Err(Invalid("text"))
            }
            Window { window, .. }
            | CloseWindow { window }
            | Screenshot {
                target: CaptureTarget::Window { window },
                ..
            } if parse_win_key(window).is_none() => Err(Invalid("window")),
            Screenshot {
                target: CaptureTarget::Display { display },
                ..
            } if !display_ok(display) => Err(Invalid("display")),
            _ => Ok(()),
        }
    }

    pub fn cap(&self) -> CapId {
        use Action::*;
        match self {
            SetMasterVolume { .. } | StepMasterVolume { .. } | SetMasterMute { .. } => {
                CapId::MasterVolume
            }
            SetAppVolume { .. } | SetAppMute { .. } => CapId::AppVolume,
            // the engine picks WMI (built-in panel) or DDC/CI (external) per display
            SetBrightness { .. } | StepBrightness { .. } => CapId::InternalBrightness,
            SetDisplayMode { .. } | SetOrientation { .. } | KeepDisplay | RevertDisplay => {
                CapId::DisplayMode
            }
            SetTopology { .. } => CapId::DisplayTopology,
            SetRadio {
                radio: RadioKind::Wifi,
                ..
            } => CapId::WifiRadio,
            SetRadio {
                radio: RadioKind::Bluetooth,
                ..
            } => CapId::BluetoothRadio,
            WifiConnect { .. } | WifiDisconnect => CapId::WifiConnect,
            SetPowerPlan { .. } => CapId::PowerPlan,
            Lock => CapId::Lock,
            Sleep => CapId::Sleep,
            Hibernate => CapId::Hibernate,
            Shutdown { .. } => CapId::Shutdown,
            Restart { .. } => CapId::Restart,
            CancelPower => CapId::ScheduledPower,
            LaunchApp { .. } => CapId::AppLaunch,
            Window { .. } => CapId::WindowControl,
            CloseWindow { .. } => CapId::WindowClose,
            OpenItem { .. }
            | RevealItem { .. }
            | CopyItem { .. }
            | MoveItem { .. }
            | RenameItem { .. }
            | NewFolder { .. } => CapId::FileActions,
            ClipboardWrite { .. } => CapId::Clipboard,
            Screenshot { .. } => CapId::Screenshot,
            OpenSettings { .. } => CapId::SettingsLinks,
        }
    }

    /// Backend risk classification of this exact action.
    pub fn risk(&self) -> Risk {
        use Action::*;
        match self {
            SetMasterVolume { .. }
            | StepMasterVolume { .. }
            | SetMasterMute { .. }
            | SetAppVolume { .. }
            | SetAppMute { .. }
            | SetBrightness { .. }
            | StepBrightness { .. }
            | OpenSettings { .. }
            | ClipboardWrite { .. }
            | Screenshot { .. }
            | KeepDisplay
            | RevertDisplay
            | CancelPower => Risk::Direct,
            // focusing / arranging a window the user picked is reversible; still bound to a re-validated key
            Window { .. } | OpenItem { .. } | RevealItem { .. } => Risk::Direct,
            SetDisplayMode { .. }
            | SetOrientation { .. }
            | SetTopology { .. }
            | SetRadio { on: true, .. }
            | WifiConnect { .. }
            | SetPowerPlan { .. }
            | Lock
            | LaunchApp { .. }
            | CloseWindow { .. }
            | CopyItem { .. }
            | MoveItem { .. }
            | RenameItem { .. }
            | NewFolder { .. } => Risk::Confirm,
            // switching a radio off or leaving a network can cut remote sessions; power actions end the session
            SetRadio { on: false, .. }
            | WifiDisconnect
            | Sleep
            | Hibernate
            | Shutdown { .. }
            | Restart { .. } => Risk::HighRisk,
        }
    }

    /// Origins that are allowed to *request* the action at all (approval is separate).
    pub fn allowed_from(&self, origin: Origin) -> bool {
        match origin {
            Origin::User => true,
            // the Assistant may propose anything typed, but never a direct clipboard write of model text
            Origin::Assistant => !matches!(self, Action::KeepDisplay | Action::RevertDisplay),
            // workflows never move/rename files, never power off/restart/sleep, never disconnect
            Origin::Automation => !matches!(
                self,
                Action::MoveItem { .. }
                    | Action::RenameItem { .. }
                    | Action::CopyItem { .. }
                    | Action::Shutdown { .. }
                    | Action::Restart { .. }
                    | Action::Sleep
                    | Action::Hibernate
                    | Action::WifiDisconnect
                    | Action::SetRadio { on: false, .. }
                    | Action::CloseWindow { .. }
                    | Action::ClipboardWrite { .. }
                    | Action::Screenshot { .. }
                    | Action::SetDisplayMode { .. }
                    | Action::SetOrientation { .. }
                    | Action::SetTopology { .. }
            ),
        }
    }

    /// Short kind used for audit subjects (no parameters that could carry personal data).
    pub fn kind(&self) -> &'static str {
        use Action::*;
        match self {
            SetMasterVolume { .. } => "setMasterVolume",
            StepMasterVolume { .. } => "stepMasterVolume",
            SetMasterMute { .. } => "setMasterMute",
            SetAppVolume { .. } => "setAppVolume",
            SetAppMute { .. } => "setAppMute",
            SetBrightness { .. } => "setBrightness",
            StepBrightness { .. } => "stepBrightness",
            SetDisplayMode { .. } => "setDisplayMode",
            SetOrientation { .. } => "setOrientation",
            SetTopology { .. } => "setTopology",
            KeepDisplay => "keepDisplay",
            RevertDisplay => "revertDisplay",
            SetRadio { .. } => "setRadio",
            WifiConnect { .. } => "wifiConnect",
            WifiDisconnect => "wifiDisconnect",
            SetPowerPlan { .. } => "setPowerPlan",
            Lock => "lock",
            Sleep => "sleep",
            Hibernate => "hibernate",
            Shutdown { .. } => "shutdown",
            Restart { .. } => "restart",
            CancelPower => "cancelPower",
            LaunchApp { .. } => "launchApp",
            Window { .. } => "window",
            CloseWindow { .. } => "closeWindow",
            OpenItem { .. } => "openItem",
            RevealItem { .. } => "revealItem",
            CopyItem { .. } => "copyItem",
            MoveItem { .. } => "moveItem",
            RenameItem { .. } => "renameItem",
            NewFolder { .. } => "newFolder",
            ClipboardWrite { .. } => "clipboardWrite",
            Screenshot { .. } => "screenshot",
            OpenSettings { .. } => "openSettings",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlOrigin")]
pub enum Origin {
    User,
    Assistant,
    Automation,
}
