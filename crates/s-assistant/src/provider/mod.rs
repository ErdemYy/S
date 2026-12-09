//! Capability-based provider adapters. Each adapter only builds its vendor's request body and parses its stream;
//! transport, limits, credentials and policy stay outside. Providers differ — the capability matrix
//! (`caps`) says what S implements and how it was verified, per provider, instead of assuming parity.
pub mod anthropic;
pub mod gemini;
pub mod ollama;
pub mod openai;

use crate::model::{CapStatus, Capabilities, ProviderId, Usage};
use crate::net::{Cancel, Endpoint, HttpRequest, NetError, Transport};
use crate::privacy::{bound, redact_secrets};
use serde_json::Value;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatRole {
    User,
    Assistant,
    Tool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolReq {
    pub id: String,
    pub name: String,
    pub args: Value,
}

/// An approved image, base64 encoded for the JSON body.
#[derive(Clone, PartialEq, Eq)]
pub struct ImagePart {
    pub mime: &'static str,
    pub data: String,
}
impl ImagePart {
    pub fn new(mime: &'static str, bytes: &[u8]) -> Self {
        use base64::Engine;
        Self {
            mime,
            data: base64::engine::general_purpose::STANDARD.encode(bytes),
        }
    }
}
impl std::fmt::Debug for ImagePart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ImagePart({}, {} bytes)", self.mime, self.data.len())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChatMsg {
    pub role: ChatRole,
    pub text: String,
    /// assistant turns that requested tools
    pub tool_calls: Vec<ToolReq>,
    /// tool results: which call they answer
    pub tool_call_id: Option<String>,
    pub tool_name: Option<String>,
    /// Phase 23: one image of a user turn (only `visual_run` sets it)
    pub image: Option<std::sync::Arc<ImagePart>>,
}

impl ChatMsg {
    pub fn user(t: impl Into<String>) -> Self {
        Self {
            role: ChatRole::User,
            text: t.into(),
            tool_calls: vec![],
            tool_call_id: None,
            tool_name: None,
            image: None,
        }
    }
    pub fn assistant(t: impl Into<String>, calls: Vec<ToolReq>) -> Self {
        Self {
            role: ChatRole::Assistant,
            text: t.into(),
            tool_calls: calls,
            tool_call_id: None,
            tool_name: None,
            image: None,
        }
    }
    pub fn tool(id: &str, name: &str, content: impl Into<String>) -> Self {
        Self {
            role: ChatRole::Tool,
            text: content.into(),
            tool_calls: vec![],
            tool_call_id: Some(id.to_owned()),
            tool_name: Some(name.to_owned()),
            image: None,
        }
    }
}

pub struct ToolDef {
    pub name: &'static str,
    pub description: &'static str,
    pub schema: Value,
}

pub struct ChatRequest<'a> {
    pub model: &'a str,
    pub system: &'a str,
    pub messages: &'a [ChatMsg],
    pub tools: &'a [ToolDef],
    pub max_tokens: u32,
    pub timeout: Duration,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ChatEvent {
    Text(String),
    ToolCall(ToolReq),
    Usage(Usage),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProvError {
    Net(NetError),
    NoKey,
    NoModel,
    Auth,
    RateLimit,
    NotFound,
    BadRequest,
    Server,
    /// the stream did not follow the vendor format
    Stream,
    Http(u16),
}

impl ProvError {
    pub fn key(&self) -> &'static str {
        match self {
            ProvError::Net(n) => n.key(),
            ProvError::NoKey => "asl.err.noKey",
            ProvError::NoModel => "asl.err.noModel",
            ProvError::Auth => "asl.err.auth",
            ProvError::RateLimit => "asl.err.rateLimit",
            ProvError::NotFound => "asl.err.modelNotFound",
            ProvError::BadRequest => "asl.err.badRequest",
            ProvError::Server => "asl.err.server",
            ProvError::Stream => "asl.err.stream",
            ProvError::Http(_) => "asl.err.http",
        }
    }
    /// a model request (never a side effect) may be retried once if nothing was received yet
    pub fn transient(&self) -> bool {
        matches!(
            self,
            ProvError::Net(NetError::Connect) | ProvError::Server | ProvError::RateLimit
        )
    }
}

impl From<NetError> for ProvError {
    fn from(e: NetError) -> Self {
        ProvError::Net(e)
    }
}

pub trait Provider: Send + Sync {
    fn id(&self) -> ProviderId;
    fn endpoint(&self) -> &Endpoint;
    fn list_models(
        &self,
        t: &dyn Transport,
        key: Option<&str>,
        cancel: &Cancel,
    ) -> Result<Vec<String>, ProvError>;
    fn chat(
        &self,
        t: &dyn Transport,
        key: Option<&str>,
        req: &ChatRequest<'_>,
        cancel: &Cancel,
        sink: &mut dyn FnMut(ChatEvent) -> bool,
    ) -> Result<(), ProvError>;
}

/// What S implements per provider and how it was verified (see the Phase 11 report for the evidence).
pub fn caps(p: ProviderId) -> Capabilities {
    use CapStatus::*;
    match p {
        ProviderId::Local => Capabilities {
            auth: NotApplicable,
            models: NotApplicable,
            streaming: NotApplicable,
            tools: Real,
            structured: Real,
            usage: NotApplicable,
            cancel: Real,
            timeout: Real,
            errors: Real,
        },
        ProviderId::Ollama => Capabilities {
            auth: NotApplicable,
            models: Synthetic,
            streaming: Synthetic,
            tools: Synthetic,
            structured: NotUsed,
            usage: Synthetic,
            cancel: Synthetic,
            timeout: Synthetic,
            errors: Synthetic,
        },
        ProviderId::Openai | ProviderId::Anthropic | ProviderId::Gemini => Capabilities {
            auth: Synthetic,
            models: Synthetic,
            streaming: Synthetic,
            tools: Synthetic,
            structured: NotUsed,
            usage: Synthetic,
            cancel: Synthetic,
            timeout: Synthetic,
            errors: Synthetic,
        },
        // depends on the server behind the endpoint: only the OpenAI wire format is verified
        ProviderId::OpenaiCompatible => Capabilities {
            auth: Synthetic,
            models: Synthetic,
            streaming: Synthetic,
            tools: Unverified,
            structured: NotUsed,
            usage: Unverified,
            cancel: Synthetic,
            timeout: Synthetic,
            errors: Synthetic,
        },
    }
}

/// Model names are opaque identifiers chosen from the provider's own list; still validated before use in a path.
pub fn valid_model(m: &str) -> bool {
    !m.is_empty()
        && m.len() <= 120
        && !m.contains("..")
        && m.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b':' | b'/'))
}

/// Map an HTTP failure to a category (the body is never shown raw).
pub fn http_error(code: u16) -> ProvError {
    match code {
        401 | 403 => ProvError::Auth,
        404 => ProvError::NotFound,
        408 | 504 => ProvError::Net(NetError::Timeout),
        413 => ProvError::Net(NetError::TooLarge),
        429 => ProvError::RateLimit,
        400 | 422 => ProvError::BadRequest,
        500..=599 => ProvError::Server,
        c => ProvError::Http(c),
    }
}

/// Short, redacted detail from an error body (`error.message` / `message`), for the UI only.
pub fn error_detail(body: &[u8]) -> Option<String> {
    let v: Value = serde_json::from_slice(&body[..body.len().min(8192)]).ok()?;
    let m = v
        .pointer("/error/message")
        .or_else(|| v.get("message"))
        .or_else(|| v.get("error"))
        .and_then(Value::as_str)?;
    Some(bound(&redact_secrets(m), 200))
}

/// Run a request, collecting a bounded body (non-streaming calls: model lists).
pub fn fetch_json(
    t: &dyn Transport,
    req: &HttpRequest<'_>,
    cancel: &Cancel,
) -> Result<Value, ProvError> {
    let mut body = Vec::new();
    let status = t.send(req, cancel, &mut |_, d| {
        body.extend_from_slice(d);
        body.len() <= 1024 * 1024
    })?;
    if !(200..300).contains(&status) {
        return Err(http_error(status));
    }
    serde_json::from_slice(&body).map_err(|_| ProvError::Stream)
}

/// Run a streaming request; 2xx bytes go to `parser` (vendor framing), other statuses become an error category
/// (the error body is read, bounded, and never shown raw).
pub fn stream(
    t: &dyn Transport,
    req: &HttpRequest<'_>,
    cancel: &Cancel,
    parser: &mut dyn FnMut(&[u8]) -> Result<bool, ProvError>,
) -> Result<(), ProvError> {
    let mut failure: Option<ProvError> = None;
    let mut err_len = 0usize;
    let status = t.send(req, cancel, &mut |code, d| {
        if !(200..300).contains(&code) {
            err_len += d.len();
            return err_len < 8192;
        }
        match parser(d) {
            Ok(go) => go,
            Err(e) => {
                failure = Some(e);
                false
            }
        }
    })?;
    if !(200..300).contains(&status) {
        return Err(http_error(status));
    }
    match failure {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// Incremental line splitter (handles `\r\n`), bounded line length.
#[derive(Default)]
pub struct Lines {
    buf: Vec<u8>,
}

impl Lines {
    pub fn push(
        &mut self,
        data: &[u8],
        mut f: impl FnMut(&str) -> Result<bool, ProvError>,
    ) -> Result<bool, ProvError> {
        self.buf.extend_from_slice(data);
        while let Some(i) = self.buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=i).collect();
            let s = std::str::from_utf8(&line).map_err(|_| ProvError::Stream)?;
            if !f(s.trim_end_matches(['\n', '\r']))? {
                return Ok(false);
            }
        }
        if self.buf.len() > 1024 * 1024 {
            return Err(ProvError::Stream);
        }
        Ok(true)
    }
}

/// Server-sent events: `event:` + `data:` lines, dispatched on a blank line.
#[derive(Default)]
pub struct Sse {
    lines: Lines,
    event: String,
    data: String,
}

impl Sse {
    pub fn push(
        &mut self,
        bytes: &[u8],
        mut f: impl FnMut(&str, &str) -> Result<bool, ProvError>,
    ) -> Result<bool, ProvError> {
        let (event, data) = (&mut self.event, &mut self.data);
        self.lines.push(bytes, |line| {
            if line.is_empty() {
                if data.is_empty() {
                    event.clear();
                    return Ok(true);
                }
                let go = f(event, data)?;
                event.clear();
                data.clear();
                return Ok(go);
            }
            if line.starts_with(':') {
                return Ok(true);
            }
            let (k, v) = line.split_once(':').unwrap_or((line, ""));
            let v = v.strip_prefix(' ').unwrap_or(v);
            match k {
                "event" => *event = v.to_owned(),
                "data" => {
                    if !data.is_empty() {
                        data.push('\n');
                    }
                    if data.len() + v.len() > 1024 * 1024 {
                        return Err(ProvError::Stream);
                    }
                    data.push_str(v);
                }
                _ => {}
            }
            Ok(true)
        })
    }
}

pub fn get_u32(v: &Value, ptr: &str) -> Option<u32> {
    v.pointer(ptr)
        .and_then(Value::as_u64)
        .map(|x| x.min(u32::MAX as u64) as u32)
}

/// Build a provider instance.
pub fn make(p: ProviderId, compat: Option<&Endpoint>) -> Option<Box<dyn Provider>> {
    Some(match p {
        ProviderId::Local => return None,
        ProviderId::Ollama => Box::new(ollama::Ollama::new()),
        ProviderId::Openai => Box::new(openai::OpenAi::official()),
        ProviderId::OpenaiCompatible => Box::new(openai::OpenAi::compatible(compat?.clone())),
        ProviderId::Anthropic => Box::new(anthropic::Anthropic::new()),
        ProviderId::Gemini => Box::new(gemini::Gemini::new()),
    })
}
