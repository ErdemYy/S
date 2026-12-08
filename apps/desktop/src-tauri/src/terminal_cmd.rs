//! Phase 22 IPC shell for S Terminal (ADR-0032, docs/TERMINAL_SECURITY_MODEL.md).
//!
//! The terminal has its own window. Reading output, typing and resizing (`terminal_attach/read/write/resize/detach`)
//! are granted to that window only, checked again here by window label, and need the lease of the session. The main
//! window, the Island, the Dock, the Assistant, automations and remote access can at most *open* an empty shell or ask
//! a session to end. Nothing a terminal shows is stored, logged or sent anywhere.
use crate::desktop_cmd::only;
use crate::lifecycle::MAIN;
use crate::state::{AppState, lock};
use s_core::{ErrorCode, SError};
use s_developer::shells::{ShellOption, ShellRequest, label, usable_distro};
use s_security::confirm::Confirmations;
use s_terminal::{Notice, Open, TermAttach, TermError, TermInfo, TermRead, TermState, Terminals};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};

pub const TERMINAL: &str = "terminal";
pub const EV_DATA: &str = "terminal://data";
pub const EV_CHANGED: &str = "terminal://changed";
const EV_CLOSE: &str = "terminal://close-requested";
const EV_SELECT: &str = "terminal://select";
const META: &str = "terminal.settings";
const SHARE_MAX: usize = 4000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum TermColors {
    /// follows S's theme
    Auto,
    Dark,
    Light,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(default, rename_all = "camelCase")]
pub struct TermSettings {
    pub font_size: u32,
    pub colors: TermColors,
    /// lines kept in the window
    pub scrollback: u32,
    /// ask before S quits while terminals or runs are active; otherwise they are ended without asking
    pub ask_on_quit: bool,
}
impl Default for TermSettings {
    fn default() -> Self {
        Self {
            font_size: 13,
            colors: TermColors::Auto,
            scrollback: 5000,
            ask_on_quit: true,
        }
    }
}
impl TermSettings {
    fn checked(mut self) -> Self {
        self.font_size = self.font_size.clamp(9, 28);
        self.scrollback = self.scrollback.clamp(200, 20_000);
        self
    }
}

pub struct Term {
    pub sessions: Arc<Terminals>,
    settings: Mutex<TermSettings>,
    kills: Confirmations<String>,
    /// text the user chose in the terminal for the Assistant; handed over once, memory only
    share: Mutex<Option<String>>,
    /// session to show when the window has loaded
    select: Mutex<Option<String>>,
    close_asked: Mutex<Option<Instant>>,
    quit_asked: AtomicBool,
}

pub fn build(app: &AppHandle, db: Option<&s_persistence::Db>) -> Term {
    let h = app.clone();
    let settings: TermSettings = db
        .and_then(|d| d.meta_get(META).ok().flatten())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    Term::new(
        settings.checked(),
        Arc::new(move |n| match n {
            // only the id travels in the event; the window fetches the text with its lease
            Notice::Data(id) => drop(h.emit_to(TERMINAL, EV_DATA, id)),
            Notice::Changed => {
                let _ = h.emit_to(TERMINAL, EV_CHANGED, ());
                let _ = h.emit_to(MAIN, EV_CHANGED, ());
            }
        }),
    )
}

impl Term {
    fn new(settings: TermSettings, notify: s_terminal::Notify) -> Self {
        Self {
            sessions: Arc::new(Terminals::new(notify)),
            settings: Mutex::new(settings),
            kills: Confirmations::new(Duration::from_secs(120)),
            share: Mutex::new(None),
            select: Mutex::new(None),
            close_asked: Mutex::new(None),
            quit_asked: AtomicBool::new(false),
        }
    }
    #[cfg(test)]
    pub fn inert() -> Self {
        Self::new(TermSettings::default(), Arc::new(|_| {}))
    }
    /// Process trees of the open sessions (Local Services).
    pub fn owned(&self) -> Vec<s_developer::ports::Owned> {
        self.sessions
            .trees()
            .into_iter()
            .map(|(id, project_id, pids)| s_developer::ports::Owned {
                pids,
                run_id: None,
                terminal_id: Some(id),
                project_id,
            })
            .collect()
    }
}

fn err(e: TermError) -> SError {
    let (c, k) = match e {
        TermError::NotFound => (ErrorCode::NotFound, "term.err.gone"),
        TermError::Lease => (ErrorCode::Forbidden, "term.err.lease"),
        TermError::Busy => (ErrorCode::Unavailable, "term.err.busy"),
        TermError::Limit => (ErrorCode::Unavailable, "term.err.limit"),
        TermError::TooLarge | TermError::BadSize => {
            (ErrorCode::InvalidInput, "errors.input.invalid")
        }
        TermError::Ended => (ErrorCode::Unavailable, "term.err.ended"),
        TermError::Spawn => (ErrorCode::Unavailable, "term.err.spawn"),
        TermError::StillRunning => (ErrorCode::Unavailable, "term.err.stillRunning"),
    };
    SError::new(c, k)
}

async fn blocking<T: Send + 'static>(
    app: &AppHandle,
    f: impl FnOnce(&AppState) -> Result<T, SError> + Send + 'static,
) -> Result<T, SError> {
    let h = app.clone();
    tauri::async_runtime::spawn_blocking(move || f(&h.state::<AppState>()))
        .await
        .map_err(|_| SError::internal("errors.system.worker"))?
}

/// Registered WSL names; empty when the user switched the WSL source off (System › data sources).
pub fn distros(st: &AppState) -> Vec<String> {
    if !s_core::prefs::system(&lock(&st.prefs)).wsl {
        return vec![];
    }
    let (d, _) = s_system::win::wsl::registry();
    d.into_iter().map(|d| d.name).collect()
}

// ── window ──

fn create(app: &AppHandle) -> tauri::Result<()> {
    let st = app.state::<AppState>();
    let dev = cfg!(debug_assertions);
    let mut b = WebviewWindowBuilder::new(app, TERMINAL, WebviewUrl::App("terminal.html".into()))
        .title("S Terminal")
        .inner_size(1000.0, 640.0)
        .min_inner_size(420.0, 260.0)
        .background_color(tauri::window::Color(8, 8, 9, 255))
        .on_navigation(move |u| crate::navguard::is_app_url(u, dev))
        .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny);
    if let Some(d) = &st.webview_dir {
        b = b.data_directory(d.clone());
    }
    b.build().map(drop)
}

/// Show the terminal window, optionally with one session in front.
pub fn show(app: &AppHandle, id: Option<String>) {
    let st = app.state::<AppState>();
    if let Some(w) = app.get_webview_window(TERMINAL) {
        if let Some(id) = id {
            let _ = app.emit_to(TERMINAL, EV_SELECT, id);
        }
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    *lock(&st.terminal.select) = id;
    let h = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Err(e) = create(&h) {
            eprintln!("[S] terminal window could not be created: {e}");
        }
    });
}

/// The module was switched off and no program runs: close the window and forget ended sessions.
pub fn release(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(TERMINAL) {
        let _ = w.destroy();
    }
    app.state::<AppState>().terminal.sessions.shutdown();
}

pub fn on_window_event(w: &tauri::Window, ev: &WindowEvent) {
    let app = w.app_handle();
    let Some(st) = app.try_state::<AppState>() else {
        return;
    };
    match ev {
        WindowEvent::CloseRequested { api, .. } => {
            if st.quitting.load(Ordering::SeqCst) || st.terminal.sessions.running() == 0 {
                return;
            }
            let mut asked = lock(&st.terminal.close_asked);
            // a window that does not answer is closed on the next click; its sessions go on in the background
            if asked.is_some_and(|t| t.elapsed() < Duration::from_secs(4)) {
                *asked = None;
                return;
            }
            *asked = Some(Instant::now());
            api.prevent_close();
            let _ = app.emit_to(TERMINAL, EV_CLOSE, ());
        }
        WindowEvent::Destroyed => {
            *lock(&st.terminal.close_asked) = None;
            st.terminal.sessions.detach_all();
            let _ = app.emit_to(MAIN, EV_CHANGED, ());
        }
        _ => {}
    }
}

/// Work that ends with S: open terminals and runs of the Developer Hub.
pub fn active_work(st: &AppState) -> usize {
    st.terminal.sessions.running() + st.developer.running()
}

/// May S quit now? With active work the user is asked in a native message (the main window may be closed); the answer
/// "yes" quits from there.
pub fn may_quit(app: &AppHandle) -> bool {
    let st = app.state::<AppState>();
    let n = active_work(&st);
    if n == 0 || !lock(&st.terminal.settings).ask_on_quit {
        return true;
    }
    if st.terminal.quit_asked.swap(true, Ordering::SeqCst) {
        return false; // the question is already open
    }
    let tr = s_core::prefs::lang(&lock(&st.prefs)) != "en";
    let h = app.clone();
    std::thread::spawn(move || {
        let yes = ask(tr, n);
        h.state::<AppState>()
            .terminal
            .quit_asked
            .store(false, Ordering::SeqCst);
        if yes {
            let h2 = h.clone();
            let _ = h.run_on_main_thread(move || crate::lifecycle::quit_now(&h2));
        }
    });
    false
}

fn ask(tr: bool, n: usize) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_SETFOREGROUND, MB_YESNO, MessageBoxW,
    };
    use windows::core::HSTRING;
    let (title, text) = if tr {
        (
            "S'den çıkılsın mı?",
            format!(
                "{n} terminal veya geliştirme işlemi hâlâ çalışıyor. S kapanırsa bunlar da sonlandırılır."
            ),
        )
    } else {
        (
            "Quit S?",
            format!(
                "{n} terminal(s) or development run(s) are still active. They end when S quits."
            ),
        )
    };
    // SAFETY: plain message box with owned strings
    let r = unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            &HSTRING::from(title),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 | MB_SETFOREGROUND,
        )
    };
    r == IDYES
}

// ── commands: open and manage ──

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TermShells {
    pub shells: Vec<ShellOption>,
    /// WSL systems a terminal can be opened in
    pub distros: Vec<String>,
}

#[tauri::command]
#[specta::specta]
pub async fn terminal_list_shells(
    window: tauri::Window,
    app: AppHandle,
) -> Result<TermShells, SError> {
    only(&window, &[MAIN, TERMINAL])?;
    blocking(&app, |st| {
        let d = distros(st);
        Ok(TermShells {
            shells: st.developer.shells(&d),
            distros: d.into_iter().filter(|d| usable_distro(d)).collect(),
        })
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn terminal_list(window: tauri::Window, app: AppHandle) -> Result<Vec<TermInfo>, SError> {
    only(&window, &[MAIN, TERMINAL])?;
    blocking(&app, |st| Ok(st.terminal.sessions.list())).await
}

/// Open an interactive shell. The request names a kind of shell and a registered project, never a command.
pub fn open(st: &AppState, r: &ShellRequest, cols: u16, rows: u16) -> Result<TermInfo, SError> {
    let d = distros(st);
    let (spec, project) = st.developer.shell_spec(r, &d)?;
    let name = r.distro.as_deref().unwrap_or(label(r.shell));
    let title = match &project {
        Some(p) => format!("{name} · {p}"),
        None => name.to_owned(),
    };
    let t = st
        .terminal
        .sessions
        .open(Open {
            shell: r.shell,
            title,
            project_id: r.project_id.clone(),
            spec,
            cols,
            rows,
        })
        .map_err(err)?;
    st.audit.record(
        "terminal.open",
        label(r.shell),
        r.project_id.as_deref().unwrap_or(""),
    );
    Ok(t)
}

#[tauri::command]
#[specta::specta]
pub async fn terminal_open(
    window: tauri::Window,
    app: AppHandle,
    request: ShellRequest,
    cols: u16,
    rows: u16,
) -> Result<TermInfo, SError> {
    only(&window, &[MAIN, TERMINAL])?;
    if let Some(p) = &request.project_id {
        crate::projects_cmd::check_id(p)?;
    }
    let from_main = window.label() == MAIN;
    let t = blocking(&app, move |st| open(st, &request, cols, rows)).await?;
    if from_main {
        show(&app, Some(t.id.clone()));
    }
    Ok(t)
}

#[tauri::command]
#[specta::specta]
pub async fn terminal_show(
    window: tauri::Window,
    app: AppHandle,
    id: Option<String>,
) -> Result<(), SError> {
    only(&window, &[MAIN])?;
    if id.as_ref().is_some_and(|i| i.len() > 40) {
        return Err(SError::invalid("errors.input.invalid", "id"));
    }
    show(&app, id);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn terminal_rename(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: String,
    title: String,
) -> Result<(), SError> {
    only(&window, &[MAIN, TERMINAL])?;
    state.terminal.sessions.rename(&id, &title).map_err(err)
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TermClose {
    pub ended: bool,
    /// present when the program did not end in time: confirms ending it by force, once
    pub force_token: Option<String>,
}

/// Close a session the normal way (programs get the "console is closing" signal and a few seconds).
#[tauri::command]
#[specta::specta]
pub async fn terminal_close(
    window: tauri::Window,
    app: AppHandle,
    id: String,
) -> Result<TermClose, SError> {
    only(&window, &[MAIN, TERMINAL])?;
    blocking(&app, move |st| {
        match st.terminal.sessions.close(&id, false) {
            Ok(()) => Ok(TermClose {
                ended: true,
                force_token: None,
            }),
            Err(TermError::StillRunning) => Ok(TermClose {
                ended: false,
                force_token: Some(st.terminal.kills.issue(id)),
            }),
            Err(e) => Err(err(e)),
        }
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn terminal_execute_kill(
    window: tauri::Window,
    app: AppHandle,
    token: String,
) -> Result<(), SError> {
    only(&window, &[MAIN, TERMINAL])?;
    blocking(&app, move |st| {
        let id = st
            .terminal
            .kills
            .take(&token)
            .map_err(|_| SError::new(ErrorCode::Forbidden, "dev.err.token"))?;
        st.audit.record("terminal.close", &id, "ended by force");
        st.terminal.sessions.close(&id, true).map_err(err)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub fn terminal_get_settings(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<TermSettings, SError> {
    only(&window, &[MAIN, TERMINAL])?;
    Ok(lock(&state.terminal.settings).clone())
}

#[tauri::command]
#[specta::specta]
pub fn terminal_set_settings(
    window: tauri::Window,
    app: AppHandle,
    state: State<'_, AppState>,
    settings: TermSettings,
) -> Result<TermSettings, SError> {
    only(&window, &[MAIN, TERMINAL])?;
    let s = settings.checked();
    if let Some(db) = &state.db {
        let js = serde_json::to_string(&s).map_err(|_| SError::internal("errors.internal"))?;
        db.meta_set(META, &js)
            .map_err(|_| SError::internal("errors.internal"))?;
    }
    *lock(&state.terminal.settings) = s.clone();
    let _ = app.emit_to(TERMINAL, EV_CHANGED, ());
    let _ = app.emit_to(MAIN, EV_CHANGED, ());
    Ok(s)
}

// ── commands: the terminal surface itself ──

/// What the window needs before its first paint.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TermBoot {
    pub lang: String,
    pub dark: bool,
    pub settings: TermSettings,
    pub select: Option<String>,
    pub projects: Vec<TermProject>,
}
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TermProject {
    pub id: String,
    pub name: String,
}

#[tauri::command]
#[specta::specta]
pub fn terminal_boot(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<TermBoot, SError> {
    only(&window, &[TERMINAL])?;
    let p = lock(&state.prefs).clone();
    let dark = match s_core::prefs::theme(&p) {
        "light" => false,
        "dark" => true,
        _ => !crate::theme::apps_use_light_theme(),
    };
    Ok(TermBoot {
        lang: s_core::prefs::lang(&p).to_owned(),
        dark,
        settings: lock(&state.terminal.settings).clone(),
        select: lock(&state.terminal.select).take(),
        projects: state
            .projects
            .list()
            .unwrap_or_default()
            .into_iter()
            .filter(|p| !p.hidden && !p.archived)
            .map(|p| TermProject {
                id: p.id,
                name: p.name,
            })
            .collect(),
    })
}

#[tauri::command]
#[specta::specta]
pub fn terminal_attach(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: String,
) -> Result<TermAttach, SError> {
    only(&window, &[TERMINAL])?;
    state.terminal.sessions.attach(&id).map_err(err)
}

#[tauri::command]
#[specta::specta]
pub fn terminal_detach(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: String,
    lease: String,
) -> Result<(), SError> {
    only(&window, &[TERMINAL])?;
    state.terminal.sessions.detach(&id, &lease).map_err(err)
}

#[tauri::command]
#[specta::specta]
pub fn terminal_read(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: String,
    lease: String,
) -> Result<TermRead, SError> {
    only(&window, &[TERMINAL])?;
    state.terminal.sessions.read(&id, &lease).map_err(err)
}

/// Keyboard input of the user. This is the only function in S that writes to a terminal.
#[tauri::command]
#[specta::specta]
pub fn terminal_write(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: String,
    lease: String,
    data: String,
) -> Result<(), SError> {
    only(&window, &[TERMINAL])?;
    state
        .terminal
        .sessions
        .write(&id, &lease, &data)
        .map_err(err)
}

#[tauri::command]
#[specta::specta]
pub fn terminal_resize(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: String,
    lease: String,
    cols: u16,
    rows: u16,
) -> Result<(), SError> {
    only(&window, &[TERMINAL])?;
    state
        .terminal
        .sessions
        .resize(&id, &lease, cols, rows)
        .map_err(err)
}

/// Answer to the close question. `end`: every session is closed the normal way first; one that does not end keeps the
/// window open (`false`).
#[tauri::command]
#[specta::specta]
pub async fn terminal_close_window(
    window: tauri::Window,
    app: AppHandle,
    end: bool,
) -> Result<bool, SError> {
    only(&window, &[TERMINAL])?;
    *lock(&app.state::<AppState>().terminal.close_asked) = None;
    if end {
        let left = blocking(&app, |st| {
            let s = &st.terminal.sessions;
            std::thread::scope(|t| {
                for i in s
                    .list()
                    .into_iter()
                    .filter(|i| i.state != TermState::Exited)
                {
                    t.spawn(move || s.close(&i.id, false));
                }
            });
            Ok(s.running())
        })
        .await?;
        if left > 0 {
            return Ok(false);
        }
    }
    if let Some(w) = app.get_webview_window(TERMINAL) {
        let _ = w.destroy();
    }
    Ok(true)
}

/// Text the user selected and chose to pass on. It waits in memory as an Assistant *draft*: nothing is sent, and the
/// existing preview and consent apply when the user sends it.
#[tauri::command]
#[specta::specta]
pub async fn terminal_share(
    window: tauri::Window,
    app: AppHandle,
    text: String,
) -> Result<(), SError> {
    only(&window, &[TERMINAL])?;
    let t = s_developer::results::plain(&text);
    if t.trim().is_empty() || t.chars().count() > SHARE_MAX {
        return Err(SError::invalid("term.err.share", "text"));
    }
    *lock(&app.state::<AppState>().terminal.share) = Some(t);
    let h = app.clone();
    let _ = app.run_on_main_thread(move || {
        crate::lifecycle::show_main(&h, Some("#/assistant/draft"));
    });
    Ok(())
}

/// One-time pick-up by the Assistant screen.
#[tauri::command]
#[specta::specta]
pub fn terminal_take_share(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<Option<String>, SError> {
    only(&window, &[MAIN])?;
    Ok(lock(&state.terminal.share).take())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_bounded_and_old_records_load() {
        let s: TermSettings = serde_json::from_str(r#"{"fontSize":900,"scrollback":1}"#).unwrap();
        let s = s.checked();
        assert_eq!((s.font_size, s.scrollback, s.ask_on_quit), (28, 200, true));
    }

    /// The input path of a terminal has one caller in the whole product.
    #[test]
    fn only_the_terminal_window_command_writes_to_a_terminal() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut callers = vec![];
        let mut stack = vec![dir.join("src"), dir.join("../../../crates")];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() && e.file_name() != "target" {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let t = std::fs::read_to_string(&p).unwrap();
                    let needle = ["sessions", ".write("].concat();
                    // formatting may put the call on several lines
                    let flat: String = t.split_whitespace().collect();
                    callers.extend(flat.matches(&needle).map(|_| e.file_name()));
                    let outside = !p.to_string_lossy().contains("s-terminal")
                        && !["terminal_cmd.rs", "developer_cmd.rs", "engine.rs"]
                            .iter()
                            .any(|f| p.ends_with(f));
                    let types = ["s_terminal", "::Terminals"].concat();
                    assert!(
                        !(outside && t.contains(&types)),
                        "{p:?} reaches terminal sessions"
                    );
                }
            }
        }
        assert_eq!(callers, ["terminal_cmd.rs"]);
    }
}
