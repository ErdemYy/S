//! Site permissions: one decision per (profile, origin, kind). Only kinds the engine really reports exist here; there
//! is no toggle for something WebView2 does not ask about. Sensitive kinds default to "ask". A site's microphone
//! permission has nothing to do with S Voice and is never derived from it.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Camera,
    Microphone,
    Geolocation,
    Notifications,
    ClipboardRead,
    MultipleDownloads,
    FileReadWrite,
    Autoplay,
    LocalFonts,
    MidiSysex,
    WindowManagement,
    OtherSensors,
    /// pop-up windows (decided by S Browser's own new-window policy)
    Popups,
    /// screen sharing (the engine's ScreenCaptureStarting event)
    ScreenCapture,
    /// links to other programs (mailto:, tel:, …)
    ExternalApps,
}

impl Kind {
    pub const ALL: [Kind; 15] = [
        Kind::Camera,
        Kind::Microphone,
        Kind::Geolocation,
        Kind::Notifications,
        Kind::ClipboardRead,
        Kind::MultipleDownloads,
        Kind::FileReadWrite,
        Kind::Autoplay,
        Kind::LocalFonts,
        Kind::MidiSysex,
        Kind::WindowManagement,
        Kind::OtherSensors,
        Kind::Popups,
        Kind::ScreenCapture,
        Kind::ExternalApps,
    ];
    /// `COREWEBVIEW2_PERMISSION_KIND` values (WebView2 SDK).
    pub fn from_engine(k: i32) -> Option<Kind> {
        Some(match k {
            1 => Kind::Microphone,
            2 => Kind::Camera,
            3 => Kind::Geolocation,
            4 => Kind::Notifications,
            5 => Kind::OtherSensors,
            6 => Kind::ClipboardRead,
            7 => Kind::MultipleDownloads,
            8 => Kind::FileReadWrite,
            9 => Kind::Autoplay,
            10 => Kind::LocalFonts,
            11 => Kind::MidiSysex,
            12 => Kind::WindowManagement,
            _ => return None,
        })
    }
    pub fn key(self) -> &'static str {
        match self {
            Kind::Camera => "camera",
            Kind::Microphone => "microphone",
            Kind::Geolocation => "geolocation",
            Kind::Notifications => "notifications",
            Kind::ClipboardRead => "clipboardRead",
            Kind::MultipleDownloads => "multipleDownloads",
            Kind::FileReadWrite => "fileReadWrite",
            Kind::Autoplay => "autoplay",
            Kind::LocalFonts => "localFonts",
            Kind::MidiSysex => "midiSysex",
            Kind::WindowManagement => "windowManagement",
            Kind::OtherSensors => "otherSensors",
            Kind::Popups => "popups",
            Kind::ScreenCapture => "screenCapture",
            Kind::ExternalApps => "externalApps",
        }
    }
    pub fn parse(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.key() == s)
    }
    /// Without a stored decision: ask the user, block, or leave it to the engine's own default.
    pub fn default_decision(self) -> Decision {
        match self {
            Kind::Popups => Decision::Block,
            // the engine's autoplay policy (muted autoplay allowed) is kept
            Kind::Autoplay => Decision::Engine,
            _ => Decision::Ask,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Decision {
    Ask,
    Allow,
    Block,
    /// not decided by S Browser: the engine's default behaviour applies
    Engine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Persist {
    /// until this browser window closes
    Session,
    /// stored for the profile
    Always,
}

/// In-memory session decisions of one window (never written to disk).
#[derive(Debug, Default)]
pub struct SessionGrants {
    items: Vec<(String, Kind, Decision)>,
}
impl SessionGrants {
    pub fn get(&self, origin: &str, k: Kind) -> Option<Decision> {
        self.items
            .iter()
            .find(|(o, kk, _)| o == origin && *kk == k)
            .map(|x| x.2)
    }
    pub fn set(&mut self, origin: &str, k: Kind, d: Decision) {
        self.items.retain(|(o, kk, _)| !(o == origin && *kk == k));
        if self.items.len() < 1000 {
            self.items.push((origin.to_string(), k, d));
        }
    }
    pub fn clear_origin(&mut self, origin: &str) {
        self.items.retain(|(o, _, _)| o != origin);
    }
}
