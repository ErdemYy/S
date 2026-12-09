mod audio;
mod media;
mod msg;
mod net;
mod power;
pub mod startup;
pub mod surface;
mod viz;

use crate::model::*;
use s_island::settings::ShortcutSettings;
use std::sync::mpsc::channel;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// COM (MTA) for the lifetime of a service thread.
pub(crate) struct Com(bool);
impl Com {
    pub fn mta() -> Com {
        Com(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

/// Bound for a synchronous request to a service thread (a stuck media app never blocks S).
const REPLY: Duration = Duration::from_secs(3);

/// All desktop services. Media / audio / visualizer start and stop with the user's settings; the message window
/// (shortcuts, power, display, foreground) lives as long as S.
pub struct Desk {
    sink: Sink,
    media: Mutex<Option<media::Media>>,
    audio: Mutex<Option<audio::Audio>>,
    viz: Mutex<Option<viz::Viz>>,
    msg: Mutex<Option<msg::Msg>>,
    net: Mutex<Option<net::Net>>,
    hotkeys: Mutex<Vec<HotkeyState>>,
}

impl Desk {
    pub fn new(sink: Sink) -> Self {
        let msg = msg::Msg::start(sink.clone());
        let net = net::Net::start(sink.clone());
        Desk {
            sink,
            media: Mutex::new(None),
            audio: Mutex::new(None),
            viz: Mutex::new(None),
            msg: Mutex::new(msg),
            net: Mutex::new(net),
            hotkeys: Mutex::new(Vec::new()),
        }
    }

    // ── media ──
    pub fn set_media(&self, on: bool) {
        let mut g = lock(&self.media);
        match (on, g.is_some()) {
            (true, false) => *g = Some(media::Media::start(self.sink.clone())),
            (false, true) => {
                if let Some(m) = g.take() {
                    m.stop();
                }
            }
            _ => {}
        }
    }
    pub fn media(&self) -> MediaState {
        match &*lock(&self.media) {
            Some(m) => lock(&m.state).clone(),
            None => MediaState::off(Avail::Disabled),
        }
    }
    pub fn media_select(&self, token: Option<String>) -> Result<(), DeskError> {
        if token.as_deref().is_some_and(|t| !valid_token(t)) {
            return Err(DeskError::Invalid);
        }
        let g = lock(&self.media);
        let m = g.as_ref().ok_or(DeskError::Unavailable)?;
        if let Some(t) = &token
            && !lock(&m.state).sessions.iter().any(|s| &s.token == t)
        {
            return Err(DeskError::StaleSession);
        }
        m.tx.send(media::Cmd::Select(token))
            .map_err(|_| DeskError::Unavailable)
    }
    pub fn media_control(&self, token: &str, a: MediaAction) -> Result<(), DeskError> {
        if !valid_token(token) {
            return Err(DeskError::Invalid);
        }
        let tx = lock(&self.media)
            .as_ref()
            .map(|m| m.tx.clone())
            .ok_or(DeskError::Unavailable)?;
        let (rt, rr) = channel();
        tx.send(media::Cmd::Control(token.to_owned(), a, rt))
            .map_err(|_| DeskError::Unavailable)?;
        rr.recv_timeout(REPLY).unwrap_or(Err(DeskError::Refused))
    }
    pub fn media_art(&self, token: &str) -> Result<Option<String>, DeskError> {
        if !valid_token(token) {
            return Err(DeskError::Invalid);
        }
        let tx = lock(&self.media)
            .as_ref()
            .map(|m| m.tx.clone())
            .ok_or(DeskError::Unavailable)?;
        let (rt, rr) = channel();
        tx.send(media::Cmd::Art(token.to_owned(), rt))
            .map_err(|_| DeskError::Unavailable)?;
        rr.recv_timeout(REPLY).unwrap_or(Ok(None))
    }

    // ── audio ──
    pub fn set_audio(&self, on: bool) {
        let mut g = lock(&self.audio);
        match (on, g.is_some()) {
            (true, false) => *g = Some(audio::Audio::start(self.sink.clone())),
            (false, true) => {
                if let Some(a) = g.take() {
                    a.stop();
                }
            }
            _ => {}
        }
    }
    pub fn audio(&self) -> AudioState {
        match &*lock(&self.audio) {
            Some(a) => lock(&a.state).clone(),
            None => AudioState::off(Avail::Disabled),
        }
    }
    pub fn set_volume(&self, pct: u32) -> Result<(), DeskError> {
        if pct > 100 {
            return Err(DeskError::Invalid);
        }
        let tx = lock(&self.audio)
            .as_ref()
            .map(|a| a.tx.clone())
            .ok_or(DeskError::Unavailable)?;
        let (rt, rr) = channel();
        tx.send(audio::Cmd::SetVolume(pct, rt))
            .map_err(|_| DeskError::Unavailable)?;
        rr.recv_timeout(REPLY).unwrap_or(Err(DeskError::Refused))
    }
    pub fn set_mute(&self, on: bool) -> Result<(), DeskError> {
        let tx = lock(&self.audio)
            .as_ref()
            .map(|a| a.tx.clone())
            .ok_or(DeskError::Unavailable)?;
        let (rt, rr) = channel();
        tx.send(audio::Cmd::SetMute(on, rt))
            .map_err(|_| DeskError::Unavailable)?;
        rr.recv_timeout(REPLY).unwrap_or(Err(DeskError::Refused))
    }

    /// Phase 14: per-app audio sessions of the default output (starts the audio service if needed).
    pub fn sessions(&self) -> Result<Vec<AppSession>, DeskError> {
        self.set_audio(true);
        let tx = lock(&self.audio)
            .as_ref()
            .map(|a| a.tx.clone())
            .ok_or(DeskError::Unavailable)?;
        let (rt, rr) = channel();
        tx.send(audio::Cmd::Sessions(rt))
            .map_err(|_| DeskError::Unavailable)?;
        rr.recv_timeout(REPLY).unwrap_or(Err(DeskError::Refused))
    }
    /// Change one session (found again by id at this moment; a closed session is `StaleSession`).
    pub fn set_session(
        &self,
        id: &str,
        volume: Option<u32>,
        mute: Option<bool>,
    ) -> Result<AppSession, DeskError> {
        if volume.is_some_and(|v| v > 100) || !id.starts_with("as") || id.len() != 18 {
            return Err(DeskError::Invalid);
        }
        let tx = lock(&self.audio)
            .as_ref()
            .map(|a| a.tx.clone())
            .ok_or(DeskError::Unavailable)?;
        let (rt, rr) = channel();
        tx.send(audio::Cmd::SetSession {
            id: id.into(),
            volume,
            mute,
            reply: rt,
        })
        .map_err(|_| DeskError::Unavailable)?;
        rr.recv_timeout(REPLY).unwrap_or(Err(DeskError::Refused))
    }

    // ── visualizer (loopback analysis) ──
    pub fn set_viz(&self, on: bool) {
        let mut g = lock(&self.viz);
        let alive = g.as_ref().is_some_and(|v| v.running());
        match (on, alive) {
            (true, false) => {
                if let Some(v) = g.take() {
                    v.stop();
                }
                *g = Some(viz::Viz::start(self.sink.clone()));
            }
            (false, _) => {
                if let Some(v) = g.take() {
                    v.stop();
                }
            }
            _ => {}
        }
    }
    pub fn viz_running(&self) -> bool {
        lock(&self.viz).as_ref().is_some_and(|v| v.running())
    }

    // ── power ──
    pub fn battery(&self) -> Battery {
        power::battery()
    }

    // ── message window: shortcuts + foreground ──
    pub fn set_hotkeys(&self, s: &ShortcutSettings) -> Vec<HotkeyState> {
        let states = match &*lock(&self.msg) {
            Some(m) => {
                let (rt, rr) = channel();
                m.send(msg::Cmd::Hotkeys(Box::new(s.clone()), rt));
                rr.recv_timeout(REPLY).unwrap_or_default()
            }
            None => Vec::new(),
        };
        let states = if states.is_empty() {
            s_island::settings::ShortcutAction::ALL
                .into_iter()
                .map(|a| HotkeyState {
                    action: a,
                    spec: s.spec(a).to_owned(),
                    status: HotkeyStatus::Unavailable,
                })
                .collect()
        } else {
            states
        };
        *lock(&self.hotkeys) = states.clone();
        states
    }
    pub fn hotkeys(&self) -> Vec<HotkeyState> {
        lock(&self.hotkeys).clone()
    }
    pub fn set_foreground_watch(&self, on: bool) {
        if let Some(m) = &*lock(&self.msg) {
            m.send(msg::Cmd::Watch(on));
        }
    }
    pub fn foreground_now(&self) -> ForegroundFacts {
        msg::facts()
    }

    /// Full exit: stop every thread, unregister every shortcut, unhook every WinEvent.
    pub fn shutdown(&self) {
        self.set_viz(false);
        self.set_media(false);
        self.set_audio(false);
        // cancelling waits for a running callback: never under the lock
        let net = lock(&self.net).take();
        drop(net);
        if let Some(m) = lock(&self.msg).take() {
            m.stop();
        }
        lock(&self.hotkeys).clear();
    }
}
