//! Phase 14 IPC shell for the Windows Control Engine (`s-control`, ADR-0024). No business logic lives here: the
//! commands check the calling window, hand typed input to the engine and translate its errors. The shell supplies
//! what other engines own (`Host`: Phase 13 audio sessions, Phase 05/13 application registry + launcher, the user's
//! registered project folders; `Extras`: Focus, media pause, Island quiet mode, workspace names) and persists
//! preferences / snippets / profiles / bounded history in `app_meta`.
//! Risk is decided by the engine, never by the caller. In test mode (`S_TEST_DATA_DIR`) the engine runs on the
//! synthetic adapter: real reads, simulated changes (the computer is never locked, powered off, re-moded or
//! disconnected by an automated test).
use crate::desktop_cmd::{ISLAND, only};
use crate::lifecycle::MAIN;
use crate::state::AppState;
use s_control::files::Item;
use s_control::os::{Host, Os};
use s_control::profiles::{Extras, Profile, ProfilePlan, Profiles, StepResult};
use s_control::store::{self, HistoryRow, Prefs, Snippet};
use s_control::synth::Synth;
use s_control::*;
use s_core::{ErrorCode, SError};
use s_island::notify::NoticeKind;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

pub const EV_CONTROL: &str = "control://event";

pub struct Control {
    pub engine: Arc<Engine>,
    pub profiles: Profiles,
    synth: Option<Arc<Synth>>,
}

impl Control {
    /// Phase 17: test mode only — record a remote side effect on the synthetic adapter instead of performing it
    /// (true = simulated; the caller must not touch the computer).
    pub fn simulate(&self, what: String) -> bool {
        match &self.synth {
            Some(s) => {
                s.record(what);
                true
            }
            None => false,
        }
    }
}

fn err(e: CtlError) -> SError {
    let k = e.key();
    match e {
        CtlError::Invalid(f) => SError::invalid("errors.ctl.invalid", &f),
        CtlError::Unsupported(_) => SError::new(ErrorCode::Unavailable, &k),
        CtlError::PermissionRequired(_) => SError::new(ErrorCode::PermissionRequired, &k),
        CtlError::Stale | CtlError::NotFound => SError::new(ErrorCode::NotFound, &k),
        CtlError::NotAllowed => SError::new(ErrorCode::Forbidden, &k),
        CtlError::NeedsApproval | CtlError::Token | CtlError::Expired => {
            SError::new(ErrorCode::ConfirmationInvalid, &k)
        }
        CtlError::Failed(_) => SError::new(ErrorCode::Unavailable, &k),
    }
}

fn desk(e: s_desk::DeskError) -> CtlError {
    match e {
        s_desk::DeskError::StaleSession => CtlError::Stale,
        s_desk::DeskError::Invalid => CtlError::Invalid("input".into()),
        s_desk::DeskError::Unavailable => CtlError::Unsupported("ctl.r.noAudio".into()),
        _ => CtlError::Failed("ctl.r.audioFailed".into()),
    }
}

// ── shell-provided effects ──

struct ShellHost {
    app: AppHandle,
    /// test mode (`S_TEST_DATA_DIR`): audio changes, app launches and media pause are simulated here too — an
    /// automated test never changes the user's real volume or starts a program. Reads stay real.
    test: Option<Arc<Synth>>,
    sim_volume: std::sync::Mutex<Option<u8>>,
}

impl ShellHost {
    fn sim(&self, what: String) -> bool {
        match &self.test {
            Some(s) => {
                s.record(what);
                true
            }
            None => false,
        }
    }
}

impl ShellHost {
    fn st(&self) -> tauri::State<'_, AppState> {
        self.app.state::<AppState>()
    }
}

impl Host for ShellHost {
    fn master_volume(&self) -> Option<u8> {
        if let Some(v) = *crate::state::lock(&self.sim_volume) {
            return Some(v);
        }
        let st = self.st();
        st.desktop.desk.set_audio(true);
        st.desktop.desk.audio().volume.map(|v| v.min(100) as u8)
    }
    fn set_master_volume(&self, percent: u8) -> Result<(), CtlError> {
        if self.sim(format!("masterVolume {percent} (simulated)")) {
            *crate::state::lock(&self.sim_volume) = Some(percent);
            return Ok(());
        }
        let st = self.st();
        st.desktop.desk.set_audio(true);
        st.desktop.desk.set_volume(percent as u32).map_err(desk)
    }
    fn set_master_mute(&self, muted: bool) -> Result<(), CtlError> {
        if self.sim(format!("masterMute {muted} (simulated)")) {
            return Ok(());
        }
        let st = self.st();
        st.desktop.desk.set_audio(true);
        st.desktop.desk.set_mute(muted).map_err(desk)
    }
    fn audio_available(&self) -> Avail {
        let st = self.st();
        st.desktop.desk.set_audio(true);
        match st.desktop.desk.audio().availability {
            s_desk::Avail::Available => Avail::Available,
            s_desk::Avail::Disabled => Avail::Disabled,
            _ => Avail::Unavailable,
        }
    }
    fn session_fingerprint(&self, session: &str) -> Result<String, CtlError> {
        let v = self.st().desktop.desk.sessions().map_err(desk)?;
        v.into_iter()
            .find(|s| s.id == session)
            .map(|s| format!("{}:{}", s.id, s.pid))
            .ok_or(CtlError::Stale)
    }
    fn set_session_volume(&self, session: &str, percent: u8) -> Result<u8, CtlError> {
        if self.test.is_some() {
            self.session_fingerprint(session)?;
            self.sim(format!("appVolume {percent} (simulated)"));
            return Ok(percent);
        }
        let s = self
            .st()
            .desktop
            .desk
            .set_session(session, Some(percent as u32), None)
            .map_err(desk)?;
        Ok(s.volume.min(100) as u8)
    }
    fn set_session_mute(&self, session: &str, muted: bool) -> Result<(), CtlError> {
        if self.test.is_some() {
            self.session_fingerprint(session)?;
            self.sim(format!("appMute {muted} (simulated)"));
            return Ok(());
        }
        self.st()
            .desktop
            .desk
            .set_session(session, None, Some(muted))
            .map(|_| ())
            .map_err(desk)
    }
    fn app_fingerprint(&self, app: &str) -> Result<String, CtlError> {
        let st = self.st();
        let reg = st.workspaces.registry();
        let t = s_workspaces::launcher::resolve(&reg, &st.projects, app, None)
            .map_err(|r| CtlError::Unsupported(r.key().into()))?;
        Ok(t.key().to_string())
    }
    fn app_name(&self, app: &str) -> Option<String> {
        let st = self.st();
        let reg = st.workspaces.registry();
        s_workspaces::launcher::resolve(&reg, &st.projects, app, None)
            .ok()
            .map(|t| t.label().to_string())
    }
    fn launch_app(&self, app: &str) -> Result<String, CtlError> {
        let st = self.st();
        let reg = st.workspaces.registry();
        let t = s_workspaces::launcher::resolve(&reg, &st.projects, app, None)
            .map_err(|r| CtlError::Unsupported(r.key().into()))?;
        if self.sim(format!("launch {} (simulated)", t.key())) {
            return Ok("ctl.r.simulated".into());
        }
        let pid = s_workspaces::launcher::spawn(&t, &st.projects)
            .map_err(|r| CtlError::Failed(r.key().into()))?;
        // honest result: started, and whether it is still running a moment later
        std::thread::sleep(std::time::Duration::from_millis(1200));
        Ok(if s_window::is_alive(pid) {
            "ctl.r.launched".into()
        } else {
            "ctl.r.launchedExited".into()
        })
    }
    fn roots(&self) -> Vec<(String, String, PathBuf)> {
        let st = self.st();
        st.projects
            .list()
            .unwrap_or_default()
            .into_iter()
            .filter(|p| !p.hidden)
            .map(|p| (format!("p:{}", p.id), p.name, PathBuf::from(p.path)))
            .collect()
    }
}

struct ShellExtras {
    app: AppHandle,
}

impl ShellExtras {
    fn synth(&self) -> Option<Arc<Synth>> {
        self.app.state::<AppState>().control.synth.clone()
    }
}

impl Extras for ShellExtras {
    fn pause_media(&self) -> Result<(), CtlError> {
        if let Some(s) = self.synth() {
            s.record("pauseMedia (simulated)".into());
            return Ok(());
        }
        let st = self.app.state::<AppState>();
        let m = st.desktop.desk.media();
        let token = m
            .selected
            .clone()
            .ok_or(CtlError::Unsupported("ctl.r.noMedia".into()))?;
        st.desktop
            .desk
            .media_control(&token, s_desk::MediaAction::Pause)
            .map_err(desk)
    }
    fn start_focus(&self, minutes: u32) -> Result<(), CtlError> {
        use s_activity::model::{Mode, StartInput};
        let st = self.app.state::<AppState>();
        let input = StartInput {
            mode: Mode::Custom,
            work_min: Some(minutes),
            break_min: None,
            project_id: None,
            workspace_id: None,
            plan_id: None,
            note: None,
        };
        st.activity.start_focus(&input).map_err(|e| match e {
            s_activity::ActError::Busy => CtlError::Failed("ctl.r.focusBusy".into()),
            _ => CtlError::Failed("ctl.r.failed".into()),
        })?;
        crate::activity_cmd::notify_focus(&self.app);
        Ok(())
    }
    fn island_quiet(&self, on: bool) -> Result<(), CtlError> {
        let st = self.app.state::<AppState>();
        let mut s = st.desktop.settings();
        s.notify.quiet = on;
        crate::desktop_cmd::save_settings(&st, s)
            .map(|_| ())
            .map_err(|_| CtlError::Failed("ctl.r.failed".into()))
    }
    fn workspace_name(&self, id: &str) -> Option<String> {
        let st = self.app.state::<AppState>();
        st.workspaces
            .list()
            .ok()?
            .into_iter()
            .find(|w| w.id == id)
            .map(|w| w.name)
    }
    fn sessions(&self) -> Vec<(String, String)> {
        let st = self.app.state::<AppState>();
        st.desktop
            .desk
            .sessions()
            .unwrap_or_default()
            .into_iter()
            .map(|s| (s.id, s.app))
            .collect()
    }
}

// ── build / events / persistence ──

pub fn build(app: &AppHandle, test_mode: bool) -> Control {
    let real: Box<dyn Os> = Box::new(s_control::win::WinOs);
    let (os, synth): (Arc<dyn Os>, Option<Arc<Synth>>) = if test_mode {
        let s = Arc::new(Synth::new(real));
        (s.clone(), Some(s))
    } else {
        (Arc::from(real), None)
    };
    let host = Arc::new(ShellHost {
        app: app.clone(),
        test: synth.clone(),
        sim_volume: std::sync::Mutex::new(None),
    });
    let a = app.clone();
    let sink: Sink = Arc::new(move |e: Event| on_event(&a, e));
    Control {
        engine: Arc::new(Engine::new(os, host, sink)),
        profiles: Profiles::default(),
        synth,
    }
}

fn meta<T: for<'de> Deserialize<'de> + Default>(st: &AppState, key: &str) -> T {
    st.db
        .as_ref()
        .and_then(|d| d.meta_get(key).ok().flatten())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn put<T: Serialize>(st: &AppState, key: &str, v: &T) -> Result<(), SError> {
    let text = serde_json::to_string(v).map_err(|_| SError::internal("errors.ctl.save"))?;
    st.db
        .as_ref()
        .ok_or_else(|| SError::unavailable("errors.ctl.save"))?
        .meta_set(key, &text)
        .map_err(|_| SError::internal("errors.ctl.save"))
}

fn on_event(app: &AppHandle, e: Event) {
    let st = app.state::<AppState>();
    match &e {
        Event::Done {
            kind,
            origin,
            result,
        }
        | Event::Refused {
            kind,
            origin,
            reason: result,
        } => {
            let ok = matches!(e, Event::Done { .. });
            st.audit
                .record("control.action", kind, if ok { "ok" } else { result });
            let prefs: Prefs = meta(&st, store::KEY_PREFS);
            // Timeline: opt-in (off by default); successful S-made actions only, kind as subject (no values / names)
            if prefs.timeline && ok {
                let at = s_persistence::now_ms();
                let _ = st.activity.ingest(s_activity::model::Ingest {
                    kind: s_activity::model::IngestKind::ControlAction,
                    at,
                    duration_ms: None,
                    project_id: None,
                    workspace_id: None,
                    session_id: None,
                    subject: kind
                        .chars()
                        .filter(|c| c.is_ascii_alphanumeric())
                        .take(24)
                        .collect(),
                    dedup: format!("ctl:{kind}:{at}"),
                });
            }
            if prefs.history {
                let h: Vec<HistoryRow> = meta(&st, store::KEY_HISTORY);
                let row = HistoryRow {
                    at: now_ms(),
                    kind: kind.clone(),
                    origin: *origin,
                    result: result.clone(),
                    ok,
                };
                let _ = put(&st, store::KEY_HISTORY, &store::push_history(h, row));
            }
            if ok {
                match kind.as_str() {
                    "setBrightness" | "stepBrightness" => {
                        let v = st
                            .control
                            .engine
                            .displays()
                            .list
                            .iter()
                            .find(|d| d.internal)
                            .and_then(|d| d.brightness.percent);
                        st.desktop.control_notice(
                            NoticeKind::Brightness,
                            "brightness",
                            "",
                            v.map(u32::from),
                        );
                    }
                    "screenshot" => {
                        st.desktop
                            .control_notice(NoticeKind::Screenshot, "shot", "", None)
                    }
                    "wifiConnect" | "wifiDisconnect" | "setRadio" => {
                        st.desktop
                            .control_notice(NoticeKind::NetworkChanged, kind, "", None)
                    }
                    _ => {}
                }
            }
        }
        Event::PowerPending { .. } => {
            st.desktop
                .control_notice(NoticeKind::PowerPending, "power", "", None)
        }
        Event::DisplayPending { .. } => {
            st.desktop
                .control_notice(NoticeKind::DisplayPending, "display", "", None)
        }
        Event::PowerCancelled | Event::DisplayReverted => {}
    }
    let _ = app.emit_to(MAIN, EV_CONTROL, &e);
    let _ = app.emit_to(ISLAND, EV_CONTROL, &e);
}

// ── views ──

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ControlAudio {
    pub state: s_desk::AudioState,
    pub sessions: Vec<s_desk::AppSession>,
    /// i18n key when the session list could not be read
    pub sessions_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ControlStatus {
    pub test_mode: bool,
    /// test mode only: what the synthetic adapter was asked to do (kinds, no personal data)
    pub synthetic: Vec<String>,
    pub power: Power,
    pub display_pending: Option<PendingDisplay>,
}

fn ctl(state: &tauri::State<'_, AppState>) -> Arc<Engine> {
    state.control.engine.clone()
}

async fn blocking<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> Result<R, SError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| SError::internal("errors.system.worker"))
}

// ── READ_ONLY ──

#[tauri::command]
#[specta::specta]
pub async fn control_get_capabilities(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<Vec<Capability>, SError> {
    only(&window, &[MAIN])?;
    let e = ctl(&state);
    blocking(move || e.capabilities()).await
}

#[tauri::command]
#[specta::specta]
pub async fn control_get_audio(window: tauri::Window) -> Result<ControlAudio, SError> {
    only(&window, &[MAIN, ISLAND])?;
    let app = window.app_handle().clone();
    blocking(move || {
        let st = app.state::<AppState>();
        st.desktop.desk.set_audio(true);
        let (sessions, sessions_reason) = match st.desktop.desk.sessions() {
            Ok(v) => (v, None),
            Err(e) => (Vec::new(), Some(e.key().to_string())),
        };
        ControlAudio {
            state: st.desktop.desk.audio(),
            sessions,
            sessions_reason,
        }
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn control_get_displays(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<Displays, SError> {
    only(&window, &[MAIN, ISLAND])?;
    let e = ctl(&state);
    blocking(move || e.displays()).await
}

#[tauri::command]
#[specta::specta]
pub async fn control_get_network(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<Network, SError> {
    only(&window, &[MAIN, ISLAND])?;
    let e = ctl(&state);
    blocking(move || e.os().network()).await
}

#[tauri::command]
#[specta::specta]
pub async fn control_get_devices(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<Devices, SError> {
    only(&window, &[MAIN])?;
    let e = ctl(&state);
    blocking(move || e.os().devices()).await
}

#[tauri::command]
#[specta::specta]
pub async fn control_get_status(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<ControlStatus, SError> {
    only(&window, &[MAIN, ISLAND])?;
    let e = ctl(&state);
    let synth = state.control.synth.clone();
    blocking(move || ControlStatus {
        test_mode: synth.is_some(),
        synthetic: synth.map(|s| s.log()).unwrap_or_default(),
        power: e.power(),
        display_pending: e.displays().pending,
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn control_list_windows(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<Vec<WindowRow>, SError> {
    only(&window, &[MAIN])?;
    let e = ctl(&state);
    blocking(move || e.os().windows()).await
}

#[tauri::command]
#[specta::specta]
pub async fn control_list_roots(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<Vec<Item>, SError> {
    only(&window, &[MAIN])?;
    let e = ctl(&state);
    blocking(move || e.roots()).await
}

#[tauri::command]
#[specta::specta]
pub async fn control_list_items(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    folder: String,
) -> Result<Vec<Item>, SError> {
    only(&window, &[MAIN])?;
    let e = ctl(&state);
    blocking(move || e.items.list(&folder)).await?.map_err(err)
}

#[tauri::command]
#[specta::specta]
pub async fn control_search_files(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    query: String,
    ext: Option<String>,
) -> Result<Vec<Item>, SError> {
    only(&window, &[MAIN])?;
    let e = ctl(&state);
    blocking(move || e.search_files(&query, ext.as_deref()))
        .await?
        .map_err(err)
}

/// Explicit user request only; the text goes back to the caller and is never stored, logged or sent anywhere.
#[tauri::command]
#[specta::specta]
pub async fn control_clipboard_read(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<Option<String>, SError> {
    only(&window, &[MAIN])?;
    let e = ctl(&state);
    blocking(move || e.os().clipboard_read())
        .await?
        .map_err(err)
}

// ── LOW_RISK: typed actions through the engine (risk decided there) ──

#[tauri::command]
#[specta::specta]
pub async fn control_direct(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    action: Action,
) -> Result<Outcome, SError> {
    only(&window, &[MAIN, ISLAND])?;
    let e = ctl(&state);
    blocking(move || e.direct(action, Origin::User))
        .await?
        .map_err(err)
}

#[tauri::command]
#[specta::specta]
pub async fn control_plan(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    action: Action,
) -> Result<Plan, SError> {
    only(&window, &[MAIN, ISLAND])?;
    let e = ctl(&state);
    blocking(move || e.plan(action, Origin::User))
        .await?
        .map_err(err)
}

/// Redeem a plan token (single use) — the user's own click on the plan preview.
#[tauri::command]
#[specta::specta]
pub async fn control_execute(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    token: String,
) -> Result<Outcome, SError> {
    only(&window, &[MAIN, ISLAND])?;
    let e = ctl(&state);
    blocking(move || e.execute(&token)).await?.map_err(err)
}

#[tauri::command]
#[specta::specta]
pub fn control_reject(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    token: String,
) -> Result<(), SError> {
    only(&window, &[MAIN, ISLAND])?;
    state.control.engine.reject(&token);
    state.control.profiles.reject(&token);
    Ok(())
}

// ── preferences, snippets, profiles, history ──

#[tauri::command]
#[specta::specta]
pub fn control_get_prefs(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<Prefs, SError> {
    only(&window, &[MAIN, ISLAND])?;
    Ok(meta::<Prefs>(&state, store::KEY_PREFS).normalized())
}

#[tauri::command]
#[specta::specta]
pub fn control_set_prefs(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    prefs: Prefs,
) -> Result<Prefs, SError> {
    only(&window, &[MAIN])?;
    let p = prefs.normalized();
    put(&state, store::KEY_PREFS, &p)?;
    if !p.history {
        put(&state, store::KEY_HISTORY, &Vec::<HistoryRow>::new())?;
    }
    Ok(p)
}

#[tauri::command]
#[specta::specta]
pub fn control_get_history(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<Vec<HistoryRow>, SError> {
    only(&window, &[MAIN])?;
    Ok(meta(&state, store::KEY_HISTORY))
}

#[tauri::command]
#[specta::specta]
pub fn control_clear_history(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    put(&state, store::KEY_HISTORY, &Vec::<HistoryRow>::new())
}

#[tauri::command]
#[specta::specta]
pub fn control_list_snippets(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<Vec<Snippet>, SError> {
    only(&window, &[MAIN])?;
    Ok(meta(&state, store::KEY_SNIPPETS))
}

#[tauri::command]
#[specta::specta]
pub fn control_save_snippet(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    id: Option<String>,
    title: String,
    text: String,
) -> Result<Vec<Snippet>, SError> {
    only(&window, &[MAIN])?;
    let list: Vec<Snippet> = meta(&state, store::KEY_SNIPPETS);
    let list = store::save_snippet(list, id.as_deref(), &title, &text).map_err(err)?;
    put(&state, store::KEY_SNIPPETS, &list)?;
    Ok(list)
}

#[tauri::command]
#[specta::specta]
pub fn control_remove_snippet(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<Vec<Snippet>, SError> {
    only(&window, &[MAIN])?;
    let mut list: Vec<Snippet> = meta(&state, store::KEY_SNIPPETS);
    let n = list.len();
    list.retain(|s| s.id != id);
    if list.len() == n {
        return Err(SError::new(ErrorCode::NotFound, "ctl.err.notFound"));
    }
    put(&state, store::KEY_SNIPPETS, &list)?;
    Ok(list)
}

/// Copy a saved snippet to the clipboard (Direct: the user's own click).
#[tauri::command]
#[specta::specta]
pub async fn control_copy_snippet(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<Outcome, SError> {
    only(&window, &[MAIN])?;
    let list: Vec<Snippet> = meta(&state, store::KEY_SNIPPETS);
    let s = list
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| SError::new(ErrorCode::NotFound, "ctl.err.notFound"))?;
    let e = ctl(&state);
    blocking(move || e.direct(Action::ClipboardWrite { text: s.text }, Origin::User))
        .await?
        .map_err(err)
}

#[tauri::command]
#[specta::specta]
pub fn control_list_profiles(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<Vec<Profile>, SError> {
    only(&window, &[MAIN])?;
    Ok(meta(&state, store::KEY_PROFILES))
}

#[tauri::command]
#[specta::specta]
pub fn control_save_profile(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    profile: Profile,
) -> Result<Profile, SError> {
    only(&window, &[MAIN])?;
    let list: Vec<Profile> = meta(&state, store::KEY_PROFILES);
    let (list, p) = store::save_profile(list, profile).map_err(err)?;
    put(&state, store::KEY_PROFILES, &list)?;
    Ok(p)
}

#[tauri::command]
#[specta::specta]
pub fn control_remove_profile(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    let mut list: Vec<Profile> = meta(&state, store::KEY_PROFILES);
    let n = list.len();
    list.retain(|p| p.id != id);
    if list.len() == n {
        return Err(SError::new(ErrorCode::NotFound, "ctl.err.notFound"));
    }
    put(&state, store::KEY_PROFILES, &list)
}

#[tauri::command]
#[specta::specta]
pub async fn control_plan_profile(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<ProfilePlan, SError> {
    only(&window, &[MAIN])?;
    let list: Vec<Profile> = meta(&state, store::KEY_PROFILES);
    let p = list
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| SError::new(ErrorCode::NotFound, "ctl.err.notFound"))?;
    let app = window.app_handle().clone();
    blocking(move || {
        let st = app.state::<AppState>();
        let x = ShellExtras { app: app.clone() };
        st.control.profiles.plan(&st.control.engine, &x, p)
    })
    .await?
    .map_err(err)
}

#[tauri::command]
#[specta::specta]
pub async fn control_apply_profile(
    window: tauri::Window,
    token: String,
) -> Result<Vec<StepResult>, SError> {
    only(&window, &[MAIN])?;
    let app = window.app_handle().clone();
    blocking(move || {
        let st = app.state::<AppState>();
        let x = ShellExtras { app: app.clone() };
        let r = st.control.profiles.apply(&st.control.engine, &x, &token);
        st.audit.record(
            "control.profile",
            "apply",
            if r.is_ok() { "ok" } else { "refused" },
        );
        r
    })
    .await?
    .map_err(err)
}

/// Unit tests of other shell modules build an `AppState` without a running app: an engine with no host effects
/// and the synthetic adapter (nothing can change the computer).
#[cfg(test)]
impl Control {
    pub fn inert() -> Control {
        struct NoHost;
        impl Host for NoHost {
            fn master_volume(&self) -> Option<u8> {
                None
            }
            fn set_master_volume(&self, _: u8) -> Result<(), CtlError> {
                Err(CtlError::NotFound)
            }
            fn set_master_mute(&self, _: bool) -> Result<(), CtlError> {
                Err(CtlError::NotFound)
            }
            fn audio_available(&self) -> Avail {
                Avail::Unavailable
            }
            fn session_fingerprint(&self, _: &str) -> Result<String, CtlError> {
                Err(CtlError::NotFound)
            }
            fn set_session_volume(&self, _: &str, _: u8) -> Result<u8, CtlError> {
                Err(CtlError::NotFound)
            }
            fn set_session_mute(&self, _: &str, _: bool) -> Result<(), CtlError> {
                Err(CtlError::NotFound)
            }
            fn app_fingerprint(&self, _: &str) -> Result<String, CtlError> {
                Err(CtlError::NotFound)
            }
            fn app_name(&self, _: &str) -> Option<String> {
                None
            }
            fn launch_app(&self, _: &str) -> Result<String, CtlError> {
                Err(CtlError::NotFound)
            }
            fn roots(&self) -> Vec<(String, String, PathBuf)> {
                Vec::new()
            }
        }
        let synth = Arc::new(Synth::new(Box::new(s_control::win::WinOs)));
        Control {
            engine: Arc::new(Engine::new(
                synth.clone(),
                Arc::new(NoHost),
                Arc::new(|_| {}),
            )),
            profiles: Profiles::default(),
            synth: Some(synth),
        }
    }
}

/// Phase 14 Automation actions, executed through the engine as `Origin::Automation` (the workflow engine already
/// obtained the run's own approval for `LockComputer`). In test mode the engine runs on the synthetic adapter.
pub fn automation_step(
    app: &AppHandle,
    spec: &s_automation::model::Spec,
    _test: bool,
) -> Result<&'static str, s_automation::host::ActError> {
    use s_automation::host::ActError;
    use s_automation::model::Spec;
    let st = app.state::<AppState>();
    let e = st.control.engine.clone();
    let map = |x: CtlError| match x {
        CtlError::NotFound | CtlError::Stale => ActError::NotFound,
        CtlError::NotAllowed => ActError::Forbidden,
        CtlError::Unsupported(_) | CtlError::PermissionRequired(_) => ActError::Unavailable,
        _ => ActError::Internal,
    };
    match spec {
        Spec::SetVolume { percent } => {
            e.direct(
                Action::SetMasterVolume {
                    percent: (*percent).min(100) as u8,
                },
                Origin::Automation,
            )
            .map_err(map)?;
            Ok("control")
        }
        Spec::SetBrightness { percent } => {
            let ds: Vec<String> = e
                .displays()
                .list
                .into_iter()
                .filter(|d| d.brightness.avail == Avail::Available)
                .map(|d| d.key)
                .collect();
            if ds.is_empty() {
                return Err(ActError::Unavailable);
            }
            for d in ds {
                e.direct(
                    Action::SetBrightness {
                        display: d,
                        percent: (*percent).min(100) as u8,
                    },
                    Origin::Automation,
                )
                .map_err(map)?;
            }
            Ok("control")
        }
        Spec::PauseMedia => {
            if let Some(s) = &st.control.synth {
                s.record("pauseMedia (simulated)".into());
                return Ok("control");
            }
            let m = st.desktop.desk.media();
            let token = m.selected.clone().ok_or(ActError::Unavailable)?;
            st.desktop
                .desk
                .media_control(&token, s_desk::MediaAction::Pause)
                .map_err(|_| ActError::Unavailable)?;
            Ok("control")
        }
        Spec::LockComputer => {
            let p = e.plan(Action::Lock, Origin::Automation).map_err(map)?;
            e.execute(&p.token).map_err(map)?;
            Ok("control")
        }
        _ => Err(ActError::Internal),
    }
}
