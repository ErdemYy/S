//! Network boundary of the Assistant. Two separate transports, never a general-purpose proxy:
//! - **Loopback** (Ollama only): plain HTTP/1.1 to `127.0.0.1:<port>`; no other address is reachable through it.
//! - **External HTTPS** (OpenAI, Anthropic, Gemini, OpenAI-compatible): WinHTTP (Windows TLS + certificate store),
//!   https only, TLS 1.2+, redirects refused, cookies / automatic Windows authentication off, request and response
//!   size limits, timeouts, cancellation. Hosts are fixed per provider; the only user-chosen host is the explicitly
//!   configured OpenAI-compatible endpoint, which must be a public https host (no IP literals in private ranges,
//!   no `localhost` / `.local` / `.internal` / single-label names) and is re-resolved before every request so a
//!   name that points into the local network is refused (SSRF).
//!
//! A URL found in model output or in a document is never requested.
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const MAX_REQUEST: usize = 512 * 1024;
/// requests that carry an approved image or recording
pub const MAX_LARGE_REQUEST: usize = 10 * 1024 * 1024;
pub const MAX_RESPONSE: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetError {
    InvalidEndpoint,
    /// the endpoint resolves to a loopback / private / link-local address
    PrivateAddress,
    Connect,
    Tls,
    Timeout,
    Cancelled,
    Redirect,
    TooLarge,
    Protocol,
}

impl NetError {
    pub fn key(self) -> &'static str {
        match self {
            NetError::InvalidEndpoint => "asl.err.endpoint",
            NetError::PrivateAddress => "asl.err.privateEndpoint",
            NetError::Connect => "asl.err.connect",
            NetError::Tls => "asl.err.tls",
            NetError::Timeout => "asl.err.timeout",
            NetError::Cancelled => "asl.err.cancelled",
            NetError::Redirect => "asl.err.redirect",
            NetError::TooLarge => "asl.err.tooLarge",
            NetError::Protocol => "asl.err.protocol",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    pub host: String,
    pub port: u16,
    /// base path without a trailing slash (e.g. `/v1`)
    pub base: String,
    /// user-configured: re-resolved and checked before every request
    pub custom: bool,
}

impl Endpoint {
    pub fn official(host: &str, base: &str) -> Self {
        Self {
            host: host.to_owned(),
            port: 443,
            base: base.to_owned(),
            custom: false,
        }
    }
    pub fn display(&self) -> String {
        if self.port == 443 {
            format!("https://{}{}", self.host, self.base)
        } else {
            format!("https://{}:{}{}", self.host, self.port, self.base)
        }
    }
}

/// Validate a user-entered OpenAI-compatible base URL.
pub fn parse_custom_endpoint(url: &str) -> Result<Endpoint, NetError> {
    let u = url.trim();
    if u.len() > 300 || u.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(NetError::InvalidEndpoint);
    }
    let rest = u
        .strip_prefix("https://")
        .ok_or(NetError::InvalidEndpoint)?;
    if rest.contains(['?', '#', '@', '\\']) {
        return Err(NetError::InvalidEndpoint);
    }
    let (auth, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ""),
    };
    let (host, port) = if let Some(h) = auth.strip_prefix('[') {
        // IPv6 literal
        let end = h.find(']').ok_or(NetError::InvalidEndpoint)?;
        let ip: Ipv6Addr = h[..end].parse().map_err(|_| NetError::InvalidEndpoint)?;
        let port = match &h[end + 1..] {
            "" => 443,
            p => p
                .strip_prefix(':')
                .and_then(|p| p.parse::<u16>().ok())
                .ok_or(NetError::InvalidEndpoint)?,
        };
        if !is_public(IpAddr::V6(ip)) {
            return Err(NetError::PrivateAddress);
        }
        (format!("[{ip}]"), port)
    } else {
        let (h, p) = match auth.rsplit_once(':') {
            Some((h, p)) => (h, p.parse::<u16>().map_err(|_| NetError::InvalidEndpoint)?),
            None => (auth, 443),
        };
        let h = h.to_ascii_lowercase();
        if h.is_empty()
            || h.len() > 253
            || !h
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
            || h.starts_with(['-', '.'])
            || h.ends_with(['-', '.'])
            || h.contains("..")
        {
            return Err(NetError::InvalidEndpoint);
        }
        if let Ok(ip) = h.parse::<Ipv4Addr>() {
            if !is_public(IpAddr::V4(ip)) {
                return Err(NetError::PrivateAddress);
            }
        } else if !h.contains('.')
            || h == "localhost"
            || [".localhost", ".local", ".internal", ".lan", ".home.arpa", ".intranet", ".corp", ".home"]
                .iter()
                .any(|s| h.ends_with(s))
            // the top-level label must be a real TLD (letters, or an IDN `xn--`): refuses numeric / hex forms that
            // some resolvers turn into private IPv4 addresses (2130706433, 0x7f.1, 10.1)
            || !h.rsplit('.').next().is_some_and(|tld| {
                tld.len() >= 2 && (tld.bytes().all(|b| b.is_ascii_alphabetic()) || tld.starts_with("xn--"))
            })
        {
            return Err(NetError::PrivateAddress);
        }
        (h, p)
    };
    if port == 0 {
        return Err(NetError::InvalidEndpoint);
    }
    let base = path.trim_end_matches('/');
    if base.len() > 200
        || base.contains("..")
        || !base
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~'))
    {
        return Err(NetError::InvalidEndpoint);
    }
    Ok(Endpoint {
        host,
        port,
        base: base.to_owned(),
        custom: true,
    })
}

/// Globally routable unicast only.
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => {
            let o = a.octets();
            !(a.is_private()
                || a.is_loopback()
                || a.is_link_local()
                || a.is_broadcast()
                || a.is_documentation()
                || a.is_unspecified()
                || a.is_multicast()
                || o[0] == 0
                || (o[0] == 100 && (64..=127).contains(&o[1])) // CGNAT
                || (o[0] == 192 && o[1] == 0 && o[2] == 0) // IETF protocol assignments
                || (o[0] == 198 && (18..=19).contains(&o[1])) // benchmarking
                || o[0] >= 240)
        }
        IpAddr::V6(a) => {
            if let Some(v4) = a.to_ipv4_mapped() {
                return is_public(IpAddr::V4(v4));
            }
            let s = a.segments();
            !(a.is_loopback()
                || a.is_unspecified()
                || a.is_multicast()
                || (s[0] & 0xfe00) == 0xfc00 // unique local
                || (s[0] & 0xffc0) == 0xfe80 // link local
                || (s[0] & 0xffc0) == 0xfec0 // site local (deprecated)
                || (s[0] == 0x2001 && s[1] == 0x0db8) // documentation
                || (s[0] == 0x0064 && s[1] == 0xff9b) // NAT64 (could reach IPv4 private space)
                || (s[0] == 0x2002)) // 6to4
        }
    }
}

/// Resolve a custom endpoint and refuse it unless every address is public.
pub fn check_resolved(e: &Endpoint) -> Result<(), NetError> {
    if !e.custom {
        return Ok(());
    }
    let host = e.host.trim_start_matches('[').trim_end_matches(']');
    let addrs: Vec<SocketAddr> = (host, e.port)
        .to_socket_addrs()
        .map_err(|_| NetError::Connect)?
        .collect();
    if addrs.is_empty() {
        return Err(NetError::Connect);
    }
    if addrs.iter().any(|a| !is_public(a.ip())) {
        return Err(NetError::PrivateAddress);
    }
    Ok(())
}

/// Cooperative cancellation shared by a turn and its requests.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);
impl Cancel {
    pub fn new() -> Self {
        Self::default()
    }
    /// Share a flag another engine already cancels with.
    pub fn shared(flag: Arc<AtomicBool>) -> Self {
        Self(flag)
    }
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
    pub fn is(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

pub struct HttpRequest<'a> {
    pub method: &'static str,
    pub endpoint: &'a Endpoint,
    /// path + query appended to `endpoint.base`
    pub path: String,
    /// header names are fixed by the adapters; values are checked for CR/LF
    pub headers: Vec<(&'static str, String)>,
    pub body: Option<&'a [u8]>,
    /// whole request deadline
    pub timeout: Duration,
    /// carries an approved image or recording (the body may be larger than a conversation)
    pub large: bool,
}

impl HttpRequest<'_> {
    pub(crate) fn too_large(&self) -> bool {
        let max = if self.large {
            MAX_LARGE_REQUEST
        } else {
            MAX_REQUEST
        };
        self.body.is_some_and(|b| b.len() > max)
    }
}

/// Body callback: `(status, bytes)` — the status is known before the first byte. Return false to stop reading
/// (the request is then closed).
pub type OnData<'a> = dyn FnMut(u16, &[u8]) -> bool + 'a;

/// Returns the HTTP status.
pub trait Transport: Send + Sync {
    fn send(
        &self,
        req: &HttpRequest<'_>,
        cancel: &Cancel,
        on_data: &mut OnData<'_>,
    ) -> Result<u16, NetError>;
}

fn header_ok(v: &str) -> bool {
    !v.is_empty() && v.len() <= 2048 && !v.chars().any(|c| c.is_control())
}

// ── loopback (Ollama) ──

/// Plain HTTP to `127.0.0.1:port` only. The endpoint host in the request is ignored on purpose.
pub struct Loopback {
    pub port: u16,
}

impl Transport for Loopback {
    fn send(
        &self,
        req: &HttpRequest<'_>,
        cancel: &Cancel,
        on_data: &mut OnData<'_>,
    ) -> Result<u16, NetError> {
        use std::io::{Read, Write};
        let deadline = Instant::now() + req.timeout;
        let addr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, self.port));
        let mut s = TcpStream::connect_timeout(&addr, Duration::from_millis(1500))
            .map_err(|_| NetError::Connect)?;
        s.set_read_timeout(Some(Duration::from_millis(200)))
            .map_err(|_| NetError::Connect)?;
        s.set_write_timeout(Some(Duration::from_secs(5)))
            .map_err(|_| NetError::Connect)?;
        let body = req.body.unwrap_or(&[]);
        if req.too_large() {
            return Err(NetError::TooLarge);
        }
        let mut head = format!(
            "{} {}{} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAccept: application/x-ndjson, application/json\r\nAccept-Encoding: identity\r\nConnection: close\r\n",
            req.method, req.endpoint.base, req.path, self.port
        );
        for (k, v) in &req.headers {
            if !header_ok(v) {
                return Err(NetError::Protocol);
            }
            head.push_str(&format!("{k}: {v}\r\n"));
        }
        if req.body.is_some() {
            head.push_str(&format!(
                "Content-Type: application/json\r\nContent-Length: {}\r\n",
                body.len()
            ));
        }
        head.push_str("\r\n");
        s.write_all(head.as_bytes())
            .and_then(|_| s.write_all(body))
            .map_err(|_| NetError::Connect)?;
        let mut buf = [0u8; 16 * 1024];
        let mut pending: Vec<u8> = Vec::new();
        let mut status: Option<u16> = None;
        let mut chunked = false;
        let mut dec = Dechunk::default();
        let mut total = 0usize;
        loop {
            if cancel.is() {
                return Err(NetError::Cancelled);
            }
            if Instant::now() >= deadline {
                return Err(NetError::Timeout);
            }
            let n = match s.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    continue;
                }
                Err(_) => return Err(NetError::Connect),
            };
            total += n;
            if total > MAX_RESPONSE + 16 * 1024 {
                return Err(NetError::TooLarge);
            }
            let data = &buf[..n];
            if status.is_none() {
                pending.extend_from_slice(data);
                if pending.len() > 16 * 1024 {
                    return Err(NetError::Protocol);
                }
                let Some(split) = pending.windows(4).position(|w| w == b"\r\n\r\n") else {
                    continue;
                };
                let head =
                    std::str::from_utf8(&pending[..split]).map_err(|_| NetError::Protocol)?;
                let line = head.lines().next().unwrap_or("");
                let code = line
                    .split(' ')
                    .nth(1)
                    .and_then(|c| c.parse::<u16>().ok())
                    .ok_or(NetError::Protocol)?;
                if (300..400).contains(&code) {
                    return Err(NetError::Redirect);
                }
                status = Some(code);
                chunked = head
                    .to_ascii_lowercase()
                    .contains("transfer-encoding: chunked");
                let rest = pending[split + 4..].to_vec();
                pending.clear();
                if !emit(code, &rest, chunked, &mut dec, on_data)? {
                    return Ok(code);
                }
                continue;
            }
            if !emit(status.unwrap_or(0), data, chunked, &mut dec, on_data)? {
                break;
            }
            if chunked && dec.done {
                break;
            }
        }
        status.ok_or(NetError::Protocol)
    }
}

fn emit(
    code: u16,
    data: &[u8],
    chunked: bool,
    dec: &mut Dechunk,
    on_data: &mut OnData<'_>,
) -> Result<bool, NetError> {
    if data.is_empty() {
        return Ok(true);
    }
    if !chunked {
        return Ok(on_data(code, data));
    }
    let out = dec.feed(data)?;
    Ok(out.is_empty() || on_data(code, &out))
}

/// Incremental `Transfer-Encoding: chunked` decoder.
#[derive(Default)]
pub struct Dechunk {
    buf: Vec<u8>,
    left: usize,
    in_data: bool,
    pub done: bool,
}

impl Dechunk {
    pub fn feed(&mut self, data: &[u8]) -> Result<Vec<u8>, NetError> {
        self.buf.extend_from_slice(data);
        let mut out = Vec::new();
        loop {
            if self.done {
                return Ok(out);
            }
            if self.in_data {
                if self.left > 0 {
                    let n = self.left.min(self.buf.len());
                    out.extend_from_slice(&self.buf[..n]);
                    self.buf.drain(..n);
                    self.left -= n;
                    if self.left > 0 {
                        return Ok(out);
                    }
                }
                if self.buf.len() < 2 {
                    return Ok(out);
                }
                if &self.buf[..2] != b"\r\n" {
                    return Err(NetError::Protocol);
                }
                self.buf.drain(..2);
                self.in_data = false;
            }
            let Some(eol) = self.buf.windows(2).position(|w| w == b"\r\n") else {
                if self.buf.len() > 1024 {
                    return Err(NetError::Protocol);
                }
                return Ok(out);
            };
            let line = std::str::from_utf8(&self.buf[..eol]).map_err(|_| NetError::Protocol)?;
            let size = usize::from_str_radix(line.split(';').next().unwrap_or("").trim(), 16)
                .map_err(|_| NetError::Protocol)?;
            self.buf.drain(..eol + 2);
            if size == 0 {
                self.done = true;
                return Ok(out);
            }
            if size > MAX_RESPONSE {
                return Err(NetError::TooLarge);
            }
            self.left = size;
            self.in_data = true;
        }
    }
}

// ── external HTTPS (WinHTTP) ──

#[cfg(windows)]
pub struct WinHttp {
    /// tests only: allow plain HTTP to 127.0.0.1 so the real transport can be exercised against a local server
    insecure_loopback: bool,
}

#[cfg(windows)]
impl WinHttp {
    pub fn new() -> Self {
        Self {
            insecure_loopback: false,
        }
    }
    #[cfg(test)]
    pub fn insecure_loopback_for_tests() -> Self {
        Self {
            insecure_loopback: true,
        }
    }
}

#[cfg(windows)]
impl Default for WinHttp {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(windows)]
struct Handle(*mut core::ffi::c_void);
#[cfg(windows)]
impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = windows::Win32::Networking::WinHttp::WinHttpCloseHandle(self.0);
            }
        }
    }
}
// the raw handle is only used by the thread that owns the request; the watcher closes it through `Shared`
#[cfg(windows)]
unsafe impl Send for Handle {}

#[cfg(windows)]
impl Transport for WinHttp {
    fn send(
        &self,
        req: &HttpRequest<'_>,
        cancel: &Cancel,
        on_data: &mut OnData<'_>,
    ) -> Result<u16, NetError> {
        use std::sync::Mutex;
        use windows::Win32::Networking::WinHttp::*;
        use windows::core::{HSTRING, PCWSTR};

        let plain = self.insecure_loopback && req.endpoint.host == "127.0.0.1";
        if req.endpoint.custom {
            check_resolved(req.endpoint)?;
        }
        let body = req.body.unwrap_or(&[]);
        if req.too_large() {
            return Err(NetError::TooLarge);
        }
        let mut headers = String::from("Accept-Encoding: identity\r\n");
        for (k, v) in &req.headers {
            if !header_ok(v) {
                return Err(NetError::Protocol);
            }
            headers.push_str(&format!("{k}: {v}\r\n"));
        }
        if req.body.is_some() {
            headers.push_str("Content-Type: application/json\r\n");
        }
        let headers: Vec<u16> = headers.encode_utf16().collect();
        let ms = req.timeout.as_millis().min(i32::MAX as u128) as i32;
        let deadline = Instant::now() + req.timeout;

        unsafe {
            let session = Handle(WinHttpOpen(
                &HSTRING::from("S-Assistant/1"),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            ));
            if session.0.is_null() {
                return Err(NetError::Connect);
            }
            let protocols =
                WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3;
            if WinHttpSetOption(
                Some(session.0),
                WINHTTP_OPTION_SECURE_PROTOCOLS,
                Some(&protocols.to_ne_bytes()),
            )
            .is_err()
            {
                // older systems without TLS 1.3 in WinHTTP: TLS 1.2 only
                let _ = WinHttpSetOption(
                    Some(session.0),
                    WINHTTP_OPTION_SECURE_PROTOCOLS,
                    Some(&WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2.to_ne_bytes()),
                );
            }
            let _ = WinHttpSetTimeouts(session.0, ms.min(15_000), ms.min(15_000), ms, ms);
            let host = req
                .endpoint
                .host
                .trim_start_matches('[')
                .trim_end_matches(']');
            let connect = Handle(WinHttpConnect(
                session.0,
                &HSTRING::from(host),
                req.endpoint.port,
                0,
            ));
            if connect.0.is_null() {
                return Err(NetError::Connect);
            }
            let object = format!("{}{}", req.endpoint.base, req.path);
            let request = WinHttpOpenRequest(
                connect.0,
                &HSTRING::from(req.method),
                &HSTRING::from(object.as_str()),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                if plain {
                    WINHTTP_OPEN_REQUEST_FLAGS(0)
                } else {
                    WINHTTP_FLAG_SECURE
                },
            );
            if request.is_null() {
                return Err(NetError::Connect);
            }
            // the watcher closes the request on cancel / deadline; whoever closes first takes the handle
            let shared: Arc<Mutex<Option<Handle>>> = Arc::new(Mutex::new(Some(Handle(request))));
            let stop = Arc::new(AtomicBool::new(false));
            let why = Arc::new(Mutex::new(None::<NetError>));
            let watcher = {
                let (shared, stop, why, cancel) =
                    (shared.clone(), stop.clone(), why.clone(), cancel.clone());
                std::thread::spawn(move || {
                    while !stop.load(Ordering::SeqCst) {
                        let reason = if cancel.is() {
                            Some(NetError::Cancelled)
                        } else if Instant::now() >= deadline {
                            Some(NetError::Timeout)
                        } else {
                            None
                        };
                        if let Some(r) = reason {
                            *why.lock().unwrap_or_else(|p| p.into_inner()) = Some(r);
                            drop(shared.lock().unwrap_or_else(|p| p.into_inner()).take());
                            return;
                        }
                        std::thread::sleep(Duration::from_millis(50));
                    }
                })
            };
            let h = request;
            let alive = || shared.lock().unwrap_or_else(|p| p.into_inner()).is_some();
            let fail = |e: NetError| -> NetError {
                why.lock().unwrap_or_else(|p| p.into_inner()).unwrap_or(e)
            };
            let result = (|| -> Result<u16, NetError> {
                let no_redirect = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
                let disable = WINHTTP_DISABLE_COOKIES
                    | WINHTTP_DISABLE_REDIRECTS
                    | WINHTTP_DISABLE_AUTHENTICATION;
                let autologon = WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH;
                let _ = WinHttpSetOption(
                    Some(h),
                    WINHTTP_OPTION_REDIRECT_POLICY,
                    Some(&no_redirect.to_ne_bytes()),
                );
                let _ = WinHttpSetOption(
                    Some(h),
                    WINHTTP_OPTION_DISABLE_FEATURE,
                    Some(&disable.to_ne_bytes()),
                );
                let _ = WinHttpSetOption(
                    Some(h),
                    WINHTTP_OPTION_AUTOLOGON_POLICY,
                    Some(&autologon.to_ne_bytes()),
                );
                if !alive() {
                    return Err(fail(NetError::Cancelled));
                }
                WinHttpSendRequest(
                    h,
                    Some(&headers),
                    if body.is_empty() {
                        None
                    } else {
                        Some(body.as_ptr() as *const core::ffi::c_void)
                    },
                    body.len() as u32,
                    body.len() as u32,
                    0,
                )
                .map_err(|e| fail(map_win(e.code().0)))?;
                if !alive() {
                    return Err(fail(NetError::Cancelled));
                }
                WinHttpReceiveResponse(h, std::ptr::null_mut())
                    .map_err(|e| fail(map_win(e.code().0)))?;
                let mut code: u32 = 0;
                let mut len = std::mem::size_of::<u32>() as u32;
                WinHttpQueryHeaders(
                    h,
                    WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                    PCWSTR::null(),
                    Some(&mut code as *mut u32 as *mut core::ffi::c_void),
                    &mut len,
                    std::ptr::null_mut(),
                )
                .map_err(|_| fail(NetError::Protocol))?;
                if (300..400).contains(&code) {
                    return Err(NetError::Redirect);
                }
                let mut buf = vec![0u8; 16 * 1024];
                let mut total = 0usize;
                loop {
                    if !alive() {
                        return Err(fail(NetError::Cancelled));
                    }
                    let mut read = 0u32;
                    WinHttpReadData(
                        h,
                        buf.as_mut_ptr() as *mut core::ffi::c_void,
                        buf.len() as u32,
                        &mut read,
                    )
                    .map_err(|e| fail(map_win(e.code().0)))?;
                    if read == 0 {
                        break;
                    }
                    total += read as usize;
                    if total > MAX_RESPONSE {
                        return Err(NetError::TooLarge);
                    }
                    if !on_data(code as u16, &buf[..read as usize]) {
                        break;
                    }
                }
                Ok(code as u16)
            })();
            stop.store(true, Ordering::SeqCst);
            let _ = watcher.join();
            drop(shared.lock().unwrap_or_else(|p| p.into_inner()).take());
            drop(connect);
            drop(session);
            result
        }
    }
}

#[cfg(windows)]
fn map_win(hr: i32) -> NetError {
    // HRESULT_FROM_WIN32(code): low 16 bits carry the WinHTTP error
    let code = (hr as u32) & 0xffff;
    match code {
        12002 => NetError::Timeout,       // ERROR_WINHTTP_TIMEOUT
        12017 | 6 => NetError::Cancelled, // OPERATION_CANCELLED / INVALID_HANDLE (closed by watcher)
        12007 | 12029 | 12030 | 12031 => NetError::Connect, // name not resolved / cannot connect / aborted / reset
        12175 | 12038 | 12037 | 12045 | 12057 | 12169 | 12044 => NetError::Tls, // certificate / secure failures
        12156 => NetError::Redirect,
        _ => NetError::Connect,
    }
}
