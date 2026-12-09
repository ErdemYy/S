//! OpenAI Chat Completions (`POST {base}/chat/completions`, `stream: true`, SSE `data:` chunks, `[DONE]`) and the
//! same wire format for a user-configured OpenAI-compatible endpoint. Tool calls stream as
//! `choices[0].delta.tool_calls[{index, id, function{name, arguments}}]` with `arguments` split across chunks;
//! they are assembled per index and parsed only when the stream ends. Usage arrives in the last chunk when
//! `stream_options.include_usage` is set (the compatible endpoint may ignore it). Models: `GET {base}/models`.
use super::*;
use serde_json::json;

pub struct OpenAi {
    ep: Endpoint,
    compatible: bool,
}

impl OpenAi {
    pub fn official() -> Self {
        Self {
            ep: Endpoint::official("api.openai.com", "/v1"),
            compatible: false,
        }
    }
    pub fn compatible(ep: Endpoint) -> Self {
        Self {
            ep,
            compatible: true,
        }
    }
}

pub fn body(req: &ChatRequest<'_>, compatible: bool) -> Value {
    let mut msgs = vec![json!({"role": "system", "content": req.system})];
    for m in req.messages {
        msgs.push(match m.role {
            ChatRole::User => match &m.image {
                Some(i) => json!({"role": "user", "content": [
                    {"type": "text", "text": m.text},
                    {"type": "image_url", "image_url": {"url": format!("data:{};base64,{}", i.mime, i.data)}},
                ]}),
                None => json!({"role": "user", "content": m.text}),
            },
            ChatRole::Assistant if !m.tool_calls.is_empty() => json!({
                "role": "assistant",
                "content": if m.text.is_empty() { Value::Null } else { Value::String(m.text.clone()) },
                "tool_calls": m.tool_calls.iter().map(|c| json!({
                    "id": c.id, "type": "function",
                    "function": {"name": c.name, "arguments": c.args.to_string()},
                })).collect::<Vec<_>>(),
            }),
            ChatRole::Assistant => json!({"role": "assistant", "content": m.text}),
            ChatRole::Tool => json!({"role": "tool", "tool_call_id": m.tool_call_id, "content": m.text}),
        });
    }
    let mut b = json!({
        "model": req.model,
        "messages": msgs,
        "stream": true,
        "stream_options": {"include_usage": true},
    });
    // OpenAI's current parameter; most compatible servers still expect `max_tokens`
    b[if compatible {
        "max_tokens"
    } else {
        "max_completion_tokens"
    }] = json!(req.max_tokens);
    if !req.tools.is_empty() {
        b["tools"] = req
            .tools
            .iter()
            .map(|t| json!({"type": "function", "function": {"name": t.name, "description": t.description, "parameters": t.schema}}))
            .collect();
    }
    b
}

#[derive(Default)]
pub struct Assembler {
    calls: Vec<(String, String, String)>,
}

impl Assembler {
    /// One SSE `data:` payload. Returns false at `[DONE]`.
    pub fn data(
        &mut self,
        data: &str,
        sink: &mut dyn FnMut(ChatEvent) -> bool,
    ) -> Result<bool, ProvError> {
        if data.trim() == "[DONE]" {
            return Ok(false);
        }
        let v: Value = serde_json::from_str(data).map_err(|_| ProvError::Stream)?;
        if v.get("error").is_some() {
            return Err(ProvError::Server);
        }
        if let Some(u) = v.get("usage").filter(|u| !u.is_null()) {
            sink(ChatEvent::Usage(Usage {
                input_tokens: get_u32(u, "/prompt_tokens"),
                output_tokens: get_u32(u, "/completion_tokens"),
            }));
        }
        let Some(delta) = v.pointer("/choices/0/delta") else {
            return Ok(true);
        };
        if let Some(t) = delta.get("content").and_then(Value::as_str)
            && !t.is_empty()
            && !sink(ChatEvent::Text(t.to_owned()))
        {
            return Ok(false);
        }
        if let Some(tc) = delta.get("tool_calls").and_then(Value::as_array) {
            for c in tc {
                let i = c.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                if i >= 16 {
                    return Err(ProvError::Stream);
                }
                while self.calls.len() <= i {
                    self.calls.push(Default::default());
                }
                let e = &mut self.calls[i];
                if let Some(id) = c.get("id").and_then(Value::as_str) {
                    e.0 = id.chars().take(64).collect();
                }
                if let Some(n) = c.pointer("/function/name").and_then(Value::as_str) {
                    e.1.push_str(n);
                }
                if let Some(a) = c.pointer("/function/arguments").and_then(Value::as_str) {
                    if e.2.len() + a.len() > 64 * 1024 {
                        return Err(ProvError::Stream);
                    }
                    e.2.push_str(a);
                }
            }
        }
        Ok(true)
    }
    pub fn finish(self, sink: &mut dyn FnMut(ChatEvent) -> bool) {
        for (n, (id, name, args)) in self.calls.into_iter().enumerate() {
            let args = if args.trim().is_empty() {
                Value::Null
            } else {
                // malformed JSON stays malformed: the tool layer rejects it
                serde_json::from_str(&args).unwrap_or(Value::String(args))
            };
            sink(ChatEvent::ToolCall(ToolReq {
                id: if id.is_empty() {
                    format!("call_{n}")
                } else {
                    id
                },
                name: name.chars().take(64).collect(),
                args,
            }));
        }
    }
}

impl Provider for OpenAi {
    fn id(&self) -> ProviderId {
        if self.compatible {
            ProviderId::OpenaiCompatible
        } else {
            ProviderId::Openai
        }
    }
    fn endpoint(&self) -> &Endpoint {
        &self.ep
    }
    fn list_models(
        &self,
        t: &dyn Transport,
        key: Option<&str>,
        cancel: &Cancel,
    ) -> Result<Vec<String>, ProvError> {
        let key = key.ok_or(ProvError::NoKey)?;
        let req = HttpRequest {
            method: "GET",
            endpoint: &self.ep,
            path: "/models".into(),
            headers: vec![("Authorization", format!("Bearer {key}"))],
            body: None,
            timeout: Duration::from_secs(15),
            large: false,
        };
        let v = fetch_json(t, &req, cancel)?;
        let mut out: Vec<String> = v
            .get("data")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|m| m.get("id").and_then(Value::as_str))
            .filter(|n| valid_model(n))
            .take(300)
            .map(str::to_owned)
            .collect();
        out.sort();
        Ok(out)
    }
    fn chat(
        &self,
        t: &dyn Transport,
        key: Option<&str>,
        req: &ChatRequest<'_>,
        cancel: &Cancel,
        sink: &mut dyn FnMut(ChatEvent) -> bool,
    ) -> Result<(), ProvError> {
        let key = key.ok_or(ProvError::NoKey)?;
        if !valid_model(req.model) {
            return Err(ProvError::NoModel);
        }
        let b = serde_json::to_vec(&body(req, self.compatible)).map_err(|_| ProvError::Stream)?;
        let hr = HttpRequest {
            method: "POST",
            endpoint: &self.ep,
            path: "/chat/completions".into(),
            headers: vec![
                ("Authorization", format!("Bearer {key}")),
                ("Accept", "text/event-stream".into()),
            ],
            body: Some(&b),
            timeout: req.timeout,
            large: req.messages.iter().any(|m| m.image.is_some()),
        };
        let mut sse = Sse::default();
        let mut asm = Assembler::default();
        stream(t, &hr, cancel, &mut |d| {
            sse.push(d, |_, data| asm.data(data, sink))
        })?;
        asm.finish(sink);
        Ok(())
    }
}
