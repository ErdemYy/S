//! SBrowser.exe — S Browser host (Phase 24, ADR-0036). One Win32 window per process; one profile per window.
//! Works without S. Arguments: `--profile <name>`, `--private`, `--url <address>`.
#![windows_subsystem = "windows"]

mod app;
mod chrome;
mod dialogs;
mod ev;
mod keys;
mod link;
mod msgs;
mod procs;
mod util;
mod util_stream;
mod view;

use std::cell::RefCell;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

thread_local! {
    static APP: RefCell<Option<app::App>> = const { RefCell::new(None) };
}

/// Windows' app theme (HKCU Personalize, AppsUseLightTheme) — read only.
pub fn system_dark() -> bool {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    let mut v = 1u32;
    let mut n = 4u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut v as *mut u32).cast()),
            Some(&mut n),
        )
    };
    r.is_ok() && v == 0
}

pub fn fatal(what: &str) {
    let msg = util::wide(&format!(
        "S Browser başlatılamadı ({what}).\n\nMicrosoft Edge WebView2 Runtime gerekiyor. Windows 11'de yerleşik olarak gelir; Windows Update ile güncel tutulur.\n\nS Browser could not start ({what}). The Microsoft Edge WebView2 Runtime is required."
    ));
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(msg.as_ptr()),
            w!("S Browser"),
            MB_OK | MB_ICONERROR,
        );
        PostQuitMessage(1);
    }
}

pub fn focus(h: HWND) {
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let _ = SetForegroundWindow(h);
    }
}

struct Args {
    profile: String,
    private: bool,
    url: Option<String>,
}

fn args() -> Args {
    let mut a = Args {
        profile: "default".into(),
        private: false,
        url: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(x) = it.next() {
        match x.as_str() {
            "--private" => a.private = true,
            "--profile" => {
                if let Some(p) = it.next().filter(|p| s_browser::store::valid_profile(p)) {
                    a.profile = p;
                }
            }
            "--url" => a.url = it.next().filter(|u| u.len() <= s_browser::addr::MAX_URL),
            // a bare address (Windows "open with")
            u if !u.starts_with("--") && a.url.is_none() && u.len() <= s_browser::addr::MAX_URL => {
                a.url = Some(u.to_string())
            }
            _ => {}
        }
    }
    a
}

/// Only http(s) addresses arrive from outside; anything else opens a new tab.
fn initial_command(url: Option<String>) -> s_browser::gateway::Command {
    use s_browser::addr::{Nav, nav_policy};
    match url.filter(|u| {
        (u.starts_with("http://") || u.starts_with("https://")) && nav_policy(u) == Nav::Allow
    }) {
        Some(url) => s_browser::gateway::Command::Open { url },
        None => s_browser::gateway::Command::NewTab {},
    }
}

fn main() {
    // the engine reads WEBVIEW2_* variables (extra flags, a different runtime, a debug port, a user data folder);
    // only the isolated test mode may pass them, so a stray environment cannot weaken the browser
    let test = util::test_dir();
    if test.is_none() {
        for (k, _) in std::env::vars_os() {
            if k.to_string_lossy()
                .to_ascii_uppercase()
                .starts_with("WEBVIEW2_")
            {
                unsafe { std::env::remove_var(&k) };
            }
        }
    }
    let a = args();
    let data = util::data_dir(test.as_deref());
    let test_str = test.as_ref().map(|t| t.to_string_lossy().to_string());
    let profile = if a.private {
        "private".to_string()
    } else {
        a.profile.clone()
    };
    let names = link::names(&data.to_string_lossy(), &profile, test_str.as_deref());
    let cmd = initial_command(a.url.clone());

    // one window per profile: a second start hands its address to the running window and exits
    if !a.private
        && let Some(n) = &names
    {
        if link::forward(&n.cmd, &cmd) {
            return;
        }
        if !link::serve_commands(n) {
            // the name is taken but nobody answered: another start is in progress
            return;
        }
    }

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let inst = GetModuleHandleW(None).unwrap_or_default();
        let icon = LoadIconW(Some(inst.into()), PCWSTR(1 as _)).unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            hInstance: inst.into(),
            hIcon: icon,
            hIconSm: icon,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: w!("SBrowserWindow"),
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let title = if a.private {
            w!("S Browser · InPrivate")
        } else {
            w!("S Browser")
        };
        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("SBrowserWindow"),
            title,
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1280,
            820,
            None,
            None,
            Some(inst.into()),
            None,
        ) else {
            return;
        };
        ev::set_hwnd(hwnd);
        let initial = matches!(cmd, s_browser::gateway::Command::Open { .. }).then_some(cmd);
        let mut app = match app::App::new(
            hwnd,
            data,
            profile,
            a.private,
            test.is_some(),
            names,
            initial,
        ) {
            Ok(x) => x,
            Err(e) => {
                fatal(&e);
                return;
            }
        };
        let dark = system_dark();
        let v: i32 = dark as i32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&v as *const i32).cast(),
            4,
        );
        let mut show = SW_SHOWNORMAL;
        if let Some(((x, y, w, h), max)) = app.window_hint() {
            if w >= 400 && h >= 300 {
                let _ = SetWindowPos(hwnd, None, x, y, w, h, SWP_NOZORDER);
            }
            if max {
                show = SW_SHOWMAXIMIZED;
            }
        }
        let _ = ShowWindow(hwnd, show);
        if let Err(e) = app.start() {
            fatal(&e);
        }
        APP.with(|c| *c.borrow_mut() = Some(app));

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        APP.with(|c| {
            if let Some(mut a) = c.borrow_mut().take() {
                a.shutdown();
            }
        });
    }
}

/// Runs `f` with the app unless it is already borrowed (a modal loop re-entered the window procedure); in that case
/// the event queue keeps the work for the next pump.
fn with_app(f: impl FnOnce(&mut app::App)) -> bool {
    APP.with(|c| match c.try_borrow_mut() {
        Ok(mut g) => match g.as_mut() {
            Some(a) => {
                f(a);
                true
            }
            None => false,
        },
        Err(_) => false,
    })
}

fn pump() {
    loop {
        let Some(e) = ev::next() else { break };
        let mut slot = Some(e);
        let ran = with_app(|a| {
            if let Some(e) = slot.take() {
                a.handle(e);
            }
        });
        if !ran {
            if let Some(e) = slot {
                ev::requeue_front(e);
            }
            break;
        }
    }
    with_app(|a| a.flush());
}

extern "system" fn wndproc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match m {
            ev::WM_PUMP => {
                pump();
                LRESULT(0)
            }
            WM_SIZE => {
                with_app(|a| a.resized());
                LRESULT(0)
            }
            WM_MOVE | WM_MOVING => {
                with_app(|a| a.moved());
                DefWindowProcW(h, m, wp, lp)
            }
            WM_TIMER => {
                with_app(|a| a.timer(wp.0));
                pump();
                LRESULT(0)
            }
            WM_GETMINMAXINFO => {
                let mi = &mut *(lp.0 as *mut MINMAXINFO);
                mi.ptMinTrackSize.x = 480;
                mi.ptMinTrackSize.y = 360;
                LRESULT(0)
            }
            WM_SETTINGCHANGE => {
                with_app(|a| a.theme_changed());
                DefWindowProcW(h, m, wp, lp)
            }
            WM_CLOSE => {
                with_app(|a| a.shutdown());
                let _ = DestroyWindow(h);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(h, m, wp, lp),
        }
    }
}
