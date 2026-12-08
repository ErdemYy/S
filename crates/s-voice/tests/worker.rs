//! The real `s-voice-worker` process, end to end, in its fixture mode (no model, no microphone): pipes, end of
//! speech, final result, cancel, stale ids, refusal of a runtime folder that is not S's, exit on close.
use s_voice::worker::{Client, Ev, LoadSpec, Req, b64_to_pcm, pcm_to_b64};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn exe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_s-voice-worker"))
}

fn next(c: &Client, ms: u64) -> Option<Ev> {
    c.events
        .lock()
        .unwrap()
        .recv_timeout(Duration::from_millis(ms))
        .ok()
}

fn load(runtime: &Path) -> Req {
    Req::Load(Box::new(LoadSpec {
        runtime: runtime.to_path_buf(),
        stt: None,
        vad: None,
        kws: None,
        threads: 2,
        lang: String::new(),
        silence_s: 0.6,
        max_s: 20.0,
        partial: true,
    }))
}

/// 20 ms blocks: `quiet` s of near-silence, `loud` s of a tone, `tail` s of near-silence.
fn blocks(quiet: f32, loud: f32, tail: f32) -> Vec<Vec<f32>> {
    let n = |s: f32| (s * 50.0) as usize;
    let mut v = Vec::new();
    let mut t = 0usize;
    for (secs, amp) in [(quiet, 0.001f32), (loud, 0.3), (tail, 0.001)] {
        for _ in 0..n(secs) {
            v.push(
                (0..320)
                    .map(|_| {
                        t += 1;
                        (t as f32 * 0.07).sin() * amp
                    })
                    .collect(),
            );
        }
    }
    v
}

#[test]
fn base64_pcm_roundtrip() {
    let x: Vec<f32> = (0..1001).map(|i| (i as f32 * 0.01).sin()).collect();
    assert_eq!(b64_to_pcm(&pcm_to_b64(&x)).unwrap(), x);
    assert!(b64_to_pcm("@@@@").is_none());
    assert!(b64_to_pcm("AAA").is_none(), "not a whole number of samples");
}

#[test]
fn fixture_worker_end_to_end() {
    let c = Client::start(&exe(), true, 256 * 1024 * 1024).expect("worker");
    c.send(&load(Path::new("C:\\nowhere"))).unwrap();
    match next(&c, 5000) {
        Some(Ev::Loaded { fixture, .. }) => assert!(fixture, "fixture engine says so"),
        e => panic!("loaded expected, got {e:?}"),
    }
    // utterance 1: speech then silence → end of speech → final = the fixture text
    c.send(&Req::Begin {
        id: 1,
        lang: "tr".into(),
        fixture: Some("bugün ne yaptım".into()),
    })
    .unwrap();
    let t0 = Instant::now();
    let mut saw_on = false;
    let mut saw_end = false;
    for b in blocks(0.3, 1.0, 1.0) {
        c.send(&Req::Audio {
            id: 1,
            pcm: pcm_to_b64(&b),
        })
        .unwrap();
        while let Some(e) = next(&c, 1) {
            match e {
                Ev::Speech { id: 1, on: true } => saw_on = true,
                Ev::EndOfSpeech { id: 1 } => saw_end = true,
                _ => {}
            }
        }
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    while !saw_end && Instant::now() < deadline {
        if let Some(Ev::EndOfSpeech { id: 1 }) = next(&c, 50) {
            saw_end = true;
        }
    }
    assert!(saw_on && saw_end, "speech {saw_on} end {saw_end}");
    c.send(&Req::End { id: 1 }).unwrap();
    let fin = loop {
        match next(&c, 5000) {
            Some(Ev::Final {
                id: 1,
                text,
                audio_s,
                ..
            }) => break (text, audio_s),
            Some(_) => continue,
            None => panic!("no final"),
        }
    };
    assert_eq!(fin.0, "bugün ne yaptım");
    assert!(fin.1 > 0.8, "{}", fin.1);
    eprintln!(
        "fixture utterance round trip {} ms",
        t0.elapsed().as_millis()
    );

    // utterance 2: cancelled → its end produces nothing; audio for a stale id is ignored
    c.send(&Req::Begin {
        id: 2,
        lang: "en".into(),
        fixture: Some("delete everything".into()),
    })
    .unwrap();
    for b in blocks(0.1, 0.5, 0.0) {
        c.send(&Req::Audio {
            id: 2,
            pcm: pcm_to_b64(&b),
        })
        .unwrap();
    }
    c.send(&Req::Cancel { id: 2 }).unwrap();
    c.send(&Req::End { id: 2 }).unwrap();
    c.send(&Req::Audio {
        id: 1,
        pcm: pcm_to_b64(&[0.5; 320]),
    })
    .unwrap();
    let mut late = Vec::new();
    while let Some(e) = next(&c, 400) {
        late.push(e);
    }
    assert!(
        !late.iter().any(|e| matches!(e, Ev::Final { .. })),
        "a cancelled utterance never yields a transcript: {late:?}"
    );

    // silence only → empty final (noise never becomes a request)
    c.send(&Req::Begin {
        id: 3,
        lang: String::new(),
        fixture: Some("x".into()),
    })
    .unwrap();
    for b in blocks(0.6, 0.0, 0.0) {
        c.send(&Req::Audio {
            id: 3,
            pcm: pcm_to_b64(&b),
        })
        .unwrap();
    }
    c.send(&Req::End { id: 3 }).unwrap();
    loop {
        match next(&c, 5000) {
            Some(Ev::Final { id: 3, text, .. }) => {
                assert!(text.is_empty());
                break;
            }
            Some(_) => continue,
            None => panic!("no final for silence"),
        }
    }
    let pid = c.pid();
    c.close(3000);
    assert!(!c.alive(), "worker {pid} exits when S closes its input");
}

#[test]
fn real_mode_refuses_a_folder_without_the_runtime() {
    let c = Client::start(&exe(), false, 256 * 1024 * 1024).expect("worker");
    c.send(&load(&std::env::temp_dir())).unwrap();
    match next(&c, 5000) {
        Some(Ev::Error { key, .. }) => assert_eq!(key, "voi.w.runtime"),
        e => panic!("runtime error expected, got {e:?}"),
    }
    // garbage is answered with an error and never crashes the worker
    c.send(&Req::End { id: 99 }).unwrap();
    assert!(c.alive());
    c.close(3000);
    assert!(!c.alive());
}
