//! Main window + application lifecycle.
//! - Close button → the frontend is told (`app://close-requested`) so it can flush and, when the user has not
//!   chosen yet, ask "keep running in the tray or quit?". Nothing runs in the background without that choice.
//! - Hiding to the tray destroys the main WebView (PB-06: no renderer, no GPU work while hidden); reopening
//!   recreates it and restores the saved geometry.
//! - Quit saves the window geometry and exits; WebView2 child processes end with the process.
use crate::state::{AppState, lock};
use crate::{geometry, theme};
use s_core::prefs::{self, CloseAction};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow, WebviewWindowBuilder, WindowEvent};

pub const MAIN: &str = "main";
pub const EV_CLOSE_REQUESTED: &str = "app://close-requested";
pub const EV_QUIT_REQUESTED: &str = "app://quit-requested";
pub const EV_NAVIGATE: &str = "app://navigate";
/// A close request the frontend does not answer within this time is handled by Rust on the next click.
const UNANSWERED: Duration = Duration::from_secs(4);

pub fn create_main(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let st = app.state::<AppState>();
    let cfg = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == MAIN)
        .cloned()
        .expect("main window config");
    let dark = match prefs::theme(&lock(&st.prefs)) {
        "light" => false,
        "dark" => true,
        _ => !theme::apps_use_light_theme(),
    };
    // token --s-bg-primary (dark #080809 / light #F5F5F7): no white flash before the first paint
    let bg = if dark {
        tauri::window::Color(8, 8, 9, 255)
    } else {
        tauri::window::Color(245, 245, 247, 255)
    };
    let dev = cfg!(debug_assertions);
    let mut b = WebviewWindowBuilder::from_config(app, &cfg)?
        .background_color(bg)
        // Phase 03S: stay on the bundled frontend; never open extra windows (see navguard.rs)
        .on_navigation(move |url| crate::navguard::is_app_url(url, dev))
        .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny);
    if let Some(d) = &st.webview_dir {
        b = b.data_directory(d.clone());
    }
    // SEC-06: the read-only diagnostics of the test suites exist only in test mode
    if crate::datadir::test_data_dir().is_some() {
        b = b.initialization_script("window.__S_TEST__ = true;");
    }
    let w = b.build()?;
    let saved = st
        .db
        .as_ref()
        .and_then(|db| db.window_get(MAIN).ok().flatten());
    let restored = geometry::restore(&w, saved.as_ref());
    st.restored_from_saved.store(restored, Ordering::Relaxed);
    if restored {
        *lock(&st.normal_geom) = saved.clone().map(|mut g| {
            g.maximized = false;
            g
        });
    }
    // show at the normal bounds first, then maximise: maximising a hidden window makes Windows forget the
    // restored position (un-maximise would jump to the centre)
    w.show()?;
    if restored && saved.as_ref().is_some_and(|g| g.maximized) {
        w.maximize()?;
    }
    w.set_focus()?;
    st.system
        .set_visibility(s_system::sampler::Visibility::Visible);
    Ok(w)
}

pub fn show_main(app: &AppHandle, route: Option<&str>) {
    if let Some(w) = app.get_webview_window(MAIN) {
        if let Some(r) = route {
            let _ = app.emit_to(MAIN, EV_NAVIGATE, r);
        }
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        app.state::<AppState>()
            .system
            .set_visibility(s_system::sampler::Visibility::Visible);
        return;
    }
    if let Some(r) = route {
        *lock(&app.state::<AppState>().pending_route) = Some(r.to_owned());
    }
    if let Err(e) = create_main(app) {
        eprintln!("[S] main window could not be created: {e}");
    }
}

pub fn save_geometry(app: &AppHandle, w: &WebviewWindow) {
    let st = app.state::<AppState>();
    let Some(db) = &st.db else { return };
    let maximized = w.is_maximized().unwrap_or(false);
    let g = lock(&st.normal_geom)
        .clone()
        .or_else(|| geometry::capture(w));
    if let Some(mut g) = g {
        g.maximized = maximized;
        if db.window_put(MAIN, &g).is_err() {
            eprintln!("[S] window geometry could not be saved");
        }
    }
}

/// Hide to the tray: geometry is saved and the WebView is destroyed (frees renderer + GPU processes).
pub fn hide_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(MAIN) {
        save_geometry(app, &w);
        let _ = w.destroy();
    }
    // the WebView (and every UI subscription) is gone: only the optional background baseline remains
    let st = app.state::<AppState>();
    st.system.unsubscribe_all();
    st.system
        .set_visibility(s_system::sampler::Visibility::Hidden);
}

/// Quit, unless terminals or development runs are active and the user wants to be asked first.
pub fn quit(app: &AppHandle) {
    if crate::terminal_cmd::may_quit(app) {
        quit_now(app);
    }
}

pub fn quit_now(app: &AppHandle) {
    prepare_exit(app);
    app.exit(0);
}

/// Quit and start again (S Backup: a confirmed restore is applied at the next start).
pub fn restart(app: &AppHandle) {
    prepare_exit(app);
    app.request_restart();
}

fn prepare_exit(app: &AppHandle) {
    let st = app.state::<AppState>();
    st.quitting.store(true, Ordering::SeqCst);
    if let Some(w) = app.get_webview_window(MAIN) {
        save_geometry(app, &w);
    }
    if let Some(db) = &st.db {
        let _ = db.meta_set("last_exit", &s_persistence::now_ms().to_string());
    }
    st.remote.shutdown();
    st.system.shutdown();
}

/// Tray › Quit: give the frontend a moment to flush pending writes, then exit regardless.
pub fn request_quit(app: &AppHandle) {
    if app.get_webview_window(MAIN).is_none() {
        quit(app);
        return;
    }
    let _ = app.emit_to(MAIN, EV_QUIT_REQUESTED, ());
    let h = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1500));
        let h2 = h.clone();
        let _ = h.run_on_main_thread(move || quit(&h2));
    });
}

pub fn on_window_event(w: &tauri::Window, ev: &WindowEvent) {
    if w.label() == crate::terminal_cmd::TERMINAL {
        crate::terminal_cmd::on_window_event(w, ev);
        return;
    }
    if w.label() != MAIN {
        crate::desktop_cmd::on_window_event(w, ev);
        return;
    }
    let app = w.app_handle();
    let st = app.state::<AppState>();
    match ev {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
            if let Some(ww) = app.get_webview_window(MAIN) {
                if let Some(g) = geometry::capture(&ww) {
                    *lock(&st.normal_geom) = Some(g);
                }
                // minimise / restore drives the sampler: no UI sampling while minimised
                let v = if ww.is_minimized().unwrap_or(false) {
                    s_system::sampler::Visibility::Minimized
                } else {
                    s_system::sampler::Visibility::Visible
                };
                st.system.set_visibility(v);
            }
        }
        WindowEvent::Focused(true) => st
            .system
            .set_visibility(s_system::sampler::Visibility::Visible),
        WindowEvent::CloseRequested { api, .. } => {
            if st.quitting.load(Ordering::SeqCst) {
                return;
            }
            api.prevent_close();
            let action = prefs::close_action(&lock(&st.prefs));
            let unanswered = lock(&st.close_pending).is_some_and(|t| t.elapsed() < UNANSWERED);
            if unanswered {
                // the frontend did not answer the previous request (hung or crashed): decide here
                *lock(&st.close_pending) = None;
                match action {
                    CloseAction::Tray => hide_main(app),
                    CloseAction::Ask | CloseAction::Quit => quit(app),
                }
                return;
            }
            *lock(&st.close_pending) = Some(Instant::now());
            let a = match action {
                CloseAction::Ask => "ask",
                CloseAction::Tray => "tray",
                CloseAction::Quit => "quit",
            };
            let _ = app.emit_to(MAIN, EV_CLOSE_REQUESTED, a);
        }
        WindowEvent::ThemeChanged(_) => crate::tray::refresh(app),
        WindowEvent::Destroyed => {
            *lock(&st.close_pending) = None;
            st.system.unsubscribe_all();
            st.system
                .set_visibility(s_system::sampler::Visibility::Hidden);
        }
        _ => {}
    }
}
