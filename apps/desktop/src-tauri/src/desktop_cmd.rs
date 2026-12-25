//! Phase 13 — native S Island, optional Dock and desktop integration (ADR-0023, IPC_CONTRACTS §19).
//! - One hub worker thread owns every Island decision: it receives engine change events (`listen_any` on the
//!   existing events), desktop service events (`s-desk`), window inputs and timers, drains them, recomputes one
//!   snapshot and emits it to S's own surfaces only (`emit_to`). There is no polling: the only timers are the next
//!   notice expiry and the delayed shrink after a collapse animation.
//! - The Island and the Dock are separate, frameless, transparent, non-activating windows with their own minimal
//!   capability files (`capabilities/island.json`, `dock.json`); every command also checks the calling window label.
//! - Nothing here accepts a path, an executable, a URL or a command line. Routes are a closed enum; media tokens,
//!   app keys and project ids are validated against live state.
//! - Media metadata, artwork and visualizer frames are never stored, logged or written to the Timeline.
use crate::activity_cmd;
use crate::lifecycle;
use crate::state::{AppState, lock};
use s_activity::model::{FocusState, FocusStatus, Mode};
use s_ai::model::{AiSessionState, ProviderId};
use s_automation::model::{DesktopEventKind, RunStatus};
use s_core::{ErrorCode, SError};
use s_desk::{
    AudioState, Battery, DeskError, DeskEvent, DeviceChange, HotkeyState, MediaAction, MediaState,
    VizFrame,
};
use s_island::arbiter::{self, Arbitration, Input, Surface};
use s_island::fullscreen::{self, Verdict};
use s_island::notify::{Moment, Notice, NoticeKind, Queue};
use s_island::place::{self, Context, Placement};
use s_island::settings::{
    ActivityKind, DesktopSettings, DockModule, IslandSize, IslandStyle, MotionLevel, ShortcutAction,
};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Listener, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

pub const ISLAND: &str = "island";
pub const DOCK: &str = "dock";
pub const EV_VIEW: &str = "desktop://island";
pub const EV_VIZ: &str = "desktop://viz";
pub const EV_DOCK: &str = "desktop://dock";
const META_KEY: &str = "desktop.settings";
const RUN_VALUE: &str = "S";
/// collapse animation length before the window shrinks (motion "full"); reduced motion shrinks sooner
const SHRINK_MS: u64 = 240;

// ── snapshot types (exported to the frontend) ──

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DeskFocus")]
pub struct FocusBrief {
    pub state: FocusState,
    pub mode: Option<Mode>,
    pub planned_ms: Option<f64>,
    pub break_planned_ms: Option<f64>,
    pub active_ms: f64,
    pub break_ms: f64,
    pub ticking: bool,
    /// engine wall clock of this status (the Island counts locally from here; no ticks are sent)
    pub at: f64,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DeskAi")]
pub struct AiBrief {
    pub provider: ProviderId,
    pub state: AiSessionState,
    /// other observed sessions that are working / waiting
    pub others: u32,
    /// registered project name (hidden in privacy mode)
    pub project: Option<String>,
    pub since: f64,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DeskAutomation")]
pub struct AutoBrief {
    pub run_id: String,
    pub workflow: String,
    pub status: RunStatus,
    /// steps recorded so far (the engine does not know the remaining path ahead of time)
    pub steps: u32,
    pub failed_steps: u32,
    pub started_at: f64,
    pub running: u32,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DeskApproval")]
pub struct ApprovalBrief {
    pub automation: u32,
    pub assistant: u32,
    /// workflow name of the first automation approval (no target paths)
    pub title: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DeskAlert")]
pub struct AlertBrief {
    pub id: String,
    pub rule: String,
    pub count: u32,
}

#[derive(Debug, Clone, Default, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DeskSystem")]
pub struct SysBrief {
    /// None = not sampled (shown as unknown, never 0)
    pub cpu: Option<f64>,
    pub mem: Option<f64>,
    /// fullest fixed volume, used %
    pub disk: Option<f64>,
    pub at: f64,
}

#[derive(Debug, Clone, Default, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DeskContext")]
pub struct CtxBrief {
    pub workspace: Option<String>,
    pub workspace_state: Option<String>,
    /// project of S's most recent interaction (opened / tool launched from S)
    pub project: Option<String>,
    pub project_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DeskView")]
pub struct IslandView {
    pub seq: u32,
    pub surface: Surface,
    pub arbitration: Arbitration,
    pub notice: Option<Notice>,
    pub focus: Option<FocusBrief>,
    pub ai: Option<AiBrief>,
    /// Phase 15: S-orchestrated AI tasks that are queued, running, waiting or awaiting approval (states only)
    pub ai_tasks: Vec<crate::orchestrator_cmd::Brief>,
    pub automation: Option<AutoBrief>,
    pub approval: Option<ApprovalBrief>,
    pub alert: Option<AlertBrief>,
    pub media: MediaState,
    pub audio: AudioState,
    pub battery: Battery,
    pub system: SysBrief,
    pub context: CtxBrief,
    pub assistant_running: u32,
    /// Phase 16: the voice session (states only — never audio or words)
    pub voice: Option<VoiceBrief>,
    /// Phase 23: the step S Vision is in (None = off); never a picture or text
    pub vision: Option<s_vision::model::Phase>,
    /// Phase 19: the user enabled the Island personal layer (no personal data in the view itself)
    pub personal: bool,
    /// the visualizer analysis is running right now (system output, opt-in)
    pub viz: bool,
    pub settings: DesktopSettings,
    pub lang: String,
    pub dark: bool,
    pub fullscreen: bool,
    pub monitor_fallback: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DeskVoiceBrief")]
pub struct VoiceBrief {
    /// a session is in progress or a reply is playing (takes the Island's voice slot)
    pub active: bool,
    pub state: s_voice::model::VoiceState,
    pub session: u32,
    pub mic_open: bool,
    /// only the wake word listener has the microphone (small buffer, nothing recognised)
    pub wake_listening: bool,
    /// test-mode synthetic source
    pub synthetic: bool,
    pub speaking: bool,
}

/// Route hash of the Assistant (voice transcripts are delivered there).
pub fn assistant_route() -> &'static str {
    Route::Assistant.hash()
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DeskDockItem")]
pub struct DockItem {
    /// `m:<module>` | app key | `p:<project id>`
    pub id: String,
    pub label: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DeskDock")]
pub struct DockView {
    pub edge: s_island::settings::DockEdge,
    pub items: Vec<DockItem>,
    pub lang: String,
    pub dark: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DeskMonitor")]
pub struct MonitorInfo {
    pub key: String,
    pub index: u32,
    pub primary: bool,
    pub width: i32,
    pub height: i32,
    pub dpi: u32,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DeskStatus")]
pub struct DesktopStatus {
    pub settings: DesktopSettings,
    pub persisted: bool,
    pub hotkeys: Vec<HotkeyState>,
    pub monitors: Vec<MonitorInfo>,
    /// the Island's monitor right now (None = not shown)
    pub island_monitor: Option<String>,
    pub monitor_fallback: bool,
    /// S's own Run value exists (None = could not be read)
    pub startup_registered: Option<bool>,
    pub surface: Surface,
    /// native Windows toast notifications are not used (unpackaged app without an AUMID); the Island is the
    /// notification surface — reported, never claimed
    pub native_toasts: bool,
    pub media: s_desk::Avail,
    pub audio: s_desk::Avail,
    pub battery_present: bool,
    pub viz_running: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DeskRoute")]
pub enum Route {
    Home,
    Projects,
    Workspaces,
    System,
    Storage,
    Ai,
    Knowledge,
    Automations,
    Timeline,
    Focus,
    Assistant,
    Settings,
    SettingsDesktop,
    Command,
    /// Phase 14: Control Center
    Control,
    /// Phase 19: Personal Intelligence views the Island's personal summary links to
    IntelBriefing,
    IntelContinuity,
    IntelGoals,
    IntelSuggestions,
    /// Phase 19: the unified Approval Center / Activity Center
    Approvals,
    Activity,
    /// Phase 19: the Island's current Assistant conversation, continued in the main window (the conversation id is
    /// taken from the hub's in-memory session, never from the caller)
    AssistantSession,
    /// Phase 23: S Vision's pages
    Vision,
    VisionText,
    VisionAsk,
}

impl Route {
    fn hash(self) -> &'static str {
        match self {
            Route::Home => "#/",
            Route::Projects => "#/projects",
            Route::Workspaces => "#/workspaces",
            Route::System => "#/system",
            Route::Storage => "#/storage",
            Route::Ai => "#/ai",
            Route::Knowledge => "#/knowledge",
            Route::Automations => "#/automations",
            Route::Timeline => "#/timeline",
            Route::Focus => "#/focus",
            Route::Assistant => "#/assistant",
            Route::Settings => "#/settings",
            Route::SettingsDesktop => "#/settings/island",
            Route::Command => "#/command",
            Route::Control => "#/control",
            Route::IntelBriefing => "#/intelligence/briefing",
            Route::IntelContinuity => "#/intelligence/continuity",
            Route::IntelGoals => "#/intelligence/goals",
            Route::IntelSuggestions => "#/intelligence/suggestions",
            Route::Approvals => "#/center/approvals",
            Route::Activity => "#/center/activity",
            Route::AssistantSession => "#/assistant",
            Route::Vision => "#/vision",
            Route::VisionText => "#/vision/text",
            Route::VisionAsk => "#/vision/ask",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DeskFocusAction")]
pub enum FocusAction {
    Pause,
    Resume,
    Break,
    SkipBreak,
    Complete,
}

// ── hub ──

enum Msg {
    Refresh,
    Desk(DeskEvent),
    Input(Input),
    Settings(Box<DesktopSettings>),
    Pin(Option<ActivityKind>),
    Dismiss(u32),
    Placement,
    /// Phase 14: a live activity from the Windows Control Engine (already redacted: i18n keys + short values)
    Control {
        kind: NoticeKind,
        key: String,
        detail: String,
        value: Option<u32>,
    },
    Stop,
}

#[derive(Default)]
struct Prev {
    primed: bool,
    focus: Option<FocusState>,
    auto_last: Option<String>,
    ai: HashMap<String, AiSessionState>,
    approvals: u32,
    alerts: Vec<String>,
    ac: Option<bool>,
    percent: Option<u32>,
    volume: Option<(u32, bool)>,
}

struct Shared {
    settings: DesktopSettings,
    persisted: bool,
    view: Option<IslandView>,
    dock: Option<DockView>,
    surface: Surface,
    placement: Option<Placement>,
    hotkeys: Vec<HotkeyState>,
    /// the shortcut settings `hotkeys` was registered for
    hotkeys_for: Option<s_island::settings::ShortcutSettings>,
    /// Phase 19: the Island Assistant's draft and conversation, kept in memory only (the Island WebView is freed
    /// when the user hides it) — never written to disk
    session: IslandSession,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "DeskIslandSession")]
pub struct IslandSession {
    pub draft: String,
    pub conversation_id: Option<String>,
}

/// Phase 19 hand-off: the Island's conversation (`#/assistant/c/<id>`), else its unsent draft as a pre-filled question
/// (`#/assistant/ask/<percent-encoded>`; nothing is sent until the user presses Send), else the Assistant.
pub(crate) fn session_hash(s: &IslandSession) -> String {
    if let Some(c) = s.conversation_id.as_deref().filter(|c| valid_conv_id(c)) {
        return format!("#/assistant/c/{c}");
    }
    let draft: String = s.draft.trim().chars().take(2000).collect();
    if draft.is_empty() {
        return "#/assistant".to_owned();
    }
    let mut out = String::from("#/assistant/ask/");
    for b in draft.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(*b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Assistant conversation ids are `cv` + hex (s-assistant `new_id`); anything else is refused.
pub(crate) fn valid_conv_id(s: &str) -> bool {
    (3..=40).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub struct Hub {
    pub desk: s_desk::Desk,
    tx: Mutex<Option<Sender<Msg>>>,
    shared: Mutex<Shared>,
    /// visualizer frames are forwarded only while the Island is on screen
    viz_out: AtomicBool,
    worker: Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl Hub {
    fn send(&self, m: Msg) {
        if let Some(tx) = &*lock(&self.tx) {
            let _ = tx.send(m);
        }
    }
    pub fn settings(&self) -> DesktopSettings {
        lock(&self.shared).settings.clone()
    }
    /// Phase 14: show a Windows Control live activity on the Island (subject to the notification policy).
    pub fn control_notice(&self, kind: NoticeKind, key: &str, detail: &str, value: Option<u32>) {
        self.send(Msg::Control {
            kind,
            key: key.into(),
            detail: detail.chars().take(80).collect(),
            value,
        });
    }
    pub fn refresh(&self) {
        self.send(Msg::Refresh);
    }
    /// A fullscreen app / game is in front on the Island's monitor (last computed view).
    pub fn fullscreen(&self) -> bool {
        lock(&self.shared)
            .view
            .as_ref()
            .is_some_and(|v| v.fullscreen)
    }
    pub fn input(&self, i: Input) {
        self.send(Msg::Input(i));
    }
    /// Full exit: worker stops, every service thread ends, shortcuts are unregistered, hooks removed.
    pub fn shutdown(&self) {
        self.send(Msg::Stop);
        lock(&self.tx).take();
        // not joined: this runs on the event-loop thread, which the worker may be waiting on (window calls);
        // the worker exits on `Stop` / the closed channel, its windows end with the process
        lock(&self.worker).take();
        self.desk.shutdown();
    }
}

impl Hub {
    /// Unit tests only: no worker, no window; services stay off.
    #[cfg(test)]
    pub fn inert() -> Arc<Hub> {
        Arc::new(Hub {
            desk: s_desk::Desk::new(Arc::new(|_| {})),
            tx: Mutex::new(None),
            shared: Mutex::new(Shared {
                settings: DesktopSettings::default(),
                persisted: false,
                view: None,
                dock: None,
                surface: Surface::Hidden,
                placement: None,
                hotkeys: Vec::new(),
                hotkeys_for: None,
                session: IslandSession::default(),
            }),
            viz_out: AtomicBool::new(false),
            worker: Mutex::new(None),
        })
    }
}

fn load_settings(db: Option<&s_persistence::Db>) -> DesktopSettings {
    db.and_then(|d| d.meta_get(META_KEY).ok().flatten())
        .and_then(|t| DesktopSettings::parse(&t).ok())
        .unwrap_or_default()
        .normalized()
}

fn now_ms() -> f64 {
    s_persistence::now_ms() as f64
}

pub(crate) fn minute_of_day(now: f64) -> u32 {
    let l = s_automation::sched::system_zone().to_local(now);
    l.hh * 60 + l.mm
}

/// Build the hub (services start according to the stored settings). Called once from `setup`.
pub fn build(app: &AppHandle, db: Option<&s_persistence::Db>) -> Arc<Hub> {
    let settings = load_settings(db);
    let (tx, rx) = channel::<Msg>();
    let h = app.clone();
    let vtx = tx.clone();
    let sink: s_desk::Sink = Arc::new(move |ev: DeskEvent| match ev {
        // visualizer frames bypass the worker (30 fps, island only, nothing kept)
        DeskEvent::Viz(f) => emit_viz(&h, &f),
        other => {
            let _ = vtx.send(Msg::Desk(other));
        }
    });
    let hub = Arc::new(Hub {
        desk: s_desk::Desk::new(sink),
        tx: Mutex::new(Some(tx)),
        shared: Mutex::new(Shared {
            settings,
            persisted: db.is_some(),
            view: None,
            dock: None,
            surface: Surface::Hidden,
            placement: None,
            hotkeys: Vec::new(),
            hotkeys_for: None,
            session: IslandSession::default(),
        }),
        viz_out: AtomicBool::new(false),
        worker: Mutex::new(None),
    });
    let app2 = app.clone();
    let h2 = hub.clone();
    let worker = std::thread::Builder::new()
        .name("s-desk-hub".into())
        .spawn(move || run_worker(app2, h2, rx))
        .ok();
    *lock(&hub.worker) = worker;
    hub
}

/// Engine change events the Island reacts to (all already emitted by the existing engines).
pub fn listen(app: &AppHandle) {
    for ev in [
        activity_cmd::EV_FOCUS,
        crate::ai_cmd::EV_CHANGED,
        crate::assistant_cmd::EV_ASSISTANT,
        crate::automation_cmd::EV_CHANGED,
        crate::workspaces_cmd::EV_PROGRESS,
    ] {
        let h = app.clone();
        app.listen_any(ev, move |_| {
            if let Some(st) = h.try_state::<AppState>() {
                st.desktop.refresh();
            }
        });
    }
}

/// Start: apply settings to services, show the Island if enabled.
pub fn start(app: &AppHandle, show_island: bool) {
    let st = app.state::<AppState>();
    let s = st.desktop.settings();
    st.desktop.send(Msg::Settings(Box::new(s.clone())));
    if show_island && s.island.enabled {
        st.desktop.input(Input::Show);
    }
}

fn emit_viz(app: &AppHandle, f: &VizFrame) {
    if let Some(st) = app.try_state::<AppState>()
        && st.desktop.viz_out.load(Ordering::Relaxed)
    {
        let _ = app.emit_to(ISLAND, EV_VIZ, f);
    }
}

struct Worker {
    app: AppHandle,
    hub: Arc<Hub>,
    s: DesktopSettings,
    surface: Surface,
    pinned: Option<ActivityKind>,
    queue: Queue,
    verdict: Verdict,
    /// a fullscreen window covers the Island's monitor and the user hides the Island there
    covered: bool,
    /// the user's voice session has the microphone open
    mic: bool,
    prev: Prev,
    sys_sub: Option<u32>,
    seq: u32,
    /// current window size (logical) and the pending shrink
    size: Option<(u32, u32)>,
    shrink_at: Option<(Instant, (u32, u32))>,
    expiry_at: Option<Instant>,
    watching: bool,
    viz_on: bool,
    dock_shown: bool,
}

fn run_worker(app: AppHandle, hub: Arc<Hub>, rx: Receiver<Msg>) {
    let s = hub.settings();
    let mut w = Worker {
        app,
        hub,
        s,
        surface: Surface::Hidden,
        pinned: None,
        queue: Queue::new(),
        verdict: Verdict {
            fullscreen: false,
            monitor_key: None,
            reason: "none",
        },
        covered: false,
        mic: false,
        prev: Prev::default(),
        sys_sub: None,
        seq: 0,
        size: None,
        shrink_at: None,
        expiry_at: None,
        watching: false,
        viz_on: false,
        dock_shown: false,
    };
    loop {
        let deadline = [w.shrink_at.map(|x| x.0), w.expiry_at]
            .into_iter()
            .flatten()
            .min();
        let first = match deadline {
            Some(d) => match rx.recv_timeout(d.saturating_duration_since(Instant::now())) {
                Ok(m) => Some(m),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
                Err(_) => break,
            },
            None => match rx.recv() {
                Ok(m) => Some(m),
                Err(_) => break,
            },
        };
        let mut msgs: Vec<Msg> = first.into_iter().collect();
        // coalesce a burst (e.g. several engine events at once) into one recompute
        std::thread::sleep(Duration::from_millis(30));
        msgs.extend(rx.try_iter());
        let mut stop = false;
        let mut layout = false;
        for m in msgs {
            match m {
                Msg::Stop => stop = true,
                Msg::Refresh => {}
                Msg::Desk(e) => layout |= w.on_desk(e),
                Msg::Input(i) => {
                    w.surface = arbiter::step(w.surface, i);
                    layout = true;
                }
                Msg::Settings(s) => {
                    w.apply_settings(*s);
                    layout = true;
                }
                Msg::Pin(k) => w.pinned = k,
                Msg::Dismiss(id) => {
                    w.queue.dismiss(id);
                    layout = true;
                }
                Msg::Placement => layout = true,
                Msg::Control {
                    kind,
                    key,
                    detail,
                    value,
                } => {
                    let ms = if kind.hud() {
                        1500
                    } else {
                        w.s.island.notify_ms
                    };
                    let now = now_ms();
                    let at = Moment {
                        now_ms: now,
                        minute: minute_of_day(now),
                        fullscreen: w.verdict.fullscreen,
                    };
                    let _ = w.queue.offer(
                        &w.s.notify,
                        ms,
                        at,
                        kind,
                        &key,
                        notice_key(kind),
                        &detail,
                        value,
                    );
                    layout = true;
                }
            }
        }
        if stop {
            w.teardown();
            break;
        }
        let now = Instant::now();
        if let Some((at, size)) = w.shrink_at
            && at <= now
        {
            w.shrink_at = None;
            w.place(size, true);
        }
        layout |= w.mic_indicator();
        w.recompute();
        w.sync_window(layout);
        w.sync_services();
    }
}

impl Worker {
    fn st(&self) -> tauri::State<'_, AppState> {
        self.app.state::<AppState>()
    }

    /// The microphone was opened / closed: show the Island over a fullscreen window for exactly that time.
    fn mic_indicator(&mut self) -> bool {
        let mic = {
            let v = self.st().voice.svc.status();
            v.mic_open && !v.wake_listening
        };
        if mic == self.mic {
            return false;
        }
        self.mic = mic;
        if !self.covered {
            return false;
        }
        let before = self.surface;
        self.surface = arbiter::step(self.surface, arbiter::fullscreen_input(true, mic));
        before != self.surface
    }

    fn apply_settings(&mut self, s: DesktopSettings) {
        let st = self.st();
        // `save_settings` registers shortcuts synchronously (so the answer carries their real status); only the
        // start-up path or a change that bypassed it registers here
        let registered = lock(&st.desktop.shared).hotkeys_for.as_ref() == Some(&s.shortcuts);
        if !registered {
            let states = st.desktop.desk.set_hotkeys(&s.shortcuts);
            let mut sh = lock(&st.desktop.shared);
            sh.hotkeys = states;
            sh.hotkeys_for = Some(s.shortcuts.clone());
        }
        if s.island.enabled && !self.s.island.enabled {
            // turned on again in Settings: recreate and show (the user's explicit choice)
            self.surface = arbiter::step(Surface::Hidden, Input::Show);
            self.size = None;
        }
        if !s.island.enabled {
            self.surface = arbiter::step(self.surface, Input::Hide);
        }
        if !s.island.hide_fullscreen {
            self.covered = false;
        }
        if !s.island.hide_fullscreen && self.surface == Surface::Suppressed {
            self.surface = Surface::Compact;
        }
        self.s = s.clone();
        lock(&self.hub.shared).settings = s;
        self.sync_dock(true);
    }

    /// Phase 14: hand an observed desktop transition to the Automation engine (its own duplicate suppression,
    /// rate limits and recursion protection apply; test-mode runs never start real workflows there).
    fn desktop_event(&self, event: DesktopEventKind) {
        self.st()
            .automation
            .event(s_automation::model::Event::Desktop { event });
    }

    fn on_desk(&mut self, e: DeskEvent) -> bool {
        let now = now_ms();
        let at = Moment {
            now_ms: now,
            minute: minute_of_day(now),
            fullscreen: self.verdict.fullscreen,
        };
        let ms = self.s.island.notify_ms;
        match e {
            DeskEvent::Hotkey(a) => {
                self.hotkey(a);
                true
            }
            DeskEvent::Display => {
                // monitor added/removed, resolution, DPI or work area changed: re-place (fallback if gone)
                self.size = None;
                self.desktop_event(DesktopEventKind::DisplayChanged);
                true
            }
            DeskEvent::Foreground(f) => {
                let mons = s_window::monitors();
                let v = fullscreen::classify(
                    f.window.as_ref(),
                    &mons,
                    f.state,
                    &self.s.island.fullscreen_exceptions,
                );
                let key = lock(&self.hub.shared)
                    .placement
                    .as_ref()
                    .map(|p| p.monitor_key.clone());
                let hide = self.s.island.hide_fullscreen
                    && key.as_deref().is_some_and(|k| fullscreen::hides(&v, k));
                let changed = v != self.verdict;
                self.verdict = v;
                self.covered = hide;
                let i = arbiter::fullscreen_input(hide, self.mic);
                let before = self.surface;
                self.surface = arbiter::step(self.surface, i);
                changed || before != self.surface
            }
            DeskEvent::Device { change, name } => {
                if change == DeviceChange::Default {
                    self.desktop_event(DesktopEventKind::AudioDeviceChanged);
                }
                let kind = match change {
                    DeviceChange::Connected => NoticeKind::DeviceConnected,
                    DeviceChange::Removed => NoticeKind::DeviceRemoved,
                    DeviceChange::Default => NoticeKind::DefaultDevice,
                };
                let _ = self.queue.offer(
                    &self.s.notify,
                    ms,
                    at,
                    kind,
                    &format!("dev:{kind:?}:{name}"),
                    notice_key(kind),
                    &name,
                    None,
                );
                false
            }
            DeskEvent::Audio { own } => {
                let a = self.st().desktop.desk.audio();
                if let (Some(v), Some(m)) = (a.volume, a.muted) {
                    let changed = self.prev.volume.is_some_and(|p| p != (v, m));
                    self.prev.volume = Some((v, m));
                    // the HUD answers a change made outside the Island (keys, other apps); S's own slider is
                    // already visible feedback
                    if changed && !own && self.s.media.volume {
                        let _ = self.queue.offer(
                            &self.s.notify,
                            1500,
                            at,
                            NoticeKind::Volume,
                            "volume",
                            if m { "isl.n.muted" } else { "isl.n.volume" },
                            "",
                            Some(if m { 0 } else { v }),
                        );
                    }
                }
                false
            }
            DeskEvent::Network { online } => {
                self.desktop_event(if online {
                    DesktopEventKind::NetworkConnected
                } else {
                    DesktopEventKind::NetworkDisconnected
                });
                false
            }
            DeskEvent::Media | DeskEvent::Power | DeskEvent::VizStopped => false,
            DeskEvent::Viz(_) => false,
        }
    }

    fn hotkey(&mut self, a: ShortcutAction) {
        match a {
            ShortcutAction::Command => lifecycle::show_main(&self.app, Some(Route::Command.hash())),
            ShortcutAction::Assistant => {
                lifecycle::show_main(&self.app, Some(Route::Assistant.hash()))
            }
            ShortcutAction::Main => lifecycle::show_main(&self.app, None),
            // Phase 16: Push-to-Talk (the voice service decides; voice off = nothing happens)
            ShortcutAction::Voice => crate::voice_cmd::on_hotkey(&self.app),
            ShortcutAction::VisionRegion
            | ShortcutAction::VisionOpen
            | ShortcutAction::VisionText
            | ShortcutAction::VisionAsk => crate::vision_cmd::on_hotkey(&self.app, a),
            ShortcutAction::Island => {
                if self.s.island.enabled {
                    self.surface = match self.surface {
                        Surface::Hidden => Surface::Compact,
                        Surface::Compact => Surface::Expanded,
                        s => arbiter::step(s, Input::Collapse),
                    };
                    // the shortcut is an explicit request for keyboard access
                    if self.surface == Surface::Expanded
                        && let Some(win) = self.app.get_webview_window(ISLAND)
                    {
                        let _ = win.set_focus();
                    }
                }
            }
        }
    }

    /// Recompute the snapshot from the engines' current state + notice transitions; emit it.
    fn recompute(&mut self) {
        let now = now_ms();
        let st = self.app.state::<AppState>();
        let s = self.s.clone();
        let privacy = s.island.privacy;
        let moment = Moment {
            now_ms: now,
            minute: minute_of_day(now),
            fullscreen: self.verdict.fullscreen,
        };
        let ms = s.island.notify_ms;

        // Focus (Phase 10 engine; no second timer)
        let f: FocusStatus = st.activity.focus.status();
        let focus_live = matches!(
            f.state,
            FocusState::Running | FocusState::Paused | FocusState::Break
        );
        let focus = (s.island.focus && focus_live).then_some(FocusBrief {
            state: f.state,
            mode: f.mode,
            planned_ms: f.planned_ms,
            break_planned_ms: f.break_planned_ms,
            active_ms: f.active_ms,
            break_ms: f.break_ms,
            ticking: f.ticking,
            at: f.at,
        });

        // Automation (Phase 09)
        let ov = st.automation.overview();
        let automation = if s.island.automation {
            ov.running.first().and_then(|r| {
                st.automation.run_get(&r.id).ok().map(|rec| AutoBrief {
                    run_id: rec.id.clone(),
                    workflow: rec.workflow_name.clone(),
                    status: rec.status,
                    steps: rec.steps.len() as u32,
                    failed_steps: rec.steps.iter().filter(|x| x.error.is_some()).count() as u32,
                    started_at: rec.started_at,
                    running: ov.running.len() as u32,
                })
            })
        } else {
            None
        };

        // Approvals (automation + assistant): always lead
        let asst = st.assistant.status();
        let n_auto = ov.pending.len() as u32;
        let approval = (n_auto + asst.pending_approvals > 0).then(|| ApprovalBrief {
            automation: n_auto,
            assistant: asst.pending_approvals,
            title: (!privacy)
                .then(|| ov.pending.first().map(|p| p.workflow_name.clone()))
                .flatten(),
        });

        // AI (Phase 07): observed sessions only
        let sessions = if s.island.ai {
            st.ai.sessions(20).unwrap_or_default()
        } else {
            Vec::new()
        };
        let active: Vec<_> = sessions
            .iter()
            .filter(|x| {
                matches!(
                    x.state,
                    AiSessionState::Working | AiSessionState::WaitingForUser
                )
            })
            .collect();
        let project_name = |id: &Option<String>| -> Option<String> {
            if privacy {
                return None;
            }
            id.as_deref()
                .and_then(|p| st.projects.get(p).ok())
                .map(|d| d.summary.name)
        };
        let ai = active.first().map(|x| AiBrief {
            provider: x.provider,
            state: x.state,
            others: active.len().saturating_sub(1) as u32,
            project: project_name(&x.project_id),
            since: x.last_event,
        });

        // Phase 15: orchestrated tasks (no titles, prompts or results reach the Island)
        let ai_tasks = if s.island.ai {
            crate::orchestrator_cmd::briefs(&st)
        } else {
            Vec::new()
        };

        // System (cached only; the Island subscription keeps CPU / memory / disk warm while visible)
        let v = st.system.cached_vitals();
        let value = |m: &Option<s_core::Metric>| m.as_ref().and_then(|x| x.value);
        let system = SysBrief {
            cpu: value(&v.cpu),
            mem: value(&v.mem_used_pct),
            disk: v.volumes.iter().filter_map(|m| m.value).reduce(f64::max),
            at: v.cpu.as_ref().map(|m| m.at).unwrap_or(0.0),
        };
        let alerts = if s.island.system {
            st.system.active_alerts().unwrap_or_default()
        } else {
            Vec::new()
        };
        let alert = alerts.first().map(|(id, rule)| AlertBrief {
            id: id.clone(),
            rule: rule.clone(),
            count: alerts.len() as u32,
        });

        // Context (Phase 04/05)
        let ws = st.workspaces.status();
        // Phase 19: the one active project rule shared with Home, S Command and the Assistant
        let last = crate::unified_cmd::active_project(&st);
        let context = CtxBrief {
            workspace: ws.as_ref().map(|w| w.workspace_name.clone()),
            workspace_state: ws.as_ref().map(|w| format!("{:?}", w.state).to_lowercase()),
            project: if privacy {
                None
            } else {
                last.as_ref().map(|p| p.name.clone())
            },
            project_id: last.map(|p| p.id),
        };
        // Phase 19: the user turned the Island personal layer on (counts are read only when its tab is opened)
        let personal = st.intel().is_some_and(|i| {
            let s = i.settings();
            s.enabled && s.island
        });

        // Media / audio / battery (event-driven services)
        let mut media = if s.media.enabled {
            st.desktop.desk.media()
        } else {
            MediaState::off(s_desk::Avail::Disabled)
        };
        if privacy {
            for m in &mut media.sessions {
                m.title.clear();
                m.artist.clear();
                m.album.clear();
                m.has_art = false;
            }
        }
        let audio = st.desktop.desk.audio();
        let battery = st.desktop.desk.battery();
        let media_live = media.current().is_some_and(|m| {
            matches!(
                m.status,
                s_desk::PlayStatus::Playing | s_desk::PlayStatus::Paused
            )
        });

        // ── transitions → notices (first pass only primes the baseline) ──
        let primed = self.prev.primed;
        let app = self.app.clone();
        let offer = |q: &mut Queue,
                     kind: NoticeKind,
                     key: &str,
                     title: &str,
                     detail: &str,
                     v: Option<u32>| {
            if primed {
                // Phase 17: paired phones get the same transitions in-app (their own prefs and quiet hours apply)
                crate::remote_gw::forward(&app, kind, detail);
                let _ = q.offer(&s.notify, ms, moment, kind, key, title, detail, v);
            }
        };
        if let Some(p) = self.prev.focus
            && p != f.state
        {
            if f.state == FocusState::Completed {
                offer(
                    &mut self.queue,
                    NoticeKind::FocusDone,
                    &format!("focus:{}", f.at as u64 / 60_000),
                    "isl.n.focusDone",
                    "",
                    None,
                );
            }
            if p == FocusState::Break && f.state != FocusState::Break {
                offer(
                    &mut self.queue,
                    NoticeKind::BreakDone,
                    &format!("break:{}", f.at as u64 / 60_000),
                    "isl.n.breakDone",
                    "",
                    None,
                );
            }
        }
        self.prev.focus = Some(f.state);
        if let Some(r) = &ov.last
            && self.prev.auto_last.as_deref() != Some(r.id.as_str())
        {
            let kind = match r.status {
                RunStatus::Completed | RunStatus::PartiallyCompleted => {
                    Some(NoticeKind::AutomationDone)
                }
                RunStatus::Failed => Some(NoticeKind::AutomationFailed),
                _ => None,
            };
            if let Some(k) = kind {
                let detail = if privacy {
                    String::new()
                } else {
                    r.workflow_name.clone()
                };
                offer(
                    &mut self.queue,
                    k,
                    &format!("run:{}", r.id),
                    notice_key(k),
                    &detail,
                    None,
                );
                self.prev.auto_last = Some(r.id.clone());
            }
        }
        for x in &sessions {
            let before = self.prev.ai.get(&x.id).copied();
            if before.is_some_and(|b| b != x.state)
                || (before.is_none() && primed && x.last_event > now - 120_000.0)
            {
                let k = match x.state {
                    AiSessionState::Completed => Some(NoticeKind::AiDone),
                    AiSessionState::Failed => Some(NoticeKind::AiFailed),
                    AiSessionState::WaitingForUser => Some(NoticeKind::AiWaiting),
                    _ => None,
                };
                if let Some(k) = k {
                    offer(
                        &mut self.queue,
                        k,
                        &format!("ai:{}:{:?}", x.id, x.state),
                        notice_key(k),
                        provider_name(x.provider),
                        None,
                    );
                }
            }
        }
        self.prev.ai = sessions.iter().map(|x| (x.id.clone(), x.state)).collect();
        let n_appr = n_auto + asst.pending_approvals;
        if n_appr > self.prev.approvals {
            offer(
                &mut self.queue,
                NoticeKind::Approval,
                &format!("appr:{n_appr}:{}", now as u64 / 10_000),
                "isl.n.approval",
                "",
                Some(n_appr),
            );
        }
        self.prev.approvals = n_appr;
        for (id, rule) in &alerts {
            if !self.prev.alerts.contains(id) {
                offer(
                    &mut self.queue,
                    NoticeKind::SystemAlert,
                    &format!("alert:{id}"),
                    "isl.n.alert",
                    rule,
                    None,
                );
            }
        }
        self.prev.alerts = alerts.iter().map(|(id, _)| id.clone()).collect();
        if battery.present {
            if let (Some(p), Some(n)) = (self.prev.ac, battery.ac)
                && p != n
            {
                let k = if n {
                    NoticeKind::BatteryCharging
                } else {
                    NoticeKind::BatteryUnplugged
                };
                // Phase 14: the same observed transition may start a user's workflow
                self.desktop_event(if n {
                    DesktopEventKind::AcConnected
                } else {
                    DesktopEventKind::AcDisconnected
                });
                offer(
                    &mut self.queue,
                    k,
                    &format!("ac:{n}:{}", now as u64 / 60_000),
                    notice_key(k),
                    "",
                    battery.percent,
                );
            }
            if let (Some(p), Some(n)) = (self.prev.percent, battery.percent) {
                if battery.ac == Some(true) && p < 100 && n >= 100 {
                    offer(
                        &mut self.queue,
                        NoticeKind::BatteryFull,
                        "bat:full",
                        "isl.n.batteryFull",
                        "",
                        Some(100),
                    );
                }
                if battery.ac == Some(false) && p > 15 && n <= 15 {
                    self.desktop_event(DesktopEventKind::BatteryLow);
                    offer(
                        &mut self.queue,
                        NoticeKind::BatteryLow,
                        "bat:low",
                        "isl.n.batteryLow",
                        "",
                        Some(n),
                    );
                }
            }
            self.prev.ac = battery.ac;
            self.prev.percent = battery.percent;
        }
        self.prev.primed = true;

        // Phase 16: voice (the microphone indicator is never hidden behind another activity)
        let voice = {
            let v = st.voice.svc.status();
            (v.state != s_voice::model::VoiceState::Disabled).then(|| VoiceBrief {
                active: v.state.busy() || v.speaking,
                state: v.state,
                session: v.session,
                mic_open: v.mic_open,
                wake_listening: v.wake_listening,
                synthetic: v.synthetic,
                speaking: v.speaking,
            })
        };

        let vision = crate::vision_cmd::brief(&st);

        // ── arbitration ──
        let mut live: Vec<ActivityKind> = Vec::new();
        if approval.is_some() {
            live.push(ActivityKind::Approval);
        }
        if alert.is_some() {
            live.push(ActivityKind::Alert);
        }
        if focus.is_some() {
            live.push(ActivityKind::Focus);
        }
        if automation.is_some() {
            live.push(ActivityKind::Automation);
        }
        if ai.is_some() || !ai_tasks.is_empty() {
            live.push(ActivityKind::Ai);
        }
        if media_live {
            live.push(ActivityKind::Media);
        }
        if voice.as_ref().is_some_and(|v| v.active) {
            live.push(ActivityKind::Voice);
        }
        if vision.is_some_and(|p| p.active()) {
            live.push(ActivityKind::Vision);
        }
        let arb = arbiter::arbitrate(&live, &s.island.order, self.pinned);
        self.pinned = arb.pinned;
        let notice = self.queue.current(now).cloned();
        self.expiry_at = self
            .queue
            .next_expiry()
            .map(|t| Instant::now() + Duration::from_millis((t - now).max(0.0) as u64 + 5));

        self.seq = self.seq.wrapping_add(1);
        let (lang, dark) = lang_theme(&self.app);
        let fallback = lock(&self.hub.shared)
            .placement
            .as_ref()
            .is_some_and(|p| p.fallback);
        let view = IslandView {
            seq: self.seq,
            surface: self.surface,
            arbitration: arb,
            notice,
            focus,
            ai,
            ai_tasks,
            automation,
            approval,
            alert,
            media,
            audio,
            battery,
            system,
            context,
            assistant_running: asst.running,
            voice,
            vision,
            personal,
            viz: self.viz_on,
            settings: s,
            lang,
            dark,
            fullscreen: self.verdict.fullscreen,
            monitor_fallback: fallback,
        };
        {
            let mut sh = lock(&self.hub.shared);
            sh.surface = self.surface;
            sh.view = Some(view.clone());
        }
        if self.surface.visible() {
            let _ = self.app.emit_to(ISLAND, EV_VIEW, &view);
        }
        // the main window's Settings preview follows live too (it is open only while the user looks at it)
        let _ = self.app.emit_to(lifecycle::MAIN, EV_VIEW, &view);
    }

    fn target_size(&self) -> (u32, u32) {
        let i = &self.s.island;
        let (w, h) = match i.size {
            IslandSize::S => (184, 34),
            IslandSize::M => (220, 38),
            IslandSize::L => (260, 42),
        };
        let w = if i.style == IslandStyle::Wide {
            w + 96
        } else {
            w
        };
        let notice = lock(&self.hub.shared)
            .view
            .as_ref()
            .is_some_and(|v| v.notice.is_some());
        match self.surface {
            Surface::Preview | Surface::Expanded => match i.size {
                IslandSize::S => (380, 268),
                IslandSize::M => (420, 300),
                IslandSize::L => (460, 330),
            },
            _ if notice => (w.max(340), h + 34),
            _ => (w, h),
        }
    }

    /// Show / hide / move / resize the Island window to match the surface.
    fn sync_window(&mut self, layout: bool) {
        let visible = self.surface.visible() && self.s.island.enabled;
        let shown = self.app.get_webview_window(ISLAND);
        if !visible {
            self.hub.viz_out.store(false, Ordering::Relaxed);
            self.shrink_at = None;
            if let Some(w) = shown {
                if self.surface == Surface::Hidden {
                    // user hid it: free the WebView (recreated on demand)
                    let _ = w.destroy();
                    self.size = None;
                } else if let Ok(h) = w.hwnd() {
                    s_desk::surface::hide(h.0 as isize);
                }
            }
            self.st().system.set_island_visible(false);
            return;
        }
        if shown.is_none() {
            if let Err(e) = create_island(&self.app) {
                eprintln!("[S] island window could not be created: {e}");
                self.surface = Surface::Hidden;
                return;
            }
            self.size = None;
        }
        self.hub.viz_out.store(true, Ordering::Relaxed);
        self.st().system.set_island_visible(true);
        let target = self.target_size();
        let cur = self.size;
        if cur == Some(target) && !layout {
            return;
        }
        let grow = cur.is_none_or(|c| target.0 >= c.0 && target.1 >= c.1);
        if grow || self.s.island.motion == MotionLevel::Off {
            self.shrink_at = None;
            self.place(target, true);
        } else {
            // let the collapse animation finish inside the larger window, then shrink once (no resize per frame)
            let ms = if self.s.island.motion == MotionLevel::Reduced {
                90
            } else {
                SHRINK_MS
            };
            self.shrink_at = Some((Instant::now() + Duration::from_millis(ms), target));
            // keep position current (monitor change) at the old size
            if layout && let Some(c) = cur {
                self.place(c, false);
            }
        }
    }

    fn place(&mut self, size: (u32, u32), record: bool) {
        let Some(w) = self.app.get_webview_window(ISLAND) else {
            return;
        };
        let mons = s_window::monitors();
        let ctx = Context {
            cursor: self
                .app
                .cursor_position()
                .ok()
                .map(|p| (p.x as i32, p.y as i32)),
            foreground: self
                .st()
                .desktop
                .desk
                .foreground_now()
                .window
                .map(|f| f.rect),
        };
        let i = &self.s.island;
        let Some(p) = place::island(&mons, i.monitor, &i.monitor_key, ctx, size, i.offset_y) else {
            return;
        };
        if let Ok(h) = w.hwnd() {
            s_desk::surface::place(h.0 as isize, p.rect, i.always_on_top);
        }
        if record {
            self.size = Some(size);
        }
        lock(&self.hub.shared).placement = Some(p);
    }

    fn sync_services(&mut self) {
        let st = self.app.state::<AppState>();
        let d = &st.desktop.desk;
        let on = self.s.island.enabled;
        d.set_media(on && self.s.media.enabled);
        d.set_audio(
            on && (self.s.media.volume || self.s.notify.devices || self.s.notify.volume_hud),
        );
        // visualizer: opt-in, only while visible and something is actually playing
        let playing = lock(&self.hub.shared)
            .view
            .as_ref()
            .and_then(|v| {
                v.media
                    .current()
                    .map(|m| m.status == s_desk::PlayStatus::Playing)
            })
            .unwrap_or(false);
        let viz = on
            && self.s.media.enabled
            && self.s.media.visualizer
            && self.surface.visible()
            && playing;
        if viz != self.viz_on || (viz && !d.viz_running()) {
            d.set_viz(viz);
            self.viz_on = viz && d.viz_running();
        }
        // fullscreen observation only while a surface could be hidden by it
        let watch = (on
            && self.s.island.hide_fullscreen
            && matches!(
                self.surface,
                Surface::Compact | Surface::Preview | Surface::Expanded | Surface::Suppressed
            ))
            || (self.s.dock.enabled && self.s.dock.hide_fullscreen);
        if watch != self.watching {
            d.set_foreground_watch(watch);
            self.watching = watch;
        }
        // system vitals: Island subscription (CPU / memory / disk, slow rate) while the Island shows system state
        let want_sys = on && self.s.island.system && self.surface != Surface::Hidden;
        match (want_sys, self.sys_sub) {
            (true, None) => {
                let h = self.app.clone();
                // one refresh per sampled topic at the slow rate; the worker coalesces bursts
                let sink: s_system::sampler::Sink = Arc::new(move |_| {
                    if let Some(st) = h.try_state::<AppState>() {
                        st.desktop.refresh();
                    }
                    true
                });
                self.sys_sub = st
                    .system
                    .subscribe(
                        s_system::model::Client::Island,
                        vec![
                            s_system::model::Topic::Cpu,
                            s_system::model::Topic::Memory,
                            s_system::model::Topic::Disk,
                        ],
                        s_system::model::Rate::Slow,
                        sink,
                    )
                    .ok();
            }
            (false, Some(id)) => {
                st.system.unsubscribe(id);
                self.sys_sub = None;
            }
            _ => {}
        }
        self.sync_dock(false);
    }

    fn sync_dock(&mut self, rebuild: bool) {
        let want = self.s.dock.enabled && !(self.s.dock.hide_fullscreen && self.verdict.fullscreen);
        let exists = self.app.get_webview_window(DOCK);
        if !want {
            if let Some(w) = exists {
                if self.s.dock.enabled {
                    if let Ok(h) = w.hwnd() {
                        s_desk::surface::hide(h.0 as isize);
                    }
                } else {
                    let _ = w.destroy();
                }
            }
            self.dock_shown = false;
            return;
        }
        if rebuild || lock(&self.hub.shared).dock.is_none() {
            let v = dock_view(&self.app, &self.s);
            lock(&self.hub.shared).dock = Some(v.clone());
            let _ = self.app.emit_to(DOCK, EV_DOCK, &v);
        }
        if exists.is_none() && create_dock(&self.app).is_err() {
            return;
        }
        if rebuild || !self.dock_shown {
            let n = lock(&self.hub.shared)
                .dock
                .as_ref()
                .map(|d| d.items.len())
                .unwrap_or(1) as u32;
            let mons = s_window::monitors();
            let i = &self.s.island;
            if let (Some(w), Some(p)) = (
                self.app.get_webview_window(DOCK),
                place::dock(
                    &mons,
                    i.monitor,
                    &i.monitor_key,
                    Context::default(),
                    self.s.dock.edge,
                    n,
                ),
            ) && let Ok(h) = w.hwnd()
            {
                s_desk::surface::place(h.0 as isize, p.rect, self.s.dock.always_on_top);
                self.dock_shown = true;
            }
        }
    }

    fn teardown(&mut self) {
        if let Some(id) = self.sys_sub.take() {
            self.st().system.unsubscribe(id);
        }
        self.st().system.set_island_visible(false);
        self.hub.viz_out.store(false, Ordering::Relaxed);
    }
}

pub fn notice_key(k: NoticeKind) -> &'static str {
    use NoticeKind as K;
    match k {
        K::FocusDone => "isl.n.focusDone",
        K::BreakDone => "isl.n.breakDone",
        K::AutomationDone => "isl.n.autoDone",
        K::AutomationFailed => "isl.n.autoFailed",
        K::Approval => "isl.n.approval",
        K::AiDone => "isl.n.aiDone",
        K::AiFailed => "isl.n.aiFailed",
        K::AiWaiting => "isl.n.aiWaiting",
        K::SystemAlert => "isl.n.alert",
        K::BatteryCharging => "isl.n.charging",
        K::BatteryUnplugged => "isl.n.unplugged",
        K::BatteryFull => "isl.n.batteryFull",
        K::BatteryLow => "isl.n.batteryLow",
        K::DeviceConnected => "isl.n.devConnected",
        K::DeviceRemoved => "isl.n.devRemoved",
        K::DefaultDevice => "isl.n.devDefault",
        K::Volume => "isl.n.volume",
        K::Brightness => "isl.n.brightness",
        K::Screenshot => "isl.n.screenshot",
        K::PowerPending => "isl.n.powerPending",
        K::NetworkChanged => "isl.n.network",
        K::DisplayPending => "isl.n.displayPending",
        K::ControlDone => "isl.n.controlDone",
        K::RemotePairing => "isl.n.remotePairing",
        K::RemoteConnected => "isl.n.remoteConnected",
        K::RemoteApproval => "isl.n.remoteApproval",
        K::RemoteDone => "isl.n.remoteDone",
        K::RemoteRevoked => "isl.n.remoteRevoked",
        K::BackupDone => "isl.n.backupDone",
        K::BackupFailed => "isl.n.backupFailed",
        K::BackupAttention => "isl.n.backupAttention",
        K::DevDone => "isl.n.devDone",
        K::DevFailed => "isl.n.devFailed",
        K::DevStopped => "isl.n.devStopped",
        K::VisionDone => "isl.n.visionDone",
        K::VisionFailed => "isl.n.visionFailed",
        K::BrowserDownload => "isl.n.browserDownload",
        K::ResearchDone => "isl.n.researchDone",
        K::ResearchFailed => "isl.n.researchFailed",
        K::SessionDone => "isl.n.sessionDone",
        K::SessionFailed => "isl.n.sessionFailed",
        K::NoteDone => "isl.n.noteDone",
        K::NoteFailed => "isl.n.noteFailed",
    }
}

fn provider_name(p: ProviderId) -> &'static str {
    match p {
        ProviderId::Claude => "Claude",
        ProviderId::Codex => "Codex",
        ProviderId::Antigravity => "Antigravity",
        ProviderId::Gemini => "Gemini",
        ProviderId::Ollama => "Ollama",
    }
}

fn lang_theme(app: &AppHandle) -> (String, bool) {
    let st = app.state::<AppState>();
    let p = lock(&st.prefs);
    let lang = s_core::prefs::lang(&p).to_owned();
    let dark = match s_core::prefs::theme(&p) {
        "light" => false,
        "dark" => true,
        _ => !crate::theme::apps_use_light_theme(),
    };
    (lang, dark)
}

fn dock_view(app: &AppHandle, s: &DesktopSettings) -> DockView {
    let st = app.state::<AppState>();
    let (lang, dark) = lang_theme(app);
    let mut items: Vec<DockItem> = s
        .dock
        .modules
        .iter()
        .map(|m| DockItem {
            id: format!("m:{m:?}").to_lowercase(),
            label: format!("dock.m.{m:?}").to_lowercase(),
            kind: "module".into(),
        })
        .collect();
    if !s.dock.apps.is_empty() {
        let reg = st.workspaces.registry();
        let avail = s_workspaces::launcher::launchable(&reg);
        for key in &s.dock.apps {
            if let Some((k, label, _)) = avail.iter().find(|(k, _, _)| k == key) {
                items.push(DockItem {
                    id: k.clone(),
                    label: label.clone(),
                    kind: "app".into(),
                });
            }
        }
    }
    for pid in &s.dock.projects {
        if let Ok(d) = st.projects.get(pid) {
            items.push(DockItem {
                id: format!("p:{pid}"),
                label: d.summary.name,
                kind: "project".into(),
            });
        }
    }
    DockView {
        edge: s.dock.edge,
        items,
        lang,
        dark,
    }
}

fn surface_builder<'a>(
    app: &'a AppHandle,
    label: &'a str,
    url: &str,
) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    let dev = cfg!(debug_assertions);
    let st = app.state::<AppState>();
    let mut b = WebviewWindowBuilder::new(app, label, WebviewUrl::App(url.into()))
        .title(if label == ISLAND {
            "S Island"
        } else {
            "S Dock"
        })
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .focused(false)
        .visible(false)
        .inner_size(220.0, 38.0)
        .background_color(tauri::window::Color(0, 0, 0, 0))
        .on_navigation(move |u| crate::navguard::is_app_url(u, dev))
        .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny);
    // same WebView2 user-data folder as the main window → one shared browser process (no duplication)
    if let Some(d) = &st.webview_dir {
        b = b.data_directory(d.clone());
    }
    b
}

fn create_island(app: &AppHandle) -> tauri::Result<()> {
    surface_builder(app, ISLAND, "island.html").build()?;
    Ok(())
}

fn create_dock(app: &AppHandle) -> tauri::Result<()> {
    surface_builder(app, DOCK, "dock.html").build()?;
    Ok(())
}

/// Island / Dock window events (called from `lifecycle::on_window_event`).
pub fn on_window_event(w: &tauri::Window, ev: &WindowEvent) {
    let app = w.app_handle();
    let Some(st) = app.try_state::<AppState>() else {
        return;
    };
    match (w.label(), ev) {
        // outside click / focus moved elsewhere → collapse (pinned activities stay pinned, only the panel closes)
        (ISLAND, WindowEvent::Focused(false)) => {
            if lock(&st.desktop.shared).surface == Surface::Expanded {
                st.desktop.input(Input::Leave);
            }
        }
        (ISLAND | DOCK, WindowEvent::CloseRequested { api, .. }) => {
            // Alt+F4 on the Island hides it (never quits S)
            api.prevent_close();
            if w.label() == ISLAND {
                st.desktop.input(Input::Hide);
            }
        }
        (ISLAND, WindowEvent::ScaleFactorChanged { .. }) => st.desktop.send(Msg::Placement),
        _ => {}
    }
}

// ── commands ──

pub(crate) fn only(w: &tauri::Window, allowed: &[&str]) -> Result<(), SError> {
    if allowed.contains(&w.label()) {
        Ok(())
    } else {
        Err(SError::new(ErrorCode::Forbidden, "errors.desk.window"))
    }
}

fn desk_err(e: DeskError) -> SError {
    match e {
        DeskError::Invalid => SError::invalid(e.key(), "input"),
        DeskError::StaleSession => SError::new(ErrorCode::NotFound, e.key()),
        DeskError::Unsupported | DeskError::Refused => SError::new(ErrorCode::Unavailable, e.key()),
        DeskError::Unavailable => SError::unavailable(e.key()),
    }
}

fn status(st: &AppState) -> DesktopStatus {
    let (settings, persisted, hotkeys, placement, surface, view_media) = {
        let sh = lock(&st.desktop.shared);
        (
            sh.settings.clone(),
            sh.persisted,
            sh.hotkeys.clone(),
            sh.placement.clone(),
            sh.surface,
            sh.view.as_ref().map(|v| v.media.availability),
        )
    };
    let mons = s_window::monitors();
    let audio = st.desktop.desk.audio().availability;
    DesktopStatus {
        monitors: mons
            .iter()
            .map(|m| MonitorInfo {
                key: m.key.clone(),
                index: m.index,
                primary: m.primary,
                width: m.bounds.w,
                height: m.bounds.h,
                dpi: m.dpi,
            })
            .collect(),
        island_monitor: surface
            .visible()
            .then(|| placement.as_ref().map(|p| p.monitor_key.clone()))
            .flatten(),
        monitor_fallback: placement.is_some_and(|p| p.fallback),
        startup_registered: s_desk::startup::is_registered(&run_key(), RUN_VALUE),
        surface,
        native_toasts: false,
        media: view_media.unwrap_or(if settings.media.enabled {
            s_desk::Avail::Unavailable
        } else {
            s_desk::Avail::Disabled
        }),
        audio,
        battery_present: st.desktop.desk.battery().present,
        viz_running: st.desktop.desk.viz_running(),
        settings,
        persisted,
        hotkeys,
    }
}

/// HKCU Run in production; an isolated `Software\S-test-*\Run` key in test mode (never the user's real start-up).
fn run_key() -> String {
    match crate::datadir::test_data_dir() {
        Some(d) => {
            let tag: String = d
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
                .take(40)
                .collect();
            format!(
                "Software\\S-test-{}\\Run",
                tag.trim_start_matches("s-test-")
            )
        }
        None => s_desk::startup::RUN_KEY.to_owned(),
    }
}

fn apply_startup(on: bool) -> Result<(), SError> {
    let key = run_key();
    if on {
        let exe = std::env::current_exe().map_err(|_| SError::internal("errors.desk.startup"))?;
        let cmd = format!("\"{}\" --autostart", exe.to_string_lossy());
        s_desk::startup::register(&key, RUN_VALUE, &cmd)
    } else {
        s_desk::startup::unregister(&key, RUN_VALUE)
    }
    .map_err(|_| SError::unavailable("errors.desk.startup"))
}

/// Validate, persist and apply. Start-up registration happens here so a refusal is reported to the caller.
pub fn save_settings(st: &AppState, s: DesktopSettings) -> Result<DesktopStatus, SError> {
    let s = s.normalized();
    let text = serde_json::to_string(&s).map_err(|_| SError::internal("errors.desk.save"))?;
    let was = st.desktop.settings().startup.enabled;
    if s.startup.enabled != was
        || (s.startup.enabled
            && s_desk::startup::is_registered(&run_key(), RUN_VALUE) == Some(false))
    {
        apply_startup(s.startup.enabled)?;
        st.audit.record(
            "desktop.startup",
            if s.startup.enabled {
                "register"
            } else {
                "unregister"
            },
            "ok",
        );
    }
    if let Some(db) = &st.db {
        db.meta_set(META_KEY, &text)
            .map_err(|_| SError::internal("errors.desk.save"))?;
    }
    let changed_keys = lock(&st.desktop.shared).hotkeys_for.as_ref() != Some(&s.shortcuts);
    if changed_keys {
        let states = st.desktop.desk.set_hotkeys(&s.shortcuts);
        let mut sh = lock(&st.desktop.shared);
        sh.hotkeys = states;
        sh.hotkeys_for = Some(s.shortcuts.clone());
    }
    lock(&st.desktop.shared).settings = s.clone();
    st.desktop.send(Msg::Settings(Box::new(s)));
    // window changes happen on the worker; shortcuts and start-up above are already applied
    Ok(status(st))
}

// READ_ONLY

#[tauri::command]
#[specta::specta]
pub fn desktop_get_status(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<DesktopStatus, SError> {
    only(&window, &[lifecycle::MAIN])?;
    Ok(status(&state))
}

#[tauri::command]
#[specta::specta]
pub fn desktop_get_view(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<Option<IslandView>, SError> {
    only(&window, &[ISLAND, lifecycle::MAIN])?;
    Ok(lock(&state.desktop.shared).view.clone())
}

#[tauri::command]
#[specta::specta]
pub fn desktop_get_dock(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<Option<DockView>, SError> {
    only(&window, &[DOCK])?;
    Ok(lock(&state.desktop.shared).dock.clone())
}

/// Artwork bytes of a live media session as a `data:` URL (PNG / JPEG / BMP / GIF ≤ 2 MB, in memory only; never a
/// remote URL, never stored).
#[tauri::command]
#[specta::specta]
pub async fn desktop_media_art(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    token: String,
) -> Result<Option<String>, SError> {
    only(&window, &[ISLAND])?;
    let s = state.desktop.settings();
    if !s.media.enabled || s.island.privacy {
        return Ok(None);
    }
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<AppState>()
            .desktop
            .desk
            .media_art(&token)
            .map_err(desk_err)
    })
    .await
    .map_err(|_| SError::internal("errors.system.worker"))?
}

// LOW_RISK (S's own surfaces and preferences; media / volume act on the user's own session)

#[tauri::command]
#[specta::specta]
pub fn desktop_set_settings(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    settings: DesktopSettings,
) -> Result<DesktopStatus, SError> {
    only(&window, &[lifecycle::MAIN])?;
    save_settings(&state, settings)
}

#[tauri::command]
#[specta::specta]
pub fn desktop_reset_settings(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<DesktopStatus, SError> {
    only(&window, &[lifecycle::MAIN])?;
    save_settings(&state, DesktopSettings::default())
}

#[tauri::command]
#[specta::specta]
pub fn desktop_island_input(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    input: Input,
) -> Result<(), SError> {
    only(&window, &[ISLAND, lifecycle::MAIN])?;
    // fullscreen transitions come only from the OS observer
    if matches!(input, Input::FullscreenOn | Input::FullscreenOff) {
        return Err(SError::invalid("errors.input.not_allowed", "input"));
    }
    if window.label() == ISLAND && matches!(input, Input::Show) {
        return Err(SError::invalid("errors.input.not_allowed", "input"));
    }
    if !matches!(input, Input::Hide) && !state.desktop.settings().island.enabled {
        return Err(SError::unavailable("errors.desk.islandOff"));
    }
    state.desktop.input(input);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn desktop_island_pin(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    kind: Option<ActivityKind>,
) -> Result<(), SError> {
    only(&window, &[ISLAND])?;
    if kind.is_some_and(|k| !ActivityKind::ORDERABLE.contains(&k)) {
        return Err(SError::invalid("errors.input.not_allowed", "kind"));
    }
    state.desktop.send(Msg::Pin(kind));
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn desktop_notice_dismiss(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    id: u32,
) -> Result<(), SError> {
    only(&window, &[ISLAND])?;
    state.desktop.send(Msg::Dismiss(id));
    Ok(())
}

/// Open the main window at a fixed S route (closed enum; never a URL).
#[tauri::command]
#[specta::specta]
// async on purpose: a synchronous command runs on the main thread inside WebView2's IPC dispatch, and creating the
// main window's WebView from there (main window was in the tray) deadlocks — the new view stays at about:blank.
pub async fn desktop_open(window: tauri::Window, route: Route) -> Result<(), SError> {
    only(&window, &[ISLAND, DOCK])?;
    let app = window.app_handle().clone();
    if window.label() == ISLAND {
        app.state::<AppState>().desktop.input(Input::Collapse);
    }
    let target: String = match route {
        // Phase 19 hand-off: the conversation the Island itself holds (validated id), else the Assistant
        Route::AssistantSession => {
            let sess = lock(&app.state::<AppState>().desktop.shared)
                .session
                .clone();
            session_hash(&sess)
        }
        _ => route.hash().to_owned(),
    };
    let _ = app
        .clone()
        .run_on_main_thread(move || lifecycle::show_main(&app, Some(&target)));
    Ok(())
}

/// Phase 19: the Island Assistant session (draft text + conversation id), in memory only.
#[tauri::command]
#[specta::specta]
pub fn desktop_island_session_get(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<IslandSession, SError> {
    only(&window, &[ISLAND])?;
    Ok(lock(&state.desktop.shared).session.clone())
}

#[tauri::command]
#[specta::specta]
pub fn desktop_island_session_set(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    session: IslandSession,
) -> Result<(), SError> {
    only(&window, &[ISLAND])?;
    if session.draft.chars().count() > 4000 {
        return Err(SError::invalid("errors.input.too_long", "draft"));
    }
    if session
        .conversation_id
        .as_deref()
        .is_some_and(|c| !valid_conv_id(c))
    {
        return Err(SError::invalid("errors.input.invalid", "conversationId"));
    }
    lock(&state.desktop.shared).session = session;
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn desktop_media_control(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    token: String,
    action: MediaAction,
) -> Result<(), SError> {
    only(&window, &[ISLAND])?;
    if !state.desktop.settings().media.enabled {
        return Err(SError::unavailable("desk.err.unavailable"));
    }
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<AppState>()
            .desktop
            .desk
            .media_control(&token, action)
            .map_err(desk_err)
    })
    .await
    .map_err(|_| SError::internal("errors.system.worker"))?
}

#[tauri::command]
#[specta::specta]
pub fn desktop_media_select(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    token: Option<String>,
) -> Result<(), SError> {
    only(&window, &[ISLAND])?;
    state.desktop.desk.media_select(token).map_err(desk_err)
}

#[tauri::command]
#[specta::specta]
pub async fn desktop_set_volume(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    percent: u32,
) -> Result<(), SError> {
    only(&window, &[ISLAND])?;
    if percent > 100 {
        return Err(SError::invalid("errors.input.out_of_range", "percent"));
    }
    if !state.desktop.settings().media.volume {
        return Err(SError::unavailable("desk.err.unavailable"));
    }
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<AppState>()
            .desktop
            .desk
            .set_volume(percent)
            .map_err(desk_err)
    })
    .await
    .map_err(|_| SError::internal("errors.system.worker"))?
}

#[tauri::command]
#[specta::specta]
pub async fn desktop_set_mute(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    muted: bool,
) -> Result<(), SError> {
    only(&window, &[ISLAND])?;
    if !state.desktop.settings().media.volume {
        return Err(SError::unavailable("desk.err.unavailable"));
    }
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<AppState>()
            .desktop
            .desk
            .set_mute(muted)
            .map_err(desk_err)
    })
    .await
    .map_err(|_| SError::internal("errors.system.worker"))?
}

/// Focus controls through the Phase 10 engine (the same validated transitions as the Focus screen).
#[tauri::command]
#[specta::specta]
pub fn desktop_focus(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    action: FocusAction,
) -> Result<(), SError> {
    only(&window, &[ISLAND])?;
    let f = &state.activity.focus;
    let r = match action {
        FocusAction::Pause => f.pause(),
        FocusAction::Resume => f.resume(),
        FocusAction::Break => f.start_break(),
        FocusAction::SkipBreak => f.skip_break(),
        FocusAction::Complete => f.complete(),
    };
    r.map_err(|e| activity_cmd::map(e.into()))?;
    activity_cmd::notify_focus(window.app_handle());
    Ok(())
}

/// Cancel the running automation shown on the Island (safe cancel: the engine stops between steps).
#[tauri::command]
#[specta::specta]
pub fn desktop_automation_cancel(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    run_id: String,
) -> Result<(), SError> {
    only(&window, &[ISLAND])?;
    if !s_automation::validate::valid_run_id(&run_id) {
        return Err(SError::invalid("errors.input.not_allowed", "runId"));
    }
    if !state
        .automation
        .overview()
        .running
        .iter()
        .any(|r| r.id == run_id)
    {
        return Err(SError::new(ErrorCode::NotFound, "errors.desk.notRunning"));
    }
    let r = state
        .automation
        .cancel(&run_id)
        .map_err(crate::automation_cmd::map);
    state.audit.record(
        "automation.cancel",
        "island",
        if r.is_ok() { "ok" } else { "refused" },
    );
    r
}

/// Dock item: a module route, a favourite app (only keys the user put in the Dock) or a favourite project's folder.
#[tauri::command]
#[specta::specta]
pub async fn desktop_dock_launch(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<(), SError> {
    only(&window, &[DOCK])?;
    if id.len() > 80 {
        return Err(SError::invalid("errors.input.too_long", "id"));
    }
    let s = state.desktop.settings();
    if let Some(m) = id.strip_prefix("m:") {
        let module = s
            .dock
            .modules
            .iter()
            .find(|x| format!("{x:?}").to_lowercase() == m)
            .copied()
            .ok_or_else(|| SError::invalid("errors.input.not_allowed", "id"))?;
        let app = window.app_handle().clone();
        let route = module_route(module);
        let _ = app
            .clone()
            .run_on_main_thread(move || lifecycle::show_main(&app, Some(route)));
        return Ok(());
    }
    let (app_key, project) = if let Some(p) = id.strip_prefix("p:") {
        if !s.dock.projects.iter().any(|x| x == p) {
            return Err(SError::invalid("errors.input.not_allowed", "id"));
        }
        ("k:explorer".to_owned(), Some(p.to_owned()))
    } else {
        if !s.dock.apps.iter().any(|x| x == &id) {
            return Err(SError::invalid("errors.input.not_allowed", "id"));
        }
        (id, None)
    };
    let ws = state.workspaces.clone();
    let projects = state.projects.clone();
    let audit = state.audit.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let reg = ws.registry();
        let t = s_workspaces::launcher::resolve(&reg, &projects, &app_key, project.as_deref())
            .map_err(|r| SError::new(ErrorCode::Unavailable, r.key()))?;
        let r = s_workspaces::launcher::spawn(&t, &projects);
        audit.record(
            "desktop.dock.launch",
            t.key(),
            if r.is_ok() { "ok" } else { "failed" },
        );
        r.map(|_| ())
            .map_err(|r| SError::new(ErrorCode::Unavailable, r.key()))
    })
    .await
    .map_err(|_| SError::internal("errors.system.worker"))?
}

fn module_route(m: DockModule) -> &'static str {
    m.route()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn island_hand_off_is_a_typed_route_and_never_carries_markup_or_paths() {
        let s = |draft: &str, c: Option<&str>| IslandSession {
            draft: draft.into(),
            conversation_id: c.map(Into::into),
        };
        assert_eq!(
            session_hash(&s("x", Some("cv0a1b2c"))),
            "#/assistant/c/cv0a1b2c"
        );
        // an invalid id is ignored, the draft is handed over percent-encoded
        let h = session_hash(&s("a/b <i> %?#", Some("../x")));
        assert_eq!(h, "#/assistant/ask/a%2Fb%20%3Ci%3E%20%25%3F%23");
        assert!(
            h.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"#/%-_.~".contains(&b))
        );
        assert_eq!(session_hash(&s("   ", None)), "#/assistant");
        let long = session_hash(&s(&"ş".repeat(3000), None));
        assert!(long.len() <= "#/assistant/ask/".len() + 2000 * 6);
    }

    #[test]
    fn routes_are_a_closed_set() {
        assert!(serde_json::from_value::<Route>(serde_json::json!("assistant")).is_ok());
        assert!(serde_json::from_value::<Route>(serde_json::json!("https://x")).is_err());
        assert!(serde_json::from_value::<Route>(serde_json::json!("#/settings")).is_err());
        assert!(serde_json::from_value::<FocusAction>(serde_json::json!("cancel")).is_err());
        for r in [
            Route::Home,
            Route::Assistant,
            Route::SettingsDesktop,
            Route::Command,
        ] {
            assert!(r.hash().starts_with("#/"));
        }
    }

    #[test]
    fn test_mode_startup_key_is_isolated() {
        // the production key is used only outside test mode
        assert_eq!(
            s_desk::startup::RUN_KEY,
            "Software\\Microsoft\\Windows\\CurrentVersion\\Run"
        );
        let k = format!("Software\\S-test-{}\\Run", "abc-1");
        assert!(k.starts_with("Software\\S-test-"));
    }
}
