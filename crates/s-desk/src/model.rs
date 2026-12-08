//! Data the services publish. Everything is a snapshot of what Windows reports *now*; unknown values stay `None`
//! (ADR-0007: never a made-up 0). Raw media app ids, device ids and paths never leave this crate.
use s_island::fullscreen::{Foreground, UserState};
use s_island::settings::ShortcutAction;
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Avail {
    Available,
    /// the user switched the feature off (the service is stopped)
    Disabled,
    /// Windows reported no such facility / the API failed
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum PlayStatus {
    Closed,
    Opened,
    Changing,
    Stopped,
    Playing,
    Paused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Repeat {
    None,
    Track,
    List,
}

/// What the session itself says it supports. A control the session does not advertise is never shown as active.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MediaCaps {
    pub play: bool,
    pub pause: bool,
    pub toggle: bool,
    pub next: bool,
    pub previous: bool,
    pub seek: bool,
    pub shuffle: bool,
    pub repeat: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MediaSession {
    /// opaque, per-S-run token (`m1`, `m2`, …); stale tokens are refused
    pub token: String,
    /// display name derived from the app id (no path, no raw id)
    pub app: String,
    pub status: PlayStatus,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// the session offers a thumbnail (fetched on demand, in memory only)
    pub has_art: bool,
    /// changes when the track (and so the artwork) changes
    pub art_rev: u32,
    pub position_ms: Option<f64>,
    pub duration_ms: Option<f64>,
    /// wall-clock ms when Windows last updated the position (the UI interpolates while playing)
    pub position_at_ms: Option<f64>,
    pub rate: f64,
    pub shuffle: Option<bool>,
    pub repeat: Option<Repeat>,
    pub caps: MediaCaps,
    /// Windows' own "current session"
    pub system_current: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum PickReason {
    /// the user chose this session in the session picker
    User,
    /// the only (or most recently started) playing session
    Playing,
    /// Windows' current session
    System,
    /// the most recently active paused session
    Recent,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MediaState {
    pub availability: Avail,
    pub sessions: Vec<MediaSession>,
    pub selected: Option<String>,
    pub reason: Option<PickReason>,
}

impl MediaState {
    pub fn off(a: Avail) -> Self {
        MediaState {
            availability: a,
            sessions: Vec::new(),
            selected: None,
            reason: None,
        }
    }
    pub fn current(&self) -> Option<&MediaSession> {
        let t = self.selected.as_deref()?;
        self.sessions.iter().find(|s| s.token == t)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum MediaAction {
    TogglePlay,
    Play,
    Pause,
    Next,
    Previous,
    #[serde(rename_all = "camelCase")]
    Seek {
        position_ms: f64,
    },
    #[serde(rename_all = "camelCase")]
    Shuffle {
        on: bool,
    },
    #[serde(rename_all = "camelCase")]
    SetRepeat {
        mode: Repeat,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DeviceKind {
    Speakers,
    Headphones,
    Headset,
    Hdmi,
    Spdif,
    LineOut,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DeviceBus {
    Bluetooth,
    Usb,
    Internal,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AudioDevice {
    /// Windows' friendly name ("Speakers (Realtek(R) Audio)")
    pub name: String,
    pub kind: DeviceKind,
    pub bus: DeviceBus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AudioState {
    pub availability: Avail,
    /// 0–100 of the default render endpoint (`None` = unknown)
    pub volume: Option<u32>,
    pub muted: Option<bool>,
    pub device: Option<AudioDevice>,
    /// active render endpoints (names only), for the output-device list
    pub outputs: Vec<AudioDevice>,
    /// Phase 14: active capture endpoints and the default one — names and state only. No capture stream is ever
    /// opened (the microphone is never used, nothing is recorded).
    #[serde(default)]
    pub inputs: Vec<AudioDevice>,
    #[serde(default)]
    pub input: Option<AudioDevice>,
}

/// Phase 14: one per-application audio session on the default output (Core Audio session API).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AppSession {
    /// short hash of Windows' session instance identifier (stable while the session lives)
    pub id: String,
    /// executable file name (no path), or empty for the system sounds session
    pub app: String,
    pub pid: u32,
    pub system: bool,
    pub active: bool,
    /// 0–100
    pub volume: u32,
    pub muted: bool,
}

impl AudioState {
    pub fn off(a: Avail) -> Self {
        AudioState {
            availability: a,
            volume: None,
            muted: None,
            device: None,
            outputs: Vec::new(),
            inputs: Vec::new(),
            input: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DeviceChange {
    Connected,
    Removed,
    Default,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Battery {
    /// a system battery exists
    pub present: bool,
    pub percent: Option<u32>,
    /// on AC power (`None` = unknown)
    pub ac: Option<bool>,
    pub charging: bool,
    /// Windows' estimate; `None` while charging or when Windows does not know
    pub seconds_left: Option<u32>,
    pub saver: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum HotkeyStatus {
    Registered,
    Disabled,
    Invalid,
    /// another application already owns the combination (not taken over)
    Conflict,
    /// Ctrl+Alt+key types a character on the current keyboard layout (AltGr); not registered
    AltGr,
    /// the service is not running
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyState {
    pub action: ShortcutAction,
    pub spec: String,
    pub status: HotkeyStatus,
}

/// Raw foreground facts (classified by `s_island::fullscreen`).
#[derive(Debug, Clone, PartialEq)]
pub struct ForegroundFacts {
    pub window: Option<Foreground>,
    pub state: UserState,
}

/// Visualizer frame for the Island (the analysis result only — no audio samples beyond a 48-point preview line).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VizFrame {
    pub bands: Vec<u8>,
    pub peaks: Vec<u8>,
    pub wave: Vec<i8>,
    pub level: u8,
    pub silent: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DeskEvent {
    Media,
    /// volume / mute / default device changed; `own` = S itself changed it (no HUD)
    Audio {
        own: bool,
    },
    Device {
        change: DeviceChange,
        name: String,
    },
    Power,
    /// Windows reports that internet access came back / went away
    Network {
        online: bool,
    },
    Hotkey(ShortcutAction),
    Display,
    Foreground(ForegroundFacts),
    Viz(VizFrame),
    /// the visualizer stopped by itself (device lost / capture failed)
    VizStopped,
}

pub type Sink = std::sync::Arc<dyn Fn(DeskEvent) + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DeskError {
    Unavailable,
    /// the session token is not (or no longer) a live session
    StaleSession,
    /// the session does not advertise this control
    Unsupported,
    /// Windows refused the request
    Refused,
    Invalid,
}

impl DeskError {
    pub fn key(self) -> &'static str {
        match self {
            DeskError::Unavailable => "desk.err.unavailable",
            DeskError::StaleSession => "desk.err.stale",
            DeskError::Unsupported => "desk.err.unsupported",
            DeskError::Refused => "desk.err.refused",
            DeskError::Invalid => "desk.err.invalid",
        }
    }
}

/// Display name for a media app id (`SourceAppUserModelId`). Known ids map to product names; anything else is
/// reduced to a short, path-free name.
pub fn app_name(aumid: &str) -> String {
    let lower = aumid.to_ascii_lowercase();
    let known: &[(&str, &str)] = &[
        ("spotify", "Spotify"),
        ("msedge", "Microsoft Edge"),
        ("chrome", "Google Chrome"),
        ("308046b0af4a39cb", "Firefox"),
        ("firefox", "Firefox"),
        ("opera", "Opera"),
        ("brave", "Brave"),
        ("vivaldi", "Vivaldi"),
        ("zunemusic", "Media Player"),
        ("zunevideo", "Movies & TV"),
        ("applemusic", "Apple Music"),
        ("youtubemusic", "YouTube Music"),
        ("vlc", "VLC"),
        ("foobar2000", "foobar2000"),
        ("tidal", "TIDAL"),
        ("deezer", "Deezer"),
        ("discord", "Discord"),
    ];
    if let Some((_, n)) = known.iter().find(|(k, _)| lower.contains(k)) {
        return (*n).to_owned();
    }
    // last path / package segment, without ".exe", alphanumerics and spaces only
    let seg = aumid
        .rsplit(['\\', '/', '!'])
        .next()
        .unwrap_or(aumid)
        .trim_end_matches(".exe")
        .trim_end_matches(".EXE");
    let seg = seg.rsplit('.').next().unwrap_or(seg);
    let clean: String = seg
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ')
        .take(24)
        .collect();
    if clean.trim().is_empty() {
        "Media".to_owned()
    } else {
        clean
    }
}

/// Deterministic session choice (explainable): user choice → playing (Windows' current one if it plays, else the
/// one that started playing last) → Windows' current → most recently active.
pub fn pick(
    sessions: &[MediaSession],
    user: Option<&str>,
    started: &dyn Fn(&str) -> u64,
) -> Option<(String, PickReason)> {
    if let Some(u) = user
        && sessions.iter().any(|s| s.token == u)
    {
        return Some((u.to_owned(), PickReason::User));
    }
    let playing: Vec<&MediaSession> = sessions
        .iter()
        .filter(|s| s.status == PlayStatus::Playing)
        .collect();
    if let Some(s) = playing.iter().find(|s| s.system_current) {
        return Some((s.token.clone(), PickReason::Playing));
    }
    if let Some(s) = playing.iter().max_by_key(|s| started(&s.token)) {
        return Some((s.token.clone(), PickReason::Playing));
    }
    if let Some(s) = sessions.iter().find(|s| s.system_current) {
        return Some((s.token.clone(), PickReason::System));
    }
    sessions
        .iter()
        .filter(|s| matches!(s.status, PlayStatus::Paused | PlayStatus::Stopped))
        .max_by_key(|s| started(&s.token))
        .map(|s| (s.token.clone(), PickReason::Recent))
}

pub fn valid_token(t: &str) -> bool {
    t.len() >= 2
        && t.len() <= 12
        && t.starts_with('m')
        && t[1..].bytes().all(|b| b.is_ascii_digit())
}

/// Minimal standard base64 (artwork data URLs; no dependency).
pub fn base64(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        out.push(A[(n >> 18) as usize & 63] as char);
        out.push(A[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 {
            A[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            A[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Only PNG / JPEG / BMP / GIF thumbnails become data URLs; anything else is refused (never handed to the WebView).
pub fn image_data_url(bytes: &[u8]) -> Option<String> {
    const MAX: usize = 2 * 1024 * 1024;
    if bytes.len() < 8 || bytes.len() > MAX {
        return None;
    }
    let mime = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if bytes.starts_with(b"BM") {
        "image/bmp"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else {
        return None;
    };
    Some(format!("data:{mime};base64,{}", base64(bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(token: &str, status: PlayStatus, cur: bool) -> MediaSession {
        MediaSession {
            token: token.into(),
            app: "x".into(),
            status,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            has_art: false,
            art_rev: 0,
            position_ms: None,
            duration_ms: None,
            position_at_ms: None,
            rate: 1.0,
            shuffle: None,
            repeat: None,
            caps: MediaCaps::default(),
            system_current: cur,
        }
    }

    #[test]
    fn app_names_are_path_free() {
        assert_eq!(app_name("Spotify.exe"), "Spotify");
        assert_eq!(app_name("MSEdge"), "Microsoft Edge");
        assert_eq!(app_name("308046B0AF4A39CB"), "Firefox");
        assert_eq!(
            app_name("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"),
            "Media Player"
        );
        assert_eq!(
            app_name("C:\\Users\\me\\AppData\\Local\\Foo\\MyPlayer.exe"),
            "MyPlayer"
        );
        assert_eq!(app_name("Company.App_abc!App"), "App");
        assert_eq!(app_name("\\\\"), "Media");
        assert!(!app_name("C:\\secret\\path\\Thing.exe").contains('\\'));
    }

    #[test]
    fn session_pick_is_deterministic() {
        let t = |tok: &str| match tok {
            "m1" => 10,
            "m2" => 20,
            "m3" => 30,
            _ => 0,
        };
        let v = vec![
            s("m1", PlayStatus::Playing, false),
            s("m2", PlayStatus::Paused, true),
            s("m3", PlayStatus::Playing, false),
        ];
        assert_eq!(
            pick(&v, None, &t),
            Some(("m3".into(), PickReason::Playing)),
            "latest started playing"
        );
        assert_eq!(
            pick(&v, Some("m2"), &t),
            Some(("m2".into(), PickReason::User))
        );
        assert_eq!(
            pick(&v, Some("m9"), &t).unwrap().1,
            PickReason::Playing,
            "stale user choice ignored"
        );
        let v = vec![
            s("m1", PlayStatus::Playing, true),
            s("m3", PlayStatus::Playing, false),
        ];
        assert_eq!(
            pick(&v, None, &t).unwrap().0,
            "m1",
            "Windows' current wins among playing"
        );
        let v = vec![
            s("m1", PlayStatus::Paused, false),
            s("m2", PlayStatus::Stopped, true),
        ];
        assert_eq!(pick(&v, None, &t), Some(("m2".into(), PickReason::System)));
        let v = vec![
            s("m1", PlayStatus::Paused, false),
            s("m2", PlayStatus::Paused, false),
        ];
        assert_eq!(pick(&v, None, &t), Some(("m2".into(), PickReason::Recent)));
        assert_eq!(pick(&[], None, &t), None);
    }

    #[test]
    fn tokens_and_images() {
        assert!(valid_token("m1") && valid_token("m123"));
        assert!(
            !valid_token("m")
                && !valid_token("x1")
                && !valid_token("m1/../")
                && !valid_token("m12345678901234")
        );
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
        let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0];
        assert!(
            image_data_url(&png)
                .unwrap()
                .starts_with("data:image/png;base64,")
        );
        assert!(
            image_data_url(b"<svg onload=alert(1)>").is_none(),
            "no SVG/HTML into the WebView"
        );
        assert!(image_data_url(&[0u8; 4]).is_none());
    }
}

/// The start-up entry could not be written/removed (refused key/value, or the registry call failed). Carries no
/// path or registry detail on purpose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartupRefused;
