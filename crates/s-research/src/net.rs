//! The research fetcher's network boundary (docs/WEB_INTELLIGENCE_SECURITY_MODEL.md §3).
//!
//! - S resolves the name itself, refuses it unless **every** address is public, and connects to one of exactly those
//!   addresses. There is no second resolution between the check and the connection, so a name that changes its answer
//!   (DNS rebinding) cannot point the connection into the local network.
//! - TLS runs over that connection (rustls); the certificate is checked by Windows for the *name* (SNI) — the
//!   user's trust store, the same as Edge. TLS 1.2+ only.
//! - One request per connection, `Connection: close`: nothing is pooled, nothing outlives a request.
//! - Header block, body, decompressed body, total time and every wait are bounded; the cancel flag is checked at
//!   least every 250 ms while waiting on the network.
//! - No proxy, no cookies, no authentication other than a provider key header the caller adds, no redirects here
//!   (the caller validates each hop as a new address).
use crate::urls::{Target, UrlError, is_public};
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetError {
    Url(UrlError),
    /// the name resolves (also) to a non-public address
    Private,
    Resolve,
    Connect,
    Tls,
    Timeout,
    Cancelled,
    TooLarge,
    Protocol,
    /// content-encoding S does not decode, or a broken compressed stream
    Encoding,
}

impl NetError {
    pub fn key(self) -> &'static str {
        match self {
            NetError::Url(u) => u.key(),
            NetError::Private => "res.err.private",
            NetError::Resolve => "res.err.resolve",
            NetError::Connect => "res.err.connect",
            NetError::Tls => "res.err.tls",
            NetError::Timeout => "res.err.timeout",
            NetError::Cancelled => "res.err.cancelled",
            NetError::TooLarge => "res.err.tooLarge",
            NetError::Protocol => "res.err.protocol",
            NetError::Encoding => "res.err.encoding",
        }
    }
    /// S's own policy refused it (not a failure of the remote side)
    pub fn blocked(self) -> bool {
        matches!(self, NetError::Url(_) | NetError::Private)
    }
}

/// Name resolution, replaceable in tests.
pub trait Resolve: Send + Sync {
    fn resolve(&self, host: &str, port: u16) -> io::Result<Vec<IpAddr>>;
}

pub struct SystemResolver;
impl Resolve for SystemResolver {
    fn resolve(&self, host: &str, port: u16) -> io::Result<Vec<IpAddr>> {
        Ok((host, port).to_socket_addrs()?.map(|a| a.ip()).collect())
    }
}

/// QA test mode only: names under `.s-test.invalid` stand for "the internet" and reach the local fixture server.
/// A few reserved names answer with non-public addresses so the refusal can be shown end to end. Every other name is
/// refused (a test run never resolves a real name).
pub struct FixtureResolver;
impl Resolve for FixtureResolver {
    fn resolve(&self, host: &str, _port: u16) -> io::Result<Vec<IpAddr>> {
        let Some(label) = host.strip_suffix(crate::urls::FIXTURE_SUFFIX) else {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "not a fixture name",
            ));
        };
        let first = label.rsplit('.').next().unwrap_or(label);
        Ok(match first {
            "private" => vec![IpAddr::V4(Ipv4Addr::new(10, 0, 0, 7))],
            "metadata" => vec![IpAddr::V4(Ipv4Addr::new(169, 254, 169, 254))],
            // one public-looking answer is not enough when another one is private
            "mixed" => vec![
                IpAddr::V4(Ipv4Addr::LOCALHOST),
                IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20)),
            ],
            _ => vec![IpAddr::V4(Ipv4Addr::LOCALHOST)],
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
}

pub struct Request<'a> {
    pub method: Method,
    pub target: &'a Target,
    /// header names are fixed by the callers; values are checked
    pub headers: Vec<(&'static str, String)>,
    pub body: Option<Vec<u8>>,
    pub accept: &'static str,
    /// bytes of the (decompressed) body
    pub max: usize,
    pub timeout: Duration,
}

#[derive(Debug, Clone)]
pub struct Response {
    pub status: u16,
    /// lower-case MIME type without parameters
    pub mime: Option<String>,
    pub charset: Option<String>,
    pub location: Option<String>,
    pub retry_after: Option<u64>,
    pub body: Vec<u8>,
    pub peer: IpAddr,
}

pub trait Http: Send + Sync {
    fn send(&self, req: &Request<'_>, cancel: &AtomicBool) -> Result<Response, NetError>;
}

pub struct Net {
    resolver: Arc<dyn Resolve>,
    /// Some(port) in QA test mode: fixture names connect to 127.0.0.1:port and nothing else loopback is reachable
    fixture_port: Option<u16>,
    agent: String,
}

impl Net {
    pub fn new(version: &str) -> Self {
        Self {
            resolver: Arc::new(SystemResolver),
            fixture_port: None,
            // the application only: never the user, the machine or an e-mail address
            agent: format!("S-Research/{version}"),
        }
    }
    /// QA test mode: only fixture names resolve; they reach `127.0.0.1:port`.
    pub fn fixtures(version: &str, port: u16) -> Self {
        Self {
            resolver: Arc::new(FixtureResolver),
            fixture_port: Some(port),
            ..Self::new(version)
        }
    }
    #[cfg(test)]
    pub fn with_resolver(version: &str, r: Arc<dyn Resolve>, fixture_port: Option<u16>) -> Self {
        Self {
            resolver: r,
            fixture_port,
            ..Self::new(version)
        }
    }
    pub fn testing(&self) -> bool {
        self.fixture_port.is_some()
    }

    /// The single address S will connect to, after the policy check. Resolved exactly once.
    pub fn pin(&self, t: &Target) -> Result<Vec<SocketAddr>, NetError> {
        let fixture = self.fixture_port.is_some()
            && t.ip.is_none()
            && t.host.ends_with(crate::urls::FIXTURE_SUFFIX);
        let ips = match t.ip {
            Some(ip) => vec![ip],
            None => {
                // a real name is never resolved in test mode, a fixture name never outside it
                if self.fixture_port.is_some() != fixture {
                    return Err(NetError::Resolve);
                }
                self.resolver
                    .resolve(&t.host, t.port)
                    .map_err(|_| NetError::Resolve)?
            }
        };
        if ips.is_empty() {
            return Err(NetError::Resolve);
        }
        if fixture {
            let port = self.fixture_port.unwrap_or(0);
            // the fixture name must use the fixture port and answer with loopback only
            if t.port != port || ips != [IpAddr::V4(Ipv4Addr::LOCALHOST)] {
                return Err(NetError::Private);
            }
            return Ok(vec![SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port)]);
        }
        if ips.iter().any(|ip| !is_public(*ip)) {
            return Err(NetError::Private);
        }
        Ok(ips
            .into_iter()
            .take(3)
            .map(|ip| SocketAddr::new(ip, t.port))
            .collect())
    }
}

fn tls_config() -> Result<Arc<rustls::ClientConfig>, NetError> {
    static CFG: OnceLock<Option<Arc<rustls::ClientConfig>>> = OnceLock::new();
    CFG.get_or_init(|| {
        use rustls_platform_verifier::BuilderVerifierExt;
        // `ring` (no C++/CMake toolchain, small): the post-quantum hybrid key exchange of the aws-lc-rs provider is
        // not available with it. Classic X25519 / P-256 key exchange, TLS 1.2 and 1.3.
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let mut c = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .ok()?
            .with_platform_verifier()
            .ok()?
            .with_no_client_auth();
        c.alpn_protocols = vec![b"http/1.1".to_vec()];
        Some(Arc::new(c))
    })
    .clone()
    .ok_or(NetError::Tls)
}

/// A socket whose waits never block longer than a slice: the cancel flag and the deadline are checked in between,
/// so TLS above it never sees a timeout.
struct Sock<'a> {
    tcp: TcpStream,
    cancel: &'a AtomicBool,
    deadline: Instant,
    why: Option<NetError>,
}

impl Sock<'_> {
    fn stop(&mut self) -> Option<io::Error> {
        let e = if self.cancel.load(Ordering::SeqCst) {
            NetError::Cancelled
        } else if Instant::now() >= self.deadline {
            NetError::Timeout
        } else {
            return None;
        };
        self.why = Some(e);
        Some(io::Error::other("stopped"))
    }
}

impl Read for Sock<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            if let Some(e) = self.stop() {
                return Err(e);
            }
            match self.tcp.read(buf) {
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock
                            | io::ErrorKind::TimedOut
                            | io::ErrorKind::Interrupted
                    ) =>
                {
                    continue;
                }
                r => return r,
            }
        }
    }
}
impl Write for Sock<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        loop {
            if let Some(e) = self.stop() {
                return Err(e);
            }
            match self.tcp.write(buf) {
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock
                            | io::ErrorKind::TimedOut
                            | io::ErrorKind::Interrupted
                    ) =>
                {
                    continue;
                }
                r => return r,
            }
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        self.tcp.flush()
    }
}

enum Conn<'a> {
    Plain(Sock<'a>),
    Tls(Box<rustls::StreamOwned<rustls::ClientConnection, Sock<'a>>>),
}
impl Conn<'_> {
    fn why(&self) -> Option<NetError> {
        match self {
            Conn::Plain(s) => s.why,
            Conn::Tls(s) => s.sock.why,
        }
    }
}
impl Read for Conn<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Conn::Plain(s) => s.read(buf),
            Conn::Tls(s) => match s.read(buf) {
                // a server that closes without close_notify: treat as end of body (length checks still apply)
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(0),
                r => r,
            },
        }
    }
}
impl Write for Conn<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Conn::Plain(s) => s.write(buf),
            Conn::Tls(s) => s.write(buf),
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        match self {
            Conn::Plain(s) => s.flush(),
            Conn::Tls(s) => s.flush(),
        }
    }
}

fn header_ok(v: &str) -> bool {
    !v.is_empty() && v.len() <= 2048 && !v.chars().any(|c| c.is_control())
}

impl Http for Net {
    fn send(&self, req: &Request<'_>, cancel: &AtomicBool) -> Result<Response, NetError> {
        let t = req.target;
        let deadline = Instant::now() + req.timeout;
        let addrs = self.pin(t)?;
        if cancel.load(Ordering::SeqCst) {
            return Err(NetError::Cancelled);
        }
        let mut tcp = None;
        for a in &addrs {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(NetError::Timeout);
            }
            if let Ok(s) = TcpStream::connect_timeout(a, left.min(Duration::from_secs(8))) {
                tcp = Some((s, *a));
                break;
            }
        }
        let (tcp, peer) = tcp.ok_or(NetError::Connect)?;
        // the address really connected to must be one S validated (it is: connect_timeout takes the address)
        debug_assert!(addrs.contains(&peer));
        let slice = Some(Duration::from_millis(250));
        tcp.set_read_timeout(slice).map_err(|_| NetError::Connect)?;
        tcp.set_write_timeout(slice)
            .map_err(|_| NetError::Connect)?;
        let _ = tcp.set_nodelay(true);
        let sock = Sock {
            tcp,
            cancel,
            deadline,
            why: None,
        };
        let mut conn = if t.https {
            let name = rustls::pki_types::ServerName::try_from(t.host.clone())
                .map_err(|_| NetError::Tls)?;
            let c =
                rustls::ClientConnection::new(tls_config()?, name).map_err(|_| NetError::Tls)?;
            Conn::Tls(Box::new(rustls::StreamOwned::new(c, sock)))
        } else {
            Conn::Plain(sock)
        };
        let r = exchange(&mut conn, req, &self.agent, t);
        let r = match r {
            Err(e) => Err(conn.why().unwrap_or(e)),
            Ok(mut resp) => {
                resp.peer = peer.ip();
                Ok(resp)
            }
        };
        if let Conn::Tls(s) = &mut conn {
            s.conn.send_close_notify();
            let _ = s.flush();
        }
        r
    }
}

fn io_err(e: io::Error, tls: bool) -> NetError {
    if tls
        && e.get_ref()
            .is_some_and(|i| i.downcast_ref::<rustls::Error>().is_some())
    {
        return NetError::Tls;
    }
    match e.kind() {
        io::ErrorKind::InvalidData if tls => NetError::Tls,
        io::ErrorKind::InvalidData => NetError::Protocol,
        _ => NetError::Connect,
    }
}

fn exchange(
    c: &mut Conn<'_>,
    req: &Request<'_>,
    agent: &str,
    t: &Target,
) -> Result<Response, NetError> {
    let tls = matches!(c, Conn::Tls(_));
    let method = match req.method {
        Method::Get => "GET",
        Method::Post => "POST",
    };
    let mut head = format!(
        "{method} {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {agent}\r\nAccept: {}\r\nAccept-Encoding: gzip, deflate, br\r\nConnection: close\r\n",
        t.path,
        t.host_header(),
        req.accept
    );
    for (k, v) in &req.headers {
        if !header_ok(v) {
            return Err(NetError::Protocol);
        }
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    if let Some(b) = &req.body {
        head.push_str(&format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            b.len()
        ));
    }
    head.push_str("\r\n");
    c.write_all(head.as_bytes()).map_err(|e| io_err(e, tls))?;
    if let Some(b) = &req.body {
        c.write_all(b).map_err(|e| io_err(e, tls))?;
    }
    c.flush().map_err(|e| io_err(e, tls))?;

    let mut buf: Vec<u8> = Vec::with_capacity(8192);
    // status + headers (1xx interim responses are skipped)
    let (status, headers, rest) = loop {
        let end = read_head(c, &mut buf, tls)?;
        let block = String::from_utf8_lossy(&buf[..end]).into_owned();
        let rest = buf[end + 4..].to_vec();
        let (status, headers) = parse_head(&block)?;
        if (100..200).contains(&status) {
            buf = rest;
            continue;
        }
        break (status, headers, rest);
    };
    let get = |n: &str| {
        headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(n))
            .map(|(_, v)| v.trim().to_owned())
    };
    let (mime, charset) = match get("content-type") {
        Some(ct) => {
            let mut parts = ct.split(';');
            let m = parts.next().unwrap_or("").trim().to_ascii_lowercase();
            let cs = parts.find_map(|p| {
                let p = p.trim();
                p.get(..8)
                    .filter(|k| k.eq_ignore_ascii_case("charset="))
                    .map(|_| p[8..].trim_matches('"').to_ascii_lowercase())
            });
            ((!m.is_empty()).then_some(m), cs)
        }
        None => (None, None),
    };
    let location = get("location");
    let retry_after = get("retry-after").and_then(|v| v.parse::<u64>().ok());
    let encoding = get("content-encoding").map(|v| v.to_ascii_lowercase());
    let chunked =
        get("transfer-encoding").is_some_and(|v| v.to_ascii_lowercase().contains("chunked"));
    let length = get("content-length").and_then(|v| v.parse::<u64>().ok());
    let mut body = Vec::new();
    // redirects and errors: the body is not needed (and not read)
    let wanted = (200..300).contains(&status) || (400..500).contains(&status);
    if wanted {
        // raw bytes are bounded by the same limit (compressed bodies are smaller than their content)
        let max = req.max;
        if length.is_some_and(|l| l > max as u64) {
            return Err(NetError::TooLarge);
        }
        let mut raw = Body {
            c,
            pending: rest,
            chunked,
            left: if chunked { None } else { length },
            chunk_left: 0,
            done: false,
            total: 0,
            max,
            tls,
            err: None,
        };
        let mut tmp = Vec::new();
        let r = (&mut raw).take(max as u64 + 1).read_to_end(&mut tmp);
        if let Some(e) = raw.err {
            return Err(e);
        }
        r.map_err(|e| io_err(e, tls))?;
        if tmp.len() > max {
            return Err(NetError::TooLarge);
        }
        body = decode(tmp, encoding.as_deref(), max)?;
    }
    Ok(Response {
        status,
        mime,
        charset,
        location,
        retry_after,
        body,
        peer: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
    })
}

fn read_head(c: &mut Conn<'_>, buf: &mut Vec<u8>, tls: bool) -> Result<usize, NetError> {
    let mut chunk = [0u8; 4096];
    loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            return Ok(i);
        }
        if buf.len() > crate::limits::HEADER_BYTES {
            return Err(NetError::Protocol);
        }
        let n = c.read(&mut chunk).map_err(|e| io_err(e, tls))?;
        if n == 0 {
            return Err(NetError::Protocol);
        }
        buf.extend_from_slice(&chunk[..n]);
    }
}

fn parse_head(block: &str) -> Result<(u16, Vec<(String, String)>), NetError> {
    let mut lines = block.split("\r\n");
    let status_line = lines.next().ok_or(NetError::Protocol)?;
    let mut parts = status_line.splitn(3, ' ');
    let ver = parts.next().unwrap_or("");
    if !ver.starts_with("HTTP/1.") {
        return Err(NetError::Protocol);
    }
    let status: u16 = parts
        .next()
        .and_then(|s| s.parse().ok())
        .filter(|s| (100..600).contains(s))
        .ok_or(NetError::Protocol)?;
    let mut headers = Vec::new();
    for l in lines.take(200) {
        if let Some((k, v)) = l.split_once(':') {
            headers.push((k.trim().to_owned(), v.trim().to_owned()));
        }
    }
    Ok((status, headers))
}

/// Body reader: content-length, chunked or until close; never more than `max` + 1 bytes.
struct Body<'a, 'b> {
    c: &'a mut Conn<'b>,
    pending: Vec<u8>,
    chunked: bool,
    left: Option<u64>,
    chunk_left: u64,
    done: bool,
    total: usize,
    max: usize,
    tls: bool,
    err: Option<NetError>,
}

impl Body<'_, '_> {
    fn fill(&mut self) -> io::Result<bool> {
        let mut chunk = [0u8; 16 * 1024];
        let n = self.c.read(&mut chunk)?;
        if n == 0 {
            return Ok(false);
        }
        self.pending.extend_from_slice(&chunk[..n]);
        Ok(true)
    }
    fn line(&mut self) -> io::Result<Option<String>> {
        loop {
            if let Some(i) = self.pending.windows(2).position(|w| w == b"\r\n") {
                let l = String::from_utf8_lossy(&self.pending[..i]).into_owned();
                self.pending.drain(..i + 2);
                return Ok(Some(l));
            }
            if self.pending.len() > 4096 {
                self.err = Some(NetError::Protocol);
                return Err(io::Error::other("chunk line"));
            }
            if !self.fill()? {
                return Ok(None);
            }
        }
    }
}

impl Read for Body<'_, '_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.done || out.is_empty() {
            return Ok(0);
        }
        if self.total > self.max {
            self.err = Some(NetError::TooLarge);
            return Err(io::Error::other("too large"));
        }
        if self.chunked {
            if self.chunk_left == 0 {
                let Some(l) = self.line()? else {
                    self.err = Some(NetError::Protocol);
                    return Err(io::Error::other("eof in chunk"));
                };
                let l = if l.is_empty() {
                    // CRLF after the previous chunk
                    match self.line()? {
                        Some(x) => x,
                        None => {
                            self.err = Some(NetError::Protocol);
                            return Err(io::Error::other("eof"));
                        }
                    }
                } else {
                    l
                };
                let size = u64::from_str_radix(l.split(';').next().unwrap_or("").trim(), 16)
                    .map_err(|_| {
                        self.err = Some(NetError::Protocol);
                        io::Error::other("chunk size")
                    })?;
                if size == 0 {
                    self.done = true;
                    return Ok(0);
                }
                if size > self.max as u64 + 1 {
                    self.err = Some(NetError::TooLarge);
                    return Err(io::Error::other("chunk too large"));
                }
                self.chunk_left = size;
            }
            if self.pending.is_empty() && !self.fill()? {
                self.err = Some(NetError::Protocol);
                return Err(io::Error::other("eof in chunk"));
            }
            let n = (self.chunk_left as usize)
                .min(self.pending.len())
                .min(out.len());
            out[..n].copy_from_slice(&self.pending[..n]);
            self.pending.drain(..n);
            self.chunk_left -= n as u64;
            self.total += n;
            return Ok(n);
        }
        if self.left == Some(0) {
            self.done = true;
            return Ok(0);
        }
        if self.pending.is_empty() && !self.fill()? {
            self.done = true;
            if self.left.is_some_and(|l| l > 0) {
                self.err = Some(NetError::Protocol);
                return Err(io::Error::other("short body"));
            }
            return Ok(0);
        }
        let mut n = self.pending.len().min(out.len());
        if let Some(l) = self.left {
            n = n.min(l as usize);
            self.left = Some(l - n as u64);
        }
        out[..n].copy_from_slice(&self.pending[..n]);
        self.pending.drain(..n);
        self.total += n;
        let _ = self.tls;
        Ok(n)
    }
}

/// Decompress with the same bound (a small "bomb" that expands past `max` is refused).
pub fn decode(raw: Vec<u8>, encoding: Option<&str>, max: usize) -> Result<Vec<u8>, NetError> {
    let enc = encoding.unwrap_or("identity").trim();
    let mut out = Vec::new();
    let r = match enc {
        "" | "identity" => return Ok(raw),
        "gzip" | "x-gzip" => flate2::read::MultiGzDecoder::new(&raw[..])
            .take(max as u64 + 1)
            .read_to_end(&mut out),
        "deflate" => {
            let z = flate2::read::ZlibDecoder::new(&raw[..])
                .take(max as u64 + 1)
                .read_to_end(&mut out);
            if z.is_err() {
                out.clear();
                flate2::read::DeflateDecoder::new(&raw[..])
                    .take(max as u64 + 1)
                    .read_to_end(&mut out)
            } else {
                z
            }
        }
        "br" => brotli::Decompressor::new(&raw[..], 8192)
            .take(max as u64 + 1)
            .read_to_end(&mut out),
        _ => return Err(NetError::Encoding),
    };
    r.map_err(|_| NetError::Encoding)?;
    if out.len() > max {
        return Err(NetError::TooLarge);
    }
    Ok(out)
}
