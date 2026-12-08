//! Real engine check (developer tool, never shipped). It reads the runtime and models that S installed (through its own
//! plan and approval) in the voice folder given as the first argument, speaks test phrases with the installed Windows
//! voice INTO MEMORY (no speakers, no microphone), feeds them to the real `s-voice-worker` in real time and prints what
//! came back. `cargo run --release -p s-voice --example realcheck -- <voice folder> [whisper-base|whisper-small|…]`
use s_voice::install::{Store, kws_pick, stt_paths};
use s_voice::model::WakePhrase;
use s_voice::worker::{Client, Ev, KwsSpec, LoadSpec, Req, SttFiles, pcm_to_b64};
use s_voice::{catalog, pcm, wav};
use std::time::{Duration, Instant};

fn say(text: &str, lang: &str) -> Option<Vec<f32>> {
    let v = s_voice::win::tts::voices();
    let v = v.iter().find(|v| s_voice::win::tts::speaks(v, lang))?;
    let w = wav::parse(&s_voice::win::tts::synthesize(text, &v.id, 0, 100).ok()?)?;
    let (mut mono, mut x) = (Vec::new(), Vec::new());
    pcm::to_mono(&w.data, w.channels, w.bits, w.float, &mut mono);
    pcm::Resampler::new(w.rate).push(&mono, &mut x);
    Some(x)
}

fn feed(c: &Client, x: &[f32], req: impl Fn(String) -> Req, mut on: impl FnMut(Ev) -> bool) {
    let mut padded = vec![0.0f32; 6400];
    padded.extend_from_slice(x);
    padded.resize(padded.len() + 16000 * 2, 0.0);
    let t0 = Instant::now();
    for (i, b) in padded.chunks(320).enumerate() {
        c.send(&req(pcm_to_b64(b))).unwrap();
        while let Ok(e) = c.events.lock().unwrap().try_recv() {
            if on(e) {
                return;
            }
        }
        let due = Duration::from_millis(20 * (i as u64 + 1));
        std::thread::sleep(due.saturating_sub(t0.elapsed()));
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    // `realcheck say <out.wav> <tr|en> <text>`: only write a test phrase (for `qa-voice-real.mjs`)
    if std::env::args().nth(1).as_deref() == Some("say") {
        let a: Vec<String> = std::env::args().skip(2).collect();
        let [out, lang, text] = a.as_slice() else {
            panic!("say <out.wav> <tr|en> <text>")
        };
        let Some(x) = say(text, lang) else {
            eprintln!("no installed {lang} voice");
            std::process::exit(3)
        };
        std::fs::write(out, wav::write_mono16(pcm::STT_RATE, &x)).expect("write");
        return;
    }
    let root = std::path::PathBuf::from(args.next().expect("folder"));
    let model = args.next().unwrap_or("whisper-base".into());
    let st = Store::new(root);
    for id in [
        "runtime-sherpa-2.0.3",
        "vad-silero",
        "kws-gigaspeech-3.3m",
        &model,
    ] {
        let it = catalog::find(id).expect("catalogue id");
        assert!(
            st.installed(it).is_some(),
            "{id} is not installed in this folder: install it in S (plan and approval); this tool downloads nothing"
        );
    }
    let [encoder, decoder, tokens] =
        stt_paths(&st, catalog::find(&model).unwrap()).expect("stt files");
    let kit = catalog::find("kws-gigaspeech-3.3m").unwrap();
    let names = st.names(kit);
    let pick = kws_pick(names.iter().map(|n| n.as_str()));
    println!("kws files: {pick:?}");
    let exe = std::env::current_exe().unwrap();
    let exe = exe
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("s-voice-worker.exe");
    for phrase in [WakePhrase::HeyS, WakePhrase::HeyEs] {
        let kws = pick.and_then(|[e, d, j, t]| {
            let tk = st.file(kit, t)?;
            let keywords =
                s_voice::service::keyword_lines(&std::fs::read_to_string(&tk).ok()?, phrase)?;
            println!("keywords: {keywords}");
            Some(KwsSpec {
                encoder: st.file(kit, e)?,
                decoder: st.file(kit, d)?,
                joiner: st.file(kit, j)?,
                tokens: tk,
                keywords,
                threshold: 0.3,
            })
        });
        let c = Client::start(&exe, false, 4 << 30).expect("worker");
        c.send(&Req::Load(Box::new(LoadSpec {
            runtime: st.runtime_dir().unwrap(),
            stt: Some(SttFiles {
                encoder: encoder.clone(),
                decoder: decoder.clone(),
                tokens: tokens.clone(),
            }),
            vad: st.file(catalog::find("vad-silero").unwrap(), "silero_vad.onnx"),
            kws,
            threads: 4,
            lang: if phrase == WakePhrase::HeyS {
                "tr".into()
            } else {
                String::new()
            },
            silence_s: 1.2,
            max_s: 60.0,
            partial: true,
        })))
        .unwrap();
        // speech sent while the model still loads must not be lost: no waiting for `Loaded` here
        let mut id = 0;
        for (lang, text) in [
            ("tr", "Bugün ne kadar çalıştım?"),
            ("tr", "Bilgisayarımın durumunu göster."),
            ("tr", "Claude'u aç."),
            ("tr", "S projesinde nerede kalmıştım?"),
            ("tr", "Sesi yüzde otuz yap."),
            ("en", "What is my CPU usage?"),
            ("en", "Show my active AI tasks."),
        ] {
            let Some(x) = say(text, lang) else {
                println!("[{lang}] no installed voice — not run: {text}");
                continue;
            };
            id += 1;
            c.send(&Req::Begin {
                id,
                lang: String::new(),
                fixture: None,
            })
            .unwrap();
            let mut ended = None;
            let mut show = |e: Ev| {
                match &e {
                    Ev::Partial { text, .. } => println!("    … {text}"),
                    Ev::EndOfSpeech { .. } => {
                        ended = Some(Instant::now());
                        return true;
                    }
                    Ev::Speech { .. } => {}
                    e => println!("    {e:?}"),
                }
                false
            };
            feed(&c, &x, |pcm| Req::Audio { id, pcm }, &mut show);
            c.send(&Req::End { id }).unwrap();
            let t = Instant::now();
            while let Ok(e) = c
                .events
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(60))
            {
                if let Ev::Final {
                    text: got,
                    lang: l,
                    ms,
                    audio_s,
                    ..
                } = e
                {
                    println!(
                        "[{lang}] {text}\n     → {got} (lang {l:?}, {audio_s:.1} s audio, {ms} ms, total {} ms, end detected {})",
                        t.elapsed().as_millis(),
                        ended.is_some()
                    );
                    break;
                }
                show(e);
            }
        }
        for (want, text) in [
            (true, "Hey S"),
            (true, "Hey Es"),
            (true, "Hey S, bilgisayarın durumu nedir?"),
            (false, "Bugün hava çok güzel, yarın da güneşli olacak."),
            (false, "Hesabı kontrol eder misin, sonra eve gideriz."),
            (false, "Heyecanla seni bekliyorum, sesini duymak istiyorum."),
        ] {
            let Some(x) = say(text, "tr") else { continue };
            let mut hit = None;
            feed(
                &c,
                &x,
                |pcm| Req::Wake { pcm },
                |e| {
                    if let Ev::Wake { keyword } = e {
                        hit = Some(keyword)
                    }
                    false
                },
            );
            println!("wake want={want} got={hit:?}: {text}");
        }
        c.close(3000);
    }
}
