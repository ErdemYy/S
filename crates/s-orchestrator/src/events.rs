//! Structured event parsing. Each stdout line of the provider is one JSON object (Claude Code `stream-json`, Codex
//! `exec --json`). Lines are bounded before they reach here; text is sanitised (terminal escapes and control
//! characters removed, length capped). Tool *inputs and outputs* are never kept — only tool names. A provider's
//! natural-language claim ("all tests passed") is kept as provider text, never as verified evidence.
use crate::model::{ErrorCategory, Usage};
use s_ai::model::ProviderId;
use serde_json::Value;

pub const LINE_MAX: usize = 256 * 1024;
pub const EVENT_TEXT_MAX: usize = 400;

/// Remove ANSI / OSC escape sequences and control characters (keeps `\n` and `\t`), cap at `max` chars.
pub fn sanitize(s: &str, max: usize) -> String {
    let mut out = String::with_capacity(s.len().min(max * 4));
    let mut it = s.chars().peekable();
    let mut n = 0;
    while let Some(c) = it.next() {
        if c == '\u{1b}' {
            match it.peek() {
                Some('[') => {
                    it.next();
                    // CSI: parameters / intermediates until a final byte 0x40–0x7E
                    for d in it.by_ref() {
                        if ('\u{40}'..='\u{7e}').contains(&d) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    it.next();
                    // OSC: until BEL or ESC \
                    while let Some(d) = it.next() {
                        if d == '\u{7}' {
                            break;
                        }
                        if d == '\u{1b}' {
                            if it.peek() == Some(&'\\') {
                                it.next();
                            }
                            break;
                        }
                    }
                }
                _ => {
                    it.next();
                }
            }
            continue;
        }
        if (c.is_control() && c != '\n' && c != '\t')
            || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}')
        {
            continue;
        }
        if n >= max {
            out.push('…');
            break;
        }
        out.push(c);
        n += 1;
    }
    out
}

/// One normalised event.
#[derive(Debug, Clone, PartialEq)]
pub enum Norm {
    Init {
        session: Option<String>,
        model: Option<String>,
        /// the access configuration the provider client reports as in force (`None`: the provider reports none)
        policy: Option<ClientPolicy>,
    },
    Text(String),
    /// tool names of one provider message (inputs are never kept)
    Tool(Vec<String>),
    ToolResult,
    Denied(String),
    Retry(String),
    FileClaim(Vec<String>),
    Final {
        success: bool,
        text: Option<String>,
        session: Option<String>,
        usage: Option<Usage>,
        denials: Vec<String>,
        error: Option<ErrorCategory>,
    },
    Error(ErrorCategory, String),
    Ignore,
}

/// What Claude Code's `system/init` says is actually in effect for this run (ORC-03). S compares it with what it
/// asked for and stops the task on any difference — an argument S passed is not proof that it applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientPolicy {
    /// `None` when the field is missing (then nothing can be verified)
    pub tools: Option<Vec<String>>,
    pub mode: Option<String>,
    pub cwd: Option<String>,
    /// number of MCP servers the client loaded (`None` = not reported)
    pub mcp_servers: Option<usize>,
}

pub struct Parser {
    provider: ProviderId,
    last_text: Option<String>,
    usage: Option<Usage>,
    pub malformed: u32,
}

fn s(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(Value::as_str).map(str::to_owned)
}
fn f(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::as_f64)
}

/// Map a provider's error text to a category (no guessing beyond clear wording).
pub fn classify(text: &str) -> ErrorCategory {
    let t = text.to_ascii_lowercase();
    if t.contains("rate limit")
        || t.contains("rate_limit")
        || t.contains("usage limit")
        || t.contains("429")
        || t.contains("quota")
        || t.contains("overloaded")
    {
        ErrorCategory::RateLimited
    } else if t.contains("not logged in")
        || t.contains("login")
        || t.contains("authenticat")
        || t.contains("unauthorized")
        || t.contains("401")
    {
        ErrorCategory::AuthRequired
    } else {
        ErrorCategory::ProviderError
    }
}

impl Parser {
    pub fn new(provider: ProviderId) -> Self {
        Parser {
            provider,
            last_text: None,
            usage: None,
            malformed: 0,
        }
    }

    pub fn line(&mut self, line: &str) -> Norm {
        let line = line.trim();
        if line.is_empty() {
            return Norm::Ignore;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            self.malformed += 1;
            return Norm::Ignore;
        };
        if !v.is_object() {
            self.malformed += 1;
            return Norm::Ignore;
        }
        match self.provider {
            ProviderId::Claude => self.claude(&v),
            ProviderId::Codex => self.codex(&v),
            _ => Norm::Ignore,
        }
    }

    fn claude(&mut self, v: &Value) -> Norm {
        let ty = s(v, "type").unwrap_or_default();
        let sub = s(v, "subtype").unwrap_or_default();
        match (ty.as_str(), sub.as_str()) {
            ("system", "init") => Norm::Init {
                session: s(v, "session_id"),
                model: s(v, "model").map(|m| sanitize(&m, 64)),
                policy: Some(ClientPolicy {
                    tools: v.get("tools").and_then(Value::as_array).map(|a| {
                        a.iter()
                            .take(256)
                            .map(|t| sanitize(t.as_str().unwrap_or("?"), 80))
                            .collect()
                    }),
                    mode: s(v, "permissionMode").map(|m| sanitize(&m, 40)),
                    cwd: s(v, "cwd"),
                    mcp_servers: v.get("mcp_servers").and_then(Value::as_array).map(Vec::len),
                }),
            },
            ("system", "api_retry") => Norm::Retry(sanitize(
                &s(v, "error").unwrap_or_else(|| "retry".into()),
                EVENT_TEXT_MAX,
            )),
            ("system", "permission_denied") | ("permission_denied", _) => Norm::Denied(sanitize(
                &s(v, "tool_name").unwrap_or_else(|| "tool".into()),
                60,
            )),
            ("assistant", _) => {
                let content = v
                    .pointer("/message/content")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let mut text = None;
                let mut tools: Vec<String> = Vec::new();
                for c in content {
                    match c.get("type").and_then(Value::as_str) {
                        Some("text") => {
                            if let Some(t) = c.get("text").and_then(Value::as_str) {
                                text = Some(t.to_owned());
                            }
                        }
                        // every call is checked against the approved tool list, not only the last one
                        Some("tool_use") => tools.push(sanitize(
                            c.get("name").and_then(Value::as_str).unwrap_or("?"),
                            60,
                        )),
                        _ => {}
                    }
                }
                if let Some(t) = &text {
                    self.last_text = Some(t.clone());
                }
                match (tools.is_empty(), text) {
                    (false, _) => Norm::Tool(tools),
                    (true, Some(t)) => Norm::Text(sanitize(&t, EVENT_TEXT_MAX)),
                    _ => Norm::Ignore,
                }
            }
            ("user", _) => Norm::ToolResult,
            ("result", _) => {
                let is_error = v.get("is_error").and_then(Value::as_bool).unwrap_or(true);
                let success = !is_error && sub == "success";
                let usage = v.get("usage").map(|u| Usage {
                    input_tokens: f(u, "input_tokens"),
                    output_tokens: f(u, "output_tokens"),
                    cached_input_tokens: f(u, "cache_read_input_tokens"),
                    reasoning_tokens: None,
                    provider_cost_estimate_usd: f(v, "total_cost_usd"),
                    turns: f(v, "num_turns"),
                });
                let denials = v
                    .get("permission_denials")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|d| d.get("tool_name").and_then(Value::as_str))
                            .map(|n| sanitize(n, 60))
                            .take(20)
                            .collect()
                    })
                    .unwrap_or_default();
                let text = s(v, "result");
                let error = (!success).then(|| match sub.as_str() {
                    "error_max_turns" => ErrorCategory::LimitReached,
                    _ => text
                        .as_deref()
                        .map(classify)
                        .unwrap_or(ErrorCategory::ProviderError),
                });
                Norm::Final {
                    success,
                    text,
                    session: s(v, "session_id"),
                    usage,
                    denials,
                    error,
                }
            }
            _ => Norm::Ignore,
        }
    }

    fn codex(&mut self, v: &Value) -> Norm {
        let ty = s(v, "type").unwrap_or_default();
        match ty.as_str() {
            "thread.started" => Norm::Init {
                session: s(v, "thread_id"),
                model: None,
                policy: None,
            },
            "turn.started" => Norm::Ignore,
            "item.started" | "item.updated" | "item.completed" => {
                let item = v.get("item").cloned().unwrap_or(Value::Null);
                let it = s(&item, "type").unwrap_or_default();
                let done = ty == "item.completed";
                match it.as_str() {
                    "agent_message" if done => {
                        let t = s(&item, "text").unwrap_or_default();
                        self.last_text = Some(t.clone());
                        Norm::Text(sanitize(&t, EVENT_TEXT_MAX))
                    }
                    "command_execution" if !done => Norm::Tool(vec!["command".into()]),
                    "command_execution" => Norm::ToolResult,
                    "mcp_tool_call" if !done => Norm::Tool(vec!["mcp".into()]),
                    "web_search" if !done => Norm::Tool(vec!["webSearch".into()]),
                    "file_change" if done => Norm::FileClaim(
                        item.get("changes")
                            .and_then(Value::as_array)
                            .map(|a| {
                                a.iter()
                                    .filter_map(|c| c.get("path").and_then(Value::as_str))
                                    .map(|p| sanitize(p, 260))
                                    .take(200)
                                    .collect()
                            })
                            .unwrap_or_default(),
                    ),
                    "error" if done => {
                        let t = s(&item, "message").unwrap_or_default();
                        Norm::Error(classify(&t), sanitize(&t, EVENT_TEXT_MAX))
                    }
                    _ => Norm::Ignore,
                }
            }
            "turn.completed" => {
                let usage = v.get("usage").map(|u| Usage {
                    input_tokens: f(u, "input_tokens"),
                    output_tokens: f(u, "output_tokens"),
                    cached_input_tokens: f(u, "cached_input_tokens"),
                    reasoning_tokens: f(u, "reasoning_output_tokens"),
                    provider_cost_estimate_usd: None,
                    turns: None,
                });
                self.usage = usage.clone();
                Norm::Final {
                    success: true,
                    text: self.last_text.clone(),
                    session: None,
                    usage,
                    denials: Vec::new(),
                    error: None,
                }
            }
            "turn.failed" | "error" => {
                let t = v
                    .pointer("/error/message")
                    .and_then(Value::as_str)
                    .or_else(|| v.get("message").and_then(Value::as_str))
                    .unwrap_or("error")
                    .to_owned();
                let cat = classify(&t);
                if ty == "turn.failed" {
                    Norm::Final {
                        success: false,
                        text: self.last_text.clone().or(Some(t)),
                        session: None,
                        usage: self.usage.clone(),
                        denials: Vec::new(),
                        error: Some(cat),
                    }
                } else {
                    Norm::Error(cat, sanitize(&t, EVENT_TEXT_MAX))
                }
            }
            _ => Norm::Ignore,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_terminal_escapes_and_controls() {
        let raw = "ok\u{1b}[31mred\u{1b}[0m \u{1b}]0;title\u{7}x\u{0}\u{8}y\u{202e}z <script>";
        assert_eq!(sanitize(raw, 100), "okred xyz <script>");
        assert_eq!(sanitize(&"a".repeat(10), 3), "aaa…");
    }

    #[test]
    fn claude_stream() {
        let mut p = Parser::new(ProviderId::Claude);
        assert_eq!(
            p.line(r#"{"type":"system","subtype":"init","session_id":"abc-123","model":"m"}"#),
            Norm::Init {
                session: Some("abc-123".into()),
                model: Some("m".into()),
                policy: Some(ClientPolicy {
                    tools: None,
                    mode: None,
                    cwd: None,
                    mcp_servers: None
                })
            }
        );
        assert_eq!(
            p.line(r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Read","input":{"file_path":"C:/secret"}}]}}"#),
            Norm::Tool(vec!["Read".into()]),
            "tool input is never kept"
        );
        match p.line(r#"{"type":"result","subtype":"success","is_error":false,"result":"All tests passed!","session_id":"abc-123","total_cost_usd":0.12,"usage":{"input_tokens":10,"output_tokens":5},"permission_denials":[{"tool_name":"Bash"}]}"#) {
            Norm::Final { success, denials, usage, .. } => {
                assert!(success);
                assert_eq!(denials, vec!["Bash".to_string()]);
                assert_eq!(usage.unwrap().provider_cost_estimate_usd, Some(0.12));
            }
            x => panic!("{x:?}"),
        }
        match p.line(r#"{"type":"result","subtype":"error_during_execution","is_error":true,"result":"API Error: rate limit exceeded"}"#) {
            Norm::Final { success, error, .. } => {
                assert!(!success);
                assert_eq!(error, Some(ErrorCategory::RateLimited));
            }
            x => panic!("{x:?}"),
        }
        assert_eq!(p.line("not json"), Norm::Ignore);
        assert_eq!(p.line("[1,2]"), Norm::Ignore);
        assert_eq!(p.malformed, 2);
    }

    #[test]
    fn codex_stream() {
        let mut p = Parser::new(ProviderId::Codex);
        assert!(
            matches!(p.line(r#"{"type":"thread.started","thread_id":"t-1"}"#), Norm::Init { session: Some(s), .. } if s == "t-1")
        );
        p.line(
            r#"{"type":"item.completed","item":{"id":"i","type":"agent_message","text":"Done."}}"#,
        );
        assert_eq!(
            p.line(r#"{"type":"item.completed","item":{"id":"j","type":"file_change","changes":[{"path":"src/a.rs","kind":"update"}]}}"#),
            Norm::FileClaim(vec!["src/a.rs".into()])
        );
        match p.line(r#"{"type":"turn.completed","usage":{"input_tokens":7,"cached_input_tokens":1,"output_tokens":3,"reasoning_output_tokens":2}}"#) {
            Norm::Final { success, text, usage, .. } => {
                assert!(success);
                assert_eq!(text.as_deref(), Some("Done."));
                assert_eq!(usage.unwrap().reasoning_tokens, Some(2.0));
            }
            x => panic!("{x:?}"),
        }
        assert!(matches!(
            p.line(r#"{"type":"turn.failed","error":{"message":"You've hit your usage limit"}}"#),
            Norm::Final {
                success: false,
                error: Some(ErrorCategory::RateLimited),
                ..
            }
        ));
    }
}
