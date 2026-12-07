//! `s-voice-worker` — S's isolated speech helper (ADR-0026). It loads the sherpa-onnx runtime and the models S
//! installed (paths arrive on stdin, never on the command line), recognises utterances, detects end of speech and
//! spots the wake word. Audio stays in this process's memory and is wiped after each utterance; nothing is written
//! to disk. It exits when S closes stdin.
//!
//! `--fixture` (passed by S only in test mode): no engine is loaded; end of speech comes from a simple energy gate
//! and the "transcript" is the text S supplied with `Begin` — a clearly labelled stand-in so S's real process,
//! pipe, timing, cancel and stale-result handling can be tested without a model or a microphone.
use s_voice::pcm;
use s_voice::sherpa::{Engine, Kws, KwsFiles, Vad, Whisper, WhisperFiles};
use s_voice::worker::{Ev, Req, b64_to_pcm};
use std::io::{BufRead, Write};
use std::time::Instant;

/// Longest request line (audio chunks are ~2 KB).
const MAX_LINE: usize = 1024 * 1024;

fn emit(e: &Ev) {
    if let Ok(s) = serde_json::to_string(e) {
        let mut o = std::io::stdout().lock();
        let _ = writeln!(o, "{s}");
        let _ = o.flush();
    }
}

fn err(id: Option<u32>, key: &str) {
    emit(&Ev::Error {
        id,
        key: key.into(),
    });
}

struct Utter {
    id: u32,
    lang: String,
    fixture: Option<String>,
    /// speech collected for recognition (VAD segments, or everything when there is no VAD)
    speech: Vec<f32>,
    speaking: bool,
    heard: bool,
    silence: f32,
    floor_db: f32,
    blocks: u32,
    ended: bool,
}

impl Utter {
    fn wipe(&mut self) {
        pcm::wipe(&mut self.speech);
    }
}

struct Limits {
    silence_s: f32,
    max_s: f32,
}

fn main() {
    let fixture = std::env::args().skip(1).any(|a| a == "--fixture");
    // the engine must outlive the recogniser objects that borrow it
    let engine: std::cell::OnceCell<Engine> = std::cell::OnceCell::new();
    let mut whisper: Option<Whisper> = None;
    let mut vad: Option<Vad> = None;
    let mut kws: Option<Kws> = None;
    let mut lim = Limits {
        silence_s: 1.2,
        max_s: 30.0,
    };
    let mut loaded = false;
    let mut u: Option<Utter> = None;
    let mut wake_hot = 0u32;

    let stdin = std::io::stdin();
    let mut r = stdin.lock();
    let mut line = String::new();
    loop {
        line.clear();
        match std::io::Read::take(&mut r, MAX_LINE as u64).read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let Ok(req) = serde_json::from_str::<Req>(line.trim()) else {
            err(None, "voi.w.badRequest");
            continue;
        };
        match req {
            Req::Load(spec) => {
                let s_voice::worker::LoadSpec {
                    runtime,
                    stt,
                    vad: vad_model,
                    kws: kws_spec,
                    threads,
                    lang,
                    silence_s,
                    max_s,
                } = *spec;
                let t0 = Instant::now();
                lim = Limits {
                    silence_s: silence_s.clamp(0.4, 5.0),
                    max_s: max_s.clamp(5.0, 120.0),
                };
                if fixture {
                    loaded = true;
                    emit(&Ev::Loaded {
                        ms: t0.elapsed().as_millis() as u64,
                        stt: true,
                        vad: true,
                        kws: true,
                        fixture: true,
                    });
                    continue;
                }
                if loaded {
                    err(None, "voi.w.alreadyLoaded");
                    continue;
                }
                let e = match Engine::load(&runtime) {
                    Ok(e) => e,
                    Err(_) => {
                        err(None, "voi.w.runtime");
                        continue;
                    }
                };
                let e = engine.get_or_init(|| e);
                if let Some(f) = stt {
                    match Whisper::new(
                        e,
                        &WhisperFiles {
                            encoder: f.encoder,
                            decoder: f.decoder,
                            tokens: f.tokens,
                        },
                        if matches!(lang.as_str(), "tr" | "en") {
                            &lang
                        } else {
                            ""
                        },
                        threads as i32,
                    ) {
                        Ok(w) => whisper = Some(w),
                        Err(_) => err(None, "voi.w.sttModel"),
                    }
                }
                if let Some(m) = vad_model {
                    match Vad::new(e, &m, lim.silence_s, lim.max_s) {
                        Ok(v) => vad = Some(v),
                        Err(_) => err(None, "voi.w.vadModel"),
                    }
                }
                if let Some(k) = kws_spec {
                    match Kws::new(
                        e,
                        &KwsFiles {
                            encoder: k.encoder,
                            decoder: k.decoder,
                            joiner: k.joiner,
                            tokens: k.tokens,
                        },
                        &k.keywords,
                        k.threshold,
                    ) {
                        Ok(k) => kws = Some(k),
                        Err(_) => err(None, "voi.w.kwsModel"),
                    }
                }
                loaded = true;
                emit(&Ev::Loaded {
                    ms: t0.elapsed().as_millis() as u64,
                    stt: whisper.is_some(),
                    vad: vad.is_some(),
                    kws: kws.is_some(),
                    fixture: false,
                });
            }
            Req::Begin {
                id,
                lang,
                fixture: text,
            } => {
                if let Some(mut old) = u.take() {
                    old.wipe();
                }
                if let Some(v) = &vad {
                    v.reset();
                }
                let lang = match lang.as_str() {
                    "tr" | "en" => lang,
                    _ => String::new(),
                };
                u = Some(Utter {
                    id,
                    lang,
                    // the transcript stand-in is honoured only by the fixture engine
                    fixture: if fixture { text } else { None },
                    speech: Vec::new(),
                    speaking: false,
                    heard: false,
                    silence: 0.0,
                    floor_db: -60.0,
                    blocks: 0,
                    ended: false,
                });
            }
            Req::Audio { id, pcm: b64 } => {
                let Some(cur) = u.as_mut().filter(|x| x.id == id) else {
                    continue; // audio of an older / cancelled utterance is dropped
                };
                let Some(x) = b64_to_pcm(&b64) else {
                    err(Some(id), "voi.w.badAudio");
                    continue;
                };
                if cur.ended {
                    continue;
                }
                let dt = x.len() as f32 / pcm::STT_RATE as f32;
                cur.blocks += 1;
                match &vad {
                    Some(v) if !fixture => {
                        v.accept(&x);
                        let on = v.speaking();
                        if on != cur.speaking {
                            cur.speaking = on;
                            cur.heard |= on;
                            emit(&Ev::Speech { id, on });
                        }
                        while let Some(seg) = v.pop() {
                            cur.speech.extend_from_slice(&seg);
                        }
                        // a finished segment and silence since: the utterance is over
                        if cur.heard && !on && !cur.speech.is_empty() {
                            cur.ended = true;
                            emit(&Ev::EndOfSpeech { id });
                        }
                    }
                    _ => {
                        // no VAD model (or fixture): energy gate on the same samples
                        let db = pcm::level_db(&x);
                        if cur.blocks <= 10 && !cur.speaking {
                            cur.floor_db = if cur.blocks == 1 {
                                db
                            } else {
                                cur.floor_db.min(db)
                            };
                        }
                        let on = pcm::is_speech(db, cur.floor_db.min(-45.0));
                        if on != cur.speaking {
                            cur.speaking = on;
                            cur.heard |= on;
                            emit(&Ev::Speech { id, on });
                        }
                        if cur.heard {
                            cur.speech.extend_from_slice(&x);
                        }
                        cur.silence = if on { 0.0 } else { cur.silence + dt };
                        if cur.heard && cur.silence >= lim.silence_s {
                            cur.ended = true;
                            emit(&Ev::EndOfSpeech { id });
                        }
                    }
                }
                if cur.speech.len() as f32 / pcm::STT_RATE as f32 >= lim.max_s && !cur.ended {
                    cur.ended = true;
                    emit(&Ev::EndOfSpeech { id });
                }
            }
            Req::End { id } => {
                let Some(mut cur) = u.take().filter(|x| x.id == id) else {
                    continue;
                };
                if let Some(v) = &vad
                    && !fixture
                {
                    v.flush();
                    while let Some(seg) = v.pop() {
                        cur.speech.extend_from_slice(&seg);
                    }
                }
                let audio_s = cur.speech.len() as f32 / pcm::STT_RATE as f32;
                let t0 = Instant::now();
                let (text, lang) = if !cur.heard || cur.speech.is_empty() {
                    (String::new(), None)
                } else if fixture {
                    (
                        cur.fixture.clone().unwrap_or_default(),
                        Some(cur.lang.clone()),
                    )
                } else if let Some(w) = &whisper {
                    match w.recognise(&cur.speech) {
                        Some(j) => parse_result(&j),
                        None => {
                            err(Some(id), "voi.w.recognise");
                            (String::new(), None)
                        }
                    }
                } else {
                    err(Some(id), "voi.w.noStt");
                    (String::new(), None)
                };
                let ms = t0.elapsed().as_millis() as u64;
                cur.wipe();
                emit(&Ev::Final {
                    id,
                    text,
                    lang,
                    ms,
                    audio_s,
                });
            }
            Req::Cancel { id } => {
                if let Some(mut cur) = u.take() {
                    if cur.id != id {
                        u = Some(cur);
                        continue;
                    }
                    cur.wipe();
                }
                if let Some(v) = &vad {
                    v.reset();
                }
            }
            Req::Wake { pcm: b64 } => {
                let Some(x) = b64_to_pcm(&b64) else {
                    continue;
                };
                if fixture {
                    // stand-in: 300 ms of loud audio counts as the wake word
                    if pcm::level_db(&x) > -20.0 {
                        wake_hot += 1;
                        if wake_hot >= 15 {
                            wake_hot = 0;
                            emit(&Ev::Wake {
                                keyword: "fixture".into(),
                            });
                        }
                    } else {
                        wake_hot = 0;
                    }
                } else if let Some(k) = &kws
                    && let Some(kw) = k.accept(&x)
                {
                    emit(&Ev::Wake { keyword: kw });
                }
            }
        }
    }
    if let Some(mut cur) = u.take() {
        cur.wipe();
    }
    // recognisers drop before the engine (declaration order is reversed on drop)
    drop(kws);
    drop(vad);
    drop(whisper);
}

/// sherpa-onnx result JSON → (text, language tag without Whisper's `<|…|>`).
fn parse_result(j: &str) -> (String, Option<String>) {
    let v: serde_json::Value = serde_json::from_str(j).unwrap_or_default();
    let text = v
        .get("text")
        .and_then(|t| t.as_str())
        .unwrap_or_default()
        .trim()
        .to_string();
    let lang = v
        .get("lang")
        .and_then(|t| t.as_str())
        .map(|l| {
            l.trim_matches(|c| c == '<' || c == '>' || c == '|')
                .to_string()
        })
        .filter(|l| !l.is_empty());
    (text, lang)
}
