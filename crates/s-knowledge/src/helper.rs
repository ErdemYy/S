//! Runs `s-knowledge-parse.exe` for one document (PDF / DOCX / PPTX / XLSX).
//!
//! The helper is S's own sibling executable (never a PATH lookup), started with a fixed argument from an enum,
//! an empty environment (only `SystemRoot`), no console window, stdin/stdout pipes and no stderr. **No path or
//! user text reaches its command line**: S reads the verified file itself and writes the bytes to stdin.
//! Before any byte is written the process is placed in a Job Object: process memory cap, one active process
//! (no children), killed when the job handle closes (also if S exits), and killed after the time limit.
//! Its output is size-capped JSON; anything else counts as a failed parse.
use serde::Deserialize;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const HELPER_EXE: &str = "s-knowledge-parse.exe";
const MAX_OUTPUT: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseKind {
    Pdf,
    Docx,
    Pptx,
    Xlsx,
}
impl ParseKind {
    fn arg(self) -> &'static str {
        match self {
            ParseKind::Pdf => "pdf",
            ParseKind::Docx => "docx",
            ParseKind::Pptx => "pptx",
            ParseKind::Xlsx => "xlsx",
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Parsed {
    pub state: String,
    pub text: String,
    pub title: Option<String>,
    pub pages: Option<u32>,
    pub slides: Option<u32>,
    pub sheets: Option<u32>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelperError {
    /// the helper is not installed next to S
    Missing,
    Spawn,
    Timeout,
    /// crashed, hit the memory cap or produced invalid output
    Failed,
}

#[derive(Debug, Clone)]
pub struct Helper {
    pub exe: PathBuf,
    pub timeout: Duration,
    pub memory: usize,
}

impl Helper {
    /// The helper next to the running program, if present.
    pub fn sibling(timeout: Duration, memory: usize) -> Option<Helper> {
        let exe = std::env::current_exe().ok()?.parent()?.join(HELPER_EXE);
        exe.is_file().then_some(Helper {
            exe,
            timeout,
            memory,
        })
    }

    pub fn run(&self, kind: ParseKind, bytes: &[u8]) -> Result<Parsed, HelperError> {
        if !self.exe.is_file() {
            return Err(HelperError::Missing);
        }
        let mut cmd = Command::new(&self.exe);
        cmd.arg(kind.arg())
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(sr) = std::env::var_os("SystemRoot") {
            cmd.env("SystemRoot", sr);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        // the deadline covers the whole run (spawn included)
        let start = Instant::now();
        let mut child = cmd.spawn().map_err(|_| HelperError::Spawn)?;
        // confine before it receives any input (it only reads stdin until then)
        let _job = match job::confine(&child, self.memory) {
            Some(j) => j,
            None => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(HelperError::Spawn);
            }
        };
        let mut stdin = child.stdin.take().ok_or(HelperError::Spawn)?;
        let mut stdout = child.stdout.take().ok_or(HelperError::Spawn)?;
        let input = bytes.to_vec();
        let writer = std::thread::spawn(move || {
            let _ = stdin.write_all(&input);
            // dropping stdin closes the pipe (EOF)
        });
        let reader = std::thread::spawn(move || {
            let mut v = Vec::new();
            let _ = (&mut stdout).take(MAX_OUTPUT + 1).read_to_end(&mut v);
            v
        });
        let status = loop {
            match child.try_wait() {
                Ok(Some(s)) => break Some(s),
                Ok(None) if start.elapsed() < self.timeout => {
                    std::thread::sleep(Duration::from_millis(15))
                }
                _ => break None,
            }
        };
        // a result that only arrived after the deadline is discarded, not trusted
        let status = status.filter(|_| start.elapsed() <= self.timeout);
        let Some(status) = status else {
            let _ = child.kill();
            let _ = child.wait();
            let _ = writer.join();
            let _ = reader.join();
            return Err(HelperError::Timeout);
        };
        let _ = writer.join();
        let out = reader.join().map_err(|_| HelperError::Failed)?;
        if !status.success() || out.len() as u64 > MAX_OUTPUT {
            return Err(HelperError::Failed);
        }
        let p: Parsed = serde_json::from_slice(&out).map_err(|_| HelperError::Failed)?;
        Ok(p)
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
    use windows::core::PCWSTR;

    /// Closing the job kills the helper if it is still running.
    pub struct Job(HANDLE);
    unsafe impl Send for Job {}
    impl Drop for Job {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    pub fn confine(child: &std::process::Child, memory: usize) -> Option<Job> {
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

/// Path of the helper built next to a test binary's target dir (tests only).
#[cfg(test)]
pub fn test_helper() -> Option<PathBuf> {
    // the test binary lives in target/<profile>/deps/ or (newer cargo) target/<profile>/build/<pkg>/<hash>/out/;
    // the helper is built to target/<profile>/
    let exe = std::env::current_exe().ok()?;
    exe.ancestors()
        .skip(1)
        .take(5)
        .map(|d| d.join(HELPER_EXE))
        .find(|p| p.is_file())
}
