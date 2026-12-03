//! The event-bridge wire contract, shared by the hook helper (`s-ai-hook`) and S.
//!
//! An official hook input (JSON on stdin) is reduced by [`extract`] to a [`Frame`] that holds metadata only: the
//! provider's opaque session id, an S event kind, a tool name, a notification kind and the working directory
//! (used by S only to match a registered project, never stored). Prompts, responses, tool input/output,
//! transcript paths, messages and model output are never copied. S validates every frame again ([`Frame::check`]);
//! the helper is not trusted.
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const VERSION: u8 = 1;
/// Largest frame S accepts (bytes of JSON).
pub const MAX_FRAME: usize = 2048;
/// Largest hook input the helper reads from stdin; anything longer is not parsed.
pub const MAX_INPUT: usize = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum EventKind {
    /// session started or resumed
    SessionStart,
    SessionEnd,
    /// the user submitted a prompt (content is never carried)
    Prompt,
    /// a tool is about to run (name only)
    Tool,
    /// the tool waits for the user's approval
    Permission,
    /// the tool is idle, waiting for input
    Idle,
    /// the turn finished
    Stop,
    /// the turn ended with an error
    Failure,
}

impl EventKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EventKind::SessionStart => "sessionStart",
            EventKind::SessionEnd => "sessionEnd",
            EventKind::Prompt => "prompt",
            EventKind::Tool => "tool",
            EventKind::Permission => "permission",
            EventKind::Idle => "idle",
            EventKind::Stop => "stop",
            EventKind::Failure => "failure",
        }
    }
}

/// Providers whose official hook input S understands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HookProvider {
    Claude,
    Codex,
}

impl HookProvider {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "claude" => Some(HookProvider::Claude),
            "codex" => Some(HookProvider::Codex),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            HookProvider::Claude => "claude",
            HookProvider::Codex => "codex",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    pub v: u8,
    /// 128-bit random id (32 lowercase hex), for duplicate rejection
    pub id: String,
    /// unix ms when the helper received the hook call
    pub ts: i64,
    pub provider: HookProvider,
    pub event: EventKind,
    /// the provider's own session id
    pub session: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameError {
    TooLarge,
    Malformed,
    Version,
    Field(&'static str),
}

/// `[A-Za-z0-9_.:-]`, 1..=max
pub fn plain_id(s: &str, max: usize) -> bool {
    !s.is_empty()
        && s.len() <= max
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'-'))
}

fn hex32(s: &str) -> bool {
    s.len() == 32
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn plain_path(s: &str) -> bool {
    !s.is_empty() && s.len() <= 1024 && !s.chars().any(|c| c.is_control())
}

impl Frame {
    /// Parse and validate bytes received from the bridge.
    pub fn parse(bytes: &[u8]) -> Result<Frame, FrameError> {
        if bytes.len() > MAX_FRAME {
            return Err(FrameError::TooLarge);
        }
        let f: Frame = serde_json::from_slice(bytes).map_err(|_| FrameError::Malformed)?;
        f.check()?;
        Ok(f)
    }

    pub fn check(&self) -> Result<(), FrameError> {
        if self.v != VERSION {
            return Err(FrameError::Version);
        }
        if !hex32(&self.id) {
            return Err(FrameError::Field("id"));
        }
        if self.ts <= 0 {
            return Err(FrameError::Field("ts"));
        }
        if !plain_id(&self.session, 128) {
            return Err(FrameError::Field("session"));
        }
        if let Some(c) = &self.cwd
            && !plain_path(c)
        {
            return Err(FrameError::Field("cwd"));
        }
        match (&self.tool, self.event) {
            (Some(t), EventKind::Tool) if plain_id(t, 64) => {}
            (Some(_), _) => return Err(FrameError::Field("tool")),
            (None, _) => {}
        }
        Ok(())
    }

    pub fn encode(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }
}

/// Map an official hook input to a metadata-only frame. Returns `None` for events S does not observe.
/// Only these input fields are read: `hook_event_name`, `session_id`, `cwd`, `tool_name`, `notification_type`.
pub fn extract(provider: HookProvider, input: &Value, id: String, ts: i64) -> Option<Frame> {
    let name = input.get("hook_event_name")?.as_str()?;
    let event = match (provider, name) {
        (_, "SessionStart") => EventKind::SessionStart,
        (_, "SessionEnd") => EventKind::SessionEnd,
        (_, "UserPromptSubmit") => EventKind::Prompt,
        (_, "PreToolUse") => EventKind::Tool,
        (_, "PermissionRequest") => EventKind::Permission,
        (_, "Stop") => EventKind::Stop,
        (HookProvider::Claude, "StopFailure") => EventKind::Failure,
        (HookProvider::Claude, "Notification") => {
            match input.get("notification_type").and_then(Value::as_str) {
                Some("permission_prompt") => EventKind::Permission,
                Some("idle_prompt") => EventKind::Idle,
                _ => return None,
            }
        }
        _ => return None,
    };
    let session = input.get("session_id")?.as_str()?;
    if !plain_id(session, 128) {
        return None;
    }
    let cwd = input
        .get("cwd")
        .and_then(Value::as_str)
        .filter(|c| plain_path(c))
        .map(str::to_owned);
    let tool =
        (event == EventKind::Tool).then(|| match input.get("tool_name").and_then(Value::as_str) {
            Some(t) if plain_id(t, 64) => t.to_owned(),
            _ => "other".to_owned(),
        });
    let f = Frame {
        v: VERSION,
        id,
        ts,
        provider,
        event,
        session: session.to_owned(),
        cwd,
        tool,
    };
    f.check().ok().map(|_| f)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const ID: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn extract_keeps_metadata_only() {
        let input = json!({
            "session_id": "abc-123", "transcript_path": "C:/secret/t.jsonl", "cwd": "C:/work/app",
            "hook_event_name": "PreToolUse", "tool_name": "Bash",
            "tool_input": {"command": "echo SECRET_TOKEN_123"}, "prompt": "my private prompt",
            "permission_mode": "default"
        });
        let f = extract(HookProvider::Claude, &input, ID.into(), 1).unwrap();
        assert_eq!(f.event, EventKind::Tool);
        assert_eq!(f.tool.as_deref(), Some("Bash"));
        let wire = String::from_utf8(f.encode()).unwrap();
        for secret in [
            "SECRET_TOKEN_123",
            "private prompt",
            "transcript",
            "secret/t.jsonl",
            "permission_mode",
        ] {
            assert!(
                !wire.contains(secret),
                "a forbidden field must not reach the bridge (frame not printed)"
            );
        }
        // prompt and stop events never carry content either
        let p = json!({"session_id": "s", "hook_event_name": "UserPromptSubmit", "prompt": "do X with key sk-abc"});
        let w = String::from_utf8(
            extract(HookProvider::Claude, &p, ID.into(), 1)
                .unwrap()
                .encode(),
        )
        .unwrap();
        assert!(!w.contains("sk-abc") && !w.contains("do X"));
        let s = json!({"session_id": "s", "hook_event_name": "Stop", "last_assistant_message": "the answer"});
        let w = String::from_utf8(
            extract(HookProvider::Codex, &s, ID.into(), 1)
                .unwrap()
                .encode(),
        )
        .unwrap();
        assert!(!w.contains("the answer"));
    }

    #[test]
    fn extract_maps_events_and_ignores_others() {
        let ev = |p, n: &str, extra: Value| {
            let mut v = json!({"session_id": "s1", "hook_event_name": n});
            if let (Value::Object(m), Value::Object(e)) = (&mut v, extra) {
                m.extend(e);
            }
            extract(p, &v, ID.into(), 1).map(|f| f.event)
        };
        use HookProvider::*;
        assert_eq!(
            ev(Claude, "SessionStart", json!({})),
            Some(EventKind::SessionStart)
        );
        assert_eq!(
            ev(
                Claude,
                "Notification",
                json!({"notification_type": "permission_prompt"})
            ),
            Some(EventKind::Permission)
        );
        assert_eq!(
            ev(
                Claude,
                "Notification",
                json!({"notification_type": "idle_prompt"})
            ),
            Some(EventKind::Idle)
        );
        assert_eq!(
            ev(
                Claude,
                "Notification",
                json!({"notification_type": "auth_success"})
            ),
            None
        );
        assert_eq!(
            ev(Claude, "StopFailure", json!({})),
            Some(EventKind::Failure)
        );
        assert_eq!(
            ev(Codex, "PermissionRequest", json!({})),
            Some(EventKind::Permission)
        );
        assert_eq!(
            ev(Codex, "Notification", json!({})),
            None,
            "codex has no Notification hook"
        );
        assert_eq!(ev(Claude, "PostToolUse", json!({})), None, "not observed");
        assert_eq!(ev(Claude, "Whatever", json!({})), None);
        // bad session ids and tool names
        let bad = json!({"session_id": "a b", "hook_event_name": "Stop"});
        assert!(extract(Claude, &bad, ID.into(), 1).is_none());
        let t =
            json!({"session_id": "s", "hook_event_name": "PreToolUse", "tool_name": "rm -rf /"});
        assert_eq!(
            extract(Claude, &t, ID.into(), 1).unwrap().tool.as_deref(),
            Some("other")
        );
        let c = json!({"session_id": "s", "hook_event_name": "Stop", "cwd": "C:/x\u{0}y"});
        assert_eq!(extract(Claude, &c, ID.into(), 1).unwrap().cwd, None);
    }

    #[test]
    fn parse_rejects_bad_frames() {
        let ok = format!(
            r#"{{"v":1,"id":"{ID}","ts":5,"provider":"claude","event":"stop","session":"s1"}}"#
        );
        assert!(Frame::parse(ok.as_bytes()).is_ok());
        let cases = [
            (ok.replace(r#""v":1"#, r#""v":2"#), FrameError::Version),
            (ok.replace(ID, "XYZ"), FrameError::Field("id")),
            (
                ok.replace(r#""ts":5"#, r#""ts":0"#),
                FrameError::Field("ts"),
            ),
            (
                ok.replace(r#""session":"s1""#, r#""session":"s 1""#),
                FrameError::Field("session"),
            ),
            (
                ok.replace(r#""event":"stop""#, r#""event":"stop","tool":"Bash""#),
                FrameError::Field("tool"),
            ),
            (
                ok.replace(r#""event":"stop""#, r#""event":"runCommand""#),
                FrameError::Malformed,
            ),
            (
                ok.replace(r#""provider":"claude""#, r#""provider":"evil""#),
                FrameError::Malformed,
            ),
            (
                ok.replace(r#""session":"s1""#, r#""session":"s1","prompt":"x""#),
                FrameError::Malformed,
            ),
            ("not json".to_string(), FrameError::Malformed),
        ];
        for (raw, want) in cases {
            assert_eq!(Frame::parse(raw.as_bytes()).unwrap_err(), want, "{raw}");
        }
        let big = format!(r#"{{"pad":"{}"}}"#, "x".repeat(MAX_FRAME));
        assert_eq!(
            Frame::parse(big.as_bytes()).unwrap_err(),
            FrameError::TooLarge
        );
    }
}
