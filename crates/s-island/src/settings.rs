//! Desktop Integration settings (Settings › Desktop Integration). Rust is the authority: a stored or submitted
//! document is parsed strictly (unknown fields rejected) and then *normalised* field by field — out-of-range numbers
//! are clamped, lists are de-duplicated and bounded, free text is checked against a narrow alphabet. A broken
//! record falls back to the defaults and can never push the Island off screen (placement is clamped separately).
use crate::keys;
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ExpandMode {
    Click,
    Hover,
    HoverDelayed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum MonitorChoice {
    Primary,
    /// the monitor under the mouse pointer when the Island is (re)placed
    Cursor,
    /// the monitor of the foreground window when the Island is (re)placed
    Active,
    /// `monitor_key`; falls back to the primary monitor while it is disconnected
    Chosen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum IslandSize {
    S,
    M,
    L,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum IslandStyle {
    Minimal,
    Wide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum MotionLevel {
    Full,
    Reduced,
    Off,
}

/// Live activities the Island can show. `Approval` and `Alert` always come first (not user-orderable).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type,
)]
#[serde(rename_all = "camelCase")]
pub enum ActivityKind {
    Approval,
    Alert,
    Focus,
    Automation,
    Ai,
    Media,
    /// Phase 16: a voice session (listening / recognising / speaking). Fixed after Approval and Alert, never
    /// user-orderable: the open microphone must always be visible.
    Voice,
    /// Phase 23: a capture, recognition, approval or analysis the user started in S Vision
    Vision,
}

impl ActivityKind {
    pub const ORDERABLE: [ActivityKind; 4] = [
        ActivityKind::Focus,
        ActivityKind::Automation,
        ActivityKind::Ai,
        ActivityKind::Media,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum QuickCard {
    Media,
    Volume,
    Focus,
    System,
    Battery,
    Workspace,
    Ai,
    Automation,
    Assistant,
    Notifications,
    // Phase 14 — Windows Control Engine quick controls (state read on demand, changes through typed actions)
    Brightness,
    Wifi,
    Bluetooth,
    AudioDevice,
    Screenshot,
}

impl QuickCard {
    pub const ALL: [QuickCard; 15] = [
        QuickCard::Media,
        QuickCard::Volume,
        QuickCard::Focus,
        QuickCard::System,
        QuickCard::Battery,
        QuickCard::Workspace,
        QuickCard::Ai,
        QuickCard::Automation,
        QuickCard::Assistant,
        QuickCard::Notifications,
        QuickCard::Brightness,
        QuickCard::Wifi,
        QuickCard::Bluetooth,
        QuickCard::AudioDevice,
        QuickCard::Screenshot,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum VizStyle {
    Bars,
    Wave,
    Pulse,
    Glow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum VizColor {
    Signal,
    Artwork,
    Mono,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DockEdge {
    Bottom,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DockModule {
    Home,
    Projects,
    Workspaces,
    System,
    Ai,
    Assistant,
    Focus,
    Settings,
    // Phase 19: the remaining S screens the native Dock can open (opt-in; the default set is unchanged)
    Control,
    Intelligence,
    Knowledge,
    Atlas,
    Center,
}

impl DockModule {
    pub fn route(self) -> &'static str {
        match self {
            DockModule::Home => "#/",
            DockModule::Projects => "#/projects",
            DockModule::Workspaces => "#/workspaces",
            DockModule::System => "#/system",
            DockModule::Ai => "#/ai",
            DockModule::Assistant => "#/assistant",
            DockModule::Focus => "#/focus",
            DockModule::Settings => "#/settings",
            DockModule::Control => "#/control",
            DockModule::Intelligence => "#/intelligence",
            DockModule::Knowledge => "#/knowledge",
            DockModule::Atlas => "#/atlas",
            DockModule::Center => "#/center",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
#[serde(rename = "DeskIslandSettings")]
pub struct IslandSettings {
    pub enabled: bool,
    pub always_on_top: bool,
    pub expand: ExpandMode,
    pub monitor: MonitorChoice,
    pub monitor_key: String,
    pub size: IslandSize,
    pub style: IslandStyle,
    /// logical px between the top of the work area and the Island (0–48)
    pub offset_y: u32,
    pub hide_fullscreen: bool,
    /// executable names that never hide the Island (e.g. `vlc.exe`), at most 20
    pub fullscreen_exceptions: Vec<String>,
    pub motion: MotionLevel,
    /// expanded → compact after this long without interaction (2–30 s)
    pub auto_collapse_ms: u32,
    /// how long a transient notification stays (2–15 s)
    pub notify_ms: u32,
    /// compact capsule hides titles and project names
    pub privacy: bool,
    pub focus: bool,
    pub automation: bool,
    pub ai: bool,
    pub system: bool,
    /// user order of the orderable activities (approval and alerts always lead)
    pub order: Vec<ActivityKind>,
    /// Quick Control Center cards, in display order (absent = hidden)
    pub quick: Vec<QuickCard>,
}

impl Default for IslandSettings {
    fn default() -> Self {
        IslandSettings {
            enabled: true,
            always_on_top: true,
            // small, minimal capsule that grows on hover (preview never takes focus); click still opens it
            expand: ExpandMode::Hover,
            monitor: MonitorChoice::Primary,
            monitor_key: String::new(),
            size: IslandSize::S,
            style: IslandStyle::Minimal,
            offset_y: 8,
            hide_fullscreen: true,
            fullscreen_exceptions: Vec::new(),
            motion: MotionLevel::Full,
            auto_collapse_ms: 6000,
            notify_ms: 4000,
            privacy: false,
            focus: true,
            automation: true,
            ai: true,
            system: true,
            order: ActivityKind::ORDERABLE.to_vec(),
            quick: vec![
                QuickCard::Media,
                QuickCard::Volume,
                QuickCard::Brightness,
                QuickCard::Wifi,
                QuickCard::Focus,
                QuickCard::System,
                QuickCard::Battery,
                QuickCard::Screenshot,
                QuickCard::Ai,
                QuickCard::Automation,
                QuickCard::Assistant,
            ],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
#[serde(rename = "DeskMediaSettings")]
pub struct MediaSettings {
    /// read the Windows media session (title, artist, app, artwork in memory only)
    pub enabled: bool,
    /// separate consent: analyse the system output (loopback) for the visualizer; off by default
    pub visualizer: bool,
    pub viz_style: VizStyle,
    pub viz_color: VizColor,
    pub artwork_tint: bool,
    /// system volume / mute controls and the volume HUD
    pub volume: bool,
}

impl Default for MediaSettings {
    fn default() -> Self {
        MediaSettings {
            enabled: true,
            visualizer: false,
            viz_style: VizStyle::Bars,
            viz_color: VizColor::Signal,
            artwork_tint: true,
            volume: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
#[serde(rename = "DeskDockSettings")]
pub struct DockSettings {
    /// optional desktop Dock window; off by default
    pub enabled: bool,
    pub always_on_top: bool,
    pub edge: DockEdge,
    pub modules: Vec<DockModule>,
    /// registered application ids (`known:<id>` / `custom:<n>`), at most 8
    pub apps: Vec<String>,
    /// registered project ids, at most 8
    pub projects: Vec<String>,
    pub hide_fullscreen: bool,
}

impl Default for DockSettings {
    fn default() -> Self {
        DockSettings {
            enabled: false,
            always_on_top: false,
            edge: DockEdge::Bottom,
            modules: vec![
                DockModule::Home,
                DockModule::Projects,
                DockModule::Workspaces,
                DockModule::System,
                DockModule::Ai,
                DockModule::Assistant,
            ],
            apps: Vec::new(),
            projects: Vec::new(),
            hide_fullscreen: true,
        }
    }
}

pub const SHORTCUT_REV: u8 = 1;

/// Global shortcuts as canonical specs (`Ctrl+Alt+Space`); empty = disabled.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
#[serde(rename = "DeskShortcutSettings")]
pub struct ShortcutSettings {
    /// Defaults revision. 0 = saved before rev 1 (missing in older JSON): the Ctrl+Alt+letter defaults collided with
    /// AltGr characters on Turkish Q and other layouts, so unchanged old defaults move to Ctrl+Alt+Shift+letter.
    #[serde(default)]
    pub rev: u8,
    pub enabled: bool,
    pub command: String,
    pub assistant: String,
    pub island: String,
    pub main: String,
    /// Phase 16: Voice Push-to-Talk (empty by default — voice is off until the user turns it on)
    #[serde(default)]
    pub voice: String,
    /// Phase 23: S Vision (empty until the user chooses them). Each one opens a visible step; none captures on its own.
    #[serde(default)]
    pub vision_region: String,
    #[serde(default)]
    pub vision_open: String,
    #[serde(default)]
    pub vision_text: String,
    #[serde(default)]
    pub vision_ask: String,
}

impl Default for ShortcutSettings {
    fn default() -> Self {
        ShortcutSettings {
            rev: SHORTCUT_REV,
            enabled: true,
            // Ctrl+Alt+Space types nothing with AltGr; letters carry Shift so they are never AltGr (Turkish Q: AltGr+A/I/S)
            command: "Ctrl+Alt+Space".into(),
            assistant: "Ctrl+Alt+Shift+A".into(),
            island: "Ctrl+Alt+Shift+I".into(),
            main: "Ctrl+Alt+Shift+S".into(),
            voice: String::new(),
            vision_region: String::new(),
            vision_open: String::new(),
            vision_text: String::new(),
            vision_ask: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ShortcutAction {
    Command,
    Assistant,
    Island,
    Main,
    Voice,
    VisionRegion,
    VisionOpen,
    VisionText,
    VisionAsk,
}

impl ShortcutAction {
    pub const ALL: [ShortcutAction; 9] = [
        ShortcutAction::Command,
        ShortcutAction::Assistant,
        ShortcutAction::Island,
        ShortcutAction::Main,
        ShortcutAction::Voice,
        ShortcutAction::VisionRegion,
        ShortcutAction::VisionOpen,
        ShortcutAction::VisionText,
        ShortcutAction::VisionAsk,
    ];
    pub fn id(self) -> i32 {
        match self {
            ShortcutAction::Command => 1,
            ShortcutAction::Assistant => 2,
            ShortcutAction::Island => 3,
            ShortcutAction::Main => 4,
            ShortcutAction::Voice => 5,
            ShortcutAction::VisionRegion => 6,
            ShortcutAction::VisionOpen => 7,
            ShortcutAction::VisionText => 8,
            ShortcutAction::VisionAsk => 9,
        }
    }
    pub fn from_id(id: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.id() == id)
    }
}

impl ShortcutSettings {
    pub fn spec(&self, a: ShortcutAction) -> &str {
        match a {
            ShortcutAction::Command => &self.command,
            ShortcutAction::Assistant => &self.assistant,
            ShortcutAction::Island => &self.island,
            ShortcutAction::Main => &self.main,
            ShortcutAction::Voice => &self.voice,
            ShortcutAction::VisionRegion => &self.vision_region,
            ShortcutAction::VisionOpen => &self.vision_open,
            ShortcutAction::VisionText => &self.vision_text,
            ShortcutAction::VisionAsk => &self.vision_ask,
        }
    }
    fn spec_mut(&mut self, a: ShortcutAction) -> &mut String {
        match a {
            ShortcutAction::Command => &mut self.command,
            ShortcutAction::Assistant => &mut self.assistant,
            ShortcutAction::Island => &mut self.island,
            ShortcutAction::Main => &mut self.main,
            ShortcutAction::Voice => &mut self.voice,
            ShortcutAction::VisionRegion => &mut self.vision_region,
            ShortcutAction::VisionOpen => &mut self.vision_open,
            ShortcutAction::VisionText => &mut self.vision_text,
            ShortcutAction::VisionAsk => &mut self.vision_ask,
        }
    }
}

/// Windows start-up behaviour. `enabled` is the user's consent; the shell writes/removes only S's own value under
/// the per-user Run key and reports the real registration state separately.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
#[serde(rename = "DeskStartupSettings")]
pub struct StartupSettings {
    pub enabled: bool,
    /// start in the tray without the main window
    pub hidden: bool,
    /// show the Island at start-up (otherwise it waits for the shortcut or the tray)
    pub island: bool,
}

impl Default for StartupSettings {
    fn default() -> Self {
        StartupSettings {
            enabled: false,
            hidden: true,
            island: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum FullscreenNotify {
    Suppress,
    Show,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
#[serde(rename = "DeskNotifySettings")]
pub struct NotifySettings {
    pub focus: bool,
    pub automation: bool,
    pub approval: bool,
    pub ai: bool,
    pub system: bool,
    pub battery: bool,
    pub devices: bool,
    pub volume_hud: bool,
    /// Phase 14: Windows Control live activities (screenshot saved, power pending, network, display revert)
    pub control: bool,
    pub quiet: bool,
    /// minutes after midnight (0–1439); the range may cross midnight
    pub quiet_start: u32,
    pub quiet_end: u32,
    pub fullscreen: FullscreenNotify,
    /// at most this many transient notifications per minute (1–10); the volume HUD is not counted
    pub per_minute: u32,
}

impl Default for NotifySettings {
    fn default() -> Self {
        NotifySettings {
            focus: true,
            automation: true,
            approval: true,
            ai: true,
            system: true,
            battery: true,
            devices: true,
            volume_hud: true,
            control: true,
            quiet: false,
            quiet_start: 22 * 60,
            quiet_end: 7 * 60,
            fullscreen: FullscreenNotify::Suppress,
            per_minute: 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
#[serde(rename = "DeskSettings")]
pub struct DesktopSettings {
    pub island: IslandSettings,
    pub media: MediaSettings,
    pub dock: DockSettings,
    pub shortcuts: ShortcutSettings,
    pub startup: StartupSettings,
    pub notify: NotifySettings,
}

pub const MAX_JSON: usize = 16 * 1024;

fn id_ok(s: &str, max: usize) -> bool {
    !s.is_empty()
        && s.len() <= max
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.'))
}

fn exe_ok(s: &str) -> bool {
    s.len() <= 64
        && s.to_ascii_lowercase().ends_with(".exe")
        && s.len() > 4
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ' '))
}

/// Monitor keys come from Windows (`\\.\DISPLAY1`); only that alphabet is kept.
fn monitor_key_ok(s: &str) -> bool {
    s.len() <= 64
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '\\' | '.' | '-' | '_'))
}

fn dedup<T: PartialEq + Copy>(v: &[T], max: usize) -> Vec<T> {
    let mut out: Vec<T> = Vec::new();
    for x in v {
        if !out.contains(x) && out.len() < max {
            out.push(*x);
        }
    }
    out
}

fn dedup_str(v: &[String], max: usize, ok: impl Fn(&str) -> bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for x in v {
        let x = x.trim();
        if ok(x) && !out.iter().any(|y| y.eq_ignore_ascii_case(x)) && out.len() < max {
            out.push(x.to_owned());
        }
    }
    out
}

impl DesktopSettings {
    /// Clamp and clean every field. Idempotent.
    pub fn normalized(mut self) -> Self {
        let i = &mut self.island;
        i.offset_y = i.offset_y.min(48);
        i.auto_collapse_ms = i.auto_collapse_ms.clamp(2000, 30_000);
        i.notify_ms = i.notify_ms.clamp(2000, 15_000);
        if !monitor_key_ok(&i.monitor_key) {
            i.monitor_key.clear();
        }
        if i.monitor == MonitorChoice::Chosen && i.monitor_key.is_empty() {
            i.monitor = MonitorChoice::Primary;
        }
        i.fullscreen_exceptions = dedup_str(&i.fullscreen_exceptions, 20, exe_ok);
        // every orderable kind exactly once, in the user's order; unknown/fixed kinds dropped
        let mut order: Vec<ActivityKind> = dedup(&i.order, 4)
            .into_iter()
            .filter(|k| ActivityKind::ORDERABLE.contains(k))
            .collect();
        for k in ActivityKind::ORDERABLE {
            if !order.contains(&k) {
                order.push(k);
            }
        }
        i.order = order;
        i.quick = dedup(&i.quick, QuickCard::ALL.len());

        let d = &mut self.dock;
        d.modules = dedup(&d.modules, 8);
        d.apps = dedup_str(&d.apps, 8, |s| id_ok(s, 64));
        d.projects = dedup_str(&d.projects, 8, |s| id_ok(s, 64));

        let n = &mut self.notify;
        n.quiet_start = n.quiet_start.min(1439);
        n.quiet_end = n.quiet_end.min(1439);
        n.per_minute = n.per_minute.clamp(1, 10);

        if self.shortcuts.rev < SHORTCUT_REV {
            let d = ShortcutSettings::default();
            let sc = &mut self.shortcuts;
            for (cur, old, new) in [
                (&mut sc.assistant, "Ctrl+Alt+A", d.assistant),
                (&mut sc.island, "Ctrl+Alt+I", d.island),
                (&mut sc.main, "Ctrl+Alt+S", d.main),
            ] {
                if cur.as_str() == old {
                    *cur = new;
                }
            }
            sc.rev = SHORTCUT_REV;
        }
        // shortcuts: canonical form, invalid → disabled, duplicates → the later one disabled
        let mut seen: Vec<keys::Shortcut> = Vec::new();
        for a in ShortcutAction::ALL {
            let s = self.shortcuts.spec_mut(a);
            match keys::parse(s) {
                Ok(k) if !seen.contains(&k) => {
                    *s = k.to_string();
                    seen.push(k);
                }
                _ => s.clear(),
            }
        }
        self
    }

    /// Strict parse of a submitted document (unknown fields rejected), then normalised.
    pub fn parse(json: &str) -> Result<Self, &'static str> {
        if json.len() > MAX_JSON {
            return Err("desk.err.tooLarge");
        }
        let s: DesktopSettings = serde_json::from_str(json).map_err(|_| "desk.err.invalid")?;
        Ok(s.normalized())
    }
}
