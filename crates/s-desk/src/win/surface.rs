//! S's own surfaces (Island, Dock): place and show them *without activating them* (no focus stealing on hover,
//! notices or fullscreen restore). Only window handles of S's own windows are passed in by the shell.
use s_window::geom::Rect;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, HWND_NOTOPMOST, HWND_TOPMOST, SW_HIDE, SWP_NOACTIVATE,
    SWP_NOOWNERZORDER, SWP_SHOWWINDOW, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};

fn h(hwnd: isize) -> HWND {
    HWND(hwnd as *mut core::ffi::c_void)
}

/// A surface is not an application window: no taskbar button and no Alt+Tab entry (tool window). Idempotent.
fn tool_window(hwnd: HWND) {
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let want = (ex | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize);
        if want != ex {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, want);
        }
    }
}

/// Move/resize (physical px) and show without activation; keeps or drops the topmost band.
pub fn place(hwnd: isize, r: Rect, topmost: bool) -> bool {
    if hwnd == 0 || r.w <= 0 || r.h <= 0 {
        return false;
    }
    tool_window(h(hwnd));
    let after = if topmost {
        HWND_TOPMOST
    } else {
        HWND_NOTOPMOST
    };
    unsafe {
        SetWindowPos(
            h(hwnd),
            Some(after),
            r.x,
            r.y,
            r.w,
            r.h,
            SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW,
        )
    }
    .is_ok()
}

pub fn hide(hwnd: isize) {
    if hwnd != 0 {
        unsafe {
            let _ = ShowWindow(h(hwnd), SW_HIDE);
        }
    }
}
