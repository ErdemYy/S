//! Fullscreen / game detection without touching the other process: the OS layer reports the foreground window's
//! rectangle, whether it belongs to the shell or to S itself, its executable name (for the user's exceptions) and
//! Windows' own `SHQueryUserNotificationState`. Exclusive fullscreen surfaces that Windows does not report are a
//! documented limitation (no DLL injection, no DirectX hooks, no game memory).
use s_window::geom::{Monitor, Rect};
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum UserState {
    /// QUNS_ACCEPTS_NOTIFICATIONS / QUNS_QUIET_TIME / QUNS_APP
    Normal,
    /// QUNS_BUSY: a fullscreen app (incl. borderless) is in front
    Busy,
    /// QUNS_RUNNING_D3D_FULL_SCREEN: exclusive Direct3D fullscreen
    D3dFullscreen,
    /// QUNS_PRESENTATION_MODE
    Presentation,
    Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Foreground {
    pub rect: Rect,
    /// desktop, taskbar, Start, lock screen surfaces (`Progman`, `WorkerW`, `Shell_TrayWnd`, …)
    pub shell: bool,
    /// one of S's own windows
    pub own: bool,
    /// lower-case executable file name, if known
    pub exe: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Verdict {
    pub fullscreen: bool,
    /// the monitor the fullscreen window covers (`None` = every monitor, e.g. exclusive D3D without a rect)
    pub monitor_key: Option<String>,
    pub reason: &'static str,
}

const NONE: Verdict = Verdict {
    fullscreen: false,
    monitor_key: None,
    reason: "none",
};

/// A window "covers" a monitor when its rectangle includes the monitor's full bounds (borderless fullscreen
/// windows are often a pixel larger).
pub fn covers(win: &Rect, mon: &Rect) -> bool {
    win.x <= mon.x && win.y <= mon.y && win.right() >= mon.right() && win.bottom() >= mon.bottom()
}

pub fn classify(
    fg: Option<&Foreground>,
    mons: &[Monitor],
    state: UserState,
    exceptions: &[String],
) -> Verdict {
    let Some(fg) = fg else {
        return match state {
            UserState::D3dFullscreen | UserState::Presentation => Verdict {
                fullscreen: true,
                monitor_key: None,
                reason: "os",
            },
            _ => NONE,
        };
    };
    if fg.own || fg.shell {
        return NONE;
    }
    if let Some(exe) = &fg.exe
        && exceptions.iter().any(|e| e.eq_ignore_ascii_case(exe))
    {
        return Verdict {
            reason: "exception",
            ..NONE
        };
    }
    if let Some(m) = mons.iter().find(|m| covers(&fg.rect, &m.bounds)) {
        return Verdict {
            fullscreen: true,
            monitor_key: Some(m.key.clone()),
            reason: "covers",
        };
    }
    match state {
        UserState::D3dFullscreen | UserState::Presentation => Verdict {
            fullscreen: true,
            monitor_key: s_window::geom::monitor_of(&fg.rect, mons).map(|m| m.key.clone()),
            reason: "os",
        },
        _ => NONE,
    }
}

/// Does the verdict hide a surface on `monitor_key`?
pub fn hides(v: &Verdict, monitor_key: &str) -> bool {
    v.fullscreen && v.monitor_key.as_deref().is_none_or(|k| k == monitor_key)
}
