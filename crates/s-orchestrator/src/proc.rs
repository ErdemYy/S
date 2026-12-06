//! Task processes. S runs only a vetted executable with a typed argument list (no shell, no `cmd /c`, no
//! PowerShell), the prompt on stdin, its own hidden console, and a Job Object that holds only that process tree.
//! S manages *only* processes it started and holds handles to — never a user's own Claude / Codex / terminal
//! session (PID reuse cannot redirect it: the handle is kept, not the number).
//!
//! Cancellation is graceful first: Ctrl+C is delivered to the task's own console (Claude Code ends the turn on
//! SIGINT; Codex stops). Only after a grace period, and only on the user's explicit Stop or the approved time limit,
//! is the task's own Job Object terminated. When S exits, the Job Object closes with it (kill-on-close), so no
//! agent keeps editing files unobserved.
use crate::provider::Launch;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;

pub trait Proc: Send {
    /// graceful interrupt (Ctrl+C to the task's console); `false` when it could not be delivered
    fn interrupt(&mut self) -> bool;
    /// end the task's own process tree (Job Object)
    fn terminate(&mut self);
    /// `Some(code)` once exited (`None` code when unknown)
    fn try_wait(&mut self) -> Option<Option<i32>>;
    fn pid(&self) -> u32;
}

pub enum Out {
    Line(String),
    /// a line longer than the limit (dropped)
    Overlong,
    Eof,
}

pub struct Spawned {
    pub proc: Box<dyn Proc>,
    pub lines: mpsc::Receiver<Out>,
    /// last few KB of stderr (sanitised later; used only to classify errors)
    pub stderr: std::sync::Arc<std::sync::Mutex<String>>,
}

pub trait Spawner: Send + Sync {
    fn spawn(&self, exe: &Path, l: &Launch) -> Result<Spawned, String>;
    /// `<exe> --version` (first line), bounded and with a timeout
    fn version(&self, exe: &Path) -> Option<String>;
}

const STDERR_KEEP: usize = 8 * 1024;

fn reader<R: Read + Send + 'static>(r: R, tx: mpsc::Sender<Out>) {
    let _ = std::thread::Builder::new()
        .name("s-orch-stdout".into())
        .spawn(move || {
            let mut br = BufReader::with_capacity(64 * 1024, r);
            let mut buf = Vec::new();
            loop {
                buf.clear();
                // bounded read of one line
                let mut over = false;
                loop {
                    let chunk = match br.fill_buf() {
                        Ok(c) => c,
                        Err(_) => {
                            let _ = tx.send(Out::Eof);
                            return;
                        }
                    };
                    if chunk.is_empty() {
                        if !buf.is_empty() && !over {
                            let _ = tx.send(Out::Line(String::from_utf8_lossy(&buf).into_owned()));
                        }
                        let _ = tx.send(Out::Eof);
                        return;
                    }
                    let (take, done) = match chunk.iter().position(|b| *b == b'\n') {
                        Some(i) => (i + 1, true),
                        None => (chunk.len(), false),
                    };
                    if !over {
                        if buf.len() + take > crate::events::LINE_MAX {
                            over = true;
                            buf.clear();
                        } else {
                            buf.extend_from_slice(&chunk[..take]);
                        }
                    }
                    br.consume(take);
                    if done {
                        break;
                    }
                }
                let msg = if over {
                    Out::Overlong
                } else {
                    Out::Line(String::from_utf8_lossy(&buf).into_owned())
                };
                if tx.send(msg).is_err() {
                    return;
                }
            }
        });
}

fn drain_stderr<R: Read + Send + 'static>(r: R, keep: std::sync::Arc<std::sync::Mutex<String>>) {
    let _ = std::thread::Builder::new()
        .name("s-orch-stderr".into())
        .spawn(move || {
            let mut r = r;
            let mut b = [0u8; 4096];
            while let Ok(n) = r.read(&mut b) {
                if n == 0 {
                    break;
                }
                let mut k = keep.lock().unwrap_or_else(|e| e.into_inner());
                k.push_str(&String::from_utf8_lossy(&b[..n]));
                if k.len() > STDERR_KEEP {
                    let cut = k.len() - STDERR_KEEP;
                    let cut = (cut..k.len()).find(|i| k.is_char_boundary(*i)).unwrap_or(0);
                    k.drain(..cut);
                }
            }
        });
}

/// Environment variables S never hands to a task process (its own test switches).
const ENV_DROP: [&str; 6] = [
    "S_TEST_DATA_DIR",
    "S_TEST_OLLAMA_PORT",
    "S_TEST_AI_FIXTURE",
    "S_TEST_WEBVIEW_DIR",
    "S_TEST_SPEED",
    "S_TEST_SYNTH",
];

pub struct Real;

impl Spawner for Real {
    fn spawn(&self, exe: &Path, l: &Launch) -> Result<Spawned, String> {
        let mut cmd = Command::new(exe);
        cmd.args(&l.args)
            .current_dir(&l.cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for k in ENV_DROP {
            cmd.env_remove(k);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // own hidden console (needed to deliver Ctrl+C); NOT a new process group (that disables Ctrl+C)
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        // the task must start with normal Ctrl+C processing (graceful cancel / exit); S's own state is what it
        // inherits, so spawning and Ctrl+C delivery are serialised and S never holds the "ignore" attribute here
        let mut child = {
            let g = win::console_guard();
            win::settle(&g);
            win::inheritable_ctrl_c(true);
            let r = cmd.spawn();
            win::inheritable_ctrl_c(false);
            r.map_err(|_| "spawn".to_string())?
        };
        let job = win::Job::attach(&child);
        let mut stdin = child.stdin.take().ok_or("stdin")?;
        let prompt = l.stdin.clone();
        let _ = std::thread::Builder::new()
            .name("s-orch-stdin".into())
            .spawn(move || {
                let _ = stdin.write_all(prompt.as_bytes());
                // closing stdin ends the prompt
            });
        let (tx, rx) = mpsc::channel();
        reader(child.stdout.take().ok_or("stdout")?, tx);
        let keep = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        drain_stderr(child.stderr.take().ok_or("stderr")?, keep.clone());
        Ok(Spawned {
            proc: Box::new(RealProc { child, job }),
            lines: rx,
            stderr: keep,
        })
    }

    fn version(&self, exe: &Path) -> Option<String> {
        let mut cmd = Command::new(exe);
        cmd.arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        for k in ENV_DROP {
            cmd.env_remove(k);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let mut child = cmd.spawn().ok()?;
        let out = child.stdout.take()?;
        let (tx, rx) = mpsc::channel();
        let _ = std::thread::Builder::new().spawn(move || {
            let mut s = String::new();
            let _ = out.take(4096).read_to_string(&mut s);
            let _ = tx.send(s);
        });
        let r = rx.recv_timeout(std::time::Duration::from_secs(8));
        if r.is_err() {
            let _ = child.kill();
        }
        let _ = child.wait();
        r.ok()
            .and_then(|s| {
                s.lines()
                    .next()
                    .map(|l| crate::events::sanitize(l.trim(), 80))
            })
            .filter(|s| !s.is_empty())
    }
}

struct RealProc {
    child: Child,
    job: Option<win::Job>,
}

impl Proc for RealProc {
    fn interrupt(&mut self) -> bool {
        win::ctrl_c(self.child.id())
    }
    fn terminate(&mut self) {
        match &self.job {
            Some(j) => j.terminate(),
            // no job (assignment failed): only the direct child, which S started and holds a handle to
            None => {
                let _ = self.child.kill();
            }
        }
    }
    fn try_wait(&mut self) -> Option<Option<i32>> {
        match self.child.try_wait() {
            Ok(Some(s)) => Some(s.code()),
            Ok(None) => None,
            Err(_) => Some(None),
        }
    }
    fn pid(&self) -> u32 {
        self.child.id()
    }
}

#[cfg(windows)]
mod win {
    use std::os::windows::io::AsRawHandle;
    use std::sync::Mutex;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Console::{
        AttachConsole, CTRL_C_EVENT, FreeConsole, GenerateConsoleCtrlEvent, SetConsoleCtrlHandler,
    };
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject, TerminateJobObject,
    };

    pub struct Job(HANDLE);
    // SAFETY: a job handle may be used from any thread
    unsafe impl Send for Job {}

    impl Job {
        pub fn attach(child: &std::process::Child) -> Option<Job> {
            // SAFETY: plain Win32 calls on a handle S owns; failures leave `None` (the child still runs, S still
            // holds its process handle)
            unsafe {
                let h = CreateJobObjectW(None, None).ok()?;
                let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let set = SetInformationJobObject(
                    h,
                    JobObjectExtendedLimitInformation,
                    &info as *const _ as *const _,
                    std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                );
                let proc = HANDLE(child.as_raw_handle());
                if set.is_err() || AssignProcessToJobObject(h, proc).is_err() {
                    let _ = CloseHandle(h);
                    return None;
                }
                Some(Job(h))
            }
        }
        pub fn terminate(&self) {
            // SAFETY: S's own job handle
            unsafe {
                let _ = TerminateJobObject(self.0, 1);
            }
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: closed once (kill-on-close ends anything left of the task tree)
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    /// Console attach / detach and the Ctrl+C attribute are process-wide: one delivery or spawn at a time.
    /// Holds the time of the last Ctrl+C delivery.
    static CONSOLE: Mutex<Option<std::time::Instant>> = Mutex::new(None);

    pub fn console_guard() -> std::sync::MutexGuard<'static, Option<std::time::Instant>> {
        CONSOLE.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The control event reaches S asynchronously; S's attribute stays "ignore" for a while after a delivery.
    const SETTLE: std::time::Duration = std::time::Duration::from_millis(500);

    /// ORC-10: Windows children inherit the "ignore Ctrl+C" attribute (`SetConsoleCtrlHandler(NULL, TRUE)`).
    /// S keeps it set for itself (the Ctrl+C it delivers must never end S), so a task started while it was set
    /// never received the graceful interrupt and cancel / exit fell back to the timeout. Around each spawn (under
    /// the console lock, so no delivery overlaps) S clears it so the task starts with normal Ctrl+C processing,
    /// then sets it again.
    pub fn settle(last: &Option<std::time::Instant>) {
        if let Some(t) = last {
            let since = t.elapsed();
            if since < SETTLE {
                std::thread::sleep(SETTLE - since);
            }
        }
    }

    pub fn inheritable_ctrl_c(normal: bool) {
        // SAFETY: toggling the documented per-process attribute of S itself
        unsafe {
            let _ = SetConsoleCtrlHandler(None, !normal);
        }
    }

    /// Deliver Ctrl+C to the task's own console only. S (a GUI process without a console) briefly attaches to it;
    /// S itself ignores Ctrl+C so the event never affects S.
    pub fn ctrl_c(pid: u32) -> bool {
        let mut g = console_guard();
        // SAFETY: documented console API sequence; S ignores console control events for its own process
        unsafe {
            let _ = SetConsoleCtrlHandler(None, true);
            let _ = FreeConsole();
            if AttachConsole(pid).is_err() {
                return false;
            }
            let ok = GenerateConsoleCtrlEvent(CTRL_C_EVENT, 0).is_ok();
            let _ = FreeConsole();
            *g = Some(std::time::Instant::now());
            ok
        }
    }
}

#[cfg(not(windows))]
mod win {
    pub struct Job;
    impl Job {
        pub fn attach(_: &std::process::Child) -> Option<Job> {
            None
        }
        pub fn terminate(&self) {}
    }
    pub fn ctrl_c(_: u32) -> bool {
        false
    }
    pub fn console_guard() -> Option<std::time::Instant> {
        None
    }
    pub fn settle(_: &Option<std::time::Instant>) {}
    pub fn inheritable_ctrl_c(_: bool) {}
}
