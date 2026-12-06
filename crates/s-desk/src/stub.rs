//! Non-Windows builds: every service reports `Unavailable` (S targets Windows; this keeps the crate portable).
use crate::model::*;
use s_island::settings::ShortcutSettings;

pub struct Desk;

impl Desk {
    pub fn new(_sink: Sink) -> Self {
        Desk
    }
    pub fn set_media(&self, _on: bool) {}
    pub fn media(&self) -> MediaState {
        MediaState::off(Avail::Unavailable)
    }
    pub fn media_select(&self, _token: Option<String>) -> Result<(), DeskError> {
        Err(DeskError::Unavailable)
    }
    pub fn media_control(&self, _token: &str, _a: MediaAction) -> Result<(), DeskError> {
        Err(DeskError::Unavailable)
    }
    pub fn media_art(&self, _token: &str) -> Result<Option<String>, DeskError> {
        Err(DeskError::Unavailable)
    }
    pub fn set_audio(&self, _on: bool) {}
    pub fn sessions(&self) -> Result<Vec<AppSession>, DeskError> {
        Err(DeskError::Unavailable)
    }
    pub fn set_session(
        &self,
        _id: &str,
        _v: Option<u32>,
        _m: Option<bool>,
    ) -> Result<AppSession, DeskError> {
        Err(DeskError::Unavailable)
    }
    pub fn audio(&self) -> AudioState {
        AudioState::off(Avail::Unavailable)
    }
    pub fn set_volume(&self, _pct: u32) -> Result<(), DeskError> {
        Err(DeskError::Unavailable)
    }
    pub fn set_mute(&self, _on: bool) -> Result<(), DeskError> {
        Err(DeskError::Unavailable)
    }
    pub fn set_viz(&self, _on: bool) {}
    pub fn viz_running(&self) -> bool {
        false
    }
    pub fn battery(&self) -> Battery {
        Battery {
            present: false,
            percent: None,
            ac: None,
            charging: false,
            seconds_left: None,
            saver: false,
        }
    }
    pub fn set_hotkeys(&self, _s: &ShortcutSettings) -> Vec<HotkeyState> {
        Vec::new()
    }
    pub fn hotkeys(&self) -> Vec<HotkeyState> {
        Vec::new()
    }
    pub fn set_foreground_watch(&self, _on: bool) {}
    pub fn foreground_now(&self) -> ForegroundFacts {
        ForegroundFacts {
            window: None,
            state: s_island::fullscreen::UserState::Unknown,
        }
    }
    pub fn shutdown(&self) {}
}

pub mod startup {
    pub fn is_registered(_key: &str, _name: &str) -> Option<bool> {
        None
    }
    pub fn register(_key: &str, _name: &str, _cmd: &str) -> Result<(), crate::StartupRefused> {
        Err(crate::StartupRefused)
    }
    pub fn unregister(_key: &str, _name: &str) -> Result<(), crate::StartupRefused> {
        Err(crate::StartupRefused)
    }
}

pub mod surface {
    use s_window::geom::Rect;
    pub fn place(_hwnd: isize, _r: Rect, _topmost: bool) -> bool {
        false
    }
    pub fn hide(_hwnd: isize) {}
}
