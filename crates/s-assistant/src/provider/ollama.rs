//! Ollama (local, loopback only): `GET /api/tags` for installed models, `POST /api/chat` with `stream: true`
//! (NDJSON). Tool calls arrive as `message.tool_calls[].function{name, arguments}` (models that support tools).
//! S never pulls or deletes models. Usage: `prompt_eval_count` / `eval_count` of the final line.
use super::*;
use serde_json::json;

pub struct Ollama {
    ep: Endpoint,
}

impl Ollama {
    pub fn new() -> Self {
        Self {
            // the loopback transport ignores the host: it only ever connects to 127.0.0.1
            ep: Endpoint {
                host: "127.0.0.1".into(),
                port: 11434,
                base: String::new(),
                custom: false,
            },
        }
    }
}

impl Default for Ollama {
    fn default() -> Self {
        Self::new()
    }
}

pub fn body(req: &ChatRequest<'_>) -> Value {
    let mut msgs = vec![json!({"role": "system", "content": req.system})];
    for m in req.messages {
        msgs.push(match m.role {
            ChatRole::User => match &m.image {
                Some(i) => json!({"role": "user", "content": m.text, "images": [i.data]}),
                None => json!({"role": "user", "content": m.text}),
            },
            ChatRole::Assistant if !m.tool_calls.is_empty() => json!({
                "role": "assistant",
                "content": m.text,
                "tool_calls": m.tool_calls.iter().map(|c| json!({"function": {"name": c.name, "arguments": c.args}})).collect::<Vec<_>>(),
            }),
            ChatRole::Assistant => json!({"role": "assistant", "content": m.text}),
            ChatRole::Tool => json!({"role": "tool", "content": m.text, "tool_name": m.tool_name}),
        });
    }
    let mut b = json!({
        "model": req.model,
        "messages": msgs,
        "stream": true,
        "options": {"num_predict": req.max_tokens},
    });
    if !req.tools.is_empty() {
        b["tools"] = req
            .tools
            .iter()
            .map(|t| json!({"type": "function", "function": {"name": t.name, "description": t.description, "parameters": t.schema}}))
            .collect();
    }
    b
}

/// One NDJSON line → events. Returns false when the stream is done.
pub fn parse_line(
    line: &str,
    n: &mut u32,
    sink: &mut dyn FnMut(ChatEvent) -> bool,
) -> Result<bool, ProvError> {
    if line.trim().is_empty() {
        return Ok(true);
    }
    let v: Value = serde_json::from_str(line).map_err(|_| ProvError::Stream)?;
    if v.get("error").is_some() {
        return Err(ProvError::Server);
    }
    if let Some(t) = v.pointer("/message/content").and_then(Value::as_str)
        && !t.is_empty()
        && !sink(ChatEvent::Text(t.to_owned()))
    {
        return Ok(false);
    }
    if let Some(calls) = v.pointer("/message/tool_calls").and_then(Value::as_array) {
        for c in calls.iter().take(16) {
            let name = c
                .pointer("/function/name")
                .and_then(Value::as_str)
                .unwrap_or("");
            let args = c
                .pointer("/function/arguments")
                .cloned()
                .unwrap_or(Value::Null);
            // arguments are an object in Ollama; tolerate a JSON string
            let args = match args {
                Value::String(s) => serde_json::from_str(&s).unwrap_or(Value::Null),
                a => a,
            };
            *n += 1;
            if !sink(ChatEvent::ToolCall(ToolReq {
                id: format!("call_{n}"),
                name: name.chars().take(64).collect(),
                args,
            })) {
                return Ok(false);
            }
        }
    }
    if v.get("done").and_then(Value::as_bool) == Some(true) {
        sink(ChatEvent::Usage(Usage {
            input_tokens: get_u32(&v, "/prompt_eval_count"),
            output_tokens: get_u32(&v, "/eval_count"),
        }));
        return Ok(false);
    }
    Ok(true)
}

impl Provider for Ollama {
    fn id(&self) -> ProviderId {
        ProviderId::Ollama
    }
    fn endpoint(&self) -> &Endpoint {
        &self.ep
    }
    fn list_models(
        &self,
        t: &dyn Transport,
        _key: Option<&str>,
        cancel: &Cancel,
    ) -> Result<Vec<String>, ProvError> {
        let req = HttpRequest {
            method: "GET",
            endpoint: &self.ep,
            path: "/api/tags".into(),
            headers: vec![],
            body: None,
            timeout: Duration::from_secs(3),
            large: false,
        };
        let v = fetch_json(t, &req, cancel)?;
        Ok(v.get("models")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|m| {
                m.get("name")
                    .or_else(|| m.get("model"))
                    .and_then(Value::as_str)
            })
            .filter(|n| valid_model(n))
            .take(100)
            .map(str::to_owned)
            .collect())
    }
    fn chat(
        &self,
        t: &dyn Transport,
        _key: Option<&str>,
        req: &ChatRequest<'_>,
        cancel: &Cancel,
        sink: &mut dyn FnMut(ChatEvent) -> bool,
    ) -> Result<(), ProvError> {
        if !valid_model(req.model) {
            return Err(ProvError::NoModel);
        }
        let b = serde_json::to_vec(&body(req)).map_err(|_| ProvError::Stream)?;
        let hr = HttpRequest {
            method: "POST",
            endpoint: &self.ep,
            path: "/api/chat".into(),
            headers: vec![],
            body: Some(&b),
            timeout: req.timeout,
            large: req.messages.iter().any(|m| m.image.is_some()),
        };
        let mut lines = Lines::default();
        let mut n = 0u32;
        stream(t, &hr, cancel, &mut |d| {
            lines.push(d, |l| parse_line(l, &mut n, sink))
        })
    }
}
