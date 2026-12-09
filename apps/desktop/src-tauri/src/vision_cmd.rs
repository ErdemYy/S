//! Phase 23 IPC shell for S Vision (ADR-0034/0035). Rules live in `s-vision` (image, redaction, text recognition, history),
//! `s-control` (the one frame) and `s-assistant` (the approved request). This file checks the calling window and the
//! input form, joins the three and tells the Island which step is running.
//!
//! - A capture happens only inside `vision_capture` (main window) or after the user finished the visible selector.
//! - Nothing leaves S except through `vision_execute_analysis` with the token of a plan the user saw.
//! - Voice, the Assistant, automations and remote devices have no path to these commands.
use crate::desktop_cmd::{ISLAND, only};
use crate::lifecycle::{MAIN, show_main};
use crate::state::{AppState, lock};
use s_assistant::AsstError;
use s_assistant::model::{ProviderId, Usage};
use s_assistant::net::{Cancel, Loopback, Transport};
use s_assistant::provider::ImagePart;
use s_assistant::visual::{VisualImage, VisualModel, VisualPlan, VisualRequest, VisualSupport};
use s_control::os::FrameTarget;
use s_core::{ErrorCode, SError};
use s_island::notify::NoticeKind;
use s_security::confirm::Confirmations;
use s_vision::engine::{NewImage, Payload, Vision};
use s_vision::img::{Encoded, Image};
use s_vision::model::*;
use s_vision::ocr::{Recognizer, WindowsOcr};
use s_vision::prompt;
use s_vision::region::{self, Area, RegionError};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

pub const EV_CHANGED: &str = "vision://changed";
/// How long an image stays in memory after the user left the Studio.
const AWAY: Duration = Duration::from_secs(300);
const MAX_ACTIVITY: usize = 20;

pub struct Vis {
    pub engine: Arc<Vision>,
    run: Mutex<Run>,
    clears: Confirmations<()>,
    /// what happened since S started: kind, time and outcome only (Activity Center)
    log: Mutex<VecDeque<VisEvent>>,
    test: bool,
}
#[derive(Default)]
struct Run {
    /// prepared, waiting for the user
    plan: Option<Prepared>,
    cancel: Option<Cancel>,
    answer: Option<Answer>,
}
struct Prepared {
    token: String,
    analysis: Analysis,
    image: Option<(String, u32)>,
    sha: Option<String>,
    project: Option<String>,
    ocr: Option<String>,
    source: SourceKind,
    label: String,
    external: bool,
    provider: ProviderId,
    model: String,
}

#[derive(Debug, Clone)]
pub struct VisEvent {
    pub at: f64,
    /// text | analysis | failed
    pub kind: &'static str,
    /// where it ran: "S" or the provider id
    pub by: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VisAnswer")]
pub struct Answer {
    pub analysis: Analysis,
    pub text: String,
    pub done: bool,
    pub error: Option<String>,
    pub truncated: bool,
    pub provider: ProviderId,
    pub model: String,
    pub external: bool,
    pub usage: Usage,
    /// the image and revision it talks about (None = text only)
    pub image: Option<String>,
    pub rev: u32,
    pub project_id: Option<String>,
    pub record: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VisStatus")]
pub struct Status {
    pub settings: Settings,
    pub phase: Phase,
    pub image: Option<ImageInfo>,
    pub ocr: Option<OcrResult>,
    pub answer: Option<Answer>,
    /// the isolated decoder is installed next to S
    pub can_open: bool,
    /// longest sides and limits shown before a file is opened
    pub max_file_mb: u32,
    pub max_megapixels: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VisDisplay")]
pub struct DisplayRow {
    pub key: String,
    pub index: u32,
    pub primary: bool,
    pub w: i32,
    pub h: i32,
    pub dpi: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VisWindow")]
pub struct WindowInfo {
    pub key: String,
    /// program file name; titles are not read
    pub app: String,
    pub minimized: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VisSources")]
pub struct Sources {
    pub displays: Vec<DisplayRow>,
    pub windows: Vec<WindowInfo>,
    pub ocr: OcrCaps,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase", tag = "kind", deny_unknown_fields)]
#[serde(rename = "VisTarget")]
pub enum Target {
    Display { key: String },
    Window { key: String },
}

/// What the Studio shows after the selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VisNext")]
pub enum Next {
    Review,
    Text,
    Ask,
}
impl Next {
    fn route(self) -> &'static str {
        match self {
            Next::Review => "#/vision/image",
            Next::Text => "#/vision/text/read",
            Next::Ask => "#/vision/ask",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VisPicture")]
pub struct Picture {
    /// data: URL
    pub url: String,
    pub w: u32,
    pub h: u32,
    pub bytes: u32,
    pub mime: String,
    pub sha256: String,
    pub redactions: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "VisAsk")]
pub struct Ask {
    /// None = text only
    pub image: Option<String>,
    pub rev: u32,
    pub analysis: Analysis,
    pub question: String,
    /// recognised or selected text to include (exactly this text)
    pub text: Option<String>,
    pub project_id: Option<String>,
    pub lang: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VisPlan")]
pub struct Plan {
    pub request: VisualPlan,
    /// both texts exactly as they are sent
    pub system: String,
    pub prompt: String,
    pub picture: Option<Picture>,
    pub has_ocr: bool,
    pub project: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase", tag = "kind", content = "id")]
#[serde(rename = "VisLink")]
pub enum Link {
    Project(Option<String>),
    Note(String),
    Task(String),
}
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VisHistory")]
pub struct History {
    pub records: Vec<Record>,
    pub image_bytes: f64,
}

pub fn build(dir: &Path, test: bool) -> Vis {
    Vis {
        engine: Arc::new(Vision::new(
            dir,
            Arc::new(WindowsOcr) as Arc<dyn Recognizer>,
            s_vision::helper::Helper::sibling(),
        )),
        run: Mutex::default(),
        clears: Confirmations::new(Duration::from_secs(120)),
        log: Mutex::default(),
        test,
    }
}
#[cfg(test)]
pub fn inert() -> Vis {
    build(&std::env::temp_dir().join("s-test-vision-none"), true)
}

impl Vis {
    /// The module was switched off or S ends.
    pub fn stop(&self) {
        cancel_all(self);
        self.engine.release();
        lock(&self.run).answer = None;
    }
    pub fn events(&self) -> Vec<VisEvent> {
        lock(&self.log).iter().cloned().collect()
    }
    fn note(&self, kind: &'static str, by: &str) {
        let mut l = lock(&self.log);
        if l.len() == MAX_ACTIVITY {
            l.pop_front();
        }
        l.push_back(VisEvent {
            at: s_persistence::now_ms() as f64,
            kind,
            by: by.into(),
        });
    }
    /// Test mode: an external provider is a synthetic server on this computer, or nothing at all.
    fn via(&self, external: bool) -> Result<Option<Loopback>, SError> {
        if !self.test || !external {
            return Ok(None);
        }
        std::env::var("S_TEST_VISION_PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .filter(|p| *p >= 1024)
            .map(|port| Some(Loopback { port }))
            .ok_or_else(|| SError::unavailable("errors.vision.testOnly"))
    }
}

/// What the Island may know: the step, never a picture or text.
pub fn brief(st: &AppState) -> Option<Phase> {
    (st.modules.usable("vision") && st.vision.engine.settings().enabled)
        .then(|| st.vision.engine.phase())
}

fn changed(app: &AppHandle) {
    let _ = app.emit_to(MAIN, EV_CHANGED, ());
    if let Some(st) = app.try_state::<AppState>() {
        st.desktop.refresh();
    }
}
fn asst(e: AsstError) -> SError {
    let code = match e {
        AsstError::Confirm | AsstError::Changed | AsstError::Expired => {
            ErrorCode::ConfirmationInvalid
        }
        AsstError::Invalid(_) | AsstError::NoModel => ErrorCode::InvalidInput,
        AsstError::NoKey => ErrorCode::PermissionRequired,
        _ => ErrorCode::Unavailable,
    };
    SError::new(code, e.key())
}
fn ctl(e: s_control::CtlError) -> SError {
    use s_control::CtlError as C;
    let key = match &e {
        C::Unsupported(k) if k == "ctl.r.protected" => "errors.vision.protected",
        C::Unsupported(k) if k == "ctl.r.secureDesktop" => "errors.vision.secureDesktop",
        C::Unsupported(k) if k == "ctl.r.minimized" => "errors.vision.minimized",
        C::Stale | C::NotFound | C::Invalid(_) => "errors.vision.gone",
        _ => "errors.vision.capture",
    };
    SError::unavailable(key)
}
async fn work<T: Send + 'static>(
    window: &tauri::Window,
    f: impl FnOnce(&AppHandle, &AppState) -> Result<T, SError> + Send + 'static,
) -> Result<T, SError> {
    only(window, &[MAIN])?;
    let h = window.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || f(&h, &h.state::<AppState>()))
        .await
        .map_err(|_| SError::internal("errors.system.worker"))?
}
fn hex_id(id: &str) -> Result<(), SError> {
    if s_vision::history::valid_id(id) {
        Ok(())
    } else {
        Err(SError::invalid("errors.input.invalid", "id"))
    }
}
fn data_url(mime: &'static str, b: &[u8]) -> String {
    format!("data:{mime};base64,{}", ImagePart::new(mime, b).data)
}
fn picture(f: &Encoded, sha: &str, redactions: u32) -> Picture {
    Picture {
        url: data_url(f.mime, &f.bytes),
        w: f.w,
        h: f.h,
        bytes: f.bytes.len() as u32,
        mime: f.mime.into(),
        sha256: sha.into(),
        redactions,
    }
}
fn status(st: &AppState) -> Status {
    let e = &st.vision.engine;
    Status {
        settings: e.settings(),
        phase: e.phase(),
        image: e.info(),
        ocr: e.ocr_result(),
        answer: lock(&st.vision.run).answer.clone(),
        can_open: e.can_open_files(),
        max_file_mb: (s_vision::decode::MAX_INPUT / 1024 / 1024) as u32,
        max_megapixels: (s_vision::decode::MAX_PIXELS / 1_000_000) as u32,
    }
}
fn lang(st: &AppState) -> String {
    s_core::prefs::lang(&lock(&st.prefs)).to_owned()
}

// ── state ──

#[tauri::command]
#[specta::specta]
pub async fn vision_get_status(window: tauri::Window) -> Result<Status, SError> {
    work(&window, |_, st| Ok(status(st))).await
}

#[tauri::command]
#[specta::specta]
pub async fn vision_set_settings(
    window: tauri::Window,
    settings: Settings,
) -> Result<Status, SError> {
    work(&window, move |app, st| {
        if let Some(p) = &settings.provider
            && ProviderId::parse(p).is_none_or(|p| p == ProviderId::Local)
        {
            return Err(SError::invalid("errors.vision.settings", "provider"));
        }
        let was = st.vision.engine.settings();
        if was.enabled && !settings.enabled {
            cancel_all(&st.vision);
            lock(&st.vision.run).answer = None;
        }
        let now = st.vision.engine.set_settings(settings)?;
        if was.enabled != now.enabled {
            st.audit.record(
                "vision.switch",
                "vision",
                if now.enabled { "on" } else { "off" },
            );
        }
        st.atlas.invalidate();
        changed(app);
        Ok(status(st))
    })
    .await
}

/// Displays, window owners and recognisers, read when the Studio asks. Takes no picture.
#[tauri::command]
#[specta::specta]
pub async fn vision_list_sources(window: tauri::Window) -> Result<Sources, SError> {
    work(&window, |_, st| {
        st.vision.engine.require_on()?;
        let mut windows: Vec<WindowInfo> = st
            .control
            .engine
            .os()
            .windows()
            .into_iter()
            .map(|w| WindowInfo {
                key: w.key,
                app: w.app,
                minimized: w.state == s_window::WinState::Minimized,
            })
            .collect();
        windows.sort_by_key(|w| (w.minimized, w.app.to_lowercase()));
        windows.truncate(100);
        Ok(Sources {
            displays: s_window::monitors()
                .into_iter()
                .map(|m| DisplayRow {
                    key: m.key,
                    index: m.index,
                    primary: m.primary,
                    w: m.bounds.w,
                    h: m.bounds.h,
                    dpi: m.dpi,
                })
                .collect(),
            windows,
            ocr: st.vision.engine.ocr_caps(),
        })
    })
    .await
}

/// The Studio was opened or closed: after a while away the image is freed.
#[tauri::command]
#[specta::specta]
pub fn vision_visit(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    open: bool,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    left(window.app_handle(), &state, open);
    Ok(())
}
pub fn left(app: &AppHandle, st: &AppState, open: bool) {
    let n = st.vision.engine.visit();
    if open || st.vision.engine.info().is_none() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(AWAY).await;
        if let Some(st) = app.try_state::<AppState>()
            && st.vision.engine.release_if_away(n)
        {
            lock(&st.vision.run).answer = None;
            changed(&app);
        }
    });
}

// ── capture ──

/// S's main window is out of the way while this exists, if the user wants that.
struct Aside(Option<AppHandle>);
impl Aside {
    fn new(app: &AppHandle, st: &AppState) -> Aside {
        let w = app
            .get_webview_window(MAIN)
            .filter(|w| st.vision.engine.settings().hide_s && !w.is_minimized().unwrap_or(true));
        if let Some(w) = &w
            && w.minimize().is_ok()
        {
            // the minimise animation
            std::thread::sleep(Duration::from_millis(350));
            return Aside(Some(app.clone()));
        }
        Aside(None)
    }
}
impl Drop for Aside {
    fn drop(&mut self) {
        if let Some(w) = self.0.as_ref().and_then(|a| a.get_webview_window(MAIN)) {
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
    }
}

fn take(
    st: &AppState,
    t: FrameTarget,
    source: SourceKind,
    label: String,
) -> Result<ImageInfo, SError> {
    let f = st.control.engine.capture_frame(&t).map_err(ctl)?;
    let image = Image::from_bgra(f.w, f.h, f.bgra)
        .ok_or_else(|| SError::unavailable("errors.vision.tooLarge"))?;
    let i = st.vision.engine.load(NewImage {
        image,
        source,
        label,
        protected: f.protected,
        synthetic: f.synthetic,
    });
    lock(&st.vision.run).answer = None;
    // the kind of source only
    st.audit.record(
        "vision.capture",
        "vision",
        &format!("{source:?}").to_lowercase(),
    );
    Ok(i)
}

#[tauri::command]
#[specta::specta]
pub async fn vision_capture(window: tauri::Window, target: Target) -> Result<ImageInfo, SError> {
    work(&window, move |app, st| {
        let e = &st.vision.engine;
        // refused before anything about the screen is looked up
        e.require_on()?;
        let (t, source, label) = match &target {
            Target::Display { key } => {
                let m = s_window::monitors()
                    .into_iter()
                    .find(|m| &m.key == key)
                    .ok_or_else(|| SError::unavailable("errors.vision.gone"))?;
                (
                    FrameTarget::Display(m.key),
                    SourceKind::Display,
                    format!("{} × {}", m.bounds.w, m.bounds.h),
                )
            }
            Target::Window { key } => {
                let w = st
                    .control
                    .engine
                    .os()
                    .windows()
                    .into_iter()
                    .find(|w| &w.key == key)
                    .ok_or_else(|| SError::unavailable("errors.vision.gone"))?;
                (FrameTarget::Window(w.key), SourceKind::Window, w.app)
            }
        };
        e.begin(Phase::Capturing)?;
        changed(app);
        let r = {
            let _aside = (source == SourceKind::Display).then(|| Aside::new(app, st));
            take(st, t, source, label)
        };
        if r.is_err() {
            e.set_phase(Phase::Error);
        }
        changed(app);
        r
    })
    .await
}

/// Opens the visible selector and returns at once; the Studio opens when the user finished.
#[tauri::command]
#[specta::specta]
pub fn vision_select_region(window: tauri::Window, next: Next) -> Result<(), SError> {
    only(&window, &[MAIN, ISLAND])?;
    select(window.app_handle(), next)
}
fn select(app: &AppHandle, next: Next) -> Result<(), SError> {
    let st = app.state::<AppState>();
    if !st.modules.usable("vision") {
        return Err(crate::modules_cmd::off_error());
    }
    st.vision.engine.begin(Phase::Capturing)?;
    changed(app);
    let h = app.clone();
    let spawned = std::thread::Builder::new()
        .name("s-vision-region".into())
        .spawn(move || {
            let st = h.state::<AppState>();
            let hint = if lang(&st) == "en" {
                "Drag to select · Enter: this screen · Esc: cancel · Space and arrow keys: keyboard"
            } else {
                "Alanı sürükleyerek seçin · Enter: bu ekran · Esc: iptal · Boşluk ve ok tuşları: klavye"
            };
            let aside = Aside::new(&h, &st);
            let r = match region::select(hint) {
                Ok(Some(Area { x, y, w, h: t })) => take(
                    &st,
                    FrameTarget::Region { x, y, w, h: t },
                    SourceKind::Region,
                    format!("{w} × {t}"),
                )
                .map(Some),
                Ok(None) => Ok(None),
                Err(RegionError::Fullscreen) => {
                    Err(SError::unavailable("errors.vision.fullscreen"))
                }
                Err(_) => Err(SError::unavailable("errors.vision.capture")),
            };
            drop(aside);
            match r {
                Ok(Some(_)) => show_main(&h, Some(next.route())),
                Ok(None) => st.vision.engine.set_phase(Phase::Cancelled),
                Err(e) => {
                    st.vision.engine.set_phase(Phase::Error);
                    st.desktop
                        .control_notice(NoticeKind::VisionFailed, &e.message_key, "", None);
                    let _ = h.emit_to(MAIN, "vision://error", &e.message_key);
                }
            }
            changed(&h);
        });
    if spawned.is_err() {
        st.vision.engine.set_phase(Phase::Error);
        return Err(SError::internal("errors.system.worker"));
    }
    Ok(())
}

/// A global shortcut. Each one leads to something visible; with Vision off it only opens its page.
pub fn on_hotkey(app: &AppHandle, a: s_island::settings::ShortcutAction) {
    use s_island::settings::ShortcutAction as A;
    let st = app.state::<AppState>();
    let on = st.modules.usable("vision") && st.vision.engine.settings().enabled;
    let next = match a {
        A::VisionRegion => Next::Review,
        A::VisionText => Next::Text,
        A::VisionAsk if st.vision.engine.info().is_none() => Next::Ask,
        A::VisionAsk => return show_main(app, Some(Next::Ask.route())),
        _ => return show_main(app, Some("#/vision")),
    };
    if !on || select(app, next).is_err() {
        show_main(app, Some("#/vision"));
    }
}

/// The Windows file dialog; the frontend cannot name a file.
#[tauri::command]
#[specta::specta]
pub async fn vision_open_file(window: tauri::Window) -> Result<Option<ImageInfo>, SError> {
    let owner = window.hwnd().ok().map(|h| h.0 as isize);
    work(&window, move |app, st| {
        st.vision.engine.require_on()?;
        let title = if lang(st) == "en" {
            "Choose an image"
        } else {
            "Görüntü seçin"
        };
        let Some(p) = crate::picker::pick_image(owner, title)
            .map_err(|_| SError::unavailable("errors.vision.open"))?
        else {
            return Ok(None);
        };
        let bytes = read_file(&p)?;
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let r = st.vision.engine.open(bytes, &name);
        if r.is_ok() {
            lock(&st.vision.run).answer = None;
        }
        changed(app);
        r.map(Some)
    })
    .await
}
/// Reads a chosen file: a regular local file within the limit, never through a link.
fn read_file(p: &Path) -> Result<Vec<u8>, SError> {
    use std::io::Read;
    let bad = || SError::unavailable("errors.vision.open");
    let m = std::fs::symlink_metadata(p).map_err(|_| bad())?;
    if !m.is_file() || s_security::scope::is_reparse_point(&m) {
        return Err(bad());
    }
    let max = s_vision::decode::MAX_INPUT as u64;
    if m.len() > max {
        return Err(SError::unavailable("errors.vision.tooLarge"));
    }
    let mut v = Vec::new();
    std::fs::File::open(p)
        .and_then(|f| f.take(max + 1).read_to_end(&mut v))
        .map_err(|_| bad())?;
    Ok(v)
}

// ── image ──

#[tauri::command]
#[specta::specta]
pub async fn vision_get_view(window: tauri::Window, id: String) -> Result<String, SError> {
    hex_id(&id)?;
    work(&window, move |_, st| {
        let v = st.vision.engine.view(&id)?;
        Ok(data_url(v.mime, &v.bytes))
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vision_edit(
    window: tauri::Window,
    id: String,
    rev: u32,
    edits: Vec<Edit>,
) -> Result<Status, SError> {
    hex_id(&id)?;
    edit(&window, move |v| v.edit(&id, rev, edits)).await
}
#[tauri::command]
#[specta::specta]
pub async fn vision_undo(window: tauri::Window, id: String, rev: u32) -> Result<Status, SError> {
    hex_id(&id)?;
    edit(&window, move |v| v.undo(&id, rev)).await
}
#[tauri::command]
#[specta::specta]
pub async fn vision_redo(window: tauri::Window, id: String, rev: u32) -> Result<Status, SError> {
    hex_id(&id)?;
    edit(&window, move |v| v.redo(&id, rev)).await
}
async fn edit(
    window: &tauri::Window,
    f: impl FnOnce(&Vision) -> Result<ImageInfo, SError> + Send + 'static,
) -> Result<Status, SError> {
    work(window, move |_, st| {
        // a request prepared for the earlier picture is worthless now
        drop_plan(st);
        f(&st.vision.engine)?;
        Ok(status(st))
    })
    .await
}

/// Exactly the file an analysis would send.
#[tauri::command]
#[specta::specta]
pub async fn vision_get_payload(
    window: tauri::Window,
    id: String,
    rev: u32,
) -> Result<Picture, SError> {
    hex_id(&id)?;
    work(&window, move |_, st| {
        let p = st.vision.engine.payload(&id, rev)?;
        Ok(picture(&p.file, &p.sha256, p.redactions))
    })
    .await
}

/// Writes the edited picture where the user says in the Windows save dialog. `false` = cancelled.
#[tauri::command]
#[specta::specta]
pub async fn vision_export(window: tauri::Window, id: String, rev: u32) -> Result<bool, SError> {
    hex_id(&id)?;
    work(&window, move |_, st| {
        let png = st.vision.engine.export(&id, rev)?;
        st.control
            .engine
            .save_image(&png)
            .map_err(|_| SError::unavailable("errors.vision.save"))
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vision_discard(window: tauri::Window) -> Result<Status, SError> {
    work(&window, |app, st| {
        st.vision.stop();
        drop_plan(st);
        changed(app);
        Ok(status(st))
    })
    .await
}

// ── text recognition ──

#[tauri::command]
#[specta::specta]
pub async fn vision_read_text(
    window: tauri::Window,
    id: String,
    rev: u32,
) -> Result<Status, SError> {
    hex_id(&id)?;
    work(&window, move |app, st| {
        let e = &st.vision.engine;
        let app2 = app.clone();
        // the Island learns that recognition runs
        let shown = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(60));
            changed(&app2);
        });
        let r = e.read_text(&id, rev, &e.settings().ocr_lang);
        let _ = shown.join();
        if let Ok(o) = &r {
            st.vision.note("text", "S");
            if let Some(i) = e.info().filter(|_| !o.lines.is_empty()) {
                e.remember(
                    Record {
                        id: String::new(),
                        at: 0.0,
                        title: o.lines.first().map(|l| l.text.clone()).unwrap_or_default(),
                        analysis: None,
                        source: i.source,
                        ocr: Some(o.text()),
                        result: None,
                        provider: None,
                        model: None,
                        external: false,
                        project_id: None,
                        note_id: None,
                        task_id: None,
                        image: false,
                    },
                    e.settings()
                        .history_images
                        .then(|| e.export(&id, rev).ok())
                        .flatten()
                        .as_deref(),
                );
            }
        }
        changed(app);
        r.map(|_| status(st))
    })
    .await
}

fn cancel_all(v: &Vis) -> bool {
    let region = v.engine.phase() == Phase::Capturing && region::cancel();
    let ocr = v.engine.cancel_ocr();
    let run = lock(&v.run).cancel.as_ref().map(Cancel::cancel).is_some();
    region || ocr || run
}
fn drop_plan(st: &AppState) {
    if let Some(p) = lock(&st.vision.run).plan.take() {
        st.assistant.visual_drop(&p.token);
        if st.vision.engine.phase() == Phase::Approval {
            st.vision.engine.set_phase(Phase::Reviewing);
        }
    }
}

/// Ends whatever runs: the selector, recognition, a waiting approval or a request.
#[tauri::command]
#[specta::specta]
pub fn vision_cancel(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
) -> Result<bool, SError> {
    only(&window, &[MAIN, ISLAND])?;
    let waiting = state.vision.engine.phase() == Phase::Approval;
    drop_plan(&state);
    if waiting {
        state.vision.engine.set_phase(Phase::Cancelled);
    }
    let any = cancel_all(&state.vision) || waiting;
    changed(window.app_handle());
    Ok(any)
}

// ── analysis by a model ──

fn provider(s: &Settings) -> Result<(ProviderId, String), SError> {
    let p = s
        .provider
        .as_deref()
        .and_then(ProviderId::parse)
        .filter(|p| *p != ProviderId::Local)
        .ok_or_else(|| SError::unavailable("errors.vision.noProvider"))?;
    if s.model.is_empty() {
        return Err(SError::unavailable("errors.vision.noModel"));
    }
    Ok((p, s.model.clone()))
}

/// Asks whether the model accepts images. Sends only the model's name, and only to providers whose API answers that.
#[tauri::command]
#[specta::specta]
pub async fn vision_check_model(
    window: tauri::Window,
    provider: ProviderId,
    model: String,
) -> Result<VisualModel, SError> {
    work(&window, move |_, st| {
        st.vision.engine.require_on()?;
        let via = st.vision.via(provider.external())?;
        st.assistant
            .visual_model(via.as_ref().map(|l| l as &dyn Transport), provider, &model)
            .map_err(asst)
    })
    .await
}
/// What is known about the model without asking anyone.
#[tauri::command]
#[specta::specta]
pub async fn vision_get_support(
    window: tauri::Window,
    provider: ProviderId,
    model: String,
) -> Result<VisualSupport, SError> {
    work(&window, move |_, st| {
        Ok(st.assistant.visual_known(provider, &model))
    })
    .await
}

/// Facts S already knows about a registered project: no file content.
fn project_text(st: &AppState, id: &str) -> Result<(String, String), SError> {
    crate::projects_cmd::check_id(id)?;
    let p = st
        .projects
        .get(id)
        .map_err(|_| SError::new(ErrorCode::NotFound, "errors.vision.project"))?
        .summary;
    let mut t = format!("Name: {}", p.name);
    let techs: Vec<String> = p
        .techs
        .iter()
        .filter_map(|t| serde_json::to_value(t).ok())
        .filter_map(|v| {
            v.as_str()
                .or_else(|| v.get("name").and_then(|n| n.as_str()))
                .map(str::to_owned)
        })
        .take(20)
        .collect();
    if !techs.is_empty() {
        t.push_str(&format!("\nTechnologies: {}", techs.join(", ")));
    }
    if !p.languages.is_empty() {
        t.push_str(&format!("\nLanguages: {}", p.languages.join(", ")));
    }
    Ok((p.name, t))
}

/// Prepares the request and returns everything that would be sent. Sends nothing.
#[tauri::command]
#[specta::specta]
pub async fn vision_plan_analysis(window: tauri::Window, ask: Ask) -> Result<Plan, SError> {
    if let Some(i) = &ask.image {
        hex_id(i)?;
    }
    work(&window, move |app, st| {
        let v = &st.vision;
        let e = &v.engine;
        e.require_on()?;
        let bad = |f: &str| Err(SError::invalid("errors.vision.ask", f));
        if ask.question.chars().count() > prompt::MAX_QUESTION {
            return bad("question");
        }
        if ask.analysis == Analysis::Question && ask.question.trim().is_empty() {
            return bad("question");
        }
        let text = ask.text.as_deref().filter(|t| !t.trim().is_empty());
        if text.is_some_and(|t| t.chars().count() > prompt::MAX_OCR) {
            return bad("text");
        }
        if ask.image.is_none() && text.is_none() {
            return bad("image");
        }
        if !matches!(ask.lang.as_str(), "tr" | "en") {
            return bad("lang");
        }
        let set = e.settings();
        let (provider, model) = provider(&set)?;
        drop_plan(st);
        let project = ask
            .project_id
            .as_deref()
            .map(|p| project_text(st, p))
            .transpose()?;
        let (system, user) = prompt::build(
            ask.analysis,
            &prompt::Parts {
                question: &ask.question,
                ocr: text,
                project: project.as_ref().map(|p| p.1.as_str()),
                answer_in: &ask.lang,
                translate_to: &set.translate_to,
                with_image: ask.image.is_some(),
            },
        );
        let info = e.info();
        let pay: Option<Payload> = ask
            .image
            .as_deref()
            .map(|id| e.payload(id, ask.rev))
            .transpose()?;
        let pic = pay
            .as_ref()
            .map(|p| picture(&p.file, &p.sha256, p.redactions));
        e.begin(Phase::Approval)?;
        let sha = pay.as_ref().map(|p| p.sha256.clone());
        let r = st.assistant.visual_plan(VisualRequest {
            provider,
            model: model.clone(),
            system: system.clone(),
            prompt: user.clone(),
            image: pay.map(|p| VisualImage {
                mime: p.file.mime,
                w: p.file.w,
                h: p.file.h,
                bytes: Arc::new(p.file.bytes),
                sha256: p.sha256,
            }),
        });
        let request = match r {
            Ok(r) => r,
            Err(x) => {
                e.set_phase(Phase::Reviewing);
                return Err(asst(x));
            }
        };
        lock(&v.run).plan = Some(Prepared {
            token: request.token.clone(),
            analysis: ask.analysis,
            image: ask.image.clone().map(|i| (i, ask.rev)),
            sha,
            project: ask.project_id.clone(),
            ocr: text.map(str::to_owned),
            source: info.as_ref().map_or(SourceKind::File, |i| i.source),
            label: info.map(|i| i.label).unwrap_or_default(),
            external: request.external,
            provider,
            model,
        });
        changed(app);
        Ok(Plan {
            request,
            system,
            prompt: user,
            picture: pic,
            has_ocr: text.is_some(),
            project: project.map(|p| p.0),
        })
    })
    .await
}

/// Sends the plan the user confirmed, once. The answer arrives in `vision_get_status`.
#[tauri::command]
#[specta::specta]
pub async fn vision_execute_analysis(window: tauri::Window, token: String) -> Result<(), SError> {
    work(&window, move |app, st| {
        let v = &st.vision;
        let e = &v.engine;
        e.require_on()?;
        let invalid = || SError::new(ErrorCode::ConfirmationInvalid, AsstError::Confirm.key());
        let cancel = Cancel::new();
        let p = {
            let mut r = lock(&v.run);
            if r.cancel.is_some() || r.plan.as_ref().is_none_or(|p| p.token != token) {
                return Err(invalid());
            }
            r.plan.take().ok_or_else(invalid)?
        };
        let via = match v.via(p.external) {
            Ok(x) => x,
            Err(x) => {
                st.assistant.visual_drop(&p.token);
                e.set_phase(Phase::Error);
                return Err(x);
            }
        };
        // the picture is rendered again: what the user confirmed must still be what is on screen
        let now = match &p.image {
            None => None,
            Some((id, rev)) => match e.payload(id, *rev) {
                Ok(x) if Some(&x.sha256) == p.sha.as_ref() => Some(x.sha256),
                _ => {
                    st.assistant.visual_drop(&p.token);
                    e.set_phase(Phase::Error);
                    return Err(SError::new(
                        ErrorCode::ConfirmationInvalid,
                        AsstError::Changed.key(),
                    ));
                }
            },
        };
        {
            let mut r = lock(&v.run);
            r.cancel = Some(cancel.clone());
            r.answer = Some(Answer {
                analysis: p.analysis,
                text: String::new(),
                done: false,
                error: None,
                truncated: false,
                provider: p.provider,
                model: p.model.clone(),
                external: p.external,
                usage: Usage::default(),
                image: p.image.as_ref().map(|i| i.0.clone()),
                rev: p.image.as_ref().map_or(0, |i| i.1),
                project_id: p.project.clone(),
                record: None,
            });
        }
        e.set_phase(Phase::Analyzing);
        if p.external {
            // provider and model only: never the picture, a hash of it, the prompt or the answer
            st.audit
                .record("vision.share", p.provider.as_str(), &p.model);
        }
        changed(app);
        let h = app.clone();
        let t = std::thread::Builder::new()
            .name("s-vision-ask".into())
            .spawn(move || run(&h, p, via, now, cancel));
        if t.is_err() {
            lock(&v.run).cancel = None;
            e.set_phase(Phase::Error);
            return Err(SError::internal("errors.system.worker"));
        }
        Ok(())
    })
    .await
}

fn run(app: &AppHandle, p: Prepared, via: Option<Loopback>, sha: Option<String>, cancel: Cancel) {
    let st = app.state::<AppState>();
    let v = &st.vision;
    let mut last = std::time::Instant::now();
    let r = st.assistant.visual_run(
        via.as_ref().map(|l| l as &dyn Transport),
        &p.token,
        sha.as_deref(),
        &cancel,
        &mut |t| {
            if let Some(a) = lock(&v.run).answer.as_mut() {
                a.text.push_str(t);
            }
            if last.elapsed() > Duration::from_millis(200) {
                last = std::time::Instant::now();
                let _ = app.emit_to(MAIN, EV_CHANGED, ());
            }
        },
    );
    let stopped = cancel.is();
    let record = r.as_ref().ok().and_then(|a| {
        let img = p
            .image
            .as_ref()
            .filter(|_| v.engine.settings().history_images)
            .and_then(|(id, rev)| v.engine.export(id, *rev).ok());
        v.engine.remember(
            Record {
                id: String::new(),
                at: 0.0,
                title: p.label.clone(),
                analysis: Some(p.analysis),
                source: p.source,
                ocr: p.ocr.clone(),
                result: Some(a.text.clone()),
                provider: Some(p.provider.as_str().into()),
                model: Some(p.model.clone()),
                external: p.external,
                project_id: p.project.clone(),
                note_id: None,
                task_id: None,
                image: false,
            },
            img.as_deref(),
        )
    });
    {
        let mut run = lock(&v.run);
        run.cancel = None;
        if let Some(a) = run.answer.as_mut() {
            a.done = true;
            match &r {
                Ok(x) => {
                    a.text = x.text.clone();
                    a.usage = x.usage.clone();
                    a.truncated = x.truncated;
                    a.record = record;
                }
                Err(e) => a.error = Some(e.key().into()),
            }
        }
    }
    v.engine.set_phase(match &r {
        _ if stopped => Phase::Cancelled,
        Ok(_) => Phase::Completed,
        Err(_) => Phase::Error,
    });
    if !stopped {
        let ok = r.is_ok();
        v.note(if ok { "analysis" } else { "failed" }, p.provider.as_str());
        let kind = if ok {
            NoticeKind::VisionDone
        } else {
            NoticeKind::VisionFailed
        };
        st.desktop
            .control_notice(kind, crate::desktop_cmd::notice_key(kind), "", None);
    }
    st.atlas.invalidate();
    changed(app);
}

// ── history ──

#[tauri::command]
#[specta::specta]
pub async fn vision_list_records(window: tauri::Window) -> Result<History, SError> {
    work(&window, |_, st| {
        Ok(History {
            records: st.vision.engine.records(),
            image_bytes: st.vision.engine.images_size() as f64,
        })
    })
    .await
}
#[tauri::command]
#[specta::specta]
pub async fn vision_get_record_image(window: tauri::Window, id: String) -> Result<String, SError> {
    hex_id(&id)?;
    work(&window, move |_, st| {
        Ok(data_url("image/png", &st.vision.engine.record_image(&id)?))
    })
    .await
}
#[tauri::command]
#[specta::specta]
pub async fn vision_delete_record(window: tauri::Window, id: String) -> Result<History, SError> {
    hex_id(&id)?;
    work(&window, move |_, st| {
        st.vision.engine.forget_records(Some(&id))?;
        st.atlas.invalidate();
        Ok(History {
            records: st.vision.engine.records(),
            image_bytes: st.vision.engine.images_size() as f64,
        })
    })
    .await
}
#[tauri::command]
#[specta::specta]
pub async fn vision_plan_clear(window: tauri::Window) -> Result<String, SError> {
    work(&window, |_, st| Ok(st.vision.clears.issue(()))).await
}
#[tauri::command]
#[specta::specta]
pub async fn vision_execute_clear(window: tauri::Window, token: String) -> Result<u32, SError> {
    work(&window, move |_, st| {
        st.vision
            .clears
            .take(&token)
            .map_err(|_| SError::new(ErrorCode::ConfirmationInvalid, AsstError::Confirm.key()))?;
        let n = st.vision.engine.forget_records(None)?;
        st.atlas.invalidate();
        Ok(n)
    })
    .await
}

/// Connects a stored analysis with something that exists in S.
#[tauri::command]
#[specta::specta]
pub async fn vision_link_record(
    window: tauri::Window,
    id: String,
    link: Link,
) -> Result<(), SError> {
    hex_id(&id)?;
    work(&window, move |_, st| {
        let missing = || SError::new(ErrorCode::NotFound, "errors.vision.link");
        match &link {
            Link::Project(Some(p)) => {
                crate::projects_cmd::check_id(p)?;
                st.projects.get(p).map_err(|_| missing())?;
            }
            Link::Project(None) => {}
            Link::Note(n) => {
                let n: i64 = n.parse().map_err(|_| missing())?;
                st.knowledge.note(n).map_err(|_| missing())?;
            }
            Link::Task(t) => {
                st.orch.task(t).ok_or_else(missing)?;
            }
        }
        st.vision.engine.update_record(&id, |r| match link {
            Link::Project(p) => r.project_id = p,
            Link::Note(n) => r.note_id = Some(n),
            Link::Task(t) => r.task_id = Some(t),
        })?;
        st.atlas.invalidate();
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inputs_are_closed_types() {
        for t in [
            r#"{"kind":"region","x":0,"y":0,"w":9,"h":9}"#,
            r#"{"kind":"display","key":"a","path":"c:/x"}"#,
            r#"{"kind":"desktop"}"#,
        ] {
            assert!(serde_json::from_str::<Target>(t).is_err(), "{t}");
        }
        assert!(serde_json::from_str::<Next>("\"send\"").is_err());
        assert!(hex_id("../../a").is_err() && hex_id(&"a".repeat(32)).is_ok());
    }

    #[test]
    fn a_test_run_never_reaches_an_external_provider() {
        let v = inert();
        // the variable is not set in unit tests
        assert!(v.via(true).is_err());
        assert!(v.via(false).unwrap().is_none());
    }

    #[test]
    fn files_are_read_only_when_regular_and_small() {
        let d = std::env::temp_dir().join(format!("s-test-visfile-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("a.png");
        std::fs::write(&f, b"abc").unwrap();
        assert_eq!(read_file(&f).unwrap(), b"abc");
        assert!(read_file(&d).is_err());
        assert!(read_file(&d.join("none.png")).is_err());
        let big = std::fs::File::create(d.join("b.png")).unwrap();
        big.set_len(s_vision::decode::MAX_INPUT as u64 + 1).unwrap();
        drop(big);
        assert_eq!(
            read_file(&d.join("b.png")).unwrap_err().message_key,
            "errors.vision.tooLarge"
        );
        std::fs::remove_dir_all(&d).unwrap();
    }
}
