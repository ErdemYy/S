//! Local Docker Engine API over the Docker Desktop named pipe. GET requests to a fixed path list only
//! (see `docker::PATHS`); there is no function that sends a body, POST/DELETE, or a caller-chosen path.
//! S never starts Docker, never contacts a remote context and never reads ~/.docker (it may hold credentials).
use super::wide;
use std::sync::mpsc;
use std::time::Duration;
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_MODE, OPEN_EXISTING, ReadFile, WriteFile,
};
use windows::Win32::System::IO::CancelIoEx;
use windows::Win32::System::Pipes::WaitNamedPipeW;
use windows::core::PCWSTR;

pub const PIPE: &str = r"\\.\pipe\docker_engine";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipeError {
    /// no engine pipe: Docker Desktop is not running (or not installed)
    NoPipe,
    PermissionDenied,
    Timeout,
    Io,
}

pub fn pipe_exists() -> bool {
    let w = wide(PIPE);
    // WaitNamedPipe returns quickly (false) when the pipe does not exist at all
    unsafe { WaitNamedPipeW(PCWSTR(w.as_ptr()), 1) }.as_bool()
        || std::path::Path::new(PIPE).exists()
}

/// One GET over a fresh pipe connection, bounded by `timeout`; returns the raw HTTP response bytes.
pub fn get(path: &'static str, timeout: Duration) -> Result<Vec<u8>, PipeError> {
    let w = wide(PIPE);
    let h = unsafe {
        CreateFileW(
            PCWSTR(w.as_ptr()),
            (GENERIC_READ | GENERIC_WRITE).0,
            FILE_SHARE_MODE(0),
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
    }
    .map_err(|e| match super::win32_code(&e) {
        2 => PipeError::NoPipe,
        5 => PipeError::PermissionDenied,
        231 => PipeError::Timeout, // ERROR_PIPE_BUSY
        _ => PipeError::Io,
    })?;
    let raw = h.0 as isize;
    let (tx, rx) = mpsc::channel();
    let worker = std::thread::Builder::new().name("s-docker-io".into()).spawn(move || {
        let h = HANDLE(raw as *mut _);
        let req = format!("GET {path} HTTP/1.1\r\nHost: docker\r\nUser-Agent: S-local\r\nAccept: application/json\r\nConnection: close\r\n\r\n");
        let mut res = Vec::new();
        let ok = unsafe { WriteFile(h, Some(req.as_bytes()), None, None) }.is_ok();
        if ok {
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                let mut n = 0u32;
                match unsafe { ReadFile(h, Some(&mut buf), Some(&mut n), None) } {
                    Ok(()) if n > 0 => {
                        res.extend_from_slice(&buf[..n as usize]);
                        if res.len() > 16 * 1024 * 1024 || crate::docker::complete(&res) {
                            break;
                        }
                    }
                    _ => break,
                }
            }
        }
        let _ = tx.send((ok, res));
    });
    let out = match worker {
        Ok(_) => match rx.recv_timeout(timeout) {
            Ok((true, res)) if !res.is_empty() => Ok(res),
            Ok(_) => Err(PipeError::Io),
            Err(_) => {
                // unblock the worker's synchronous read, then let it finish on its own
                unsafe {
                    let _ = CancelIoEx(h, None);
                }
                let _ = rx.recv_timeout(Duration::from_millis(500));
                Err(PipeError::Timeout)
            }
        },
        Err(_) => Err(PipeError::Io),
    };
    unsafe {
        let _ = CloseHandle(h);
    }
    out
}

/// Docker Desktop installed? (read-only registry / Program Files check; never starts it)
pub fn installed() -> bool {
    windows_registry::LOCAL_MACHINE
        .open(r"SOFTWARE\Docker Inc.\Docker Desktop")
        .is_ok()
        || windows_registry::LOCAL_MACHINE
            .open(r"SOFTWARE\Docker Inc.\Docker")
            .is_ok()
        || std::env::var("ProgramFiles")
            .map(|p| {
                std::path::Path::new(&p)
                    .join(r"Docker\Docker\Docker Desktop.exe")
                    .is_file()
            })
            .unwrap_or(false)
}
