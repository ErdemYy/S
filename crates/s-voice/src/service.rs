//! The voice service: one microphone session at a time, driven by explicit user actions (button, Push-to-Talk
//! shortcut, the optional wake word). It owns the capture stream, the `s-voice-worker` helper, the session timers
//! and spoken replies; the shell only forwards IPC calls and delivers events (`Host`). The transcript leaves this
//! module as text only — the UI hands it to the Assistant, whose approvals apply unchanged. Audio never leaves
//! memory: it is streamed to the helper and wiped; nothing is written to the database, logs or audit. Only when the
//! user approved external recognition is the finished utterance handed to the shell's provider request instead
//! (never for the wake word; never as a fallback).
use crate::catalog::{self, Kind};
use crate::install::{Store, kws_pick, stt_paths};
use crate::model::{Lang, Origin, PttMode, VoiceSettings, VoiceState, WakePhrase, validate};
use crate::session::{Machine, Refusal};
use crate::source::{Capture, End, Event as SrcEvent, Sink};
use crate::worker::{Client, Ev, KwsSpec, LoadSpec, Req, SttFiles, pcm_to_b64};
use crate::{pcm, policy, wav};
use serde::Serialize;
use specta::Type;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

/// What the shell supplies.
pub trait Host: Send + Sync + 'static {
    /// state / session changes (UI + Island)
    fn status(&self, s: &Status);
    /// live level + waveform of the open microphone (≈ 25 per second)
    fn level(&self, l: &Level);
    /// provisional text of the running utterance (display only; never sent anywhere)
    fn partial(&self, _p: &Partial) {}
    /// a final transcript (the UI sends it to the Assistant or shows it for review)
    fn transcript(&self, t: &Transcript);
    /// persist settings (S's database; never audio)
    fn save(&self, s: &VoiceSettings) -> bool;
    /// security-relevant events (no audio, no transcript text)
    fn audit(&self, kind: &str, detail: &str);
    /// external recognition could run now (a key is stored)
    fn cloud_ready(&self) -> bool {
        false
    }
    /// Recognise one utterance with the external provider (the user approved it). `Err` = i18n key.
    fn transcribe(
        &self,
        _wav: &[u8],
        _lang: &str,
        _cancel: &Arc<AtomicBool>,
    ) -> Result<(String, Option<String>), &'static str> {
        Err("voi.e.cloud")
    }
    /// opt-in Timeline entry: outcome + duration only
    fn timeline(&self, _outcome: &str, _ms: u64) {}
    /// a fullscreen app is in front (wake word pauses)
    fn fullscreen(&self) -> bool {
        false
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VoiceLevel")]
pub struct Level {
    pub session: u32,
    pub db: f32,
    pub wave: Vec<f32>,
    pub speech: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VoicePartial")]
pub struct Partial {
    pub session: u32,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VoiceTranscript")]
pub struct Transcript {
    pub session: u32,
    pub text: String,
    /// language the recogniser reported ("tr" / "en" / other), if any
    pub lang: Option<String>,
    /// must be checked on screen before sending (setting, action words or wake word start)
    pub review: bool,
    pub reasons: Vec<String>,
    pub ms: u32,
    pub audio_s: f32,
    /// produced by the test-mode fixture engine, not a recogniser
    pub synthetic: bool,
    /// recognised by the external provider (the audio of this utterance was sent to it)
    pub cloud: bool,
    pub origin: Origin,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VoiceWorkerInfo")]
pub struct WorkerInfo {
    pub running: bool,
    pub loaded: bool,
    pub fixture: bool,
    pub stt: bool,
    pub vad: bool,
    pub kws: bool,
    pub load_ms: Option<u32>,
    pub pid: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VoiceStatus")]
pub struct Status {
    pub state: VoiceState,
    pub session: u32,
    pub origin: Option<Origin>,
    pub turn: u32,
    pub mic_open: bool,
    /// the open stream is the test-mode synthetic source
    pub synthetic: bool,
    /// listening only for the wake word (small buffer, nothing recognised)
    pub wake_listening: bool,
    pub speaking: bool,
    /// i18n key of the last error / notice of this session
    pub error: Option<String>,
    pub notice: Option<String>,
    /// a speech-to-text model and the runtime are installed (or test mode)
    pub stt_ready: bool,
    /// external recognition is turned on (utterances are sent to the provider)
    pub cloud: bool,
    /// a key for external recognition is stored
    pub cloud_ready: bool,
    pub wake_ready: bool,
    pub worker: WorkerInfo,
    pub can_replay: bool,
    pub test_mode: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VoiceRefusal")]
pub enum StartRefusal {
    Disabled,
    Busy,
    NoModel,
    NoWorker,
    /// external recognition is on but no key is stored (never a silent change of engine)
    NoKey,
    /// Windows' privacy settings deny the microphone (S never works around them)
    Permission,
    Fullscreen,
}

impl From<Refusal> for StartRefusal {
    fn from(r: Refusal) -> Self {
        match r {
            Refusal::Disabled => StartRefusal::Disabled,
            _ => StartRefusal::Busy,
        }
    }
}

/// Test mode: the synthetic source and the fixture transcript (S's own test data folder only).
#[derive(Debug, Clone)]
pub struct TestInput {
    pub wav: PathBuf,
    pub transcript: PathBuf,
    /// playback speed of the synthetic source
    pub speed: f32,
    /// the WAV goes to the REAL engine and models (installed in the test folder) instead of the fixture engine;
    /// the real microphone and the speakers stay out of it either way
    pub real_engine: bool,
}

pub struct Config {
    /// S's voice data folder (models, runtime)
    pub root: PathBuf,
    /// the helper executable (next to S)
    pub worker: Option<PathBuf>,
    /// `Some` = test mode: never the real microphone, the fixture engine, silent playback
    pub test: Option<TestInput>,
    /// worker memory cap
    pub worker_memory: usize,
}

#[derive(Default)]
struct Loaded {
    stt: bool,
    vad: bool,
    kws: bool,
    fixture: bool,
    ms: Option<u64>,
}

/// One utterance kept for external recognition (memory only, wiped after the request or on cancel).
struct Take {
    id: u32,
    pcm: Vec<f32>,
    /// quietest level so far: speech is measured against the room
    floor: f32,
    heard: bool,
    quiet: usize,
    ended: bool,
}

impl Take {
    /// Add a block. Returns (speech just began, silence ended the utterance).
    fn push(&mut self, x: &[f32], db: f32, silence: usize, max: usize) -> (bool, bool) {
        let room = max.saturating_sub(self.pcm.len()).min(x.len());
        self.pcm.extend_from_slice(&x[..room]);
        self.floor = self.floor.min(db.max(-70.0));
        let speech = pcm::is_speech(db, self.floor);
        let began = speech && !self.heard;
        self.heard |= speech;
        self.quiet = if speech { 0 } else { self.quiet + x.len() };
        let end = self.heard && !self.ended && self.quiet >= silence;
        self.ended |= end;
        (began, end)
    }
}

impl Drop for Take {
    fn drop(&mut self) {
        pcm::wipe(&mut self.pcm);
    }
}

struct Inner {
    m: Machine,
    s: VoiceSettings,
    cap: Option<Capture>,
    /// the open stream serves the wake word listener
    cap_wake: bool,
    synthetic: bool,
    worker: Option<Arc<Client>>,
    worker_key: String,
    loaded: Loaded,
    last_use: Instant,
    started: Option<Instant>,
    heard: bool,
    /// external recognition of the current utterance, and the flag that stops its request
    take: Option<Arc<Mutex<Take>>>,
    cloud_stop: Arc<AtomicBool>,
    /// when the helper could first hear anything (model loading time is not the user's silence)
    ears: Option<Instant>,
    error: Option<String>,
    notice: Option<String>,
    speaking: bool,
    tts_stop: Arc<AtomicBool>,
    /// last spoken reply (memory only) for Replay
    last_reply: Option<(String, String)>,
    /// worker event pump generation (an old pump stops)
    pump: u32,
}

pub struct Service {
    host: Arc<dyn Host>,
    cfg: Config,
    store: Store,
    inner: Mutex<Inner>,
    me: Weak<Service>,
    level_gen: AtomicU32,
    stopped: AtomicBool,
    /// the Voice module is turned off (Phase 21): no start, no wake word, no speech — the user's settings are kept
    suspended: AtomicBool,
}

fn lk<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl Service {
    pub fn new(host: Arc<dyn Host>, cfg: Config, settings: VoiceSettings) -> Arc<Service> {
        let s = if validate(&settings).is_ok() {
            settings
        } else {
            VoiceSettings::default()
        };
        let mut m = Machine::new();
        m.set_enabled(s.enabled, false);
        let store = Store::new(cfg.root.clone());
        let svc = Arc::new_cyclic(|me| Service {
            host,
            store,
            cfg,
            inner: Mutex::new(Inner {
                m,
                s,
                cap: None,
                cap_wake: false,
                synthetic: false,
                worker: None,
                worker_key: String::new(),
                loaded: Loaded::default(),
                last_use: Instant::now(),
                started: None,
                heard: false,
                take: None,
                cloud_stop: Arc::default(),
                ears: None,
                error: None,
                notice: None,
                speaking: false,
                tts_stop: Arc::new(AtomicBool::new(false)),
                last_reply: None,
                pump: 0,
            }),
            me: me.clone(),
            level_gen: AtomicU32::new(0),
            stopped: AtomicBool::new(false),
            suspended: AtomicBool::new(false),
        });
        // one housekeeping thread: session timers, wake word (re)arming, idle unload
        let w = Arc::downgrade(&svc);
        let _ = std::thread::Builder::new()
            .name("s-voice-tick".into())
            .spawn(move || {
                loop {
                    std::thread::sleep(Duration::from_millis(100));
                    let Some(s) = w.upgrade() else { return };
                    if s.stopped.load(Ordering::SeqCst) {
                        return;
                    }
                    s.tick();
                }
            });
        svc
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn test_mode(&self) -> bool {
        self.cfg.test.is_some()
    }

    /// The stand-in engine is in use (test mode without the real engine).
    fn fixture(&self) -> bool {
        self.cfg.test.as_ref().is_some_and(|t| !t.real_engine)
    }

    pub fn settings(&self) -> VoiceSettings {
        lk(&self.inner).s.clone()
    }

    fn stt_ready(&self, s: &VoiceSettings) -> bool {
        if s.cloud_stt {
            return self.host.cloud_ready();
        }
        self.local_ready(s)
    }

    fn local_ready(&self, s: &VoiceSettings) -> bool {
        if self.fixture() {
            return true;
        }
        self.store.runtime_ready()
            && s.stt_model
                .as_deref()
                .and_then(catalog::find)
                .and_then(|it| stt_paths(&self.store, it))
                .is_some()
    }

    fn wake_ready(&self) -> bool {
        if self.fixture() {
            return true;
        }
        self.store.runtime_ready()
            && catalog::CATALOG
                .iter()
                .any(|i| i.kind == Kind::Kws && self.store.installed(i).is_some())
    }

    pub fn status(&self) -> Status {
        let g = lk(&self.inner);
        self.status_of(&g)
    }

    fn status_of(&self, g: &Inner) -> Status {
        let snap = g.m.snapshot();
        let w = g.worker.as_ref();
        Status {
            state: if self.suspended.load(Ordering::SeqCst) {
                VoiceState::Disabled
            } else {
                snap.state
            },
            session: snap.session,
            origin: snap.origin,
            turn: snap.turn,
            mic_open: g.cap.is_some(),
            synthetic: g.cap.is_some() && g.synthetic,
            wake_listening: g.cap.is_some() && g.cap_wake,
            speaking: g.speaking,
            error: g.error.clone(),
            notice: g.notice.clone(),
            stt_ready: self.stt_ready(&g.s),
            cloud: g.s.cloud_stt,
            cloud_ready: self.host.cloud_ready(),
            wake_ready: self.wake_ready(),
            worker: WorkerInfo {
                running: w.is_some_and(|c| c.alive()),
                loaded: g.loaded.ms.is_some(),
                fixture: g.loaded.fixture,
                stt: g.loaded.stt,
                vad: g.loaded.vad,
                kws: g.loaded.kws,
                load_ms: g.loaded.ms.map(|m| m.min(u32::MAX as u64) as u32),
                pid: w.map(|c| c.pid()),
            },
            can_replay: g.last_reply.is_some(),
            test_mode: self.test_mode(),
        }
    }

    fn emit(&self, g: &Inner) {
        self.host.status(&self.status_of(g));
    }

    // ── settings ──

    pub fn set_settings(&self, s: VoiceSettings) -> Result<Status, String> {
        validate(&s)?;
        let mut g = lk(&self.inner);
        if s.cloud_stt && !g.s.cloud_stt {
            return Err("voi.e.cloudConsent".into());
        }
        if g.s.cloud_stt && !s.cloud_stt {
            g.cloud_stop.store(true, Ordering::SeqCst);
            self.host.audit("voice.external", "off");
        }
        let was_on = g.s.enabled;
        let key_changed = worker_key(&s) != g.worker_key;
        g.s = s.clone();
        if !self.host.save(&s) {
            return Err("voi.e.save".into());
        }
        if !s.enabled {
            // off: every stream, helper and timer is released at once
            self.shutdown_locked(&mut g);
            g.m.set_enabled(false, false);
        } else {
            if !was_on {
                g.m.set_enabled(true, false);
                self.host.audit("voice.enabled", "on");
            }
            if !s.wake.enabled && g.cap_wake {
                self.close_capture(&mut g);
                let _ = g.m.idle(false);
            }
            if key_changed && !g.m.state().busy() {
                self.drop_worker(&mut g);
            }
        }
        if was_on && !s.enabled {
            self.host.audit("voice.enabled", "off");
        }
        self.emit(&g);
        Ok(self.status_of(&g))
    }

    /// The user approved sending utterances to the external provider.
    pub fn allow_cloud(&self) -> Result<Status, String> {
        if !self.host.cloud_ready() {
            return Err("voi.e.cloudKey".into());
        }
        let mut g = lk(&self.inner);
        let mut s = g.s.clone();
        s.cloud_stt = true;
        if !self.host.save(&s) {
            return Err("voi.e.save".into());
        }
        g.s = s;
        self.host.audit("voice.external", "on");
        self.emit(&g);
        Ok(self.status_of(&g))
    }

    // ── sessions ──

    /// Start listening (button / shortcut / wake word / mic test).
    pub fn start(&self, origin: Origin) -> Result<Status, StartRefusal> {
        let mut g = lk(&self.inner);
        if !g.s.enabled || self.suspended.load(Ordering::SeqCst) {
            return Err(StartRefusal::Disabled);
        }
        if g.m.state().busy() {
            return Err(StartRefusal::Busy);
        }
        if origin == Origin::WakeWord && self.host.fullscreen() {
            return Err(StartRefusal::Fullscreen);
        }
        #[cfg(windows)]
        if !self.test_mode() {
            use crate::win::devices::{Permission, permission};
            if !matches!(permission(), Permission::Allowed | Permission::Unknown) {
                g.error = Some("voi.e.permission".into());
                self.emit(&g);
                return Err(StartRefusal::Permission);
            }
        }
        let test_only = origin == Origin::Test;
        // a wake word start may be a mistake of the detector: its audio never leaves the computer
        let cloud = g.s.cloud_stt && !test_only && origin != Origin::WakeWord;
        if cloud && !self.host.cloud_ready() {
            return Err(StartRefusal::NoKey);
        }
        if !cloud && !test_only && !self.local_ready(&g.s) {
            return Err(StartRefusal::NoModel);
        }
        // one stream: the wake word listener yields to the utterance
        if g.cap.is_some() {
            self.close_capture(&mut g);
        }
        let worker = if test_only || cloud {
            None
        } else {
            match self.ensure_worker(&mut g) {
                Some(w) => Some(w),
                None => return Err(StartRefusal::NoWorker),
            }
        };
        let id = g.m.begin(origin).map_err(StartRefusal::from)?;
        g.error = None;
        g.notice = None;
        g.heard = false;
        g.ears = (cloud || g.loaded.ms.is_some()).then(Instant::now);
        g.cloud_stop = Arc::default();
        g.take = cloud.then(|| {
            Arc::new(Mutex::new(Take {
                id,
                pcm: Vec::new(),
                floor: -45.0,
                heard: false,
                quiet: 0,
                ended: false,
            }))
        });
        g.started = Some(Instant::now());
        g.last_use = Instant::now();
        if let Some(w) = &worker {
            let lang = lang_code(g.s.language);
            let fixture = self.fixture_text();
            if w.send(&Req::Begin {
                id,
                lang: lang.into(),
                fixture,
            })
            .is_err()
            {
                self.fail(&mut g, id, "voi.e.worker");
                return Err(StartRefusal::NoWorker);
            }
        }
        self.open_capture(&mut g, id, false);
        self.host.audit(
            "voice.listen",
            match origin {
                Origin::Button => "button",
                Origin::Shortcut => "shortcut",
                Origin::WakeWord => "wake",
                Origin::Conversation => "conversation",
                Origin::Test => "mic-test",
            },
        );
        self.emit(&g);
        Ok(self.status_of(&g))
    }

    /// The user finished speaking (key released, button pressed again): recognise what was said.
    pub fn stop(&self, id: u32) -> Result<Status, Refusal> {
        let mut g = lk(&self.inner);
        self.finish_listening(&mut g, id)?;
        Ok(self.status_of(&g))
    }

    fn finish_listening(&self, g: &mut Inner, id: u32) -> Result<(), Refusal> {
        if !g.m.is_current(id) || g.m.state() != VoiceState::Listening {
            return Err(Refusal::Stale);
        }
        self.close_capture(g);
        if g.m.snapshot().origin == Some(Origin::Test) {
            // the mic test recognises nothing
            g.m.advance(id, VoiceState::ProcessingSpeech)?;
            g.m.advance(id, VoiceState::Cancelled)?;
            g.notice = Some("voi.i.micTestDone".into());
            self.after_session(g);
            self.emit(g);
            return Ok(());
        }
        g.m.advance(id, VoiceState::ProcessingSpeech)?;
        if let Some(take) = g.take.take() {
            self.recognise_cloud(g, id, take);
            self.emit(g);
            return Ok(());
        }
        if let Some(w) = &g.worker
            && w.send(&Req::End { id }).is_ok()
        {
            self.emit(g);
            return Ok(());
        }
        self.fail(g, id, "voi.e.worker");
        Ok(())
    }

    /// Send the finished utterance to the external provider (one request, its own thread). Nothing was heard → nothing
    /// is sent. The result takes the same way as a local one, so a cancelled or replaced session ignores it.
    fn recognise_cloud(&self, g: &Inner, id: u32, take: Arc<Mutex<Take>>) {
        let (me, stop) = (self.me.clone(), g.cloud_stop.clone());
        let lang = lang_code(g.s.language);
        let host = self.host.clone();
        std::thread::spawn(move || {
            let (mut samples, heard) = {
                let mut t = lk(&take);
                debug_assert_eq!(t.id, id);
                (std::mem::take(&mut t.pcm), t.heard)
            };
            let audio_s = samples.len() as f32 / 16_000.0;
            let t0 = Instant::now();
            let r = if heard && !samples.is_empty() {
                let mut wav = wav::write_mono16(16_000, &samples);
                host.audit("voice.external", "sent");
                let r = host.transcribe(&wav, lang, &stop);
                wav.fill(0);
                r
            } else {
                Ok((String::new(), None))
            };
            pcm::wipe(&mut samples);
            let Some(s) = me.upgrade() else { return };
            s.on_result(
                match r {
                    Ok((text, lang)) => Ev::Final {
                        id,
                        text,
                        lang,
                        ms: t0.elapsed().as_millis() as u64,
                        audio_s,
                    },
                    Err(key) => Ev::Error {
                        id: Some(id),
                        key: key.into(),
                    },
                },
                true,
            );
        });
    }

    /// Esc / cancel button / device loss: whatever runs stops; its results are dropped.
    pub fn cancel(&self) -> Status {
        let mut g = lk(&self.inner);
        g.tts_stop.store(true, Ordering::SeqCst);
        g.cloud_stop.store(true, Ordering::SeqCst);
        g.take = None;
        if let Some(id) = g.m.cancel() {
            self.close_capture(&mut g);
            if let Some(w) = &g.worker {
                let _ = w.send(&Req::Cancel { id });
            }
            self.log_outcome(&g, "cancelled");
            g.notice = Some("voi.i.cancelled".into());
            self.after_session(&mut g);
        }
        self.emit(&g);
        self.status_of(&g)
    }

    /// The reviewed (possibly corrected) transcript was handed to the Assistant.
    pub fn submitted(&self, id: u32) -> Result<Status, Refusal> {
        let mut g = lk(&self.inner);
        g.m.advance(id, VoiceState::Thinking)?;
        self.emit(&g);
        Ok(self.status_of(&g))
    }

    /// The Assistant's progress for this session: an approval card is open / the turn ended without speech.
    pub fn progress(&self, id: u32, to: VoiceState) -> Result<Status, Refusal> {
        if !matches!(
            to,
            VoiceState::Thinking | VoiceState::AwaitingApproval | VoiceState::Completed
        ) {
            return Err(Refusal::Illegal);
        }
        let mut g = lk(&self.inner);
        g.m.advance(id, to)?;
        if to == VoiceState::AwaitingApproval {
            // approvals are decided on screen only; the microphone stays closed meanwhile
            debug_assert!(!policy::spoken_approval_allowed());
            self.close_capture(&mut g);
        }
        if to == VoiceState::Completed {
            self.log_outcome(&g, "completed");
            self.after_session(&mut g);
        }
        self.emit(&g);
        Ok(self.status_of(&g))
    }

    // ── spoken replies ──

    /// Speak the Assistant's reply for session `id` (`0` = a test outside a session). Plain text only.
    pub fn speak(&self, id: u32, text: &str, lang: &str) -> Result<Status, String> {
        let mut g = lk(&self.inner);
        if !g.s.enabled || self.suspended.load(Ordering::SeqCst) {
            return Err("voi.e.disabled".into());
        }
        if id != 0 {
            g.m.advance(id, VoiceState::Speaking)
                .map_err(|_| "voi.e.stale".to_string())?;
        }
        let voice = self.voice_for(&g.s, lang)?;
        g.tts_stop.store(true, Ordering::SeqCst);
        let stop = Arc::new(AtomicBool::new(false));
        g.tts_stop = stop.clone();
        g.speaking = true;
        let text: String = text.chars().take(8000).collect();
        g.last_reply = Some((text.clone(), lang.to_string()));
        let (rate, volume) = (g.s.tts.rate, g.s.tts.volume);
        let silent = self.test_mode();
        self.emit(&g);
        drop(g);
        let me = self.me.clone();
        let _ = std::thread::Builder::new()
            .name("s-voice-tts".into())
            .spawn(move || {
                let outcome = speak_sentences(&text, &voice, rate, volume, &stop, silent);
                if let Some(s) = me.upgrade() {
                    s.spoken(id, outcome, &stop);
                }
            });
        Ok(self.status())
    }

    fn spoken(&self, id: u32, outcome: Result<(), String>, stop: &Arc<AtomicBool>) {
        let mut g = lk(&self.inner);
        if !Arc::ptr_eq(stop, &g.tts_stop) {
            return; // a newer reply replaced this one
        }
        g.speaking = false;
        if let Err(e) = &outcome {
            g.error = Some(e.clone());
        }
        if id != 0 && g.m.is_current(id) && g.m.state() == VoiceState::Speaking {
            let _ = g.m.advance(
                id,
                if outcome.is_ok() {
                    VoiceState::Completed
                } else {
                    VoiceState::Error
                },
            );
            self.log_outcome(
                &g,
                if outcome.is_ok() {
                    "completed"
                } else {
                    "error"
                },
            );
            // conversation mode: listen again (bounded turns, idle timeout via no-speech)
            let conv = g.s.conversation.clone();
            if outcome.is_ok()
                && conv.enabled
                && !stop.load(Ordering::SeqCst)
                && let Ok(_turn) = g.m.listen_again(id, conv.max_turns)
            {
                g.heard = false;
                g.ears = Some(Instant::now());
                g.started = Some(Instant::now());
                let lang = lang_code(g.s.language);
                let ok = g.worker.as_ref().is_some_and(|w| {
                    w.send(&Req::Begin {
                        id,
                        lang: lang.into(),
                        fixture: self.fixture_text(),
                    })
                    .is_ok()
                });
                if ok {
                    self.open_capture(&mut g, id, false);
                } else {
                    self.fail(&mut g, id, "voi.e.worker");
                }
                self.emit(&g);
                return;
            }
            self.after_session(&mut g);
        }
        self.emit(&g);
    }

    pub fn stop_speaking(&self) -> Status {
        let mut g = lk(&self.inner);
        g.tts_stop.store(true, Ordering::SeqCst);
        g.speaking = false;
        self.emit(&g);
        self.status_of(&g)
    }

    pub fn replay(&self) -> Result<Status, String> {
        let r = lk(&self.inner).last_reply.clone();
        let (t, l) = r.ok_or("voi.e.nothingToReplay")?;
        self.speak(0, &t, &l)
    }

    /// Voice for `lang`: the chosen one if it speaks that language, else the first installed voice that does.
    /// Never an English voice for Turkish (or the reverse).
    fn voice_for(&self, s: &VoiceSettings, lang: &str) -> Result<String, String> {
        let lang = if lang.starts_with("tr") { "tr" } else { "en" };
        #[cfg(windows)]
        {
            use crate::win::tts::{speaks, voices};
            let all = voices();
            let want = if lang == "tr" {
                &s.tts.voice_tr
            } else {
                &s.tts.voice_en
            };
            if let Some(id) = want
                && let Some(v) = all.iter().find(|v| &v.id == id && speaks(v, lang))
            {
                return Ok(v.id.clone());
            }
            all.iter()
                .find(|v| speaks(v, lang))
                .map(|v| v.id.clone())
                .ok_or_else(|| format!("voi.e.noVoice.{lang}"))
        }
        #[cfg(not(windows))]
        {
            let _ = (s, lang);
            Err("voi.e.noVoice".into())
        }
    }

    // ── internals ──

    /// Test mode only: the transcript the fixture engine returns (S's own test data folder).
    fn fixture_text(&self) -> Option<String> {
        self.cfg
            .test
            .as_ref()
            .and_then(|t| std::fs::read_to_string(&t.transcript).ok())
            .map(|t| t.chars().take(policy::MAX_TRANSCRIPT).collect())
    }

    fn fail(&self, g: &mut Inner, id: u32, key: &str) {
        self.close_capture(g);
        g.error = Some(key.into());
        let _ = g.m.advance(id, VoiceState::Error);
        self.log_outcome(g, "error");
        self.after_session(g);
        self.emit(g);
    }

    fn log_outcome(&self, g: &Inner, outcome: &str) {
        if g.s.timeline {
            let ms = g
                .started
                .map(|t| t.elapsed().as_millis() as u64)
                .unwrap_or(0);
            self.host.timeline(outcome, ms);
        }
    }

    /// Back to idle after a session (wake word re-arms on the next tick).
    fn after_session(&self, g: &mut Inner) {
        g.take = None;
        g.started = None;
        g.last_use = Instant::now();
    }

    fn close_capture(&self, g: &mut Inner) {
        self.level_gen.fetch_add(1, Ordering::SeqCst);
        if let Some(c) = g.cap.take() {
            c.stop();
        }
        g.cap_wake = false;
    }

    fn shutdown_locked(&self, g: &mut Inner) {
        g.tts_stop.store(true, Ordering::SeqCst);
        g.cloud_stop.store(true, Ordering::SeqCst);
        g.take = None;
        g.speaking = false;
        let _ = g.m.cancel();
        self.close_capture(g);
        self.drop_worker(g);
    }

    fn drop_worker(&self, g: &mut Inner) {
        g.pump = g.pump.wrapping_add(1);
        if let Some(w) = g.worker.take() {
            std::thread::spawn(move || w.close(1500));
        }
        g.loaded = Loaded::default();
        g.worker_key.clear();
    }

    /// Re-announce the status (models installed / removed).
    pub fn notify(&self) {
        let g = lk(&self.inner);
        self.emit(&g);
    }

    /// Unload the helper now (before its model files are removed); a running session is cancelled first.
    pub fn unload(&self) {
        let mut g = lk(&self.inner);
        if g.m.state().busy() {
            g.tts_stop.store(true, Ordering::SeqCst);
            if g.m.cancel().is_some() {
                g.notice = Some("voi.i.cancelled".into());
            }
        }
        self.close_capture(&mut g);
        let _ = g.m.idle(false);
        self.drop_worker(&mut g);
        self.emit(&g);
    }

    /// Turn the whole module off or on again. Off: the session, the microphone, speech and the helper end now.
    pub fn set_suspended(&self, off: bool) {
        self.suspended.store(off, Ordering::SeqCst);
        if off {
            self.stop_speaking();
            self.unload();
        } else {
            self.notify();
        }
    }

    /// S exits: release everything.
    pub fn shutdown(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        let mut g = lk(&self.inner);
        self.shutdown_locked(&mut g);
    }

    fn ensure_worker(&self, g: &mut Inner) -> Option<Arc<Client>> {
        let key = worker_key(&g.s);
        if let Some(w) = &g.worker
            && w.alive()
            && g.worker_key == key
        {
            return Some(w.clone());
        }
        self.drop_worker(g);
        let exe = self.cfg.worker.clone()?;
        let w = Client::start(&exe, self.fixture(), self.cfg.worker_memory).ok()?;
        let spec = self.load_spec(&g.s);
        if w.send(&Req::Load(Box::new(spec))).is_err() {
            return None;
        }
        g.pump = g.pump.wrapping_add(1);
        let gen_ = g.pump;
        g.worker = Some(w.clone());
        g.worker_key = key;
        let me = self.me.clone();
        let pump = w.clone();
        let _ = std::thread::Builder::new()
            .name("s-voice-events".into())
            .spawn(move || {
                loop {
                    let ev = {
                        let rx = pump.events.lock().unwrap_or_else(|p| p.into_inner());
                        rx.recv_timeout(Duration::from_millis(500))
                    };
                    let Some(s) = me.upgrade() else { return };
                    if lk(&s.inner).pump != gen_ {
                        return;
                    }
                    match ev {
                        Ok(e) => s.on_worker(e),
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                        Err(_) => {
                            s.worker_gone(gen_);
                            return;
                        }
                    }
                }
            });
        Some(w)
    }

    fn load_spec(&self, s: &VoiceSettings) -> LoadSpec {
        let st = &self.store;
        let stt = s
            .stt_model
            .as_deref()
            .and_then(catalog::find)
            .and_then(|it| stt_paths(st, it))
            .map(|[encoder, decoder, tokens]| SttFiles {
                encoder,
                decoder,
                tokens,
            });
        let vad = catalog::find("vad-silero").and_then(|it| {
            st.file(it, "silero_vad.onnx")
                .filter(|_| st.installed(it).is_some())
        });
        let kws = if s.wake.enabled {
            catalog::CATALOG
                .iter()
                .filter(|i| i.kind == Kind::Kws && st.installed(i).is_some())
                .find_map(|it| {
                    let names = st.names(it);
                    let [e, d, j, t] = kws_pick(names.iter().map(|n| n.as_str()))?;
                    let tokens = st.file(it, t)?;
                    let keywords =
                        keyword_lines(&std::fs::read_to_string(&tokens).ok()?, s.wake.phrase)?;
                    Some(KwsSpec {
                        encoder: st.file(it, e)?,
                        decoder: st.file(it, d)?,
                        joiner: st.file(it, j)?,
                        tokens,
                        keywords,
                        // sensitivity 1 … 5 → detection threshold 0.45 … 0.15
                        threshold: 0.45 - (s.wake.sensitivity.clamp(1, 5) - 1) as f32 * 0.075,
                    })
                })
        } else {
            None
        };
        LoadSpec {
            runtime: st.runtime_dir().unwrap_or_default(),
            stt,
            vad,
            kws,
            threads: s.threads,
            lang: lang_code(s.language).into(),
            silence_s: s.silence_ms as f32 / 1000.0,
            max_s: s.max_seconds as f32,
            partial: s.live_text,
        }
    }

    fn worker_gone(&self, gen_: u32) {
        let mut g = lk(&self.inner);
        if g.pump != gen_ {
            return;
        }
        g.worker = None;
        g.loaded = Loaded::default();
        g.worker_key.clear();
        let snap = g.m.snapshot();
        if g.m.is_current(snap.session)
            && matches!(
                snap.state,
                VoiceState::Listening | VoiceState::ProcessingSpeech
            )
        {
            self.fail(&mut g, snap.session, "voi.e.workerExited");
        } else if g.cap_wake {
            self.close_capture(&mut g);
        }
        self.emit(&g);
    }

    fn on_worker(&self, e: Ev) {
        self.on_result(e, false);
    }

    fn on_result(&self, e: Ev, cloud: bool) {
        let mut g = lk(&self.inner);
        match e {
            Ev::Loaded {
                ms,
                stt,
                vad,
                kws,
                fixture,
            } => {
                g.loaded = Loaded {
                    stt,
                    vad,
                    kws,
                    fixture,
                    ms: Some(ms),
                };
                g.ears = Some(Instant::now());
                self.emit(&g);
            }
            Ev::Speech { id, on } => {
                if g.m.is_current(id) && on {
                    g.heard = true;
                }
            }
            Ev::Partial { id, text } => {
                if g.m.is_current(id)
                    && g.m.state() == VoiceState::Listening
                    && let Some(text) = policy::clean(&text)
                {
                    drop(g);
                    self.host.partial(&Partial { session: id, text });
                }
            }
            Ev::EndOfSpeech { id } => {
                // Hold-to-talk ends when the key is released; other starts end on silence
                let hold =
                    g.s.ptt == PttMode::Hold && g.m.snapshot().origin == Some(Origin::Shortcut);
                if !hold && g.m.is_current(id) && g.m.state() == VoiceState::Listening {
                    let _ = self.finish_listening(&mut g, id);
                }
            }
            Ev::Final {
                id,
                text,
                lang,
                ms,
                audio_s,
            } => {
                if !g.m.is_current(id) || g.m.state() != VoiceState::ProcessingSpeech {
                    return; // stale: cancelled or replaced
                }
                g.last_use = Instant::now();
                let origin = g.m.snapshot().origin.unwrap_or(Origin::Button);
                let Some(text) = policy::clean(&text) else {
                    g.notice = Some("voi.i.nothingHeard".into());
                    let _ = g.m.advance(id, VoiceState::Cancelled);
                    self.log_outcome(&g, "empty");
                    self.after_session(&mut g);
                    self.emit(&g);
                    return;
                };
                let mut reasons = Vec::new();
                if g.s.review_always {
                    reasons.push("voi.r.always".to_string());
                }
                if policy::mentions_action(&text) {
                    reasons.push("voi.r.action".to_string());
                }
                if origin == Origin::WakeWord {
                    reasons.push("voi.r.wake".to_string());
                }
                let review = !reasons.is_empty();
                let to = if review {
                    VoiceState::TranscriptReview
                } else {
                    VoiceState::Thinking
                };
                if g.m.advance(id, to).is_err() {
                    return;
                }
                let t = Transcript {
                    session: id,
                    text,
                    lang,
                    review,
                    reasons,
                    ms: ms.min(u32::MAX as u64) as u32,
                    audio_s,
                    synthetic: !cloud && g.loaded.fixture,
                    cloud,
                    origin,
                };
                self.emit(&g);
                drop(g);
                self.host.transcript(&t);
            }
            Ev::Wake { .. } => {
                if g.cap_wake && !g.m.state().busy() {
                    self.close_capture(&mut g);
                    drop(g);
                    let _ = self.start(Origin::WakeWord);
                }
            }
            Ev::Error { id, key } => {
                if let Some(id) = id {
                    if g.m.is_current(id) {
                        self.fail(&mut g, id, &key);
                    }
                } else {
                    g.error = Some(key);
                    self.emit(&g);
                }
            }
        }
    }

    fn open_capture(&self, g: &mut Inner, id: u32, wake: bool) {
        let lgen = self.level_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let me = self.me.clone();
        let take = if wake { None } else { g.take.clone() };
        let worker = g.worker.clone().filter(|_| take.is_none());
        let silence = g.s.silence_ms as usize * 16;
        let max = g.s.max_seconds as usize * 16_000;
        let host = self.host.clone();
        let sink_state = Arc::new(Mutex::new(0u32));
        let sink: Sink = Arc::new(move |e: SrcEvent| {
            let Some(s) = me.upgrade() else { return };
            if s.level_gen.load(Ordering::SeqCst) != lgen {
                return;
            }
            match e {
                SrcEvent::Started { .. } => {}
                SrcEvent::Block {
                    mut samples,
                    level_db,
                    wave,
                } => {
                    if let Some(w) = &worker {
                        let req = if wake {
                            Req::Wake {
                                pcm: pcm_to_b64(&samples),
                            }
                        } else {
                            Req::Audio {
                                id,
                                pcm: pcm_to_b64(&samples),
                            }
                        };
                        let _ = w.send(&req);
                    }
                    if let Some(t) = &take {
                        let (began, end) = lk(t).push(&samples, level_db, silence, max);
                        // on their own thread: the handlers may release the capture we are on
                        for e in [
                            began.then_some(Ev::Speech { id, on: true }),
                            end.then_some(Ev::EndOfSpeech { id }),
                        ]
                        .into_iter()
                        .flatten()
                        {
                            let s = s.clone();
                            std::thread::spawn(move || s.on_worker(e));
                        }
                    }
                    pcm::wipe(&mut samples);
                    // ~25 level updates per second (every second 20 ms block)
                    let mut n = sink_state.lock().unwrap_or_else(|p| p.into_inner());
                    *n = n.wrapping_add(1);
                    if !wake && (*n).is_multiple_of(2) {
                        host.level(&Level {
                            session: id,
                            db: level_db,
                            wave,
                            speech: pcm::is_speech(level_db, -45.0),
                        });
                    }
                }
                SrcEvent::Ended(end) => {
                    // on its own thread: the handler releases this capture, which waits for the thread we are on
                    if end != End::Stopped {
                        std::thread::spawn(move || s.capture_ended(id, wake, end));
                    }
                }
            }
        });
        let (cap, synthetic) = match &self.cfg.test {
            Some(t) => {
                // test mode: never the real microphone
                let w = std::fs::read(&t.wav).ok().and_then(|b| wav::parse(&b));
                match w {
                    Some(w) => (Some(crate::source::synthetic(w, t.speed, sink)), true),
                    None => (None, true),
                }
            }
            None => {
                #[cfg(windows)]
                {
                    (
                        Some(crate::win::capture::start(
                            g.s.mic_device.clone(),
                            g.s.ducking && !wake,
                            sink,
                        )),
                        false,
                    )
                }
                #[cfg(not(windows))]
                {
                    let _ = sink;
                    (None, false)
                }
            }
        };
        g.synthetic = synthetic;
        g.cap_wake = wake;
        g.cap = cap;
        if g.cap.is_none() && !wake {
            self.fail(g, id, "voi.e.noDevice");
        }
    }

    fn capture_ended(&self, id: u32, wake: bool, end: End) {
        let mut g = lk(&self.inner);
        let key = match end {
            End::PermissionDenied => "voi.e.permission",
            End::DeviceLost => "voi.e.deviceLost",
            End::NoDevice => "voi.e.noDevice",
            End::Failed | End::Stopped => "voi.e.capture",
        };
        if wake {
            if g.cap_wake {
                self.close_capture(&mut g);
                g.error = Some(key.into());
                self.emit(&g);
            }
            return;
        }
        if g.m.is_current(id) && g.m.state() == VoiceState::Listening {
            if let Some(w) = &g.worker {
                let _ = w.send(&Req::Cancel { id });
            }
            self.fail(&mut g, id, key);
        }
    }

    /// Timers: longest utterance, no speech, wake word arming, idle unload.
    fn tick(&self) {
        if self.suspended.load(Ordering::SeqCst) {
            return;
        }
        let mut g = lk(&self.inner);
        let snap = g.m.snapshot();
        if snap.state == VoiceState::Listening
            && let Some(t) = g.started
        {
            let el = t.elapsed();
            let test = snap.origin == Some(Origin::Test);
            let no_speech = if snap.origin == Some(Origin::Conversation) || snap.turn > 1 {
                g.s.conversation.idle_ms
            } else {
                g.s.no_speech_ms
            };
            if test && el >= Duration::from_secs(5) {
                let _ = self.finish_listening(&mut g, snap.session);
            } else if !test
                && !g.heard
                && g.ears
                    .is_some_and(|t| t.elapsed() >= Duration::from_millis(no_speech as u64))
            {
                // nothing said: end quietly (the conversation ends here too)
                if let Some(w) = &g.worker {
                    let _ = w.send(&Req::Cancel { id: snap.session });
                }
                self.close_capture(&mut g);
                let _ = g.m.advance(snap.session, VoiceState::Cancelled);
                g.notice = Some("voi.i.noSpeech".into());
                self.log_outcome(&g, "noSpeech");
                self.after_session(&mut g);
                self.emit(&g);
            } else if !test && el >= Duration::from_secs(g.s.max_seconds as u64) {
                g.notice = Some("voi.i.maxDuration".into());
                let _ = self.finish_listening(&mut g, snap.session);
            }
            return;
        }
        // wake word: armed only while idle, enabled, installed, not fullscreen
        let want_wake = g.s.enabled
            && g.s.wake.enabled
            && !snap.state.busy()
            && !g.speaking
            && self.wake_ready()
            && !self.host.fullscreen();
        if want_wake && g.cap.is_none() && g.error.as_deref() != Some("voi.e.permission") {
            let _ = g.m.idle(true);
            if let Some(w) = self.ensure_worker(&mut g)
                && (g.loaded.kws || g.loaded.ms.is_none())
            {
                let _ = w;
                self.open_capture(&mut g, 0, true);
                self.emit(&g);
            }
        } else if !want_wake && g.cap_wake {
            self.close_capture(&mut g);
            let _ = g.m.idle(false);
            self.emit(&g);
        }
        // a loaded helper without the wake model cannot listen for it
        if g.cap_wake && g.loaded.ms.is_some() && !g.loaded.kws && !self.fixture() {
            self.close_capture(&mut g);
            let _ = g.m.idle(false);
            g.error = Some("voi.e.wakeModel".into());
            self.emit(&g);
        }
        // idle unload: the helper (and the model's memory) goes away after the idle time
        if g.worker.is_some()
            && !snap.state.busy()
            && g.cap.is_none()
            && g.last_use.elapsed() >= Duration::from_secs(g.s.idle_unload_s as u64)
        {
            self.drop_worker(&mut g);
            self.emit(&g);
        }
    }
}

fn lang_code(l: Lang) -> &'static str {
    match l {
        Lang::Tr => "tr",
        Lang::En => "en",
        Lang::Auto => "",
    }
}

/// Settings that require reloading the helper when they change.
fn worker_key(s: &VoiceSettings) -> String {
    format!(
        "{:?}|{:?}|{}|{}|{}|{}|{:?}|{}|{}",
        s.stt_model,
        s.language,
        s.threads,
        s.silence_ms,
        s.max_seconds,
        s.wake.enabled,
        s.wake.phrase,
        s.wake.sensitivity,
        s.live_text
    )
}

/// Keyword lines for the English keyword model: the phrase split into the model's BPE tokens by greedy longest
/// match over its own `tokens.txt` (`▁` marks a word start). `None` if the vocabulary cannot spell the phrase.
pub fn keyword_lines(tokens_txt: &str, phrase: WakePhrase) -> Option<String> {
    let vocab: std::collections::HashSet<&str> = tokens_txt
        .lines()
        .filter_map(|l| l.split_whitespace().next())
        .collect();
    let words: &[&str] = match phrase {
        WakePhrase::HeyS => &["HEY", "S"],
        WakePhrase::HeyEs => &["HEY", "ES"],
    };
    let mut toks: Vec<String> = Vec::new();
    for w in words {
        let s: Vec<char> = format!("▁{w}").chars().collect();
        let mut i = 0;
        while i < s.len() {
            let mut j = s.len();
            loop {
                if j <= i {
                    return None;
                }
                let piece: String = s[i..j].iter().collect();
                if vocab.contains(piece.as_str()) {
                    toks.push(piece);
                    i = j;
                    break;
                }
                j -= 1;
            }
        }
    }
    let name = match phrase {
        WakePhrase::HeyS => "HEY_S",
        WakePhrase::HeyEs => "HEY_ES",
    };
    Some(format!("{} @{}", toks.join(" "), name))
}

/// Synthesise sentence by sentence; the next one is prepared while the current one plays.
fn speak_sentences(
    text: &str,
    voice: &str,
    rate: i32,
    volume: u32,
    stop: &Arc<AtomicBool>,
    silent: bool,
) -> Result<(), String> {
    #[cfg(windows)]
    {
        use crate::win::play::{Played, play};
        use crate::win::tts::{sentences, synthesize};
        let parts = sentences(text);
        if parts.is_empty() {
            return Err("voi.e.ttsText".into());
        }
        let synth =
            |s: &str| synthesize(s, voice, rate, volume).map_err(|_| "voi.e.tts".to_string());
        let mut next = Some(synth(&parts[0])?);
        for i in 0..parts.len() {
            if stop.load(Ordering::SeqCst) {
                return Ok(());
            }
            let cur = next.take().ok_or("voi.e.tts")?;
            let upcoming = parts.get(i + 1).cloned();
            let (voice2, stop2) = (voice.to_string(), stop.clone());
            let pre = upcoming.map(|s| {
                std::thread::spawn(move || {
                    if stop2.load(Ordering::SeqCst) {
                        return Err("voi.e.tts".to_string());
                    }
                    synthesize(&s, &voice2, rate, volume).map_err(|_| "voi.e.tts".to_string())
                })
            });
            let w = wav::parse(&cur).ok_or("voi.e.tts")?;
            if silent {
                // test mode: no sound from the speakers; wait as long as the audio lasts
                let secs = w.data.len() as f64
                    / (w.rate as f64 * w.channels.max(1) as f64 * (w.bits.max(8) / 8) as f64);
                let t0 = Instant::now();
                while t0.elapsed().as_secs_f64() < secs.min(30.0) {
                    if stop.load(Ordering::SeqCst) {
                        return Ok(());
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
            } else if play(&w, stop, &mut |_| {}) == Played::Failed {
                return Err("voi.e.playback".into());
            }
            if let Some(p) = pre {
                next = Some(p.join().map_err(|_| "voi.e.tts".to_string())??);
            }
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (text, voice, rate, volume, stop, silent);
        Err("voi.e.tts".into())
    }
}
