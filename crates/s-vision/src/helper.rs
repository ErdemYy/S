//! Runs `s-vision-decode.exe` for one file. Same rules as the document parser (ADR-0018): S's own sibling program, empty
//! environment, no window, no arguments, bytes over stdin; a Job Object caps its memory, forbids children and ends it
//! with S; a deadline ends it otherwise. A broken image can crash the helper, not S.
use crate::decode::{DecodeError, MAX_PIXELS, MAX_SIDE};
use crate::img::Image;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const HELPER_EXE: &str = "s-vision-decode.exe";
const MEMORY: usize = 640 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelperError {
    Missing,
    Spawn,
    Timeout,
    /// crashed, hit the memory cap or answered nonsense
    Failed,
    Refused(DecodeError),
}

#[derive(Debug, Clone)]
pub struct Helper {
    pub exe: PathBuf,
    pub timeout: Duration,
}

impl Helper {
    pub fn sibling() -> Option<Helper> {
        let exe = std::env::current_exe().ok()?.parent()?.join(HELPER_EXE);
        exe.is_file().then_some(Helper {
            exe,
            timeout: Duration::from_secs(20),
        })
    }

    pub fn run(&self, bytes: Vec<u8>) -> Result<Image, HelperError> {
        if !self.exe.is_file() {
            return Err(HelperError::Missing);
        }
        let mut cmd = Command::new(&self.exe);
        cmd.env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(sr) = std::env::var_os("SystemRoot") {
            cmd.env("SystemRoot", sr);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let start = Instant::now();
        let mut child = cmd.spawn().map_err(|_| HelperError::Spawn)?;
        #[cfg(windows)]
        let Some(_job) = crate::win::confine(&child, MEMORY) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(HelperError::Spawn);
        };
        #[cfg(not(windows))]
        let _ = MEMORY;
        let mut stdin = child.stdin.take().ok_or(HelperError::Spawn)?;
        let mut stdout = child.stdout.take().ok_or(HelperError::Spawn)?;
        let writer = std::thread::spawn(move || {
            let _ = stdin.write_all(&bytes);
        });
        let reader = std::thread::spawn(move || {
            let mut head = [0u8; 12];
            let mut v = Vec::new();
            let n = fill(&mut stdout, &mut head);
            if n == 12 && &head[..4] == b"SVI1" {
                let (w, h) = dims(&head);
                let len = w as u64 * h as u64 * 4;
                if w <= MAX_SIDE && h <= MAX_SIDE && len <= MAX_PIXELS * 4 {
                    v.reserve_exact(len as usize);
                    let _ = (&mut stdout).take(len).read_to_end(&mut v);
                }
            }
            (n, head, v)
        });
        let status = loop {
            match child.try_wait() {
                Ok(Some(s)) => break Some(s),
                Ok(None) if start.elapsed() < self.timeout => {
                    std::thread::sleep(Duration::from_millis(5))
                }
                _ => break None,
            }
        };
        if status.is_none() {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = writer.join();
        let (n, head, px) = reader.join().map_err(|_| HelperError::Failed)?;
        let Some(status) = status else {
            return Err(HelperError::Timeout);
        };
        if n == 5 && &head[..4] == b"SVE1" {
            return Err(HelperError::Refused(DecodeError::from_code(head[4])));
        }
        if !status.success() || n != 12 || &head[..4] != b"SVI1" {
            return Err(HelperError::Failed);
        }
        let (w, h) = dims(&head);
        Image::new(w, h, px).ok_or(HelperError::Failed)
    }
}

fn dims(h: &[u8; 12]) -> (u32, u32) {
    (
        u32::from_le_bytes([h[4], h[5], h[6], h[7]]),
        u32::from_le_bytes([h[8], h[9], h[10], h[11]]),
    )
}
fn fill(r: &mut impl Read, b: &mut [u8]) -> usize {
    let mut n = 0;
    while n < b.len() {
        match r.read(&mut b[n..]) {
            Ok(0) | Err(_) => break,
            Ok(k) => n += k,
        }
    }
    n
}
