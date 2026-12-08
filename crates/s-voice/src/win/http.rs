//! HTTPS download for the pinned voice catalogue only (WinHTTP, system proxy, TLS 1.2+). Redirects are followed
//! (GitHub release assets and Hugging Face files are served from their CDNs) but never from HTTPS to HTTP; no
//! cookies, no credentials. The bytes are trusted only after the caller's digest check.
use crate::install::FetchError;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use windows::Win32::Networking::WinHttp::*;
use windows_core::{HSTRING, PCWSTR};

struct Handle(*mut core::ffi::c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: a WinHTTP handle S opened, closed once
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}
// SAFETY: closed only through its owner; the watcher closes the request handle at most once via `Option::take`
unsafe impl Send for Handle {}

/// GET `url` (https only) from byte `from` on, calling `on` with each chunk; stops with `TooLarge` past `max` bytes.
pub fn get(
    url: &str,
    from: u64,
    max: u64,
    cancel: &Arc<AtomicBool>,
    on: &mut dyn FnMut(&[u8]) -> bool,
) -> Result<(), FetchError> {
    let rest = url.strip_prefix("https://").ok_or(FetchError::Url)?;
    let (host, path) = rest.split_once('/').ok_or(FetchError::Url)?;
    if host.is_empty() || host.contains([':', '@', ' ']) {
        return Err(FetchError::Url);
    }
    let path = format!("/{path}");
    // SAFETY: plain WinHTTP calls on handles owned by this function
    unsafe {
        let session = Handle(WinHttpOpen(
            &HSTRING::from("S-Voice/1"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ));
        if session.0.is_null() {
            return Err(FetchError::Connect);
        }
        let protocols = WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3;
        if WinHttpSetOption(
            Some(session.0),
            WINHTTP_OPTION_SECURE_PROTOCOLS,
            Some(&protocols.to_ne_bytes()),
        )
        .is_err()
        {
            let _ = WinHttpSetOption(
                Some(session.0),
                WINHTTP_OPTION_SECURE_PROTOCOLS,
                Some(&WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2.to_ne_bytes()),
            );
        }
        let _ = WinHttpSetTimeouts(session.0, 15_000, 15_000, 30_000, 30_000);
        let connect = Handle(WinHttpConnect(
            session.0,
            &HSTRING::from(host),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ));
        if connect.0.is_null() {
            return Err(FetchError::Connect);
        }
        let req = WinHttpOpenRequest(
            connect.0,
            &HSTRING::from("GET"),
            &HSTRING::from(path.as_str()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if req.is_null() {
            return Err(FetchError::Connect);
        }
        // the watcher closes the request on cancel, which makes a blocked read return at once
        let shared = Arc::new(std::sync::Mutex::new(Some(Handle(req))));
        let stop = Arc::new(AtomicBool::new(false));
        let watcher = {
            let (shared, stop, cancel) = (shared.clone(), stop.clone(), cancel.clone());
            std::thread::spawn(move || {
                while !stop.load(Ordering::SeqCst) {
                    if cancel.load(Ordering::SeqCst) {
                        drop(shared.lock().unwrap_or_else(|p| p.into_inner()).take());
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            })
        };
        let alive = || shared.lock().unwrap_or_else(|p| p.into_inner()).is_some();
        let r = (|| -> Result<(), FetchError> {
            let policy = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP;
            let disable = WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION;
            let _ = WinHttpSetOption(
                Some(req),
                WINHTTP_OPTION_REDIRECT_POLICY,
                Some(&policy.to_ne_bytes()),
            );
            let _ = WinHttpSetOption(
                Some(req),
                WINHTTP_OPTION_DISABLE_FEATURE,
                Some(&disable.to_ne_bytes()),
            );
            let cancelled = || {
                if cancel.load(Ordering::SeqCst) || !alive() {
                    FetchError::Cancelled
                } else {
                    FetchError::Connect
                }
            };
            let range: Vec<u16> = format!("Range: bytes={from}-").encode_utf16().collect();
            let headers = (from > 0).then_some(range.as_slice());
            WinHttpSendRequest(req, headers, None, 0, 0, 0).map_err(|_| cancelled())?;
            WinHttpReceiveResponse(req, std::ptr::null_mut()).map_err(|_| cancelled())?;
            let mut code: u32 = 0;
            let mut len = std::mem::size_of::<u32>() as u32;
            WinHttpQueryHeaders(
                req,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut code as *mut u32 as *mut core::ffi::c_void),
                &mut len,
                std::ptr::null_mut(),
            )
            .map_err(|_| FetchError::Http(0))?;
            // a server that ignores the range would send the file from its start again
            if code != if from > 0 { 206 } else { 200 } {
                return Err(FetchError::Http(code as u16));
            }
            let mut buf = vec![0u8; 64 * 1024];
            let mut total = 0u64;
            loop {
                if !alive() {
                    return Err(FetchError::Cancelled);
                }
                let mut read = 0u32;
                WinHttpReadData(
                    req,
                    buf.as_mut_ptr() as *mut core::ffi::c_void,
                    buf.len() as u32,
                    &mut read,
                )
                .map_err(|_| cancelled())?;
                if read == 0 {
                    return Ok(());
                }
                total += read as u64;
                if total > max {
                    return Err(FetchError::TooLarge);
                }
                if !on(&buf[..read as usize]) {
                    return Err(FetchError::Cancelled);
                }
            }
        })();
        stop.store(true, Ordering::SeqCst);
        let _ = watcher.join();
        drop(shared.lock().unwrap_or_else(|p| p.into_inner()).take());
        drop(connect);
        drop(session);
        r
    }
}
