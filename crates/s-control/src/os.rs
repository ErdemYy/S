//! The two seams of the engine.
//! - [`Os`]: the Windows adapters owned by this crate (display, network, radios, devices, power, windows, clipboard,
//!   capture, Settings links). `win::WinOs` is the real one; `synth::Synth` wraps it in test mode so reads stay real
//!   while every change is simulated and recorded (automated tests never power off, lock, disconnect or re-mode the
//!   real computer).
//! - [`Host`]: what the shell provides from other engines — the Phase 13 audio service (master + per-app sessions),
//!   the Phase 05/13 application registry and launcher, the user's authorised roots for file actions and Windows'
//!   own save dialog. This keeps `s-control` free of dependencies on higher layers.
use crate::action::{Action, CaptureTarget, WinOp};
use crate::error::CtlError;
use crate::model::*;

/// What a single frame is taken from (Phase 23, S Vision). The region is in physical virtual-screen pixels and may
/// have negative coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameTarget {
    Display(String),
    Window(String),
    Region { x: i32, y: i32, w: i32, h: i32 },
}

/// One frame in memory: top-down, opaque BGRA.
#[derive(Clone, PartialEq, Eq)]
pub struct Frame {
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
    /// a window inside the area refuses to be captured; Windows left it out or black and S does not work around it
    pub protected: bool,
    /// not the real screen (test mode)
    pub synthetic: bool,
}

pub trait Os: Send + Sync {
    fn displays(&self) -> Displays;
    /// Returns the brightness read back after the change, when readable.
    fn set_brightness(&self, display: &str, percent: u8) -> Result<Option<u8>, CtlError>;
    /// Apply a display mode / orientation / topology change and return how to undo it.
    fn apply_display(&self, a: &Action) -> Result<Box<dyn FnOnce() + Send>, CtlError>;

    fn network(&self) -> Network;
    /// Returns the radio state read back after the request.
    fn set_radio(&self, kind: RadioKind, on: bool) -> Result<Option<bool>, CtlError>;
    fn wifi_connect(&self, ssid: &str) -> Result<(), CtlError>;
    fn wifi_disconnect(&self) -> Result<(), CtlError>;

    fn devices(&self) -> Devices;

    fn power(&self) -> Power;
    fn set_power_plan(&self, guid: &str) -> Result<(), CtlError>;
    fn lock(&self) -> Result<(), CtlError>;
    fn suspend(&self, hibernate: bool) -> Result<(), CtlError>;
    /// Windows' own shutdown timer (no force flags).
    fn shutdown(&self, restart: bool, grace_s: u32) -> Result<(), CtlError>;
    fn abort_shutdown(&self) -> Result<(), CtlError>;

    fn windows(&self) -> Vec<WindowRow>;
    /// Re-validated identity of a window (HWND + PID + process start); `Stale` when it changed.
    fn window_fingerprint(&self, key: &s_window::WindowKey) -> Result<String, CtlError>;
    fn window_op(&self, key: &s_window::WindowKey, op: WinOp) -> Result<(), CtlError>;
    /// Ask the window to close (WM_CLOSE): the application may still ask the user to save; nothing is killed.
    fn close_window(&self, key: &s_window::WindowKey) -> Result<(), CtlError>;

    /// Explicit user request only; the text is returned to the caller and never stored or logged.
    fn clipboard_read(&self) -> Result<Option<String>, CtlError>;
    fn clipboard_write(&self, text: &str) -> Result<(), CtlError>;
    /// PNG bytes, in memory only.
    fn capture(&self, target: &CaptureTarget) -> Result<Vec<u8>, CtlError>;
    /// One frame as pixels for S Vision. Refused on the secure desktop, for protected and for minimised windows.
    fn capture_frame(&self, _target: &FrameTarget) -> Result<Frame, CtlError> {
        Err(CtlError::Unsupported("ctl.r.captureFailed".into()))
    }
    /// Capture straight to the clipboard (bitmap + PNG formats); nothing touches the disk.
    fn capture_to_clipboard(&self, target: &CaptureTarget) -> Result<(), CtlError>;

    fn open_settings(&self, page: SettingsPage) -> Result<(), CtlError>;
    /// Open a resolved, authorised, non-executable file / folder with its default handler, or select it in Explorer.
    fn open_path(&self, path: &std::path::Path, reveal: bool) -> Result<(), CtlError>;
    /// Windows' own save dialog, then write the PNG there; `false` = the user cancelled.
    fn save_png(&self, png: &[u8]) -> Result<bool, CtlError>;
}

/// Audio session as the shell's Phase 13 audio service reports it.
pub trait Host: Send + Sync {
    fn master_volume(&self) -> Option<u8>;
    fn set_master_volume(&self, percent: u8) -> Result<(), CtlError>;
    fn set_master_mute(&self, muted: bool) -> Result<(), CtlError>;
    fn audio_available(&self) -> Avail;
    /// Identity of a per-app session right now (instance id + pid); `Stale` / `NotFound` when it went away.
    fn session_fingerprint(&self, session: &str) -> Result<String, CtlError>;
    /// Returns the value read back.
    fn set_session_volume(&self, session: &str, percent: u8) -> Result<u8, CtlError>;
    fn set_session_mute(&self, session: &str, muted: bool) -> Result<(), CtlError>;

    fn app_fingerprint(&self, app: &str) -> Result<String, CtlError>;
    fn app_name(&self, app: &str) -> Option<String>;
    /// Returns the i18n key of the honest result (started / not running after start / …).
    fn launch_app(&self, app: &str) -> Result<String, CtlError>;

    /// The user's authorised roots right now (registered project folders, granted Knowledge sources):
    /// (record id, label, folder). Revoking a root in its own screen removes it here at once.
    fn roots(&self) -> Vec<(String, String, std::path::PathBuf)>;
}
