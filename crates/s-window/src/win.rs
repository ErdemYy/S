//! Win32 layer. Every entry point first makes the calling thread per-monitor DPI aware (v2) so all coordinates
//! are physical pixels regardless of which thread calls.
use crate::geom::{Monitor, Rect, monitor_of, order_monitors};
use crate::{Manage, Placed, RawWindow, WinError, WinState, WindowKey, classify, judge};
use std::collections::HashMap;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, FILETIME, GetLastError, HANDLE, HWND, LPARAM, RECT,
};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetProcessTimes, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
    SetThreadDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GWL_EXSTYLE, GWL_STYLE, GetClassNameW, GetWindow, GetWindowLongPtrW,
    GetWindowPlacement, GetWindowRect, GetWindowTextLengthW, GetWindowThreadProcessId,
    IsHungAppWindow, IsIconic, IsWindow, IsWindowVisible, IsZoomed, SW_MAXIMIZE, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER, SetWindowPlacement, SetWindowPos, ShowWindow,
    WINDOWPLACEMENT, WS_CAPTION, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_THICKFRAME,
};
use windows::core::BOOL;

fn dpi_aware() {
    unsafe {
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

fn rect(r: RECT) -> Rect {
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

struct H(HANDLE);
impl Drop for H {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

// ── monitors ──
pub fn monitors() -> Vec<Monitor> {
    dpi_aware();
    unsafe extern "system" fn cb(h: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<HMONITOR>)).push(h) };
        BOOL(1)
    }
    let mut hs: Vec<HMONITOR> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut hs as *mut _ as isize));
    }
    let list = hs
        .into_iter()
        .filter_map(|h| unsafe {
            let mut mi = MONITORINFOEXW::default();
            mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
            if !GetMonitorInfoW(h, &mut mi as *mut _ as *mut MONITORINFO).as_bool() {
                return None;
            }
            let (mut dx, mut dy) = (96u32, 96u32);
            if GetDpiForMonitor(h, MDT_EFFECTIVE_DPI, &mut dx, &mut dy).is_err() {
                dx = 96;
            }
            let n = mi
                .szDevice
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(mi.szDevice.len());
            Some(Monitor {
                key: String::from_utf16_lossy(&mi.szDevice[..n]),
                index: 0,
                primary: mi.monitorInfo.dwFlags & 1 == 1,
                bounds: rect(mi.monitorInfo.rcMonitor),
                work: rect(mi.monitorInfo.rcWork),
                dpi: dx,
            })
        })
        .collect();
    order_monitors(list)
}

// ── processes ──
#[derive(Clone)]
struct Proc {
    exe: Option<String>,
    started: u64,
    elevated: bool,
}

fn proc_info(pid: u32) -> Option<Proc> {
    unsafe {
        let h = H(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
        let (mut c, mut e, mut k, mut u) = (
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
        );
        GetProcessTimes(h.0, &mut c, &mut e, &mut k, &mut u).ok()?;
        let started = ((c.dwHighDateTime as u64) << 32) | c.dwLowDateTime as u64;
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let exe = QueryFullProcessImageNameW(
            h.0,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut n,
        )
        .ok()
        .map(|_| String::from_utf16_lossy(&buf[..n as usize]));
        Some(Proc {
            exe,
            started,
            elevated: token_elevated(h.0).unwrap_or(false),
        })
    }
}

fn token_elevated(process: HANDLE) -> Option<bool> {
    unsafe {
        let mut tok = HANDLE::default();
        OpenProcessToken(process, TOKEN_QUERY, &mut tok).ok()?;
        let tok = H(tok);
        let mut el = TOKEN_ELEVATION::default();
        let mut ret = 0u32;
        GetTokenInformation(
            tok.0,
            TokenElevation,
            Some(&mut el as *mut _ as *mut core::ffi::c_void),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret,
        )
        .ok()?;
        Some(el.TokenIsElevated != 0)
    }
}

fn self_elevated() -> bool {
    token_elevated(unsafe { GetCurrentProcess() }).unwrap_or(false)
}

/// The process exists and S may query it (used to tell "still starting" from "exited").
pub fn is_alive(pid: u32) -> bool {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let h = H(h);
        let mut code = 0u32;
        windows::Win32::System::Threading::GetExitCodeProcess(h.0, &mut code).is_ok() && code == 259 // STILL_ACTIVE
    }
}

// ── windows ──
fn frame_of(h: HWND) -> Option<(Rect, Rect)> {
    unsafe {
        let mut outer = RECT::default();
        GetWindowRect(h, &mut outer).ok()?;
        let mut fr = RECT::default();
        let frame = if DwmGetWindowAttribute(
            h,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut fr as *mut _ as *mut core::ffi::c_void,
            std::mem::size_of::<RECT>() as u32,
        )
        .is_ok()
        {
            rect(fr)
        } else {
            rect(outer)
        };
        Some((rect(outer), frame))
    }
}

enum Skip {
    Gone,
    Hidden,
}

fn inspect(
    h: HWND,
    mons: &[Monitor],
    cache: &mut HashMap<u32, Option<Proc>>,
    self_el: bool,
) -> Result<(RawWindow, u32), Skip> {
    unsafe {
        if !IsWindow(Some(h)).as_bool() {
            return Err(Skip::Gone);
        }
        if !IsWindowVisible(h).as_bool() {
            return Err(Skip::Hidden);
        }
        let style = GetWindowLongPtrW(h, GWL_STYLE) as u32;
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        let appwin = ex & WS_EX_APPWINDOW.0 != 0;
        if ex & WS_EX_TOOLWINDOW.0 != 0 && !appwin {
            return Err(Skip::Hidden);
        }
        if GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid()) && !appwin {
            return Err(Skip::Hidden); // owned dialogs / popups follow their owner
        }
        // only the *length* of the title is read: untitled windows are helper surfaces
        if GetWindowTextLengthW(h) == 0 {
            return Err(Skip::Hidden);
        }
        let mut cloaked = 0u32;
        if DwmGetWindowAttribute(
            h,
            DWMWA_CLOAKED,
            &mut cloaked as *mut _ as *mut core::ffi::c_void,
            4,
        )
        .is_ok()
            && cloaked != 0
        {
            return Err(Skip::Hidden); // other virtual desktop / suspended app
        }
        let mut cls = [0u16; 128];
        let n = GetClassNameW(h, &mut cls).max(0) as usize;
        let class = String::from_utf16_lossy(&cls[..n]);
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let info = cache.entry(pid).or_insert_with(|| proc_info(pid)).clone();
        let (_, frame) = frame_of(h).ok_or(Skip::Gone)?;
        let state = if IsIconic(h).as_bool() {
            WinState::Minimized
        } else if IsZoomed(h).as_bool() {
            WinState::Maximized
        } else {
            WinState::Normal
        };
        let manage = classify(
            &class,
            info.as_ref().and_then(|p| p.exe.as_deref()),
            style & WS_CAPTION.0 == WS_CAPTION.0,
            info.is_some(),
            info.as_ref().is_some_and(|p| p.elevated),
            self_el,
            IsHungAppWindow(h).as_bool(),
        );
        Ok((
            RawWindow {
                key: WindowKey {
                    hwnd: h.0 as isize,
                    pid,
                    started: info.as_ref().map(|p| p.started).unwrap_or(0),
                },
                exe: info.and_then(|p| p.exe),
                frame,
                state,
                resizable: style & WS_THICKFRAME.0 != 0,
                manage,
                // minimised windows report an off-screen frame; their monitor is unknown until restored
                monitor: (state != WinState::Minimized)
                    .then(|| monitor_of(&frame, mons).map(|m| m.key.clone()))
                    .flatten(),
            },
            pid,
        ))
    }
}

/// Visible top-level application windows in Z order (S's own windows excluded).
pub fn enumerate(exclude_pid: u32, mons: &[Monitor]) -> Vec<RawWindow> {
    dpi_aware();
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
        BOOL(1)
    }
    let mut hs: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut hs as *mut _ as isize));
    }
    let self_el = self_elevated();
    let mut cache = HashMap::new();
    hs.into_iter()
        .filter_map(|h| inspect(h, mons, &mut cache, self_el).ok())
        .filter(|(_, pid)| *pid != exclude_pid)
        .map(|(w, _)| w)
        .collect()
}

/// Re-check a window immediately before using it: same handle, same process id, same process instance.
pub fn validate(k: &WindowKey, mons: &[Monitor]) -> Result<RawWindow, WinError> {
    dpi_aware();
    let h = HWND(k.hwnd as *mut _);
    let mut cache = HashMap::new();
    let (w, pid) = match inspect(h, mons, &mut cache, self_elevated()) {
        Ok(x) => x,
        Err(Skip::Gone) => return Err(WinError::Gone),
        Err(Skip::Hidden) => {
            // still exists but no longer a visible app window: check whether it was recycled first
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
            return Err(if pid != k.pid {
                WinError::Reused
            } else {
                WinError::Gone
            });
        }
    };
    if pid != k.pid || w.key.started != k.started || k.started == 0 {
        return Err(WinError::Reused);
    }
    Ok(w)
}

/// Move/resize one validated window so its *visible frame* equals `target` (physical px), without activating it.
/// `maximize` maximises it on the target monitor afterwards (snapshot restore of a maximised window).
pub fn place(
    k: &WindowKey,
    target: Rect,
    maximize: bool,
    mons: &[Monitor],
) -> Result<Placed, WinError> {
    let w = validate(k, mons)?;
    match w.manage {
        Manage::Manageable => {}
        Manage::Hung => return Err(WinError::Hung),
        Manage::Elevated | Manage::Restricted => return Err(WinError::PermissionDenied),
        _ => return Err(WinError::NotManageable),
    }
    let h = HWND(k.hwnd as *mut _);
    let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
    unsafe {
        if w.state != WinState::Normal {
            // leave minimised / maximised state without activating the window
            let mut wp = WINDOWPLACEMENT {
                length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                ..Default::default()
            };
            if GetWindowPlacement(h, &mut wp).is_ok() {
                wp.showCmd = SW_SHOWNOACTIVATE.0 as u32;
                wp.flags = Default::default();
                let _ = SetWindowPlacement(h, &wp);
            }
        }
        let set = |dest: Rect| -> Result<(), WinError> {
            SetWindowPos(h, None, dest.x, dest.y, dest.w, dest.h, flags).map_err(|_| {
                if GetLastError() == ERROR_ACCESS_DENIED {
                    WinError::PermissionDenied
                } else {
                    WinError::Failed
                }
            })
        };
        // outer rect = frame + invisible resize borders; borders depend on DPI, so moving across monitors with
        // different DPI takes two passes (the window rescales itself on WM_DPICHANGED after the first one)
        let dest = |target: Rect| -> Option<Rect> {
            let (outer, frame) = frame_of(h)?;
            let (l, t) = (frame.x - outer.x, frame.y - outer.y);
            let (r, b) = (
                (outer.right() - frame.right()) as i32,
                (outer.bottom() - frame.bottom()) as i32,
            );
            Some(Rect::new(
                target.x - l,
                target.y - t,
                target.w + l + r,
                target.h + t + b,
            ))
        };
        let from = monitor_of(&w.frame, mons).map(|m| m.key.clone());
        let to = monitor_of(&target, mons).map(|m| m.key.clone());
        if from != to || w.state == WinState::Minimized {
            set(dest(target).ok_or(WinError::Gone)?)?;
        }
        // the window may have closed or been recycled while we waited on it
        validate(k, mons)?;
        set(dest(target).ok_or(WinError::Gone)?)?;
        if maximize {
            // (Win32 has no non-activating maximise; used only when restoring a window that was saved maximised)
            let _ = ShowWindow(h, SW_MAXIMIZE);
        }
        let (_, actual) = frame_of(h).ok_or(WinError::Gone)?;
        if maximize {
            return Ok(Placed {
                actual,
                exact: IsZoomed(h).as_bool(),
                constrained: false,
            });
        }
        let (exact, constrained) = judge(&target, &actual);
        Ok(Placed {
            actual,
            exact,
            constrained,
        })
    }
}

#[cfg(test)]
mod tests {
    //! Uses a window created by this test process — never a user window.
    use super::*;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, WINDOW_EX_STYLE, WNDCLASSW,
        WS_OVERLAPPEDWINDOW, WS_VISIBLE,
    };
    use windows::core::w;

    fn test_window() -> HWND {
        unsafe extern "system" fn wndproc(
            h: HWND,
            m: u32,
            wp: windows::Win32::Foundation::WPARAM,
            lp: LPARAM,
        ) -> windows::Win32::Foundation::LRESULT {
            unsafe { DefWindowProcW(h, m, wp, lp) }
        }
        unsafe {
            let inst = GetModuleHandleW(None).unwrap();
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wndproc),
                hInstance: inst.into(),
                lpszClassName: w!("SWindowTest"),
                ..Default::default()
            };
            RegisterClassW(&wc);
            CreateWindowExW(
                WINDOW_EX_STYLE(0x0800_0000), // WS_EX_NOACTIVATE: never takes focus from the user
                w!("SWindowTest"),
                w!("s-window test"),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                100,
                100,
                500,
                400,
                None,
                None,
                Some(inst.into()),
                None,
            )
            .unwrap()
        }
    }

    #[test]
    fn place_validate_and_detect_reuse_on_own_test_window() {
        let mons = monitors();
        assert!(!mons.is_empty(), "at least one monitor");
        let h = test_window();
        let me = std::process::id();
        let all = enumerate(0, &mons);
        let w = all
            .iter()
            .find(|w| w.key.hwnd == h.0 as isize)
            .expect("test window enumerated");
        assert_eq!(w.key.pid, me);
        assert_eq!(w.manage, Manage::Manageable);
        assert!(
            enumerate(me, &mons).iter().all(|x| x.key.pid != me),
            "own windows excluded"
        );
        let key = w.key;
        let work = mons.iter().find(|m| m.primary).unwrap().work;
        let target = Rect::new(work.x + 40, work.y + 30, 640, 420);
        let p = place(&key, target, false, &mons).expect("placed");
        assert!(p.exact, "frame {:?} vs target {target:?}", p.actual);
        // PID reuse: same handle and pid but a different process instance
        assert_eq!(
            validate(
                &WindowKey {
                    started: key.started + 1,
                    ..key
                },
                &mons
            )
            .unwrap_err(),
            WinError::Reused
        );
        assert_eq!(
            place(
                &WindowKey {
                    pid: key.pid + 4,
                    ..key
                },
                target,
                false,
                &mons
            )
            .unwrap_err(),
            WinError::Reused
        );
        unsafe { DestroyWindow(h).unwrap() };
        // HWND gone (and possibly recycled later): never moved
        let e = place(&key, target, false, &mons).unwrap_err();
        assert!(matches!(e, WinError::Gone | WinError::Reused), "{e:?}");
    }
}
