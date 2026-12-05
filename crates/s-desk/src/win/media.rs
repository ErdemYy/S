//! Windows Global System Media Transport Controls. One worker thread owns every WinRT object; event handlers only
//! post "refresh" to it. Metadata and artwork stay in memory (nothing is written to disk, the database or the
//! Timeline). Transport controls are only attempted when the session advertises them.
use crate::model::*;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as St,
};
use windows::Media::MediaPlaybackAutoRepeatMode as Rep;
use windows::Storage::Streams::DataReader;
use windows_core::Interface;

pub enum Cmd {
    Refresh,
    Select(Option<String>),
    Control(String, MediaAction, Sender<Result<(), DeskError>>),
    Art(String, Sender<Result<Option<String>, DeskError>>),
    Stop,
}

pub struct Media {
    pub tx: Sender<Cmd>,
    pub state: Arc<Mutex<MediaState>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Media {
    pub fn start(sink: Sink) -> Media {
        let (tx, rx) = channel();
        let state = Arc::new(Mutex::new(MediaState::off(Avail::Unavailable)));
        let st = state.clone();
        let tx2 = tx.clone();
        let thread = std::thread::Builder::new()
            .name("s-desk-media".into())
            .spawn(move || worker(rx, tx2, st, sink))
            .ok();
        Media { tx, state, thread }
    }
    pub fn stop(mut self) {
        let _ = self.tx.send(Cmd::Stop);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

struct Tracked {
    session: Session,
    token: String,
    regs: [i64; 3],
    started: u64,
    playing: bool,
    track: String,
    art_rev: u32,
}

/// 100-ns ticks since 1601-01-01 → Unix ms.
fn unix_ms(universal: i64) -> f64 {
    (universal - 116_444_736_000_000_000) as f64 / 10_000.0
}

fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64() * 1000.0)
        .unwrap_or(0.0)
}

fn worker(rx: Receiver<Cmd>, tx: Sender<Cmd>, state: Arc<Mutex<MediaState>>, sink: Sink) {
    let _com = super::Com::mta();
    let mgr = match Manager::RequestAsync().and_then(|op| op.join()) {
        Ok(m) => m,
        Err(_) => {
            *super::lock(&state) = MediaState::off(Avail::Unavailable);
            sink(DeskEvent::Media);
            // keep answering until stopped (every request is "unavailable")
            for c in rx {
                match c {
                    Cmd::Stop => break,
                    Cmd::Control(_, _, r) => {
                        let _ = r.send(Err(DeskError::Unavailable));
                    }
                    Cmd::Art(_, r) => {
                        let _ = r.send(Err(DeskError::Unavailable));
                    }
                    _ => {}
                }
            }
            return;
        }
    };
    let t1 = tx.clone();
    let r1 = mgr
        .SessionsChanged(&TypedEventHandler::new(move |_, _| {
            let _ = t1.send(Cmd::Refresh);
            Ok(())
        }))
        .ok();
    let t2 = tx.clone();
    let r2 = mgr
        .CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
            let _ = t2.send(Cmd::Refresh);
            Ok(())
        }))
        .ok();
    let mut tracked: HashMap<String, Tracked> = HashMap::new();
    let mut next_token = 0u32;
    let mut user: Option<String> = None;
    let mut tick = 0u64;
    let mut dirty = true;
    loop {
        if dirty {
            // coalesce bursts (a track change fires several events)
            let until = Instant::now() + Duration::from_millis(60);
            while let Ok(c) = rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                match c {
                    Cmd::Refresh => {}
                    other => {
                        if handle(other, &tracked, &mut user, &tx) {
                            unregister(&mgr, r1, r2, &mut tracked);
                            return;
                        }
                    }
                }
            }
            tick += 1;
            refresh(
                &mgr,
                &tx,
                &mut tracked,
                &mut next_token,
                &user,
                tick,
                &state,
                &sink,
            );
            dirty = false;
        }
        match rx.recv() {
            Ok(Cmd::Refresh) => dirty = true,
            Ok(Cmd::Select(t)) => {
                user = t;
                dirty = true;
            }
            Ok(other) => {
                if handle(other, &tracked, &mut user, &tx) {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    unregister(&mgr, r1, r2, &mut tracked);
}

fn unregister(
    mgr: &Manager,
    r1: Option<i64>,
    r2: Option<i64>,
    tracked: &mut HashMap<String, Tracked>,
) {
    if let Some(r) = r1 {
        let _ = mgr.RemoveSessionsChanged(r);
    }
    if let Some(r) = r2 {
        let _ = mgr.RemoveCurrentSessionChanged(r);
    }
    for (_, t) in tracked.drain() {
        drop_regs(&t);
    }
}

/// A session event handler that only asks the worker to refresh.
fn on_change<A: windows_core::RuntimeType + 'static>(
    tx: &Sender<Cmd>,
) -> TypedEventHandler<Session, A> {
    let tx = tx.clone();
    TypedEventHandler::new(move |_, _| {
        let _ = tx.send(Cmd::Refresh);
        Ok(())
    })
}

fn drop_regs(t: &Tracked) {
    let _ = t.session.RemoveMediaPropertiesChanged(t.regs[0]);
    let _ = t.session.RemovePlaybackInfoChanged(t.regs[1]);
    let _ = t.session.RemoveTimelinePropertiesChanged(t.regs[2]);
}

/// Returns true when the worker must stop.
fn handle(
    c: Cmd,
    tracked: &HashMap<String, Tracked>,
    user: &mut Option<String>,
    tx: &Sender<Cmd>,
) -> bool {
    match c {
        Cmd::Stop => return true,
        Cmd::Refresh => {}
        Cmd::Select(t) => {
            *user = t;
            let _ = tx.send(Cmd::Refresh);
        }
        Cmd::Control(token, a, reply) => {
            let r = match tracked.values().find(|t| t.token == token) {
                None => Err(DeskError::StaleSession),
                Some(t) => control(&t.session, a),
            };
            let _ = reply.send(r);
        }
        Cmd::Art(token, reply) => {
            let r = match tracked.values().find(|t| t.token == token) {
                None => Err(DeskError::StaleSession),
                Some(t) => Ok(art(&t.session)),
            };
            let _ = reply.send(r);
        }
    }
    false
}

fn caps(s: &Session) -> MediaCaps {
    let Ok(c) = s.GetPlaybackInfo().and_then(|p| p.Controls()) else {
        return MediaCaps::default();
    };
    let b = |r: windows_core::Result<bool>| r.unwrap_or(false);
    MediaCaps {
        play: b(c.IsPlayEnabled()),
        pause: b(c.IsPauseEnabled()),
        toggle: b(c.IsPlayPauseToggleEnabled()),
        next: b(c.IsNextEnabled()),
        previous: b(c.IsPreviousEnabled()),
        seek: b(c.IsPlaybackPositionEnabled()),
        shuffle: b(c.IsShuffleEnabled()),
        repeat: b(c.IsRepeatEnabled()),
    }
}

fn control(s: &Session, a: MediaAction) -> Result<(), DeskError> {
    let c = caps(s);
    let op = match a {
        MediaAction::TogglePlay if c.toggle => s.TryTogglePlayPauseAsync(),
        MediaAction::TogglePlay if c.play || c.pause => {
            let playing = s
                .GetPlaybackInfo()
                .and_then(|p| p.PlaybackStatus())
                .is_ok_and(|x| x == St::Playing);
            if playing && c.pause {
                s.TryPauseAsync()
            } else if !playing && c.play {
                s.TryPlayAsync()
            } else {
                return Err(DeskError::Unsupported);
            }
        }
        MediaAction::Play if c.play => s.TryPlayAsync(),
        MediaAction::Pause if c.pause => s.TryPauseAsync(),
        MediaAction::Next if c.next => s.TrySkipNextAsync(),
        MediaAction::Previous if c.previous => s.TrySkipPreviousAsync(),
        MediaAction::Seek { position_ms } if c.seek => {
            if !position_ms.is_finite() || position_ms < 0.0 {
                return Err(DeskError::Invalid);
            }
            let end = s
                .GetTimelineProperties()
                .and_then(|t| {
                    Ok((t.EndTime()?.Duration - t.StartTime()?.Duration) as f64 / 10_000.0)
                })
                .unwrap_or(0.0);
            if end > 0.0 && position_ms > end {
                return Err(DeskError::Invalid);
            }
            s.TryChangePlaybackPositionAsync((position_ms * 10_000.0) as i64)
        }
        MediaAction::Shuffle { on } if c.shuffle => s.TryChangeShuffleActiveAsync(on),
        MediaAction::SetRepeat { mode } if c.repeat => s.TryChangeAutoRepeatModeAsync(match mode {
            Repeat::None => Rep::None,
            Repeat::Track => Rep::Track,
            Repeat::List => Rep::List,
        }),
        _ => return Err(DeskError::Unsupported),
    };
    match op.and_then(|o| o.join()) {
        Ok(true) => Ok(()),
        _ => Err(DeskError::Refused),
    }
}

fn art(s: &Session) -> Option<String> {
    let props = s.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    let r = props.Thumbnail().ok()?;
    let stream = r.OpenReadAsync().ok()?.join().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > 2 * 1024 * 1024 {
        return None;
    }
    let input: windows::Storage::Streams::IInputStream = stream.cast().ok()?;
    let reader = DataReader::CreateDataReader(&input).ok()?;
    let op = reader.LoadAsync(size as u32).ok()?;
    let n = op
        .cast::<windows_future::IAsyncOperation<u32>>()
        .ok()?
        .join()
        .ok()?;
    let mut buf = vec![0u8; n as usize];
    reader.ReadBytes(&mut buf).ok()?;
    let _ = reader.DetachStream();
    image_data_url(&buf)
}

#[allow(clippy::too_many_arguments)]
fn refresh(
    mgr: &Manager,
    tx: &Sender<Cmd>,
    tracked: &mut HashMap<String, Tracked>,
    next_token: &mut u32,
    user: &Option<String>,
    tick: u64,
    state: &Arc<Mutex<MediaState>>,
    sink: &Sink,
) {
    let current_id = mgr
        .GetCurrentSession()
        .and_then(|s| s.SourceAppUserModelId())
        .map(|h| h.to_string())
        .ok();
    let list = mgr.GetSessions().ok();
    let n = list.as_ref().and_then(|l| l.Size().ok()).unwrap_or(0);
    let mut seen: Vec<String> = Vec::new();
    let mut out: Vec<MediaSession> = Vec::new();
    for i in 0..n.min(16) {
        let Some(s) = list.as_ref().and_then(|l| l.GetAt(i).ok()) else {
            continue;
        };
        let Ok(id) = s.SourceAppUserModelId().map(|h| h.to_string()) else {
            continue;
        };
        if seen.contains(&id) {
            continue;
        }
        seen.push(id.clone());
        let t = tracked.entry(id.clone()).or_insert_with(|| {
            *next_token += 1;
            let r0 = s.MediaPropertiesChanged(&on_change(tx)).unwrap_or(0);
            let r1 = s.PlaybackInfoChanged(&on_change(tx)).unwrap_or(0);
            let r2 = s.TimelinePropertiesChanged(&on_change(tx)).unwrap_or(0);
            Tracked {
                session: s.clone(),
                token: format!("m{}", *next_token),
                regs: [r0, r1, r2],
                started: 0,
                playing: false,
                track: String::new(),
                art_rev: 0,
            }
        });
        let props = s.TryGetMediaPropertiesAsync().and_then(|o| o.join()).ok();
        let txt = |f: &dyn Fn() -> windows_core::Result<windows_core::HSTRING>| {
            f().map(|h| h.to_string())
                .unwrap_or_default()
                .chars()
                .take(200)
                .collect::<String>()
        };
        let (title, artist, album, has_art) = match &props {
            Some(p) => (
                txt(&|| p.Title()),
                txt(&|| p.Artist()),
                txt(&|| p.AlbumTitle()),
                p.Thumbnail().is_ok(),
            ),
            None => Default::default(),
        };
        let key = format!("{title}\u{1}{artist}\u{1}{album}");
        if key != t.track {
            t.track = key;
            t.art_rev = t.art_rev.wrapping_add(1);
        }
        let info = s.GetPlaybackInfo().ok();
        let status = match info.as_ref().and_then(|p| p.PlaybackStatus().ok()) {
            Some(St::Playing) => PlayStatus::Playing,
            Some(St::Paused) => PlayStatus::Paused,
            Some(St::Stopped) => PlayStatus::Stopped,
            Some(St::Changing) => PlayStatus::Changing,
            Some(St::Opened) => PlayStatus::Opened,
            _ => PlayStatus::Closed,
        };
        // "started playing" order: set on each transition into Playing
        let playing = status == PlayStatus::Playing;
        if playing && !t.playing {
            t.started = tick;
        }
        t.playing = playing;
        let shuffle = info
            .as_ref()
            .and_then(|p| p.IsShuffleActive().ok())
            .and_then(|r| r.Value().ok());
        let repeat = info
            .as_ref()
            .and_then(|p| p.AutoRepeatMode().ok())
            .and_then(|r| r.Value().ok())
            .map(|m| match m {
                Rep::Track => Repeat::Track,
                Rep::List => Repeat::List,
                _ => Repeat::None,
            });
        let rate = info
            .as_ref()
            .and_then(|p| p.PlaybackRate().ok())
            .and_then(|r| r.Value().ok())
            .unwrap_or(1.0);
        let tl = s.GetTimelineProperties().ok();
        let (position_ms, duration_ms, position_at_ms) = match &tl {
            Some(tl) => {
                let start = tl.StartTime().map(|x| x.Duration).unwrap_or(0);
                let end = tl.EndTime().map(|x| x.Duration).unwrap_or(0);
                let pos = tl.Position().map(|x| x.Duration).ok();
                let at = tl.LastUpdatedTime().map(|d| unix_ms(d.UniversalTime)).ok();
                let dur = end - start;
                if dur > 0 {
                    (
                        pos.map(|p| ((p - start).max(0)) as f64 / 10_000.0),
                        Some(dur as f64 / 10_000.0),
                        at.filter(|a| *a > 0.0 && *a <= now_ms() + 60_000.0),
                    )
                } else {
                    (None, None, None)
                }
            }
            None => (None, None, None),
        };
        out.push(MediaSession {
            token: t.token.clone(),
            app: app_name(&id),
            status,
            title,
            artist,
            album,
            has_art,
            art_rev: t.art_rev,
            position_ms,
            duration_ms,
            position_at_ms,
            rate,
            shuffle,
            repeat,
            caps: caps(&s),
            system_current: current_id.as_deref() == Some(id.as_str()),
        });
    }
    // sessions that went away: unsubscribe and forget (their tokens become stale)
    let gone: Vec<String> = tracked
        .keys()
        .filter(|k| !seen.contains(k))
        .cloned()
        .collect();
    for k in gone {
        if let Some(t) = tracked.remove(&k) {
            drop_regs(&t);
        }
    }
    let started: HashMap<String, u64> = tracked
        .values()
        .map(|t| (t.token.clone(), t.started))
        .collect();
    let picked = pick(&out, user.as_deref(), &|tok| {
        started.get(tok).copied().unwrap_or(0)
    });
    let next = MediaState {
        availability: Avail::Available,
        selected: picked.as_ref().map(|p| p.0.clone()),
        reason: picked.map(|p| p.1),
        sessions: out,
    };
    let changed = {
        let mut g = super::lock(state);
        let c = *g != next;
        *g = next;
        c
    };
    if changed {
        sink(DeskEvent::Media);
    }
}
