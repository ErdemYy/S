//! Loopback-only HTTP/1.1 server (hyper) on one dedicated thread with a current-thread tokio runtime. It exists only
//! while remote access is on: turning it off closes the listener, aborts every connection and stream, drops the
//! runtime and joins the thread. Request bodies are size-limited and time-limited; connections are capped.
use crate::api::{Body as RBody, MAX_BODY, Reply, Req, StreamSpec};
use crate::core::{Event, Remote};
use crate::model::{ServerState, Settings};
use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::{Frame, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Request, Response};
use hyper_util::rt::{TokioIo, TokioTimer};
use std::convert::Infallible;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::sync::{Semaphore, mpsc, watch};

pub const MAX_CONNECTIONS: usize = 32;
const HEADER_TIMEOUT: Duration = Duration::from_secs(10);
const BODY_TIMEOUT: Duration = Duration::from_secs(10);
const API_TIMEOUT: Duration = Duration::from_secs(20);
const HEARTBEAT: Duration = Duration::from_secs(20);
const SLOW_CONSUMER: Duration = Duration::from_secs(5);

pub const CSP: &str = "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'self'; manifest-src 'self'; worker-src 'self'; frame-ancestors 'none'; object-src 'none'; base-uri 'none'; form-action 'none'";

type BoxBody = http_body_util::combinators::BoxBody<Bytes, Infallible>;

pub struct Handle {
    stop: watch::Sender<bool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Handle {
    fn shutdown(mut self) {
        let _ = self.stop.send(true);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Server-sent events body fed by the stream task; dropping it (client gone) closes the task's sender.
struct ChanBody {
    rx: mpsc::Receiver<Bytes>,
}

impl hyper::body::Body for ChanBody {
    type Data = Bytes;
    type Error = Infallible;
    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        self.rx.poll_recv(cx).map(|o| o.map(|b| Ok(Frame::data(b))))
    }
}

fn full(b: Vec<u8>) -> BoxBody {
    Full::new(Bytes::from(b)).boxed()
}

fn response(r: Reply, body: BoxBody) -> Response<BoxBody> {
    let mut b = Response::builder().status(r.status);
    for (k, v) in &r.headers {
        b = b.header(*k, v.as_str());
    }
    b = b
        .header("x-content-type-options", "nosniff")
        .header("referrer-policy", "no-referrer")
        .header("x-frame-options", "DENY")
        .header("cross-origin-opener-policy", "same-origin")
        .header("cross-origin-resource-policy", "same-origin")
        .header(
            "permissions-policy",
            "camera=(), geolocation=(), microphone=(self), payment=(), usb=()",
        )
        .header("content-security-policy", CSP);
    if r.private {
        b = b.header("strict-transport-security", "max-age=31536000");
    }
    b.body(body)
        .unwrap_or_else(|_| Response::new(full(b"{\"error\":\"internal\"}".to_vec())))
}

fn header(req: &Request<Incoming>, name: &str) -> Option<String> {
    req.headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.chars().take(512).collect())
}

async fn handle(
    remote: Arc<Remote>,
    stop: watch::Receiver<bool>,
    req: Request<Incoming>,
) -> Result<Response<BoxBody>, Infallible> {
    let declared = req
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<usize>().ok());
    if declared.is_some_and(|n| n > MAX_BODY) {
        return Ok(response(
            Reply::err(413, "tooLarge"),
            full(br#"{"error":"tooLarge"}"#.to_vec()),
        ));
    }
    let mut r = Req {
        method: req.method().as_str().to_owned(),
        path: req.uri().path().to_owned(),
        query: req.uri().query().unwrap_or("").chars().take(1024).collect(),
        host: header(&req, "host"),
        forwarded_host: header(&req, "x-forwarded-host"),
        origin: header(&req, "origin"),
        cookie: header(&req, "cookie"),
        content_type: header(&req, "content-type"),
        csrf: header(&req, "x-s-remote").as_deref() == Some("1"),
        idem_key: header(&req, "idempotency-key"),
        fetch_site: header(&req, "sec-fetch-site"),
        user_agent: header(&req, "user-agent").unwrap_or_default(),
        body: vec![],
    };
    let body = tokio::time::timeout(
        BODY_TIMEOUT,
        Limited::new(req.into_body(), MAX_BODY).collect(),
    )
    .await;
    match body {
        Ok(Ok(c)) => r.body = c.to_bytes().to_vec(),
        Ok(Err(_)) => {
            return Ok(response(
                Reply::err(413, "tooLarge"),
                full(br#"{"error":"tooLarge"}"#.to_vec()),
            ));
        }
        Err(_) => {
            return Ok(response(
                Reply::err(408, "timeout"),
                full(br#"{"error":"timeout"}"#.to_vec()),
            ));
        }
    }
    let rm = remote.clone();
    let reply = match tokio::time::timeout(
        API_TIMEOUT,
        tokio::task::spawn_blocking(move || rm.handle(r)),
    )
    .await
    {
        Ok(Ok(x)) => x,
        Ok(Err(_)) => Reply::err(500, "internal"),
        Err(_) => Reply::err(504, "timeout"),
    };
    let head = Reply {
        status: reply.status,
        headers: reply.headers,
        body: RBody::Bytes(vec![]),
        private: reply.private,
    };
    Ok(match reply.body {
        RBody::Bytes(b) => response(head, full(b)),
        RBody::Stream(spec) => stream(remote, stop, spec, head),
    })
}

fn sse(e: &Event) -> Bytes {
    let data = serde_json::to_string(&e.data).unwrap_or_else(|_| "null".into());
    Bytes::from(format!(
        "id: {}\nevent: {}\ndata: {}\n\n",
        e.seq, e.kind, data
    ))
}

fn stream(
    remote: Arc<Remote>,
    mut stop: watch::Receiver<bool>,
    spec: StreamSpec,
    mut head: Reply,
) -> Response<BoxBody> {
    let StreamSpec {
        caller,
        live,
        set_cookies,
    } = spec;
    for c in set_cookies {
        head.headers.push(("set-cookie", c));
    }
    if !remote.stream_open(&caller.device_id, live) {
        // keep freshly rotated cookies: losing them would lock the phone out
        let mut r = Reply::err(429, "streams");
        r.headers
            .extend(head.headers.into_iter().filter(|(k, _)| *k == "set-cookie"));
        let b = r.bytes().to_vec();
        return response(r, full(b));
    }
    head.headers
        .push(("content-type", "text/event-stream".into()));
    head.headers.push(("cache-control", "no-store".into()));
    let (tx, rx) = mpsc::channel::<Bytes>(64);
    let mut sub = remote.events.subscribe();
    let me = caller.device_id.clone();
    let session = caller.session_id.clone();
    tokio::spawn(async move {
        let mut scopes = caller.scopes.clone();
        let mut hb = tokio::time::interval(HEARTBEAT);
        hb.tick().await;
        let _ = tx
            .send(Bytes::from_static(b"event: ready\ndata: {}\n\n"))
            .await;
        loop {
            let out: Option<Bytes> = tokio::select! {
                _ = stop.changed() => break,
                _ = tx.closed() => break,
                _ = hb.tick() => {
                    if !remote.session_alive(&session) {
                        let _ = tx.send(Bytes::from_static(b"event: auth\ndata: {}\n\n")).await;
                        break;
                    }
                    Some(Bytes::from_static(b": hb\n\n"))
                }
                ev = sub.recv() => match ev {
                    // signed out, ended or expired since the last heartbeat: not one more event
                    Ok(e) if !matches!(e.kind, "revoked" | "sessionEnded") && !remote.session_alive(&session) => {
                        let _ = tx.send(Bytes::from_static(b"event: auth\ndata: {}\n\n")).await;
                        break;
                    }
                    Ok(e) => {
                        if e.device.as_deref().is_some_and(|d| d != me) {
                            None
                        } else if matches!(e.kind, "revoked" | "sessionEnded") {
                            let _ = tx.send(sse(&e)).await;
                            break;
                        } else {
                            if e.kind == "session"
                                && let Some(s) = remote.device_scopes(&me)
                            {
                                scopes = s;
                            }
                            e.scope.is_none_or(|s| scopes.contains(&s)).then(|| sse(&e))
                        }
                    }
                    // the phone fell behind: close; it reconnects and re-reads real state
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => break,
                    Err(_) => break,
                },
            };
            if let Some(b) = out
                && tokio::time::timeout(SLOW_CONSUMER, tx.send(b))
                    .await
                    .is_err_or(|r| r.is_err())
            {
                break;
            }
        }
        remote.stream_close(&me, live);
    });
    response(head, ChanBody { rx }.boxed())
}

trait IsErrOr<T> {
    // lint-only (Phase 18 workspace clippy): behaviour unchanged; Phase 17 review is deferred to Phase 20
    #[allow(clippy::wrong_self_convention)]
    fn is_err_or(self, f: impl FnOnce(T) -> bool) -> bool;
}
impl<T, E> IsErrOr<T> for Result<T, E> {
    fn is_err_or(self, f: impl FnOnce(T) -> bool) -> bool {
        match self {
            Ok(v) => f(v),
            Err(_) => true,
        }
    }
}

impl Remote {
    fn set_server(&self, s: ServerState, reason: Option<&str>) {
        let mut c = self.lock();
        c.server = s;
        c.reason = reason.map(str::to_owned);
    }

    fn start_server(self: &Arc<Self>) {
        if self.is_locked() {
            self.set_server(ServerState::Off, Some("rmt.reason.verificationPending"));
            return;
        }
        let port = self.settings().port;
        self.set_server(ServerState::Starting, None);
        let (stop_tx, stop_rx) = watch::channel(false);
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<bool>();
        let me = self.clone();
        let thread = std::thread::Builder::new()
            .name("s-remote".into())
            .spawn(move || {
                let rt = match tokio::runtime::Builder::new_current_thread()
                    .enable_io()
                    .enable_time()
                    .max_blocking_threads(4)
                    .build()
                {
                    Ok(rt) => rt,
                    Err(_) => {
                        let _ = ready_tx.send(false);
                        return;
                    }
                };
                rt.block_on(serve(me, port, stop_rx, ready_tx));
                rt.shutdown_timeout(Duration::from_secs(2));
            });
        let Ok(thread) = thread else {
            self.set_server(ServerState::Failed, Some("rmt.reason.thread"));
            return;
        };
        let ok = ready_rx
            .recv_timeout(Duration::from_secs(5))
            .unwrap_or(false);
        let h = Handle {
            stop: stop_tx,
            thread: Some(thread),
        };
        if ok {
            self.set_server(ServerState::Running, None);
            *self.srv.lock().unwrap_or_else(|p| p.into_inner()) = Some(h);
            self.audit("", "server.start", None, "ok");
        } else {
            h.shutdown();
            self.set_server(ServerState::Failed, Some("rmt.reason.port"));
            self.audit("", "server.start", None, "portUnavailable");
        }
    }

    fn stop_server(&self) {
        let h = self.srv.lock().unwrap_or_else(|p| p.into_inner()).take();
        if let Some(h) = h {
            h.shutdown();
            self.audit("", "server.stop", None, "ok");
        }
        self.clear_runtime();
        self.set_server(ServerState::Off, None);
    }

    /// Start the server at app start if the user left remote access on.
    pub fn boot(self: &Arc<Self>) {
        if self.settings().enabled && !self.is_locked() {
            self.start_server();
        }
    }

    /// Apply new settings from the desktop (validated). Starting/stopping/restarting the listener as needed.
    pub fn apply_settings(self: &Arc<Self>, s: Settings) -> Result<(), &'static str> {
        let s = s.validate()?;
        if s.enabled && self.is_locked() {
            return Err("verificationPending");
        }
        let old = self.settings();
        let restart = old.enabled && s.enabled && old.port != s.port;
        {
            let mut c = self.lock();
            c.settings = s.clone();
        }
        self.store_settings(&s);
        if !s.enabled && old.enabled {
            self.stop_server();
        } else if restart {
            self.stop_server();
            self.start_server();
        } else if s.enabled && self.srv.lock().unwrap_or_else(|p| p.into_inner()).is_none() {
            self.start_server();
        }
        if old.private_host != s.private_host {
            self.lock().private_seen = None;
        }
        Ok(())
    }

    /// Everything off at once (also used at app exit).
    pub fn shutdown(&self) {
        self.stop_server();
    }

    pub fn is_listening(&self) -> bool {
        self.srv.lock().unwrap_or_else(|p| p.into_inner()).is_some()
    }
}

async fn serve(
    remote: Arc<Remote>,
    port: u16,
    mut stop: watch::Receiver<bool>,
    ready: std::sync::mpsc::Sender<bool>,
) {
    // loopback only — there is no code path that binds another address
    let listener = match tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port)).await
    {
        Ok(l) => l,
        Err(_) => {
            let _ = ready.send(false);
            return;
        }
    };
    let _ = ready.send(true);
    let permits = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    let mut conns = tokio::task::JoinSet::new();
    loop {
        tokio::select! {
            _ = stop.changed() => break,
            Some(_) = conns.join_next(), if !conns.is_empty() => {}
            acc = listener.accept() => {
                let Ok((sock, peer)) = acc else { continue };
                if !peer.ip().is_loopback() {
                    continue;
                }
                let Ok(permit) = permits.clone().try_acquire_owned() else {
                    drop(sock);
                    continue;
                };
                let (rm, st) = (remote.clone(), stop.clone());
                conns.spawn(async move {
                    let svc = service_fn(move |req| handle(rm.clone(), st.clone(), req));
                    let mut b = http1::Builder::new();
                    b.timer(TokioTimer::new())
                        .header_read_timeout(HEADER_TIMEOUT)
                        .max_buf_size(32 * 1024)
                        .keep_alive(true);
                    let _ = b.serve_connection(TokioIo::new(sock), svc).await;
                    drop(permit);
                });
            }
        }
    }
    drop(listener);
    conns.abort_all();
    while conns.join_next().await.is_some() {}
}
