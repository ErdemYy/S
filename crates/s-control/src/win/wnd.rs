//! Window control for a window the user picked: identity (HWND + PID + process start) is re-validated through
//! `s-window` before every action; system surfaces, elevated windows (UIPI) and hung windows are refused. Window
//! titles are never read. Closing posts WM_CLOSE only: the application keeps its own "save changes?" prompt and
//! no process is ever terminated.
use crate::action::WinOp;
use crate::error::CtlError;
use crate::model::*;
use s_window::geom::Rect;
use s_window::{Manage, WinError, WinState, WindowKey};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    PostMessageW, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SetForegroundWindow, ShowWindow, WM_CLOSE,
};

fn err(e: WinError) -> CtlError {
    match e {
        WinError::Gone | WinError::Reused => CtlError::Stale,
        WinError::PermissionDenied => CtlError::Unsupported("ctl.r.windowElevated".into()),
        WinError::Hung => CtlError::Unsupported("ctl.r.windowHung".into()),
        WinError::NotManageable => CtlError::Unsupported("ctl.r.windowSystem".into()),
        _ => CtlError::Failed("ctl.r.windowFailed".into()),
    }
}

fn file_name(p: &str) -> String {
    p.rsplit(['\\', '/']).next().unwrap_or(p).to_string()
}

pub fn list() -> Vec<WindowRow> {
    let mons = s_window::monitors();
    s_window::enumerate(std::process::id(), &mons)
        .into_iter()
        .filter(|w| !matches!(w.manage, Manage::System | Manage::Unsupported))
        .map(|w| WindowRow {
            key: win_key_text(&w.key),
            app: w.exe.as_deref().map(file_name).unwrap_or_default(),
            monitor: w.monitor,
            state: w.state,
            manage: w.manage,
        })
        .take(80)
        .collect()
}

fn checked(k: &WindowKey) -> Result<(s_window::RawWindow, Vec<s_window::geom::Monitor>), CtlError> {
    let mons = s_window::monitors();
    let w = s_window::validate(k, &mons).map_err(err)?;
    match w.manage {
        Manage::Manageable => Ok((w, mons)),
        Manage::Hung => Err(err(WinError::Hung)),
        Manage::Elevated | Manage::Restricted => Err(err(WinError::PermissionDenied)),
        _ => Err(err(WinError::NotManageable)),
    }
}

pub fn fingerprint(k: &WindowKey) -> Result<String, CtlError> {
    let (w, _) = checked(k)?;
    Ok(format!("{}:{}:{}", w.key.hwnd, w.key.pid, w.key.started))
}

pub fn op(k: &WindowKey, op: WinOp) -> Result<(), CtlError> {
    let (w, mons) = checked(k)?;
    let h = HWND(k.hwnd as *mut _);
    let mon = w
        .monitor
        .as_ref()
        .and_then(|m| mons.iter().find(|x| &x.key == m))
        .or_else(|| mons.iter().find(|m| m.primary))
        .ok_or(CtlError::Failed("ctl.r.windowFailed".into()))?
        .clone();
    let wa = mon.work;
    let place = |r: Rect| s_window::place(k, r, false, &mons).map(|_| ()).map_err(err);
    unsafe {
        match op {
            WinOp::Focus => {
                if w.state == WinState::Minimized {
                    let _ = ShowWindow(h, SW_RESTORE);
                }
                // Windows' foreground rules apply; this runs only on the user's own click
                if !SetForegroundWindow(h).as_bool() {
                    return Err(CtlError::Failed("ctl.r.focusDenied".into()));
                }
                Ok(())
            }
            WinOp::Minimize => {
                let _ = ShowWindow(h, SW_MINIMIZE);
                Ok(())
            }
            WinOp::Maximize => {
                let _ = ShowWindow(h, SW_MAXIMIZE);
                Ok(())
            }
            WinOp::Restore => {
                let _ = ShowWindow(h, SW_RESTORE);
                Ok(())
            }
            WinOp::SnapLeft => place(Rect::new(wa.x, wa.y, wa.w / 2, wa.h)),
            WinOp::SnapRight => place(Rect::new(wa.x + wa.w / 2, wa.y, wa.w - wa.w / 2, wa.h)),
            WinOp::SnapTop => place(Rect::new(wa.x, wa.y, wa.w, wa.h / 2)),
            WinOp::SnapBottom => place(Rect::new(wa.x, wa.y + wa.h / 2, wa.w, wa.h - wa.h / 2)),
            WinOp::Center => {
                let f = w.frame;
                let (fw, fh) = (f.w.min(wa.w), f.h.min(wa.h));
                place(Rect::new(
                    wa.x + (wa.w - fw) / 2,
                    wa.y + (wa.h - fh) / 2,
                    fw,
                    fh,
                ))
            }
            WinOp::NextMonitor => {
                if mons.len() < 2 {
                    return Err(CtlError::Unsupported("ctl.r.singleDisplay".into()));
                }
                let i = mons.iter().position(|m| m.key == mon.key).unwrap_or(0);
                let to = &mons[(i + 1) % mons.len()];
                let f = w.frame;
                // keep the relative position and size inside the work area
                let rx = (f.x - wa.x) as f64 / wa.w.max(1) as f64;
                let ry = (f.y - wa.y) as f64 / wa.h.max(1) as f64;
                let t = to.work;
                let (fw, fh) = (f.w.min(t.w), f.h.min(t.h));
                let x = (t.x + (rx * t.w as f64) as i32).min(t.x + t.w - fw);
                let y = (t.y + (ry * t.h as f64) as i32).min(t.y + t.h - fh);
                place(Rect::new(x, y, fw, fh))
            }
        }
    }
}

pub fn close(k: &WindowKey) -> Result<(), CtlError> {
    checked(k)?;
    unsafe { PostMessageW(Some(HWND(k.hwnd as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)) }
        .map_err(|_| CtlError::Failed("ctl.r.windowFailed".into()))
}
