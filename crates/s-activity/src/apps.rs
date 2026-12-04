//! Opt-in foreground-application observer (off by default; started only after an explicit, previewed consent).
//!
//! What it reads every 5 s: the foreground window's **process image file name** (mapped to a closed application id;
//! anything else is `other`) and the Windows session idle time (`GetLastInputInfo` — a timestamp, not input).
//! What it never reads: window titles, documents, URLs, keystrokes, mouse positions, screen contents, clipboard.
//! Idle (≥ 5 min without input), a locked session, sleep and S not running are not recorded — gaps stay gaps.
use s_persistence::Db;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const SAMPLE_MS: u64 = 5_000;
pub const IDLE_MS: u64 = 5 * 60_000;
/// a sampling gap larger than this (sleep, freeze) ends the interval at the last sample
const GAP_MS: i64 = 30_000;
const EXTEND_EVERY_MS: i64 = 60_000;

/// One observation: application id (None = locked / no foreground window) and idle time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sample {
    pub app: Option<String>,
    pub idle_ms: u64,
}

pub trait SampleSource: Send + Sync {
    fn sample(&self) -> Sample;
}

/// Closed mapping from an executable file name to an application id.
pub fn app_id(exe: &str) -> &'static str {
    let e = exe.to_ascii_lowercase();
    match e.as_str() {
        "code.exe" | "code - insiders.exe" => "vscode",
        "devenv.exe" => "visualStudio",
        "idea64.exe" | "pycharm64.exe" | "webstorm64.exe" | "rider64.exe" | "clion64.exe"
        | "goland64.exe" | "rustrover64.exe" | "phpstorm64.exe" | "datagrip64.exe" => "jetbrains",
        "windowsterminal.exe" | "wt.exe" | "powershell.exe" | "pwsh.exe" | "cmd.exe" => "terminal",
        "explorer.exe" => "explorer",
        "chrome.exe" => "chrome",
        "msedge.exe" => "edge",
        "firefox.exe" => "firefox",
        "blender.exe" => "blender",
        "obsidian.exe" => "obsidian",
        "figma.exe" => "figma",
        "notepad++.exe" => "notepadpp",
        "notepad.exe" => "notepad",
        "unity hub.exe" => "unityHub",
        "unity.exe" => "unity",
        "discord.exe" => "discord",
        "spotify.exe" => "spotify",
        "steam.exe" => "steam",
        "slack.exe" => "slack",
        "ms-teams.exe" | "teams.exe" => "teams",
        "winword.exe" => "word",
        "excel.exe" => "excel",
        "powerpnt.exe" => "powerpoint",
        "claude.exe" => "claude",
        "s.exe" => "s",
        e if e.starts_with("godot") && e.ends_with(".exe") => "godot",
        _ => "other",
    }
}

/// QA / test mode: never looks at the real desktop.
pub struct Synthetic;
impl SampleSource for Synthetic {
    fn sample(&self) -> Sample {
        Sample {
            app: Some("test".into()),
            idle_ms: 0,
        }
    }
}

#[cfg(windows)]
pub struct Desktop;
#[cfg(windows)]
impl SampleSource for Desktop {
    fn sample(&self) -> Sample {
        use windows::Win32::Foundation::{CloseHandle, HWND};
        use windows::Win32::System::SystemInformation::GetTickCount;
        use windows::Win32::System::Threading::{
            OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        };
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
        use windows::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId,
        };
        use windows::core::PWSTR;
        unsafe {
            let mut lii = LASTINPUTINFO {
                cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
                dwTime: 0,
            };
            let idle_ms = if GetLastInputInfo(&mut lii).as_bool() {
                GetTickCount().wrapping_sub(lii.dwTime) as u64
            } else {
                0
            };
            let hwnd: HWND = GetForegroundWindow();
            if hwnd.0.is_null() {
                return Sample { app: None, idle_ms };
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 {
                return Sample { app: None, idle_ms };
            }
            if pid == std::process::id() {
                return Sample {
                    app: Some("s".into()),
                    idle_ms,
                };
            }
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return Sample {
                    app: Some("other".into()),
                    idle_ms,
                };
            };
            let mut buf = [0u16; 520];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                h,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .is_ok();
            let _ = CloseHandle(h);
            if !ok {
                return Sample {
                    app: Some("other".into()),
                    idle_ms,
                };
            }
            // only the file name is looked at; the path is dropped here
            let full = String::from_utf16_lossy(&buf[..len as usize]);
            let exe = full.rsplit(['\\', '/']).next().unwrap_or("").to_owned();
            if exe.eq_ignore_ascii_case("LockApp.exe") {
                return Sample { app: None, idle_ms };
            }
            Sample {
                app: Some(app_id(&exe).into()),
                idle_ms,
            }
        }
    }
}

#[derive(Debug, Clone)]
struct Open {
    app: String,
    start: i64,
    last: i64,
    id: Option<i64>,
    wrote: i64,
}

/// Turns samples into closed intervals. Pure (time is passed in) so it is tested without a desktop.
#[derive(Debug, Default)]
pub struct Recorder {
    cur: Option<Open>,
}

impl Recorder {
    pub fn feed(&mut self, db: &Db, s: &Sample, now: i64) {
        let active = s.app.clone().filter(|_| s.idle_ms < IDLE_MS);
        if let Some(o) = self.cur.as_mut() {
            let gap = now - o.last > GAP_MS;
            if !gap && active.as_deref() == Some(o.app.as_str()) {
                o.last = now;
                if now - o.wrote >= EXTEND_EVERY_MS {
                    Self::persist(db, o);
                }
                return;
            }
            // close at the last sample (gap), at the start of idleness, or now (app switch / lock)
            o.last = if gap {
                o.last
            } else if s.idle_ms >= IDLE_MS {
                (now - s.idle_ms as i64).max(o.start)
            } else {
                now
            };
            Self::persist(db, o);
            self.cur = None;
        }
        if let Some(app) = active {
            self.cur = Some(Open {
                app,
                start: now,
                last: now,
                id: None,
                wrote: now,
            });
        }
    }

    fn persist(db: &Db, o: &mut Open) {
        if o.last > o.start {
            match o.id {
                Some(i) => {
                    let _ = db.app_extend(i, o.last);
                }
                None => o.id = db.app_insert(&o.app, o.start, o.last).ok(),
            }
        }
        o.wrote = o.last;
    }

    pub fn close(&mut self, db: &Db) {
        if let Some(o) = self.cur.as_mut() {
            Self::persist(db, o);
        }
        self.cur = None;
    }
}

/// The sampling thread. `stop` returns only after the thread has closed its last interval (≤ 250 ms), so nothing is
/// written after a revocation returns.
pub struct Observer {
    stop: Arc<AtomicBool>,
    thread: Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl Observer {
    pub fn start(db: Arc<Db>, source: Box<dyn SampleSource>, now: fn() -> i64) -> Option<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let rec = Arc::new(Mutex::new(Recorder::default()));
        let thread = std::thread::Builder::new()
            .name("s-activity-apps".into())
            .spawn(move || {
                while !flag.load(Ordering::SeqCst) {
                    let s = source.sample();
                    rec.lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .feed(&db, &s, now());
                    let mut waited = 0;
                    while waited < SAMPLE_MS && !flag.load(Ordering::SeqCst) {
                        std::thread::sleep(Duration::from_millis(250));
                        waited += 250;
                    }
                }
                rec.lock().unwrap_or_else(|p| p.into_inner()).close(&db);
            })
            .ok()?;
        Some(Self {
            stop,
            thread: Mutex::new(Some(thread)),
        })
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        let h = self.thread.lock().unwrap_or_else(|p| p.into_inner()).take();
        if let Some(h) = h
            && h.thread().id() != std::thread::current().id()
        {
            let _ = h.join();
        }
    }
}

impl Drop for Observer {
    fn drop(&mut self) {
        self.stop();
    }
}
