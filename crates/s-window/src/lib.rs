//! S native window manager (MODULE_CATALOG layer 3, Phase 05).
//! - Reads: monitor topology (bounds, work area, DPI) and the *manageable* top-level application windows.
//!   Window titles and contents are never read (only whether a title exists, to skip helper windows);
//!   no screenshots, no input hooks.
//! - Writes: only [`place`] — move / resize / restore / maximise one window, and only after re-validating that the
//!   handle still belongs to the same process instance (HWND and PID reuse are both detected).
//!   Nothing here closes, minimises, hides or focuses a window.
pub mod geom;
pub mod layout;
#[cfg(windows)]
mod win;

#[cfg(not(windows))]
use geom::Monitor;
use geom::Rect;
use serde::{Deserialize, Serialize};
use specta::Type;

/// Identity of a live window: handle + owning process id + that process's creation time (100 ns FILETIME).
/// A recycled HWND or PID fails validation because the triple no longer matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowKey {
    pub hwnd: isize,
    pub pid: u32,
    pub started: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum WinState {
    Normal,
    Minimized,
    Maximized,
}

/// Whether S may move a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Manage {
    Manageable,
    /// the process runs elevated (S never asks for administrator rights)
    Elevated,
    /// S cannot inspect the process (protected / other user) — treated as permission denied
    Restricted,
    /// shell, desktop, taskbar, lock / sign-in and other system surfaces
    System,
    /// no caption (splash, overlay) or a UWP frame host whose content belongs to another process
    Unsupported,
    /// not responding: S does not wait on hung windows
    Hung,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawWindow {
    pub key: WindowKey,
    /// full image path of the owning process (None when S may not query it)
    pub exe: Option<String>,
    /// visible frame (DWM extended frame bounds), physical px
    pub frame: Rect,
    pub state: WinState,
    pub resizable: bool,
    pub manage: Manage,
    /// key of the monitor holding most of the frame
    pub monitor: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum WinError {
    /// the window no longer exists (or is no longer shown)
    Gone,
    /// the handle now belongs to another process instance (HWND / PID reuse)
    Reused,
    NotManageable,
    /// Windows refused the move (UIPI: higher-integrity window)
    PermissionDenied,
    Hung,
    Failed,
    /// not available on this platform
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Placed {
    /// frame after the move, read back from the window
    pub actual: Rect,
    /// within a few pixels of the target (or maximised when asked)
    pub exact: bool,
    /// the window kept a larger size than asked (its minimum size)
    pub constrained: bool,
}

/// Pixel tolerance for "placed as asked" (DWM rounding at fractional DPI scales).
pub const TOLERANCE: i32 = 3;

#[cfg(windows)]
pub use win::{enumerate, is_alive, monitors, place, validate};

#[cfg(not(windows))]
pub fn monitors() -> Vec<Monitor> {
    vec![]
}
#[cfg(not(windows))]
pub fn enumerate(_exclude_pid: u32, _mons: &[Monitor]) -> Vec<RawWindow> {
    vec![]
}
#[cfg(not(windows))]
pub fn validate(_k: &WindowKey, _mons: &[Monitor]) -> Result<RawWindow, WinError> {
    Err(WinError::Unsupported)
}
#[cfg(not(windows))]
pub fn place(_k: &WindowKey, _t: Rect, _max: bool, _mons: &[Monitor]) -> Result<Placed, WinError> {
    Err(WinError::Unsupported)
}
#[cfg(not(windows))]
pub fn is_alive(_pid: u32) -> bool {
    false
}

/// Compare a read-back frame with the target.
pub fn judge(target: &Rect, actual: &Rect) -> (bool, bool) {
    let exact = actual.near(target, TOLERANCE);
    let constrained =
        !exact && (actual.w > target.w + TOLERANCE || actual.h > target.h + TOLERANCE);
    (exact, constrained)
}

/// Executable file names whose windows are system surfaces S never touches.
pub const SYSTEM_EXES: &[&str] = &[
    "csrss.exe",
    "winlogon.exe",
    "logonui.exe",
    "consent.exe",
    "dwm.exe",
    "lockapp.exe",
    "searchhost.exe",
    "searchui.exe",
    "startmenuexperiencehost.exe",
    "shellexperiencehost.exe",
    "textinputhost.exe",
    "sihost.exe",
    "credentialuibroker.exe",
    "smartscreen.exe",
    "securityhealthsystray.exe",
    "systemsettingsadminflows.exe",
];

/// Window classes of shell / desktop surfaces.
pub const SYSTEM_CLASSES: &[&str] = &[
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Progman",
    "WorkerW",
    "Windows.UI.Core.CoreWindow",
    "NotifyIconOverflowWindow",
    "TopLevelWindowForOverflowXamlIsland",
    "XamlExplorerHostIslandWindow",
    "ForegroundStaging",
    "MultitaskingViewFrame",
    "#32769",
];

/// Pure classification (unit-tested); the Windows layer gathers the inputs.
pub fn classify(
    class: &str,
    exe: Option<&str>,
    has_caption: bool,
    proc_ok: bool,
    elevated: bool,
    self_elevated: bool,
    hung: bool,
) -> Manage {
    let file = exe
        .and_then(|e| e.rsplit(['\\', '/']).next())
        .map(|f| f.to_ascii_lowercase());
    if SYSTEM_CLASSES.contains(&class) || file.as_deref().is_some_and(|f| SYSTEM_EXES.contains(&f))
    {
        return Manage::System;
    }
    // Explorer's desktop and taskbar are caught above; its folder windows are ordinary app windows
    if class == "ApplicationFrameWindow" || !has_caption {
        return Manage::Unsupported;
    }
    if !proc_ok {
        return Manage::Restricted;
    }
    if elevated && !self_elevated {
        return Manage::Elevated;
    }
    if hung {
        return Manage::Hung;
    }
    Manage::Manageable
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classification_protects_system_surfaces() {
        let c = |class, exe, cap, ok, el| classify(class, exe, cap, ok, el, false, false);
        assert_eq!(
            c(
                "Shell_TrayWnd",
                Some(r"C:\Windows\explorer.exe"),
                false,
                true,
                false
            ),
            Manage::System
        );
        assert_eq!(
            c(
                "CabinetWClass",
                Some(r"C:\Windows\explorer.exe"),
                true,
                true,
                false
            ),
            Manage::Manageable
        );
        assert_eq!(
            c(
                "Credential Dialog Xaml Host",
                Some(r"C:\Windows\System32\CredentialUIBroker.exe"),
                true,
                true,
                false
            ),
            Manage::System
        );
        assert_eq!(
            c(
                "$$$Secure UAP Dummy Window",
                Some(r"C:\Windows\System32\consent.exe"),
                true,
                true,
                false
            ),
            Manage::System
        );
        assert_eq!(
            c(
                "ApplicationFrameWindow",
                Some(r"C:\Windows\System32\ApplicationFrameHost.exe"),
                true,
                true,
                false
            ),
            Manage::Unsupported
        );
        assert_eq!(
            c(
                "Chrome_WidgetWin_1",
                Some(r"C:\x\app.exe"),
                true,
                true,
                true
            ),
            Manage::Elevated
        );
        assert_eq!(
            c("Chrome_WidgetWin_1", None, true, false, false),
            Manage::Restricted
        );
        assert_eq!(
            c("Splash", Some(r"C:\x\app.exe"), false, true, false),
            Manage::Unsupported
        );
        assert_eq!(
            classify("X", Some(r"C:\x\app.exe"), true, true, false, false, true),
            Manage::Hung
        );
        assert_eq!(
            classify("X", Some(r"C:\x\app.exe"), true, true, true, true, false),
            Manage::Manageable,
            "elevated S may move elevated windows"
        );
    }

    #[test]
    fn judge_reports_minimum_size_honestly() {
        let t = Rect::new(0, 0, 400, 300);
        assert_eq!(judge(&t, &Rect::new(1, 2, 401, 299)), (true, false));
        assert_eq!(
            judge(&t, &Rect::new(0, 0, 640, 480)),
            (false, true),
            "window kept its minimum size"
        );
        assert_eq!(
            judge(&t, &Rect::new(200, 0, 400, 300)),
            (false, false),
            "moved elsewhere: not exact, not min-size"
        );
    }
}
