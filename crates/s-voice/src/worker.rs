//! The `s-voice-worker` helper: protocol and S's client.
//!
//! The helper is S's own sibling executable (never a PATH lookup), started with an empty environment (only
//! `SystemRoot`), no console window and no arguments except the fixed `--fixture` switch S passes in test mode.
//! Paths (S's own data folder) and audio travel over stdin as JSON lines; events come back on stdout. The process
//! is confined in a Job Object (memory cap, one process, killed with S) and ends when S closes its stdin — that is
//! how idle unloading returns the model's memory.
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

pub const WORKER_EXE: &str = "s-voice-worker.exe";
/// Longest line accepted from the worker.
const MAX_LINE: usize = 64 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", tag = "op")]
pub enum Req {
    /// load the engine (runtime folder + model files inside S's data folder)
    Load(Box<LoadSpec>),
    /// start an utterance; `lang` "tr" / "en" / "" (detect); `fixture` = test mode transcript (fixture only)
    Begin {
        id: u32,
        lang: String,
        fixture: Option<String>,
    },
    /// 16 kHz mono f32 little-endian, base64
    Audio { id: u32, pcm: String },
    /// the user stopped (key released / button): recognise what was said
    End { id: u32 },
    /// drop the utterance; nothing is recognised
    Cancel { id: u32 },
    /// audio for the wake word listener (no utterance open)
    Wake { pcm: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LoadSpec {
    pub runtime: PathBuf,
    pub stt: Option<SttFiles>,
    pub vad: Option<PathBuf>,
    pub kws: Option<KwsSpec>,
    pub threads: u32,
    /// recognition language "tr" / "en" / "" (detect)
    pub lang: String,
    /// end-of-speech silence (s) and longest utterance (s)
    pub silence_s: f32,
    pub max_s: f32,
    /// recognise what was said so far while the user still speaks (`Ev::Partial`)
    pub partial: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SttFiles {
    pub encoder: PathBuf,
    pub decoder: PathBuf,
    pub tokens: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KwsSpec {
    pub encoder: PathBuf,
    pub decoder: PathBuf,
    pub joiner: PathBuf,
    pub tokens: PathBuf,
    /// sherpa-onnx keyword lines
    pub keywords: String,
    pub threshold: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", tag = "ev")]
pub enum Ev {
    Loaded {
        ms: u64,
        stt: bool,
        vad: bool,
        kws: bool,
        /// the test-mode fixture engine (never a real recogniser)
        fixture: bool,
    },
    /// speech started / stopped inside the utterance (VAD)
    Speech {
        id: u32,
        on: bool,
    },
    /// end of speech detected by VAD: S stops the microphone
    EndOfSpeech {
        id: u32,
    },
    /// what the recogniser makes of the speech so far: provisional, shown only, never acted on
    Partial {
        id: u32,
        text: String,
    },
    Final {
        id: u32,
        text: String,
        lang: Option<String>,
        /// recognition time of this utterance (ms), S's own compute only
        ms: u64,
        /// seconds of speech recognised
        audio_s: f32,
    },
    Wake {
        keyword: String,
    },
    /// i18n key
    Error {
        id: Option<u32>,
        key: String,
    },
}

// ---- base64 (audio over JSON lines) ---------------------------------------------------------------------------

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn pcm_to_b64(x: &[f32]) -> String {
    let mut bytes = Vec::with_capacity(x.len() * 4);
    for v in x {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    let mut o = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            if k <= c.len() {
                o.push(B64[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                o.push('=');
            }
        }
    }
    o
}

pub fn b64_to_pcm(s: &str) -> Option<Vec<f32>> {
    let mut val = [0u8; 256];
    for (i, c) in B64.iter().enumerate() {
        val[*c as usize] = i as u8 + 1;
    }
    let s = s.trim_end_matches('=').as_bytes();
    let mut bytes = Vec::with_capacity(s.len() * 3 / 4);
    for c in s.chunks(4) {
        let mut n = 0u32;
        for (k, b) in c.iter().enumerate() {
            let v = val[*b as usize];
            if v == 0 {
                return None;
            }
            n |= ((v - 1) as u32) << (18 - 6 * k);
        }
        let take = c.len().saturating_sub(1);
        for k in 0..take {
            bytes.push((n >> (16 - 8 * k)) as u8);
        }
    }
    if bytes.len() % 4 != 0 {
        return None;
    }
    Some(
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect(),
    )
}

// ---- client -------------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientError {
    /// the helper is not installed next to S
    Missing,
    Spawn,
    /// the helper exited or stopped answering
    Gone,
}

/// A running worker. Dropping it closes stdin (the worker exits and frees the model) and the job.
pub struct Client {
    stdin: Mutex<Option<ChildStdin>>,
    child: Mutex<Child>,
    _job: job::Job,
    pub events: Mutex<Receiver<Ev>>,
    pub fixture: bool,
}

impl Client {
    /// The helper next to S.
    pub fn sibling() -> Option<PathBuf> {
        let exe = std::env::current_exe().ok()?.parent()?.join(WORKER_EXE);
        exe.is_file().then_some(exe)
    }

    /// Start the helper. `memory` caps its working set (bytes).
    pub fn start(
        exe: &std::path::Path,
        fixture: bool,
        memory: usize,
    ) -> Result<Arc<Client>, ClientError> {
        if !exe.is_file() {
            return Err(ClientError::Missing);
        }
        let mut cmd = Command::new(exe);
        cmd.env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if fixture {
            cmd.arg("--fixture");
        }
        if let Some(sr) = std::env::var_os("SystemRoot") {
            cmd.env("SystemRoot", sr);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = cmd.spawn().map_err(|_| ClientError::Spawn)?;
        let Some(j) = job::confine(&child, memory) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(ClientError::Spawn);
        };
        let stdin = child.stdin.take().ok_or(ClientError::Spawn)?;
        let stdout = child.stdout.take().ok_or(ClientError::Spawn)?;
        let (tx, rx) = channel();
        let _ = std::thread::Builder::new()
            .name("s-voice-worker-out".into())
            .spawn(move || {
                let mut r = BufReader::new(stdout);
                let mut line = String::new();
                loop {
                    line.clear();
                    match (&mut r).take(MAX_LINE as u64).read_line(&mut line) {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {
                            // anything that is not a known event is ignored, never acted on
                            if let Ok(ev) = serde_json::from_str::<Ev>(line.trim()) {
                                if tx.send(ev).is_err() {
                                    break;
                                }
                            } else if !line.ends_with('\n') {
                                break;
                            }
                        }
                    }
                }
            });
        Ok(Arc::new(Client {
            stdin: Mutex::new(Some(stdin)),
            child: Mutex::new(child),
            _job: j,
            events: Mutex::new(rx),
            fixture,
        }))
    }

    pub fn send(&self, r: &Req) -> Result<(), ClientError> {
        let mut g = self.stdin.lock().unwrap_or_else(|e| e.into_inner());
        let w = g.as_mut().ok_or(ClientError::Gone)?;
        let mut line = serde_json::to_string(r).map_err(|_| ClientError::Gone)?;
        line.push('\n');
        w.write_all(line.as_bytes())
            .and_then(|_| w.flush())
            .map_err(|_| ClientError::Gone)
    }

    pub fn alive(&self) -> bool {
        let mut c = self.child.lock().unwrap_or_else(|e| e.into_inner());
        matches!(c.try_wait(), Ok(None))
    }

    pub fn pid(&self) -> u32 {
        self.child.lock().unwrap_or_else(|e| e.into_inner()).id()
    }

    /// Close stdin: the worker finishes and exits; waits up to `ms`, then the job ends it.
    pub fn close(&self, ms: u64) {
        drop(self.stdin.lock().unwrap_or_else(|e| e.into_inner()).take());
        let t = std::time::Instant::now();
        while t.elapsed().as_millis() < ms as u128 {
            if !self.alive() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let mut c = self.child.lock().unwrap_or_else(|e| e.into_inner());
        let _ = c.kill();
        let _ = c.wait();
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.close(1500);
    }
}

#[cfg(windows)]
mod job {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
        JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOB_OBJECT_LIMIT_PROCESS_MEMORY, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectExtendedLimitInformation, SetInformationJobObject,
    };
    use windows_core::PCWSTR;

    /// Closing the job ends the worker if it is still running (also when S exits).
    pub struct Job(HANDLE);
    // SAFETY: a job handle may be used from any thread
    unsafe impl Send for Job {}
    unsafe impl Sync for Job {}
    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: S's own handle, closed once
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    pub fn confine(child: &std::process::Child, memory: usize) -> Option<Job> {
        // SAFETY: plain Win32 calls on handles S owns
        unsafe {
            let h = CreateJobObjectW(None, PCWSTR::null()).ok()?;
            let job = Job(h);
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_PROCESS_MEMORY
                | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
                | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
                | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
            info.BasicLimitInformation.ActiveProcessLimit = 1;
            info.ProcessMemoryLimit = memory;
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const core::ffi::c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
            .ok()?;
            AssignProcessToJobObject(job.0, HANDLE(child.as_raw_handle())).ok()?;
            Some(job)
        }
    }
}

#[cfg(not(windows))]
mod job {
    pub struct Job;
    pub fn confine(_child: &std::process::Child, _memory: usize) -> Option<Job> {
        Some(Job)
    }
}
