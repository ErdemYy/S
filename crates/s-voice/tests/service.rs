//! The voice service end to end in test mode: the real helper process (fixture engine) and the synthetic source —
//! never the microphone. Start → speech → end of speech → transcript; cancel drops late results; action words force
//! review; voice off refuses and releases everything; no-speech timeout; mic test recognises nothing.
use s_voice::model::{Origin, VoiceSettings, VoiceState};
use s_voice::service::{Config, Host, Level, Service, StartRefusal, Status, TestInput, Transcript};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Default)]
struct Rec {
    statuses: Mutex<Vec<Status>>,
    levels: Mutex<u32>,
    transcripts: Mutex<Vec<Transcript>>,
    audits: Mutex<Vec<String>>,
}
impl Host for Rec {
    fn status(&self, s: &Status) {
        self.statuses.lock().unwrap().push(s.clone());
    }
    fn level(&self, _: &Level) {
        *self.levels.lock().unwrap() += 1;
    }
    fn transcript(&self, t: &Transcript) {
        self.transcripts.lock().unwrap().push(t.clone());
    }
    fn save(&self, _: &VoiceSettings) -> bool {
        true
    }
    fn audit(&self, kind: &str, detail: &str) {
        self.audits.lock().unwrap().push(format!("{kind}:{detail}"));
    }
}

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("s-test-voice-svc-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// quiet, a tone ("speech"), then quiet — 16 kHz mono 16-bit
fn wav(quiet: f32, loud: f32, tail: f32) -> Vec<u8> {
    let mut x = Vec::new();
    for (s, a) in [(quiet, 0.001f32), (loud, 0.3), (tail, 0.001)] {
        for i in 0..(s * 16000.0) as usize {
            x.push((i as f32 * 0.09).sin() * a);
        }
    }
    s_voice::wav::write_mono16(16000, &x)
}

fn svc(tag: &str, audio: Vec<u8>, text: &str) -> (Arc<Service>, Arc<Rec>, PathBuf) {
    let d = dir(tag);
    std::fs::write(d.join("in.wav"), audio).unwrap();
    std::fs::write(d.join("in.txt"), text).unwrap();
    let rec = Arc::new(Rec::default());
    let s = Service::new(
        rec.clone(),
        Config {
            root: d.join("voice"),
            worker: Some(PathBuf::from(env!("CARGO_BIN_EXE_s-voice-worker"))),
            test: Some(TestInput {
                wav: d.join("in.wav"),
                transcript: d.join("in.txt"),
                speed: 2.0,
                real_engine: false,
            }),
            worker_memory: 256 * 1024 * 1024,
        },
        VoiceSettings::default(),
    );
    (s, rec, d)
}

fn on(s: &Service) -> VoiceSettings {
    let v = VoiceSettings {
        enabled: true,
        silence_ms: 600,
        no_speech_ms: 2000,
        ..Default::default()
    };
    s.set_settings(v.clone()).unwrap();
    v
}

fn wait(s: &Service, ms: u64, f: impl Fn(&Status) -> bool) -> Status {
    let t = Instant::now();
    loop {
        let st = s.status();
        if f(&st) || t.elapsed() > Duration::from_millis(ms) {
            return st;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn off_by_default_and_refuses() {
    let (s, rec, d) = svc("off", wav(0.2, 0.5, 1.0), "x");
    let st = s.status();
    assert_eq!(st.state, VoiceState::Disabled);
    assert!(!st.mic_open && !st.worker.running, "nothing held while off");
    assert_eq!(s.start(Origin::Button).err(), Some(StartRefusal::Disabled));
    assert!(rec.transcripts.lock().unwrap().is_empty());
    s.shutdown();
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn button_session_to_transcript_then_off_releases() {
    let (s, rec, d) = svc("flow", wav(0.3, 1.2, 3.0), "bugün ne yaptım");
    on(&s);
    let st = s.start(Origin::Button).unwrap();
    assert_eq!(st.state, VoiceState::Listening);
    assert!(
        st.mic_open && st.synthetic,
        "test mode uses the labelled synthetic source"
    );
    assert_eq!(
        s.start(Origin::Button).err(),
        Some(StartRefusal::Busy),
        "one session"
    );
    let st = wait(&s, 8000, |x| x.state == VoiceState::Thinking);
    assert_eq!(st.state, VoiceState::Thinking, "{st:?}");
    assert!(!st.mic_open, "microphone closed after end of speech");
    let t = rec.transcripts.lock().unwrap().clone();
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].text, "bugün ne yaptım");
    assert!(!t[0].review && t[0].synthetic);
    assert!(
        *rec.levels.lock().unwrap() > 5,
        "real level updates from the samples"
    );
    // the Assistant finished without speech
    s.progress(t[0].session, VoiceState::Completed).unwrap();
    // a stale id cannot move anything
    assert!(s.progress(t[0].session, VoiceState::Thinking).is_err());
    // voice off: helper and stream go away
    let mut v = s.settings();
    v.enabled = false;
    let st = s.set_settings(v).unwrap();
    assert_eq!(st.state, VoiceState::Disabled);
    assert!(!st.mic_open && st.worker.pid.is_none());
    let audits = rec.audits.lock().unwrap().join(",");
    assert!(
        audits.contains("voice.listen:button") && !audits.contains("bugün"),
        "{audits}"
    );
    s.shutdown();
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn action_words_force_review_and_cancel_drops_results() {
    let (s, rec, d) = svc("review", wav(0.2, 1.0, 3.0), "proje klasörünü sil");
    on(&s);
    let st = s.start(Origin::Button).unwrap();
    let id = st.session;
    let st = wait(&s, 8000, |x| x.state == VoiceState::TranscriptReview);
    assert_eq!(st.state, VoiceState::TranscriptReview);
    let t = rec.transcripts.lock().unwrap()[0].clone();
    assert!(t.review && t.reasons.contains(&"voi.r.action".to_string()));
    // the user sends the checked text
    assert_eq!(s.submitted(id).unwrap().state, VoiceState::Thinking);
    // an approval card: decided on screen only, microphone closed
    let st = s.progress(id, VoiceState::AwaitingApproval).unwrap();
    assert!(!st.mic_open);
    s.cancel();

    // a new session cancelled while listening: its transcript never arrives
    let n = rec.transcripts.lock().unwrap().len();
    s.start(Origin::Button).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let st = s.cancel();
    assert_eq!(st.state, VoiceState::Cancelled);
    assert!(!st.mic_open);
    std::thread::sleep(Duration::from_millis(2500));
    assert_eq!(
        rec.transcripts.lock().unwrap().len(),
        n,
        "no late transcript"
    );
    s.shutdown();
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn silence_times_out_and_mic_test_recognises_nothing() {
    let (s, rec, d) = svc("silence", wav(4.0, 0.0, 0.0), "should never appear");
    on(&s);
    s.start(Origin::Button).unwrap();
    let st = wait(&s, 6000, |x| x.state == VoiceState::Cancelled);
    assert_eq!(st.state, VoiceState::Cancelled);
    assert_eq!(st.notice.as_deref(), Some("voi.i.noSpeech"));
    assert!(rec.transcripts.lock().unwrap().is_empty());
    // mic test: levels only, ends by itself, no helper needed
    let st = s.start(Origin::Test).unwrap();
    assert!(st.mic_open);
    let st = wait(&s, 8000, |x| x.state != VoiceState::Listening);
    assert_eq!(st.notice.as_deref(), Some("voi.i.micTestDone"));
    assert!(rec.transcripts.lock().unwrap().is_empty());
    s.shutdown();
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn keyword_lines_from_vocabulary() {
    use s_voice::model::WakePhrase;
    use s_voice::service::keyword_lines;
    let tokens = "<blk> 0\n▁HE 1\n▁HEY 2\nY 3\n▁S 4\n▁E 5\nS 6\n";
    assert_eq!(
        keyword_lines(tokens, WakePhrase::HeyS).unwrap(),
        "▁HEY ▁S @HEY_S"
    );
    assert_eq!(
        keyword_lines(tokens, WakePhrase::HeyEs).unwrap(),
        "▁HEY ▁E S @HEY_ES"
    );
    assert!(keyword_lines("<blk> 0\n", WakePhrase::HeyS).is_none());
}
