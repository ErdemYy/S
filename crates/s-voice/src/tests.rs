use crate::catalog::{self, Digest, Kind};
use crate::model::*;
use crate::names::{self, Resolution};
use crate::pcm;
use crate::policy;
use crate::session::{Machine, Refusal};

#[test]
fn defaults_are_off_and_valid() {
    let s = VoiceSettings::default();
    assert!(!s.enabled && !s.wake.enabled && !s.tts.enabled && !s.conversation.enabled);
    assert!(!s.ducking && !s.timeline && s.stt_model.is_none());
    assert_eq!(validate(&s), Ok(()));
}

#[test]
fn settings_are_validated() {
    let bad = |f: &dyn Fn(&mut VoiceSettings), key: &str| {
        let mut s = VoiceSettings::default();
        f(&mut s);
        assert_eq!(validate(&s), Err(key.to_string()), "{key}");
    };
    bad(&|s| s.max_seconds = 500, "voi.e.maxSeconds");
    bad(&|s| s.silence_ms = 10, "voi.e.silence");
    bad(&|s| s.no_speech_ms = 100, "voi.e.noSpeech");
    bad(&|s| s.mic_device = Some("a\u{0}b".into()), "voi.e.device");
    bad(&|s| s.mic_device = Some(String::new()), "voi.e.device");
    bad(
        &|s| s.stt_model = Some("whisper-huge".into()),
        "voi.e.model",
    );
    // a catalogue item that is not a recogniser cannot be the STT model
    bad(&|s| s.stt_model = Some("vad-silero".into()), "voi.e.model");
    bad(&|s| s.tts.rate = 11, "voi.e.rate");
    bad(&|s| s.tts.volume = 101, "voi.e.volume");
    bad(&|s| s.wake.sensitivity = 0, "voi.e.sensitivity");
    bad(&|s| s.conversation.max_turns = 0, "voi.e.turns");
    bad(&|s| s.threads = 64, "voi.e.threads");
    let ok = VoiceSettings {
        stt_model: Some("whisper-small".into()),
        ..Default::default()
    };
    assert_eq!(validate(&ok), Ok(()));
}

#[test]
fn one_session_at_a_time_and_stale_results_never_act() {
    let mut m = Machine::new();
    assert_eq!(m.begin(Origin::Button), Err(Refusal::Disabled));
    m.set_enabled(true, false);
    assert_eq!(m.state(), VoiceState::Ready);
    let a = m.begin(Origin::Shortcut).unwrap();
    assert!(m.state().mic_open());
    assert_eq!(m.begin(Origin::Button), Err(Refusal::Busy));
    // cancel: the transcript of the cancelled session arrives late and is refused
    assert_eq!(m.cancel(), Some(a));
    assert_eq!(
        m.advance(a, VoiceState::ProcessingSpeech),
        Err(Refusal::Stale)
    );
    assert_eq!(m.advance(a, VoiceState::Thinking), Err(Refusal::Stale));
    assert!(!m.is_current(a));
    // a new session gets a new id; the old one stays stale
    m.idle(false).unwrap();
    let b = m.begin(Origin::Button).unwrap();
    assert_ne!(a, b);
    assert_eq!(
        m.advance(a, VoiceState::ProcessingSpeech),
        Err(Refusal::Stale)
    );
    m.advance(b, VoiceState::ProcessingSpeech).unwrap();
    // illegal jumps are refused
    assert_eq!(m.advance(b, VoiceState::Speaking), Err(Refusal::Illegal));
    m.advance(b, VoiceState::TranscriptReview).unwrap();
    m.advance(b, VoiceState::Thinking).unwrap();
    m.advance(b, VoiceState::AwaitingApproval).unwrap();
    m.advance(b, VoiceState::Thinking).unwrap();
    m.advance(b, VoiceState::Speaking).unwrap();
    m.advance(b, VoiceState::Completed).unwrap();
    // after completion nothing more can act on b
    assert_eq!(m.advance(b, VoiceState::Thinking), Err(Refusal::Stale));
    // turning voice off ends everything
    m.idle(false).unwrap();
    let c = m.begin(Origin::Button).unwrap();
    m.set_enabled(false, false);
    assert_eq!(m.state(), VoiceState::Disabled);
    assert_eq!(
        m.advance(c, VoiceState::ProcessingSpeech),
        Err(Refusal::Disabled)
    );
}

#[test]
fn conversation_is_bounded_and_cancel_ends_it() {
    let mut m = Machine::new();
    m.set_enabled(true, true);
    assert_eq!(m.state(), VoiceState::WaitingForWakeWord);
    let s = m.begin(Origin::WakeWord).unwrap();
    for _ in 0..2 {
        m.advance(s, VoiceState::ProcessingSpeech).unwrap();
        m.advance(s, VoiceState::Thinking).unwrap();
        m.advance(s, VoiceState::Speaking).unwrap();
        m.listen_again(s, 3).unwrap();
        assert_eq!(
            m.snapshot().origin,
            Some(Origin::Conversation),
            "follow-up turn origin"
        );
    }
    m.advance(s, VoiceState::ProcessingSpeech).unwrap();
    m.advance(s, VoiceState::Thinking).unwrap();
    m.advance(s, VoiceState::Speaking).unwrap();
    assert_eq!(m.listen_again(s, 3), Err(Refusal::Illegal), "turn limit");
    m.cancel();
    assert_eq!(
        m.listen_again(s, 9),
        Err(Refusal::Illegal),
        "cancelled is not continued"
    );
    m.idle(true).unwrap();
    assert_eq!(m.state(), VoiceState::WaitingForWakeWord);
}

#[test]
fn pcm_mono_resample_level() {
    // stereo 16-bit: L = 0.5, R = -0.5 → mono 0
    let mut raw = Vec::new();
    for _ in 0..10 {
        raw.extend_from_slice(&16384i16.to_le_bytes());
        raw.extend_from_slice(&(-16384i16).to_le_bytes());
    }
    let mut m = Vec::new();
    pcm::to_mono(&raw, 2, 16, false, &mut m);
    assert_eq!(m.len(), 10);
    assert!(m.iter().all(|v| v.abs() < 1e-6));
    // 48 kHz → 16 kHz in uneven blocks keeps the length ratio and continuity
    let src: Vec<f32> = (0..48_000)
        .map(|i| (i as f32 / 48_000.0 * 440.0 * std::f32::consts::TAU).sin() * 0.5)
        .collect();
    let mut r = pcm::Resampler::new(48_000);
    let mut out = Vec::new();
    for c in src.chunks(441) {
        r.push(c, &mut out);
    }
    assert!((out.len() as i64 - 16_000).abs() <= 2, "{}", out.len());
    let jumps = out.windows(2).filter(|w| (w[1] - w[0]).abs() > 0.3).count();
    assert_eq!(jumps, 0, "no seams at block borders");
    assert!(pcm::level_db(&vec![0.0; 100]) <= -99.0);
    let db = pcm::level_db(&out);
    assert!((-12.0..-6.0).contains(&db), "{db}");
    let e = pcm::envelope(&out, 48);
    assert_eq!(e.len(), 48);
    assert!(e.iter().all(|v| (0.0..=1.0).contains(v)));
    let mut b = vec![0.3f32; 1000];
    pcm::wipe(&mut b);
    assert!(b.is_empty() && b.capacity() == 0);
}

#[test]
fn catalogue_is_pinned_and_complete() {
    for i in catalog::CATALOG {
        assert!(!i.files.is_empty(), "{}", i.id);
        for f in i.files {
            assert!(
                f.url
                    .starts_with("https://github.com/k2-fsa/sherpa-onnx/releases/download/")
                    || f.url
                        .starts_with("https://huggingface.co/csukuangfj/sherpa-onnx-whisper-"),
                "{}",
                f.url
            );
            // Hugging Face URLs are pinned to a commit, never a moving branch
            assert!(!f.url.contains("/resolve/main/"), "{}", f.url);
            match f.digest {
                Digest::Sha256(h) => {
                    assert!(h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
                }
                Digest::GitBlob(h) => {
                    assert!(
                        h.len() == 40 && !f.archive && f.size < 2_000_000,
                        "{}",
                        f.name
                    )
                }
            }
            assert!(f.size > 0 && !f.name.contains(['/', '\\', ':']) && !f.name.starts_with('.'));
            assert!(catalog::allowed_url(f.url));
        }
        if i.kind != Kind::Runtime {
            assert!(i.needs_runtime);
        }
    }
    assert!(!catalog::allowed_url("https://example.com/x.onnx"));
    assert_eq!(
        catalog::find("whisper-small").map(|i| i.kind),
        Some(Kind::Stt)
    );
    assert_eq!(
        catalog::CATALOG
            .iter()
            .filter(|i| i.kind == Kind::Runtime)
            .count(),
        1
    );
}

#[test]
fn names_fold_turkish_and_ask_when_close() {
    assert_eq!(
        names::fold("İSTANBUL Şehri, Çok GÜZEL!"),
        "istanbul sehri cok guzel"
    );
    let known = vec![
        "Claude".to_string(),
        "Codex".to_string(),
        "AFET360".to_string(),
        "S".to_string(),
    ];
    assert_eq!(
        names::resolve("klod", &known),
        Resolution::Match("Claude".into())
    );
    assert_eq!(
        names::resolve("kodeks", &known),
        Resolution::Match("Codex".into())
    );
    assert_eq!(
        names::resolve("afet 360", &known),
        Resolution::Match("AFET360".into())
    );
    assert_eq!(names::resolve("muz", &known), Resolution::None);
    let projects = vec![
        "proje alfa".to_string(),
        "proje elfa".to_string(),
        "beta".to_string(),
    ];
    // an exact name wins
    assert_eq!(
        names::resolve("proje alfa", &projects),
        Resolution::Match("proje alfa".into())
    );
    // a mishearing between two names is never guessed
    match names::resolve("proje olfa", &projects) {
        Resolution::Ambiguous(v) => {
            assert!(v.contains(&"proje alfa".to_string()) && v.contains(&"proje elfa".to_string()))
        }
        r => panic!("expected ambiguity, got {r:?}"),
    }
}

#[test]
fn voice_never_approves_and_actions_are_reviewed() {
    assert!(!policy::spoken_approval_allowed());
    assert!(policy::mentions_action("Proje klasörünü sil"));
    assert!(policy::mentions_action("bilgisayarı kapatır mısın"));
    assert!(policy::mentions_action("Shut down the computer"));
    assert!(!policy::mentions_action("Bugün hava nasıl"));
    assert!(policy::needs_review("bugün ne yaptım", true, false));
    assert!(policy::needs_review("bugün ne yaptım", false, true));
    assert!(!policy::needs_review("bugün ne yaptım", false, false));
    assert_eq!(policy::clean("  [Music]  "), None);
    assert_eq!(policy::clean("   "), None);
    assert_eq!(
        policy::clean("merhaba\u{7}  dünya\n"),
        Some("merhaba dünya".into())
    );
    assert_eq!(
        policy::clean(&"a".repeat(5000)).map(|s| s.len()),
        Some(policy::MAX_TRANSCRIPT)
    );
}

/// Real OneCore synthesis into memory (nothing is played) and the read-only microphone inventory (no stream).
#[cfg(windows)]
#[test]
fn onecore_tts_synthesises_and_voices_carry_their_language() {
    use crate::win::{devices, tts};
    let voices = tts::voices();
    for v in &voices {
        assert!(!v.language.is_empty(), "{v:?}");
    }
    if let Some(tr) = voices.iter().find(|v| tts::speaks(v, "tr")) {
        assert!(
            !tts::speaks(tr, "en"),
            "a Turkish voice is never listed as English"
        );
        let t0 = std::time::Instant::now();
        let bytes = tts::synthesize("Merhaba, ben S.", &tr.id, 0, 80).expect("synthesis");
        let ms = t0.elapsed().as_millis();
        let w = crate::wav::parse(&bytes).expect("wav");
        assert!(w.rate >= 8000 && !w.data.is_empty());
        eprintln!(
            "onecore {} ({}): {} ms, {} bytes",
            tr.name,
            tr.language,
            ms,
            bytes.len()
        );
    }
    assert_eq!(
        tts::synthesize("x", "no-such-voice", 0, 80),
        Err(tts::TtsError::NoVoice)
    );
    assert_eq!(tts::synthesize("   ", "x", 0, 80), Err(tts::TtsError::Text));
    let _ = devices::list();
    let _ = devices::permission();
    assert_eq!(
        tts::sentences("Merhaba. Nasılsın? İyiyim"),
        vec!["Merhaba.", "Nasılsın?", "İyiyim"]
    );
}

#[test]
fn wav_roundtrip_and_synthetic_source_is_labelled() {
    let x: Vec<f32> = (0..8000).map(|i| ((i as f32) * 0.05).sin() * 0.4).collect();
    let b = crate::wav::write_mono16(8000, &x);
    let w = crate::wav::parse(&b).unwrap();
    assert_eq!((w.rate, w.channels, w.bits, w.float), (8000, 1, 16, false));
    assert_eq!(w.data.len(), 16000);
    assert!(crate::wav::parse(b"RIFF....WAVEjunk").is_none());
    let got = std::sync::Arc::new(std::sync::Mutex::new((false, 0usize, false)));
    let g = got.clone();
    let cap = crate::source::synthetic(
        w,
        10.0,
        std::sync::Arc::new(move |e| {
            let mut s = g.lock().unwrap();
            match e {
                crate::source::Event::Started { synthetic, .. } => s.0 = synthetic,
                crate::source::Event::Block { samples, .. } => s.1 += samples.len(),
                crate::source::Event::Ended(_) => s.2 = true,
            }
        }),
    );
    std::thread::sleep(std::time::Duration::from_millis(250));
    cap.stop();
    let s = got.lock().unwrap();
    assert!(s.0, "the test source says it is synthetic");
    assert!(s.1 >= 16000, "1 s of audio at 16 kHz arrived ({})", s.1);
    assert!(s.2, "stop ends the source");
}

#[test]
fn long_speech_is_split_into_whisper_windows_at_a_pause() {
    let rate = pcm::STT_RATE as usize;
    let mut x: Vec<f32> = (0..rate * 60)
        .map(|i| (i as f32 * 0.3).sin() * 0.4)
        .collect();
    // a short pause 26 s in
    x[rate * 26..rate * 26 + rate / 2].fill(0.0);
    let w = pcm::windows(&x);
    assert_eq!(
        w.iter().map(|p| p.len()).sum::<usize>(),
        x.len(),
        "nothing lost"
    );
    assert!(w.iter().all(|p| p.len() <= pcm::WINDOW_S * rate));
    assert!(
        (rate * 26..rate * 26 + rate / 2).contains(&w[0].len()),
        "{}",
        w[0].len()
    );
    assert_eq!(pcm::windows(&x[..rate]).len(), 1);
    assert!(pcm::windows(&[]).is_empty());
}

#[test]
fn a_capture_released_from_its_own_thread_does_not_wait_for_itself() {
    use crate::source::Capture;
    use std::sync::mpsc::channel;
    use std::sync::{Arc, atomic::AtomicBool};
    let (give, take) = channel::<Capture>();
    let (done, ok) = channel();
    let thread = std::thread::spawn(move || {
        take.recv().unwrap().stop();
        done.send(()).unwrap();
    });
    give.send(Capture {
        stop: Arc::new(AtomicBool::new(false)),
        thread: Some(thread),
    })
    .unwrap();
    ok.recv_timeout(std::time::Duration::from_secs(3))
        .expect("deadlock");
}
