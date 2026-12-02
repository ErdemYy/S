//! SafeCommand (SECURITY_MODEL §4). The only external programs S may start are listed in this enum.
//! Each variant maps to an absolute path inside the real System32 directory (GetSystemDirectoryW — not PATH,
//! not %SystemRoot%) and a constant argument list. There is no variant that accepts free text, so no IPC input
//! can ever reach a command line. `cmd /c` and `powershell -Command` do not exist here by construction.
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafeCommand {
    /// `wsl.exe --list --running --quiet` — read-only: lists running distributions; starts none.
    WslListRunning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CmdError {
    /// the program is not present on this computer
    NotFound,
    Spawn,
    Timeout,
}

#[derive(Debug, Clone)]
pub struct CmdOutput {
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
}

impl SafeCommand {
    pub fn program(self) -> &'static str {
        match self {
            SafeCommand::WslListRunning => "wsl.exe",
        }
    }
    pub fn args(self) -> &'static [&'static str] {
        match self {
            SafeCommand::WslListRunning => &["--list", "--running", "--quiet"],
        }
    }
    pub fn timeout(self) -> Duration {
        match self {
            SafeCommand::WslListRunning => Duration::from_secs(6),
        }
    }

    /// Absolute program path in System32. `None` if the program is not installed.
    pub fn resolve(self) -> Option<PathBuf> {
        let p = system_dir()?.join(self.program());
        p.is_file().then_some(p)
    }

    /// Run with stdin closed, no console window, stdout captured (max 64 KiB), killed after `timeout()`.
    pub fn run(self) -> Result<CmdOutput, CmdError> {
        let exe = self.resolve().ok_or(CmdError::NotFound)?;
        let mut cmd = Command::new(exe);
        cmd.args(self.args());
        run_captured(cmd, self.timeout(), 64 * 1024)
    }
}

/// Shared runner for every captured external call (SafeCommand, Git): stdin closed, stderr discarded, no console
/// window, stdout read up to `limit` bytes, child killed after `timeout`.
pub(crate) fn run_captured(
    mut cmd: Command,
    timeout: Duration,
    limit: u64,
) -> Result<CmdOutput, CmdError> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd.spawn().map_err(|_| CmdError::Spawn)?;
    let mut out = child.stdout.take().ok_or(CmdError::Spawn)?;
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("s-safecmd-read".into())
        .spawn(move || {
            let mut buf = Vec::new();
            let _ = out.by_ref().take(limit).read_to_end(&mut buf);
            let _ = tx.send(buf);
        })
        .map_err(|_| CmdError::Spawn)?;
    match rx.recv_timeout(timeout) {
        Ok(stdout) => {
            let code = child.wait().ok().and_then(|s| s.code());
            Ok(CmdOutput { code, stdout })
        }
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            Err(CmdError::Timeout)
        }
    }
}

#[cfg(windows)]
pub(crate) fn system_dir() -> Option<PathBuf> {
    use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
    let mut buf = [0u16; 260];
    let n = unsafe { GetSystemDirectoryW(Some(&mut buf)) } as usize;
    (n > 0 && n < buf.len()).then(|| PathBuf::from(String::from_utf16_lossy(&buf[..n])))
}
#[cfg(not(windows))]
pub(crate) fn system_dir() -> Option<PathBuf> {
    None
}

/// Decode `wsl.exe` output (UTF-16LE, optionally with BOM; older builds print UTF-8).
pub fn decode_console(bytes: &[u8]) -> String {
    let utf16 = bytes.len() >= 2
        && bytes.len().is_multiple_of(2)
        && bytes.iter().skip(1).step_by(2).filter(|b| **b == 0).count() * 2 >= bytes.len() / 2;
    if utf16 {
        let w: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        String::from_utf16_lossy(&w)
            .trim_start_matches('\u{feff}')
            .to_owned()
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowlist_is_fixed_and_shell_free() {
        let c = SafeCommand::WslListRunning;
        assert_eq!(c.program(), "wsl.exe");
        assert_eq!(c.args(), &["--list", "--running", "--quiet"]);
        for a in c.args() {
            assert!(!a.contains(' ') && !a.contains('&') && !a.contains('|'));
        }
        if let Some(p) = c.resolve() {
            assert!(p.is_absolute());
            assert!(p.to_string_lossy().to_lowercase().contains("system32"));
        }
    }

    #[test]
    fn decodes_utf16_and_utf8_console_output() {
        let s = "Ubuntu\r\ndocker-desktop\r\n";
        let mut b = vec![0xFF, 0xFE];
        for u in s.encode_utf16() {
            b.extend_from_slice(&u.to_le_bytes());
        }
        assert_eq!(decode_console(&b), s);
        assert_eq!(decode_console(s.as_bytes()), s);
    }
}
