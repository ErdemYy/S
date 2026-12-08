//! Phase 16 IPC shell for S Voice (`s-voice`, ADR-0026). No business logic here: commands check their input, call
//! the voice service and translate its refusals. The shell supplies S's data folder, the helper next to S.exe, the
//! settings row, the audit log, the opt-in Timeline, fullscreen state and — in test mode only — the synthetic
//! source (`S_TEST_DATA_DIR/voice-fixture.wav` + `.txt`) and a local stand-in for downloads. Events carry states,
//! levels and the transcript for the main window; nothing audio-related is stored.
use crate::lifecycle::MAIN;
use crate::state::AppState;
use s_core::{ErrorCode, SError};
use s_security::confirm::Confirmations;
use s_voice::catalog::{self, Item};
use s_voice::install::{Fetch, FetchError, Https, InstallError, Progress};
use s_voice::model::{Origin, VoiceSettings, VoiceState};
use s_voice::service::{
    Config, Host, Level, Partial, Service, StartRefusal, Status, TestInput, Transcript,
};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

pub const EV_STATUS: &str = "voice://status";
pub const EV_LEVEL: &str = "voice://level";
pub const EV_PARTIAL: &str = "voice://partial";
pub const EV_TRANSCRIPT: &str = "voice://transcript";
pub const EV_INSTALL: &str = "voice://install";
const META_KEY: &str = "voice.settings";
/// Upper bound of the helper's memory (the largest catalogue model needs ~1.6 GB).
const WORKER_MEMORY: usize = 4 * 1024 * 1024 * 1024;

struct ShellHost {
    app: AppHandle,
    test: bool,
}

/// Test mode: external recognition goes to a synthetic server on this computer, or nowhere.
fn test_stt_port() -> Option<u16> {
    std::env::var("S_TEST_STT_PORT")
        .ok()?
        .parse()
        .ok()
        .filter(|p| *p >= 1024)
}

impl Host for ShellHost {
    fn status(&self, s: &Status) {
        let _ = self.app.emit_to(MAIN, EV_STATUS, s);
        let _ = self.app.emit_to(crate::desktop_cmd::ISLAND, EV_STATUS, s);
        if let Some(st) = self.app.try_state::<AppState>() {
            st.desktop.refresh();
        }
    }
    fn level(&self, l: &Level) {
        let _ = self.app.emit_to(MAIN, EV_LEVEL, l);
        let _ = self.app.emit_to(crate::desktop_cmd::ISLAND, EV_LEVEL, l);
    }
    fn partial(&self, p: &Partial) {
        // the main window only: what the user says is not shown on the always-on-top Island
        let _ = self.app.emit_to(MAIN, EV_PARTIAL, p);
    }
    fn transcript(&self, t: &Transcript) {
        // the main window hosts the Assistant: the text waits there (memory only) until the Assistant takes it —
        // the window may still be loading (it is created on demand), so the event is only a wake-up call
        if let Some(st) = self.app.try_state::<AppState>() {
            *lockm(&st.voice.pending) = Some(t.clone());
        }
        crate::lifecycle::show_main(&self.app, Some(crate::desktop_cmd::assistant_route()));
        let _ = self.app.emit_to(MAIN, EV_TRANSCRIPT, t.session);
    }
    fn save(&self, s: &VoiceSettings) -> bool {
        let Some(st) = self.app.try_state::<AppState>() else {
            return false;
        };
        let Some(db) = st.db.as_ref() else {
            return false;
        };
        serde_json::to_string(s)
            .ok()
            .is_some_and(|t| db.meta_set(META_KEY, &t).is_ok())
    }
    fn audit(&self, kind: &str, detail: &str) {
        if let Some(st) = self.app.try_state::<AppState>() {
            st.audit.record(kind, "voice", detail);
        }
    }
    fn cloud_ready(&self) -> bool {
        (!self.test || test_stt_port().is_some())
            && self
                .app
                .try_state::<AppState>()
                .is_some_and(|st| st.assistant.stt_key())
    }
    fn transcribe(
        &self,
        wav: &[u8],
        lang: &str,
        cancel: &Arc<AtomicBool>,
    ) -> Result<(String, Option<String>), &'static str> {
        use s_assistant::net::{Cancel, Loopback, Transport};
        use s_assistant::transcribe::SttError;
        let st = self.app.try_state::<AppState>().ok_or("voi.e.cloud")?;
        let local = match (self.test, test_stt_port()) {
            (false, _) => None,
            (true, Some(port)) => Some(Loopback { port }),
            (true, None) => return Err("voi.e.cloud"),
        };
        st.assistant
            .transcribe(
                local.as_ref().map(|l| l as &dyn Transport),
                wav,
                lang,
                &Cancel::shared(cancel.clone()),
            )
            .map(|t| (t.text, t.lang))
            .map_err(|e| match e {
                SttError::NoKey => "voi.e.cloudKey",
                SttError::Auth => "voi.e.cloudAuth",
                SttError::Limit => "voi.e.cloudLimit",
                SttError::Network => "voi.e.cloudNet",
                SttError::Cancelled | SttError::Failed => "voi.e.cloud",
            })
    }
    fn timeline(&self, outcome: &str, ms: u64) {
        let Some(st) = self.app.try_state::<AppState>() else {
            return;
        };
        let at = s_persistence::now_ms();
        let _ = st.activity.ingest(s_activity::model::Ingest {
            kind: s_activity::model::IngestKind::VoiceSession,
            at: at - ms as i64,
            duration_ms: Some(ms as i64),
            project_id: None,
            workspace_id: None,
            session_id: None,
            subject: format!("voice.{outcome}"),
            dedup: format!("voice:{at}"),
        });
    }
    fn fullscreen(&self) -> bool {
        self.app
            .try_state::<AppState>()
            .is_some_and(|st| st.desktop.fullscreen())
    }
}

/// Test mode: downloads are served from `voice-fetch.bin` in the test data folder (never the network).
struct TestFetch(PathBuf);

/// Test mode with the real engine and real downloads (still the test data folder, still no microphone or sound).
fn real_test() -> bool {
    std::env::var("S_TEST_VOICE_REAL").as_deref() == Ok("1")
}

impl Fetch for TestFetch {
    fn get(
        &self,
        _url: &str,
        max: u64,
        cancel: &Arc<AtomicBool>,
        on: &mut dyn FnMut(&[u8]) -> bool,
    ) -> Result<(), FetchError> {
        let b = std::fs::read(&self.0).map_err(|_| FetchError::Connect)?;
        for c in b.chunks(64 * 1024) {
            if cancel.load(Ordering::SeqCst) || !on(c) {
                return Err(FetchError::Cancelled);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        if b.len() as u64 > max {
            return Err(FetchError::TooLarge);
        }
        Ok(())
    }
}

#[derive(Clone)]
struct InstallPlanData {
    id: &'static str,
}
#[derive(Clone)]
struct RemovePlanData {
    id: &'static str,
}

struct Job {
    id: &'static str,
    cancel: Arc<AtomicBool>,
    progress: Option<Progress>,
}

pub struct Voice {
    pub svc: Arc<Service>,
    test_dir: Option<PathBuf>,
    install_plans: Confirmations<InstallPlanData>,
    remove_plans: Confirmations<RemovePlanData>,
    cloud_plans: Confirmations<()>,
    job: Mutex<Option<Job>>,
    /// the Push-to-Talk key is being held (Hold mode watcher running)
    holding: AtomicBool,
    /// the latest transcript, until the Assistant takes it (memory only)
    pending: Mutex<Option<Transcript>>,
}

pub fn build(
    app: &AppHandle,
    db: Option<&s_persistence::Db>,
    data_dir: &Path,
    test_dir: Option<&Path>,
) -> Arc<Voice> {
    let settings = db
        .and_then(|d| d.meta_get(META_KEY).ok().flatten())
        .and_then(|t| serde_json::from_str::<VoiceSettings>(&t).ok())
        .unwrap_or_default();
    let test = test_dir.map(|d| TestInput {
        wav: d.join("voice-fixture.wav"),
        transcript: d.join("voice-fixture.txt"),
        speed: 1.0,
        // the real-engine QA suite: WAV input through the installed runtime and models
        real_engine: real_test(),
    });
    let svc = Service::new(
        Arc::new(ShellHost {
            app: app.clone(),
            test: test_dir.is_some(),
        }),
        Config {
            root: data_dir.join("voice"),
            worker: s_voice::worker::Client::sibling(),
            test,
            worker_memory: WORKER_MEMORY,
        },
        settings,
    );
    Arc::new(Voice {
        svc,
        test_dir: test_dir.map(Path::to_path_buf),
        install_plans: Confirmations::new(Duration::from_secs(300)),
        remove_plans: Confirmations::new(Duration::from_secs(120)),
        cloud_plans: Confirmations::new(Duration::from_secs(120)),
        job: Mutex::new(None),
        holding: AtomicBool::new(false),
        pending: Mutex::new(None),
    })
}

/// Unit tests of other modules: a voice service that never opens anything.
#[cfg(test)]
pub fn inert() -> Arc<Voice> {
    struct Null;
    impl Host for Null {
        fn status(&self, _: &Status) {}
        fn level(&self, _: &Level) {}
        fn transcript(&self, _: &Transcript) {}
        fn save(&self, _: &VoiceSettings) -> bool {
            false
        }
        fn audit(&self, _: &str, _: &str) {}
    }
    Arc::new(Voice {
        svc: Service::new(
            Arc::new(Null),
            Config {
                root: std::env::temp_dir().join("s-test-voice-inert"),
                worker: None,
                test: None,
                worker_memory: WORKER_MEMORY,
            },
            VoiceSettings::default(),
        ),
        test_dir: None,
        install_plans: Confirmations::new(Duration::from_secs(1)),
        remove_plans: Confirmations::new(Duration::from_secs(1)),
        cloud_plans: Confirmations::new(Duration::from_secs(1)),
        job: Mutex::new(None),
        holding: AtomicBool::new(false),
        pending: Mutex::new(None),
    })
}

fn lockm<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

fn refused(r: StartRefusal) -> SError {
    let (code, key) = match r {
        StartRefusal::Disabled => (ErrorCode::Unavailable, "voi.e.disabled"),
        StartRefusal::Busy => (ErrorCode::Unavailable, "voi.e.busy"),
        StartRefusal::NoModel => (ErrorCode::Unavailable, "voi.e.noModel"),
        StartRefusal::NoKey => (ErrorCode::Unavailable, "voi.e.cloudKey"),
        StartRefusal::NoWorker => (ErrorCode::Unavailable, "voi.e.worker"),
        StartRefusal::Permission => (ErrorCode::PermissionRequired, "voi.e.permission"),
        StartRefusal::Fullscreen => (ErrorCode::Unavailable, "voi.e.fullscreen"),
    };
    SError::new(code, key)
}

fn stale() -> SError {
    SError::new(ErrorCode::ConfirmationInvalid, "voi.e.stale")
}

fn session_ok(id: u32) -> Result<u32, SError> {
    if id == 0 || id > 1_000_000_000 {
        return Err(SError::invalid("voi.e.session", "session"));
    }
    Ok(id)
}

fn item(id: &str) -> Result<&'static Item, SError> {
    if id.len() > 64 {
        return Err(SError::invalid("voi.e.item", "id"));
    }
    catalog::find(id).ok_or_else(|| SError::new(ErrorCode::NotFound, "voi.e.item"))
}

fn install_err(e: InstallError) -> &'static str {
    match e {
        InstallError::NotInCatalog => "voi.e.item",
        InstallError::NeedsRuntime => "voi.e.needsRuntime",
        InstallError::Fetch(_) => "voi.e.download",
        InstallError::Integrity => "voi.e.integrity",
        InstallError::Archive => "voi.e.archive",
        InstallError::Io => "voi.e.io",
        InstallError::Cancelled => "voi.i.installCancelled",
        InstallError::Unsupported => "voi.e.unsupported",
    }
}

// ── views ──

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VoiceView {
    pub status: Status,
    pub settings: VoiceSettings,
    /// the global Push-to-Talk shortcut lives with S's other shortcuts (Settings → Desktop)
    pub shortcut: String,
    /// a spoken "yes" never decides an approval (always false; shown in the UI)
    pub spoken_approval: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VoiceDevices {
    pub mics: Vec<VoiceMic>,
    /// Windows' microphone privacy setting as S reads it (S never changes it)
    pub permission: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VoiceMic {
    pub id: String,
    pub name: String,
    pub default: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VoiceTtsVoice {
    pub id: String,
    pub name: String,
    pub language: String,
    pub gender: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VoiceModel {
    pub item: Item,
    pub size: f64,
    /// bytes on disk when installed and intact
    pub installed: Option<f64>,
    pub installing: Option<Progress>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VoiceInstallPlan {
    pub token: String,
    pub item: Item,
    pub size: f64,
    /// the runtime will be needed first (not installed)
    pub needs_runtime: bool,
    pub hosts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VoiceCloudPlan {
    pub token: String,
    pub host: String,
    pub model: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VoiceRemovePlan {
    pub token: String,
    pub item: Item,
    pub bytes: f64,
    /// removing it stops speech recognition / the wake word until something else is installed
    pub in_use: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VoiceInstallEvent {
    pub id: String,
    pub progress: Option<Progress>,
    /// final outcome: "ok" or an i18n key
    pub done: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum VoiceStartFrom {
    /// the microphone button (Assistant, Island, S Command)
    Button,
    /// microphone test in Settings (levels only, nothing recognised)
    MicTest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum VoiceStep {
    Thinking,
    AwaitingApproval,
    Completed,
}

fn voice(st: &AppState) -> &Arc<Voice> {
    &st.voice
}

// ── READ_ONLY ──

#[tauri::command]
#[specta::specta]
pub fn voice_get_status(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<VoiceView, SError> {
    crate::desktop_cmd::only(&window, &[MAIN])?;
    Ok(view(&state))
}

fn view(state: &AppState) -> VoiceView {
    let v = voice(state);
    VoiceView {
        status: v.svc.status(),
        settings: v.svc.settings(),
        shortcut: state.desktop.settings().shortcuts.voice,
        spoken_approval: s_voice::policy::spoken_approval_allowed(),
    }
}

#[tauri::command]
#[specta::specta]
pub async fn voice_list_devices(window: tauri::Window) -> Result<VoiceDevices, SError> {
    crate::desktop_cmd::only(&window, &[MAIN])?;
    tauri::async_runtime::spawn_blocking(|| {
        #[cfg(windows)]
        {
            use s_voice::win::devices::{Permission, list, permission};
            VoiceDevices {
                mics: list()
                    .into_iter()
                    .map(|m| VoiceMic {
                        id: m.id,
                        name: m.name,
                        default: m.default,
                    })
                    .collect(),
                permission: match permission() {
                    Permission::Allowed => "allowed",
                    Permission::DeniedBySystem => "deniedBySystem",
                    Permission::DeniedForUser => "deniedForUser",
                    Permission::DeniedForDesktopApps => "deniedForDesktopApps",
                    Permission::Unknown => "unknown",
                }
                .into(),
            }
        }
        #[cfg(not(windows))]
        VoiceDevices {
            mics: Vec::new(),
            permission: "unknown".into(),
        }
    })
    .await
    .map_err(|_| SError::internal("errors.system.worker"))
}

#[tauri::command]
#[specta::specta]
pub async fn voice_list_voices(window: tauri::Window) -> Result<Vec<VoiceTtsVoice>, SError> {
    crate::desktop_cmd::only(&window, &[MAIN])?;
    tauri::async_runtime::spawn_blocking(|| {
        #[cfg(windows)]
        {
            s_voice::win::tts::voices()
                .into_iter()
                .map(|v| VoiceTtsVoice {
                    id: v.id,
                    name: v.name,
                    language: v.language,
                    gender: v.gender,
                })
                .collect()
        }
        #[cfg(not(windows))]
        Vec::new()
    })
    .await
    .map_err(|_| SError::internal("errors.system.worker"))
}

/// The transcript of the current session, once (the Assistant takes it; a stale one is dropped).
#[tauri::command]
#[specta::specta]
pub fn voice_take_transcript(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<Option<Transcript>, SError> {
    crate::desktop_cmd::only(&window, &[MAIN])?;
    let v = voice(&state);
    let Some(t) = lockm(&v.pending).take() else {
        return Ok(None);
    };
    let s = v.svc.status();
    Ok((s.session == t.session
        && matches!(s.state, VoiceState::TranscriptReview | VoiceState::Thinking))
    .then_some(t))
}

#[tauri::command]
#[specta::specta]
pub fn voice_list_models(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<Vec<VoiceModel>, SError> {
    crate::desktop_cmd::only(&window, &[MAIN])?;
    Ok({
        let v = voice(&state);
        let job = lockm(&v.job);
        catalog::CATALOG
            .iter()
            .map(|it| VoiceModel {
                item: *it,
                size: it.size() as f64,
                installed: v.svc.store().installed(it).map(|b| b as f64),
                installing: job.as_ref().filter(|j| j.id == it.id).map(|j| {
                    j.progress.clone().unwrap_or(Progress {
                        item: it.id.into(),
                        file: 0,
                        files: it.files.len() as u32,
                        done: 0.0,
                        total: it.size() as f64,
                        stage: "download",
                    })
                }),
            })
            .collect()
    })
}

// ── LOW_RISK (S's own state; the microphone opens only on these explicit calls) ──

#[tauri::command]
#[specta::specta]
pub fn voice_set_settings(
    window: tauri::Window,
    state: State<'_, AppState>,
    settings: VoiceSettings,
) -> Result<VoiceView, SError> {
    crate::desktop_cmd::only(&window, &[MAIN])?;
    voice(&state)
        .svc
        .set_settings(settings)
        .map_err(|k| SError::invalid(&k, "settings"))?;
    Ok(view(&state))
}

#[tauri::command]
#[specta::specta]
pub fn voice_start(
    window: tauri::Window,
    state: State<'_, AppState>,
    from: VoiceStartFrom,
) -> Result<Status, SError> {
    crate::desktop_cmd::only(&window, &[MAIN, crate::desktop_cmd::ISLAND])?;
    let origin = match from {
        VoiceStartFrom::Button => Origin::Button,
        VoiceStartFrom::MicTest => Origin::Test,
    };
    voice(&state).svc.start(origin).map_err(refused)
}

#[tauri::command]
#[specta::specta]
pub fn voice_stop(
    window: tauri::Window,
    state: State<'_, AppState>,
    session: u32,
) -> Result<Status, SError> {
    crate::desktop_cmd::only(&window, &[MAIN, crate::desktop_cmd::ISLAND])?;
    voice(&state)
        .svc
        .stop(session_ok(session)?)
        .map_err(|_| stale())
}

#[tauri::command]
#[specta::specta]
pub fn voice_cancel(window: tauri::Window, state: State<'_, AppState>) -> Result<Status, SError> {
    crate::desktop_cmd::only(&window, &[MAIN, crate::desktop_cmd::ISLAND])?;
    Ok({ voice(&state).svc.cancel() })
}

/// The (reviewed) transcript was handed to the Assistant by the UI.
#[tauri::command]
#[specta::specta]
pub fn voice_submitted(
    window: tauri::Window,
    state: State<'_, AppState>,
    session: u32,
) -> Result<Status, SError> {
    crate::desktop_cmd::only(&window, &[MAIN])?;
    voice(&state)
        .svc
        .submitted(session_ok(session)?)
        .map_err(|_| stale())
}

#[tauri::command]
#[specta::specta]
pub fn voice_progress(
    window: tauri::Window,
    state: State<'_, AppState>,
    session: u32,
    step: VoiceStep,
) -> Result<Status, SError> {
    crate::desktop_cmd::only(&window, &[MAIN])?;
    let to = match step {
        VoiceStep::Thinking => VoiceState::Thinking,
        VoiceStep::AwaitingApproval => VoiceState::AwaitingApproval,
        VoiceStep::Completed => VoiceState::Completed,
    };
    voice(&state)
        .svc
        .progress(session_ok(session)?, to)
        .map_err(|_| stale())
}

/// Speak an Assistant reply of a voice session (`session` 0 = not part of a session). Plain text only.
#[tauri::command]
#[specta::specta]
pub fn voice_speak(
    window: tauri::Window,
    state: State<'_, AppState>,
    session: u32,
    text: String,
    lang: String,
) -> Result<Status, SError> {
    crate::desktop_cmd::only(&window, &[MAIN])?;
    if text.trim().is_empty() || text.chars().count() > 8000 {
        return Err(SError::invalid("voi.e.ttsText", "text"));
    }
    if !matches!(lang.as_str(), "tr" | "en") {
        return Err(SError::invalid("voi.e.lang", "lang"));
    }
    if session > 1_000_000_000 {
        return Err(SError::invalid("voi.e.session", "session"));
    }
    voice(&state)
        .svc
        .speak(session, &text, &lang)
        .map_err(|k| SError::new(ErrorCode::Unavailable, &k))
}

/// The voice test in Settings: a fixed sentence in the chosen language.
#[tauri::command]
#[specta::specta]
pub fn voice_test_voice(
    window: tauri::Window,
    state: State<'_, AppState>,
    lang: String,
) -> Result<Status, SError> {
    crate::desktop_cmd::only(&window, &[MAIN])?;
    let text = match lang.as_str() {
        "tr" => "Merhaba, ben S. Sesli yanıtlar böyle duyulacak.",
        "en" => "Hello, I am S. This is how spoken replies will sound.",
        _ => return Err(SError::invalid("voi.e.lang", "lang")),
    };
    voice(&state)
        .svc
        .speak(0, text, &lang)
        .map_err(|k| SError::new(ErrorCode::Unavailable, &k))
}

#[tauri::command]
#[specta::specta]
pub fn voice_stop_speaking(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<Status, SError> {
    crate::desktop_cmd::only(&window, &[MAIN, crate::desktop_cmd::ISLAND])?;
    Ok({ voice(&state).svc.stop_speaking() })
}

#[tauri::command]
#[specta::specta]
pub fn voice_replay(window: tauri::Window, state: State<'_, AppState>) -> Result<Status, SError> {
    crate::desktop_cmd::only(&window, &[MAIN])?;
    voice(&state)
        .svc
        .replay()
        .map_err(|k| SError::new(ErrorCode::Unavailable, &k))
}

#[tauri::command]
#[specta::specta]
pub fn voice_cancel_install(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<(), SError> {
    crate::desktop_cmd::only(&window, &[MAIN])?;
    if let Some(j) = lockm(&voice(&state).job).as_ref() {
        j.cancel.store(true, Ordering::SeqCst);
    }
    Ok(())
}

// ── CONFIRMATION_REQUIRED (network download / deleting S's model files / sending speech to a provider) ──

/// External recognition: what would be sent where. Changes nothing.
#[tauri::command]
#[specta::specta]
pub fn voice_plan_cloud(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<VoiceCloudPlan, SError> {
    crate::desktop_cmd::only(&window, &[MAIN])?;
    let v = voice(&state);
    if !v.svc.status().cloud_ready {
        return Err(SError::new(ErrorCode::Unavailable, "voi.e.cloudKey"));
    }
    Ok(VoiceCloudPlan {
        token: v.cloud_plans.issue(()),
        host: s_assistant::transcribe::HOST.into(),
        model: s_assistant::transcribe::MODEL.into(),
    })
}

#[tauri::command]
#[specta::specta]
pub fn voice_execute_cloud(
    window: tauri::Window,
    state: State<'_, AppState>,
    token: String,
) -> Result<VoiceView, SError> {
    crate::desktop_cmd::only(&window, &[MAIN])?;
    let v = voice(&state);
    v.cloud_plans
        .take(&token)
        .map_err(|_| SError::new(ErrorCode::ConfirmationInvalid, "voi.e.token"))?;
    v.svc
        .allow_cloud()
        .map_err(|k| SError::new(ErrorCode::Unavailable, &k))?;
    Ok(view(&state))
}

#[tauri::command]
#[specta::specta]
pub fn voice_plan_install(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: String,
) -> Result<VoiceInstallPlan, SError> {
    crate::desktop_cmd::only(&window, &[MAIN])?;
    let it = item(&id)?;
    let v = voice(&state);
    if v.svc.store().installed(it).is_some() {
        return Err(SError::new(ErrorCode::InvalidInput, "voi.e.installed"));
    }
    let mut hosts: Vec<String> = it
        .files
        .iter()
        .filter_map(|f| f.url.strip_prefix("https://")?.split('/').next())
        .map(str::to_string)
        .collect();
    hosts.dedup();
    Ok(VoiceInstallPlan {
        token: v.install_plans.issue(InstallPlanData { id: it.id }),
        item: *it,
        size: it.size() as f64,
        needs_runtime: it.needs_runtime && !v.svc.store().runtime_ready(),
        hosts,
    })
}

#[tauri::command]
#[specta::specta]
pub fn voice_execute_install(
    window: tauri::Window,
    app: AppHandle,
    state: State<'_, AppState>,
    token: String,
) -> Result<(), SError> {
    crate::desktop_cmd::only(&window, &[MAIN])?;
    let v = voice(&state).clone();
    let plan = v
        .install_plans
        .take(&token)
        .map_err(|_| SError::new(ErrorCode::ConfirmationInvalid, "voi.e.token"))?;
    let it =
        catalog::find(plan.id).ok_or_else(|| SError::new(ErrorCode::NotFound, "voi.e.item"))?;
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut j = lockm(&v.job);
        if j.is_some() {
            return Err(SError::new(ErrorCode::Unavailable, "voi.e.installBusy"));
        }
        *j = Some(Job {
            id: it.id,
            cancel: cancel.clone(),
            progress: None,
        });
    }
    state.audit.record("voice.install", it.id, "approved");
    let audit = state.audit.clone();
    std::thread::Builder::new()
        .name("s-voice-install".into())
        .spawn(move || {
            let fetch: Box<dyn Fetch> = match &v.test_dir {
                Some(d) if !real_test() => Box::new(TestFetch(d.join("voice-fetch.bin"))),
                _ => Box::new(Https),
            };
            let mut last = std::time::Instant::now();
            let r = v
                .svc
                .store()
                .install(it, fetch.as_ref(), &cancel, &mut |p| {
                    if let Some(j) = lockm(&v.job).as_mut() {
                        j.progress = Some(p.clone());
                    }
                    if last.elapsed() >= Duration::from_millis(150) || p.stage != "download" {
                        last = std::time::Instant::now();
                        let _ = app.emit_to(
                            MAIN,
                            EV_INSTALL,
                            VoiceInstallEvent {
                                id: it.id.into(),
                                progress: Some(p),
                                done: None,
                            },
                        );
                    }
                });
            lockm(&v.job).take();
            let done = match r {
                Ok(_) => "ok".to_string(),
                Err(e) => install_err(e).to_string(),
            };
            audit.record("voice.install", it.id, &done);
            let _ = app.emit_to(
                MAIN,
                EV_INSTALL,
                VoiceInstallEvent {
                    id: it.id.into(),
                    progress: None,
                    done: Some(done),
                },
            );
            v.svc.notify();
        })
        .map_err(|_| SError::internal("errors.system.worker"))?;
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn voice_plan_remove(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: String,
) -> Result<VoiceRemovePlan, SError> {
    crate::desktop_cmd::only(&window, &[MAIN])?;
    let it = item(&id)?;
    let v = voice(&state);
    let bytes = v.svc.store().bytes(it);
    if bytes == 0 {
        return Err(SError::new(ErrorCode::NotFound, "voi.e.notInstalled"));
    }
    let s = v.svc.settings();
    let in_use = s.stt_model.as_deref() == Some(it.id)
        || it.kind == catalog::Kind::Runtime
        || (it.kind == catalog::Kind::Kws && s.wake.enabled);
    Ok(VoiceRemovePlan {
        token: v.remove_plans.issue(RemovePlanData { id: it.id }),
        item: *it,
        bytes: bytes as f64,
        in_use,
    })
}

#[tauri::command]
#[specta::specta]
pub fn voice_execute_remove(
    window: tauri::Window,
    state: State<'_, AppState>,
    token: String,
) -> Result<f64, SError> {
    crate::desktop_cmd::only(&window, &[MAIN])?;
    let v = voice(&state);
    let plan = v
        .remove_plans
        .take(&token)
        .map_err(|_| SError::new(ErrorCode::ConfirmationInvalid, "voi.e.token"))?;
    let it =
        catalog::find(plan.id).ok_or_else(|| SError::new(ErrorCode::NotFound, "voi.e.item"))?;
    if lockm(&v.job).as_ref().is_some_and(|j| j.id == it.id) {
        return Err(SError::new(ErrorCode::Unavailable, "voi.e.installBusy"));
    }
    // the helper may hold the files open: it is unloaded first
    v.svc.unload();
    let r = v.svc.store().remove(it);
    state.audit.record(
        "voice.remove",
        it.id,
        if r.is_ok() { "ok" } else { "failed" },
    );
    v.svc.notify();
    r.map(|b| b as f64)
        .map_err(|e| SError::new(ErrorCode::Unavailable, install_err(e)))
}

// ── global Push-to-Talk (Phase 13 shortcut registry; no keyboard hook) ──

/// The registered voice shortcut was pressed.
pub fn on_hotkey(app: &AppHandle) {
    let Some(st) = app.try_state::<AppState>() else {
        return;
    };
    if !st.modules.usable("voice") {
        return;
    }
    let v = st.voice.clone();
    let s = v.svc.settings();
    let status = v.svc.status();
    // Toggle: a second press ends the utterance
    if status.state == VoiceState::Listening && status.origin == Some(Origin::Shortcut) {
        if s.ptt == s_voice::model::PttMode::Toggle {
            let _ = v.svc.stop(status.session);
        }
        return;
    }
    if status.state.busy() {
        return;
    }
    // the transcript is delivered to the Assistant in the main window
    crate::lifecycle::show_main(app, Some(crate::desktop_cmd::assistant_route()));
    let Ok(started) = v.svc.start(Origin::Shortcut) else {
        return;
    };
    if s.ptt != s_voice::model::PttMode::Hold {
        return;
    }
    // Hold: watch only the shortcut's own key until it is released (GetAsyncKeyState of that one key while the
    // session listens — not a keyboard hook, nothing else is read)
    let spec = st.desktop.settings().shortcuts.voice;
    let Ok(k) = s_island::keys::parse(&spec) else {
        return;
    };
    if v.holding.swap(true, Ordering::SeqCst) {
        return;
    }
    let id = started.session;
    let vk = k.vk();
    std::thread::spawn(move || {
        #[cfg(windows)]
        {
            use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
            loop {
                std::thread::sleep(Duration::from_millis(30));
                let st = v.svc.status();
                if st.session != id || st.state != VoiceState::Listening {
                    break;
                }
                // SAFETY: reads the up/down state of one virtual key
                let down = unsafe { GetAsyncKeyState(vk as i32) } as u16 & 0x8000 != 0;
                if !down {
                    let _ = v.svc.stop(id);
                    break;
                }
            }
        }
        #[cfg(not(windows))]
        let _ = (vk, id);
        v.holding.store(false, Ordering::SeqCst);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refusals_map_to_voice_keys() {
        for r in [
            StartRefusal::Disabled,
            StartRefusal::Busy,
            StartRefusal::NoModel,
            StartRefusal::NoWorker,
            StartRefusal::Permission,
            StartRefusal::Fullscreen,
        ] {
            assert!(refused(r).message_key.starts_with("voi.e."));
        }
        assert_eq!(
            refused(StartRefusal::Permission).code,
            ErrorCode::PermissionRequired
        );
    }

    #[test]
    fn input_validation() {
        assert!(session_ok(0).is_err());
        assert!(session_ok(2_000_000_000).is_err());
        assert!(session_ok(5).is_ok());
        assert!(item("../../etc").is_err());
        assert!(item(&"x".repeat(100)).is_err());
        assert!(item("whisper-small").is_ok());
        for e in [
            InstallError::NotInCatalog,
            InstallError::NeedsRuntime,
            InstallError::Integrity,
            InstallError::Archive,
            InstallError::Io,
            InstallError::Unsupported,
        ] {
            assert!(install_err(e).starts_with("voi.e."));
        }
    }
}
