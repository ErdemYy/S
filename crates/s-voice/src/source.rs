//! Microphone sources. The real one is WASAPI (`win::capture`); in test mode a **synthetic** source plays a WAV
//! file in real time instead, so automated tests never record the room. Both deliver the same events: 16 kHz mono
//! blocks for the recogniser plus a level and a waveform envelope for the UI — taken from the very samples that are
//! recognised (no decorative data).
use crate::pcm;
use serde::Serialize;
use specta::Type;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum End {
    /// stopped by S (session ended or cancelled)
    Stopped,
    /// Windows refused microphone access (privacy settings)
    PermissionDenied,
    /// the device was removed or disabled while recording
    DeviceLost,
    /// no capture device / the chosen one is gone
    NoDevice,
    Failed,
}

#[derive(Debug, Clone)]
pub enum Event {
    /// stream open (`synthetic` = the test-mode source, labelled as such everywhere)
    Started {
        rate: u32,
        synthetic: bool,
    },
    /// ~20 ms at 16 kHz mono
    Block {
        samples: Vec<f32>,
        level_db: f32,
        wave: Vec<f32>,
    },
    Ended(End),
}

pub type Sink = Arc<dyn Fn(Event) + Send + Sync>;

/// A running capture; dropping or `stop()` closes the stream and joins the thread.
pub struct Capture {
    pub(crate) stop: Arc<AtomicBool>,
    pub(crate) thread: Option<std::thread::JoinHandle<()>>,
}

impl Capture {
    pub fn running(&self) -> bool {
        self.thread.as_ref().is_some_and(|t| !t.is_finished())
    }
    pub fn stop(mut self) {
        self.halt();
    }
    fn halt(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // a capture that ends by itself may be released from its own thread: never wait for oneself
        if let Some(t) = self.thread.take()
            && t.thread().id() != std::thread::current().id()
        {
            let _ = t.join();
        }
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.halt();
    }
}

/// Points of the UI waveform per block.
pub const WAVE_POINTS: usize = 24;
/// Block length handed to the sink (16 kHz samples, 20 ms).
pub const BLOCK: usize = 320;

/// Chops 16 kHz audio into `BLOCK`s and emits them with level and envelope.
pub(crate) struct Blocker {
    buf: Vec<f32>,
}

impl Blocker {
    pub(crate) fn new() -> Blocker {
        Blocker {
            buf: Vec::with_capacity(BLOCK * 4),
        }
    }
    pub(crate) fn push(&mut self, x: &[f32], sink: &Sink) {
        self.buf.extend_from_slice(x);
        while self.buf.len() >= BLOCK {
            let rest = self.buf.split_off(BLOCK);
            let block = std::mem::replace(&mut self.buf, rest);
            let level_db = pcm::level_db(&block);
            let wave = pcm::envelope(&block, WAVE_POINTS);
            sink(Event::Block {
                samples: block,
                level_db,
                wave,
            });
        }
    }
    pub(crate) fn clear(&mut self) {
        pcm::wipe(&mut self.buf);
    }
}

/// Test mode only: play `wav` as if it were the microphone, in real time (`speed` > 1 runs faster).
pub fn synthetic(wav: crate::wav::Wav, speed: f32, sink: Sink) -> Capture {
    let stop = Arc::new(AtomicBool::new(false));
    let s = stop.clone();
    let thread = std::thread::Builder::new()
        .name("s-voice-synth".into())
        .spawn(move || {
            let mut mono = Vec::new();
            pcm::to_mono(&wav.data, wav.channels, wav.bits, wav.float, &mut mono);
            let mut rs = pcm::Resampler::new(wav.rate);
            let mut x16 = Vec::new();
            rs.push(&mono, &mut x16);
            pcm::wipe(&mut mono);
            sink(Event::Started {
                rate: wav.rate,
                synthetic: true,
            });
            let mut b = Blocker::new();
            let t0 = Instant::now();
            let speed = speed.clamp(0.25, 20.0) as f64;
            let mut sent = 0usize;
            // after the file, the "room" is silent until S stops the source (like a real microphone)
            loop {
                if s.load(Ordering::SeqCst) {
                    break;
                }
                let due = ((t0.elapsed().as_secs_f64() * speed) * pcm::STT_RATE as f64) as usize;
                if due > sent {
                    let end = due.min(sent + pcm::STT_RATE as usize);
                    let chunk: Vec<f32> = (sent..end)
                        .map(|i| x16.get(i).copied().unwrap_or(0.0))
                        .collect();
                    b.push(&chunk, &sink);
                    sent = end;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            b.clear();
            pcm::wipe(&mut x16);
            sink(Event::Ended(End::Stopped));
        })
        .ok();
    Capture { stop, thread }
}
