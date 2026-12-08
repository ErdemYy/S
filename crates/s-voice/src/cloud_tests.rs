//! External recognition (VOI-09) through the whole service: synthetic microphone, fake provider, no helper process.
use crate::model::{Origin, VoiceSettings, VoiceState};
use crate::service::{Config, Host, Level, Service, StartRefusal, Status, TestInput, Transcript};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Default)]
struct Fake {
    key: AtomicBool,
    slow: AtomicBool,
    sent: Mutex<Vec<(usize, String)>>,
    got: Mutex<Vec<Transcript>>,
    audit: Mutex<Vec<String>>,
}
impl Host for Fake {
    fn status(&self, _: &Status) {}
    fn level(&self, _: &Level) {}
    fn transcript(&self, t: &Transcript) {
        self.got.lock().unwrap().push(t.clone());
    }
    fn save(&self, _: &VoiceSettings) -> bool {
        true
    }
    fn audit(&self, k: &str, d: &str) {
        self.audit.lock().unwrap().push(format!("{k}:{d}"));
    }
    fn cloud_ready(&self) -> bool {
        self.key.load(Ordering::SeqCst)
    }
    fn transcribe(
        &self,
        wav: &[u8],
        lang: &str,
        stop: &Arc<AtomicBool>,
    ) -> Result<(String, Option<String>), &'static str> {
        assert_eq!(&wav[..4], b"RIFF");
        self.sent.lock().unwrap().push((wav.len(), lang.into()));
        let t = Instant::now();
        while self.slow.load(Ordering::SeqCst) && t.elapsed() < Duration::from_secs(5) {
            if stop.load(Ordering::SeqCst) {
                return Err("voi.e.cloud");
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(("Bilgisayarımın durumunu göster.".into(), Some("tr".into())))
    }
}

fn service(name: &str, speech: bool) -> (Arc<Fake>, Arc<Service>, PathBuf) {
    let dir =
        std::env::temp_dir().join(format!("s-test-voice-cloud-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // 0.5 s room noise, 1 s loud tone, 3 s room noise
    let x: Vec<f32> = (0..72_000)
        .map(|i| {
            let loud = speech && (8_000..24_000).contains(&i);
            (i as f32 * 0.2).sin() * if loud { 0.3 } else { 0.0005 }
        })
        .collect();
    let wav = dir.join("in.wav");
    std::fs::write(&wav, crate::wav::write_mono16(16_000, &x)).unwrap();
    let h = Arc::new(Fake::default());
    let s = Service::new(
        h.clone(),
        Config {
            root: dir.join("voice"),
            worker: None,
            test: Some(TestInput {
                wav,
                transcript: dir.join("none.txt"),
                speed: 4.0,
                real_engine: true,
            }),
            worker_memory: 1 << 20,
        },
        VoiceSettings {
            enabled: true,
            silence_ms: 800,
            ..Default::default()
        },
    );
    (h, s, dir)
}

fn wait(f: impl Fn() -> bool) -> bool {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(10) {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

#[test]
fn off_until_approved_then_one_request_per_utterance() {
    let (h, s, dir) = service("ok", true);
    // the settings call cannot turn it on; without a key the approval cannot either
    let mut on = s.settings();
    on.cloud_stt = true;
    assert_eq!(s.set_settings(on).unwrap_err(), "voi.e.cloudConsent");
    assert_eq!(s.allow_cloud().unwrap_err(), "voi.e.cloudKey");
    // a stored key alone changes nothing: no local model, no session, nothing sent
    h.key.store(true, Ordering::SeqCst);
    assert_eq!(s.start(Origin::Button).unwrap_err(), StartRefusal::NoModel);
    assert!(s.allow_cloud().unwrap().cloud);
    s.start(Origin::Button).unwrap();
    assert!(
        wait(|| !h.got.lock().unwrap().is_empty()),
        "{:?}",
        s.status()
    );
    let t = h.got.lock().unwrap()[0].clone();
    assert!(t.cloud && !t.synthetic);
    assert_eq!(t.text, "Bilgisayarımın durumunu göster.");
    let sent = h.sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 1);
    // silence ended it: 0.5 s + 1 s + 0.8 s, not the whole 4.5 s file
    assert!((60_000..100_000).contains(&sent[0].0), "{}", sent[0].0);
    s.cancel();
    // the key is gone: refused, never a silent change of engine
    h.key.store(false, Ordering::SeqCst);
    assert_eq!(s.start(Origin::Button).unwrap_err(), StartRefusal::NoKey);
    // a wake word start never uses the provider
    h.key.store(true, Ordering::SeqCst);
    assert_eq!(
        s.start(Origin::WakeWord).unwrap_err(),
        StartRefusal::NoModel
    );
    let mut off = s.settings();
    off.cloud_stt = false;
    assert!(!s.set_settings(off).unwrap().cloud);
    assert_eq!(h.sent.lock().unwrap().len(), 1);
    let a = h.audit.lock().unwrap().join(" ");
    assert!(a.contains("voice.external:on") && a.contains("voice.external:sent"));
    s.shutdown();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn silence_is_never_sent_and_cancel_drops_the_result() {
    let (h, s, dir) = service("quiet", false);
    h.key.store(true, Ordering::SeqCst);
    s.allow_cloud().unwrap();
    let id = s.start(Origin::Button).unwrap().session;
    std::thread::sleep(Duration::from_millis(400));
    s.stop(id).unwrap();
    assert!(wait(|| s.status().state == VoiceState::Cancelled));
    assert!(
        h.sent.lock().unwrap().is_empty(),
        "nothing heard, nothing sent"
    );
    s.shutdown();
    let _ = std::fs::remove_dir_all(dir);

    let (h, s, dir) = service("cancel", true);
    h.key.store(true, Ordering::SeqCst);
    h.slow.store(true, Ordering::SeqCst);
    s.allow_cloud().unwrap();
    s.start(Origin::Button).unwrap();
    assert!(wait(|| h.sent.lock().unwrap().len() == 1));
    s.cancel();
    std::thread::sleep(Duration::from_millis(200));
    assert!(h.got.lock().unwrap().is_empty());
    assert_eq!(s.status().error, None);
    s.shutdown();
    let _ = std::fs::remove_dir_all(dir);
}
