//! The capability registry contract: what S can really do on this computer, how risky it is and why something is
//! not available. Every value here is either observed from Windows or explicitly `Unknown` — never invented.
use serde::{Deserialize, Serialize};
use specta::Type;

/// Availability of a capability or a value, as observed (ADR-0007).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlAvail")]
pub enum Avail {
    Available,
    /// the hardware / driver / Windows edition does not offer it (reason says which)
    Unsupported,
    /// Windows needs the user's permission first (e.g. precise location for Wi-Fi names)
    PermissionRequired,
    /// it exists but cannot be read right now (device busy, service stopped)
    Unavailable,
    /// turned off in S's own settings
    Disabled,
}

/// Risk is decided by the backend only; the frontend's opinion is never trusted.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Type,
)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlRisk")]
pub enum Risk {
    /// reads state only
    ReadOnly,
    /// the user's own direct, reversible gesture (slider, mute, media button)
    Direct,
    /// side effect: plan → single-use approval → execute
    Confirm,
    /// may interrupt the session or lose work (power, disconnect): plan → approval → countdown / cancel
    HighRisk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlDomain")]
pub enum Domain {
    Audio,
    Display,
    Network,
    Devices,
    Power,
    Apps,
    Windows,
    Files,
    Clipboard,
    Capture,
    Settings,
}

/// Every control S knows about. Unknown ids cannot be sent from the frontend (closed enum).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlCapId")]
pub enum CapId {
    MasterVolume,
    AppVolume,
    AudioDevices,
    DefaultAudioDevice,
    DisplayInfo,
    InternalBrightness,
    ExternalBrightness,
    DisplayMode,
    DisplayTopology,
    NightLight,
    NetworkStatus,
    WifiInfo,
    WifiConnect,
    WifiRadio,
    BluetoothRadio,
    BluetoothDevices,
    DeviceList,
    DeviceBattery,
    Battery,
    PowerPlan,
    Lock,
    Sleep,
    Hibernate,
    Shutdown,
    Restart,
    ScheduledPower,
    AppLaunch,
    WindowControl,
    WindowClose,
    FileActions,
    Clipboard,
    Snippets,
    Screenshot,
    RegionCapture,
    SettingsLinks,
}

impl CapId {
    pub const ALL: [CapId; 35] = [
        CapId::MasterVolume,
        CapId::AppVolume,
        CapId::AudioDevices,
        CapId::DefaultAudioDevice,
        CapId::DisplayInfo,
        CapId::InternalBrightness,
        CapId::ExternalBrightness,
        CapId::DisplayMode,
        CapId::DisplayTopology,
        CapId::NightLight,
        CapId::NetworkStatus,
        CapId::WifiInfo,
        CapId::WifiConnect,
        CapId::WifiRadio,
        CapId::BluetoothRadio,
        CapId::BluetoothDevices,
        CapId::DeviceList,
        CapId::DeviceBattery,
        CapId::Battery,
        CapId::PowerPlan,
        CapId::Lock,
        CapId::Sleep,
        CapId::Hibernate,
        CapId::Shutdown,
        CapId::Restart,
        CapId::ScheduledPower,
        CapId::AppLaunch,
        CapId::WindowControl,
        CapId::WindowClose,
        CapId::FileActions,
        CapId::Clipboard,
        CapId::Snippets,
        CapId::Screenshot,
        CapId::RegionCapture,
        CapId::SettingsLinks,
    ];

    pub fn domain(self) -> Domain {
        use CapId::*;
        match self {
            MasterVolume | AppVolume | AudioDevices | DefaultAudioDevice => Domain::Audio,
            DisplayInfo | InternalBrightness | ExternalBrightness | DisplayMode
            | DisplayTopology | NightLight => Domain::Display,
            NetworkStatus | WifiInfo | WifiConnect | WifiRadio => Domain::Network,
            BluetoothRadio | BluetoothDevices | DeviceList | DeviceBattery => Domain::Devices,
            Battery | PowerPlan | Lock | Sleep | Hibernate | Shutdown | Restart
            | ScheduledPower => Domain::Power,
            AppLaunch => Domain::Apps,
            WindowControl | WindowClose => Domain::Windows,
            FileActions => Domain::Files,
            Clipboard | Snippets => Domain::Clipboard,
            Screenshot | RegionCapture => Domain::Capture,
            SettingsLinks => Domain::Settings,
        }
    }

    /// The highest risk of any operation this capability offers (backend classification).
    pub fn risk(self) -> Risk {
        use CapId::*;
        match self {
            AudioDevices | DisplayInfo | NetworkStatus | WifiInfo | BluetoothDevices
            | DeviceList | DeviceBattery | Battery | DefaultAudioDevice | NightLight
            | RegionCapture => Risk::ReadOnly,
            MasterVolume | AppVolume | InternalBrightness | ExternalBrightness | Screenshot
            | SettingsLinks | Clipboard | Snippets => Risk::Direct,
            DisplayMode | DisplayTopology | WifiConnect | WifiRadio | BluetoothRadio
            | PowerPlan | Lock | AppLaunch | WindowControl | WindowClose | FileActions => {
                Risk::Confirm
            }
            Sleep | Hibernate | Shutdown | Restart | ScheduledPower => Risk::HighRisk,
        }
    }

    /// Windows Settings page that covers this capability (shown as "open in Windows Settings" — never as control).
    pub fn settings(self) -> Option<SettingsPage> {
        use CapId::*;
        Some(match self {
            MasterVolume | AppVolume | AudioDevices | DefaultAudioDevice => SettingsPage::Sound,
            DisplayInfo | InternalBrightness | ExternalBrightness | DisplayMode
            | DisplayTopology => SettingsPage::Display,
            NightLight => SettingsPage::NightLight,
            NetworkStatus => SettingsPage::NetworkStatus,
            WifiInfo | WifiConnect | WifiRadio => SettingsPage::Wifi,
            BluetoothRadio | BluetoothDevices | DeviceList | DeviceBattery => {
                SettingsPage::Bluetooth
            }
            Battery => SettingsPage::Battery,
            PowerPlan | Sleep | Hibernate | Shutdown | Restart | ScheduledPower | Lock => {
                SettingsPage::Power
            }
            AppLaunch => SettingsPage::Apps,
            _ => return None,
        })
    }
}

/// One entry of the capability registry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlCapability")]
pub struct Capability {
    pub id: CapId,
    pub domain: Domain,
    pub avail: Avail,
    /// operation names (i18n keys `ctl.op.*`) this capability offers here
    pub ops: Vec<String>,
    pub risk: Risk,
    pub approval: bool,
    /// Unix ms of the last real check
    pub verified_at: f64,
    /// i18n key explaining `avail` when it is not `available`
    pub reason: Option<String>,
    /// Windows Settings fallback, when the capability is not (fully) controllable
    pub settings: Option<SettingsPage>,
    /// `true` when S only opens Windows Settings for it (no real control)
    pub redirect_only: bool,
}

impl Capability {
    pub fn new(id: CapId, avail: Avail, ops: &[&str], reason: Option<&str>, now: f64) -> Self {
        let risk = id.risk();
        Capability {
            id,
            domain: id.domain(),
            avail,
            ops: ops.iter().map(|s| s.to_string()).collect(),
            risk,
            approval: risk >= Risk::Confirm,
            verified_at: now,
            reason: reason.map(str::to_string),
            settings: id.settings(),
            redirect_only: false,
        }
    }
    /// A capability Windows offers no documented API for: S only opens the right Settings page.
    pub fn redirect(id: CapId, reason: &str, now: f64) -> Self {
        let mut c = Capability::new(id, Avail::Unsupported, &["openSettings"], Some(reason), now);
        c.redirect_only = true;
        c.risk = Risk::Direct;
        c.approval = false;
        c
    }
}

/// Server-side allowlist of Windows Settings pages (`ms-settings:` URIs). Nothing else can be opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlSettingsPage")]
pub enum SettingsPage {
    Display,
    NightLight,
    Sound,
    Bluetooth,
    Wifi,
    NetworkStatus,
    Vpn,
    Battery,
    Power,
    Storage,
    Notifications,
    Apps,
    DefaultApps,
    WindowsUpdate,
    Accessibility,
    Personalization,
    Privacy,
    Location,
    WindowsSecurity,
    Snip,
}

impl SettingsPage {
    pub const ALL: [SettingsPage; 20] = [
        SettingsPage::Display,
        SettingsPage::NightLight,
        SettingsPage::Sound,
        SettingsPage::Bluetooth,
        SettingsPage::Wifi,
        SettingsPage::NetworkStatus,
        SettingsPage::Vpn,
        SettingsPage::Battery,
        SettingsPage::Power,
        SettingsPage::Storage,
        SettingsPage::Notifications,
        SettingsPage::Apps,
        SettingsPage::DefaultApps,
        SettingsPage::WindowsUpdate,
        SettingsPage::Accessibility,
        SettingsPage::Personalization,
        SettingsPage::Privacy,
        SettingsPage::Location,
        SettingsPage::WindowsSecurity,
        SettingsPage::Snip,
    ];
    /// The fixed URI. Only these literals are ever handed to the shell.
    pub fn uri(self) -> &'static str {
        match self {
            SettingsPage::Display => "ms-settings:display",
            SettingsPage::NightLight => "ms-settings:nightlight",
            SettingsPage::Sound => "ms-settings:sound",
            SettingsPage::Bluetooth => "ms-settings:bluetooth",
            SettingsPage::Wifi => "ms-settings:network-wifi",
            SettingsPage::NetworkStatus => "ms-settings:network-status",
            SettingsPage::Vpn => "ms-settings:network-vpn",
            SettingsPage::Battery => "ms-settings:batterysaver",
            SettingsPage::Power => "ms-settings:powersleep",
            SettingsPage::Storage => "ms-settings:storagesense",
            SettingsPage::Notifications => "ms-settings:notifications",
            SettingsPage::Apps => "ms-settings:appsfeatures",
            SettingsPage::DefaultApps => "ms-settings:defaultapps",
            SettingsPage::WindowsUpdate => "ms-settings:windowsupdate",
            SettingsPage::Accessibility => "ms-settings:easeofaccess",
            SettingsPage::Personalization => "ms-settings:personalization",
            SettingsPage::Privacy => "ms-settings:privacy",
            SettingsPage::Location => "ms-settings:privacy-location",
            SettingsPage::WindowsSecurity => "windowsdefender:",
            SettingsPage::Snip => "ms-screenclip:",
        }
    }
}

// ── observed state ──

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlOrientation")]
pub enum Orientation {
    Landscape,
    Portrait,
    LandscapeFlipped,
    PortraitFlipped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlBrightnessVia")]
pub enum BrightnessVia {
    /// built-in panel, WMI `WmiMonitorBrightnessMethods`
    Wmi,
    /// external monitor, DDC/CI (Monitor Configuration API)
    Ddc,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlBrightness")]
pub struct Brightness {
    pub avail: Avail,
    pub percent: Option<u8>,
    pub via: Option<BrightnessVia>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlDisplayMode")]
pub struct DisplayMode {
    pub width: u32,
    pub height: u32,
    pub hz: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlDisplay")]
pub struct Display {
    /// GDI device name (`\\.\DISPLAY1`) — the identity used by every display action
    pub key: String,
    /// monitor friendly name from the display configuration, or None
    pub name: Option<String>,
    pub internal: bool,
    pub primary: bool,
    pub mode: DisplayMode,
    pub dpi: u32,
    pub orientation: Orientation,
    pub brightness: Brightness,
    /// supported modes (bounded, highest first)
    pub modes: Vec<DisplayMode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlTopology")]
pub enum Topology {
    Extend,
    Clone,
    Internal,
    External,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlPendingDisplay")]
pub struct PendingDisplay {
    /// what was applied (summary)
    pub what: String,
    /// Unix ms when S reverts unless the user keeps it
    pub revert_at: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlDisplays")]
pub struct Displays {
    pub avail: Avail,
    pub list: Vec<Display>,
    pub pending: Option<PendingDisplay>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlAdapterKind")]
pub enum AdapterKind {
    Wifi,
    Ethernet,
    Cellular,
    Vpn,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlAdapter")]
pub struct Adapter {
    /// interface LUID as text (identity)
    pub id: String,
    pub name: String,
    pub kind: AdapterKind,
    pub up: bool,
    /// local IPv4 addresses (shown, never logged)
    pub ipv4: Vec<String>,
    /// link speed, bit/s, as reported
    pub speed: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlConnectivity")]
pub enum Connectivity {
    Internet,
    Local,
    None,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlWifiNet")]
pub struct WifiNet {
    pub ssid: String,
    /// 0..100 as Windows reports the link quality
    pub signal: u8,
    pub secured: bool,
    /// a saved Windows profile exists (S can connect without a password)
    pub known: bool,
    pub connected: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlWifi")]
pub struct Wifi {
    pub avail: Avail,
    pub reason: Option<String>,
    pub connected: Option<String>,
    pub signal: Option<u8>,
    pub networks: Vec<WifiNet>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlRadioKind")]
pub enum RadioKind {
    Wifi,
    Bluetooth,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlRadio")]
pub struct Radio {
    pub kind: RadioKind,
    pub avail: Avail,
    pub on: Option<bool>,
    /// S may switch it (Windows granted radio access)
    pub controllable: bool,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlNetwork")]
pub struct Network {
    pub connectivity: Connectivity,
    pub adapters: Vec<Adapter>,
    pub wifi: Wifi,
    pub radios: Vec<Radio>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlDeviceKind")]
pub enum DeviceKind {
    Headset,
    Speaker,
    Microphone,
    Keyboard,
    Mouse,
    Phone,
    Controller,
    Storage,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlBus")]
pub enum Bus {
    Bluetooth,
    Usb,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlDevice")]
pub struct Device {
    /// short hash of the Windows device id (the raw id is never sent or stored)
    pub id: String,
    pub name: String,
    pub kind: DeviceKind,
    pub bus: Bus,
    pub paired: bool,
    pub connected: Option<bool>,
    /// only when Windows exposes it through a documented API; otherwise None (never estimated)
    pub battery: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlDevices")]
pub struct Devices {
    pub avail: Avail,
    pub list: Vec<Device>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlPowerPlan")]
pub struct PowerPlan {
    /// scheme GUID (identity)
    pub id: String,
    pub name: String,
    pub active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlPowerKind")]
pub enum PowerKind {
    Lock,
    Sleep,
    Hibernate,
    Shutdown,
    Restart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlPowerMechanism")]
pub enum PowerMechanism {
    /// Windows' own shutdown timer (InitiateShutdownW grace period): runs even if S closes
    WindowsTimer,
    /// S's own countdown: only while S runs
    SCountdown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlPendingPower")]
pub struct PendingPower {
    pub kind: PowerKind,
    pub at: f64,
    pub mechanism: PowerMechanism,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlPower")]
pub struct Power {
    pub plans: Vec<PowerPlan>,
    pub plans_avail: Avail,
    pub can_sleep: bool,
    pub can_hibernate: bool,
    pub pending: Option<PendingPower>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlWindow")]
pub struct WindowRow {
    /// `hwnd-pid-started` in hex (`win_key_text`): the 64-bit start time does not fit a JS number
    pub key: String,
    /// executable file name only (no path, no title)
    pub app: String,
    pub monitor: Option<String>,
    pub state: s_window::WinState,
    pub manage: s_window::Manage,
}

/// Text form of a window identity (`hwnd-pid-started`, lowercase hex).
pub fn win_key_text(k: &s_window::WindowKey) -> String {
    format!("{:x}-{:x}-{:x}", k.hwnd as usize, k.pid, k.started)
}

/// Parse `win_key_text`; anything else is refused.
pub fn parse_win_key(s: &str) -> Option<s_window::WindowKey> {
    let mut it = s.split('-');
    let (h, p, t) = (it.next()?, it.next()?, it.next()?);
    if it.next().is_some()
        || [h, p, t].iter().any(|x| {
            x.is_empty()
                || x.len() > 16
                || !x
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        })
    {
        return None;
    }
    Some(s_window::WindowKey {
        hwnd: usize::from_str_radix(h, 16).ok()? as isize,
        pid: u32::from_str_radix(p, 16).ok()?,
        started: u64::from_str_radix(t, 16).ok()?,
    })
}

/// Unix ms now.
pub fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as f64)
        .unwrap_or(0.0)
}

/// Short, stable, non-reversible id for a Windows device id / path (FNV-1a 64).
pub fn short_id(prefix: &str, raw: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in raw.to_ascii_lowercase().bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{prefix}{h:016x}")
}
