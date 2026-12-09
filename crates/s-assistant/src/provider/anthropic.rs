//! Anthropic Messages API (`POST /v1/messages`, headers `x-api-key` + `anthropic-version: 2023-06-01`,
//! `stream: true`). SSE events: `message_start` (input usage), `content_block_start` (`text` | `tool_use{id,name}`),
//! `content_block_delta` (`text_delta` | `input_json_delta.partial_json`), `content_block_stop`, `message_delta`
//! (output usage), `message_stop`, `error`. Tool results go back as a user turn of `tool_result` blocks.
//! Models: `GET /v1/models`.
use super::*;
use serde_json::json;

pub const VERSION: &str = "2023-06-01";

pub struct Anthropic {
    ep: Endpoint,
}

impl Anthropic {
    pub fn new() -> Self {
        Self {
            ep: Endpoint::official("api.anthropic.com", "/v1"),
        }
    }
}

impl Default for Anthropic {
    fn default() -> Self {
        Self::new()
    }
}

pub fn body(req: &ChatRequest<'_>) -> Value {
    let mut msgs: Vec<Value> = vec![];
    for m in req.messages {
        match m.role {
            ChatRole::User => msgs.push(match &m.image {
                // the image goes before the question (vendor recommendation)
                Some(i) => json!({"role": "user", "content": [
                    {"type": "image", "source": {"type": "base64", "media_type": i.mime, "data": i.data}},
                    {"type": "text", "text": m.text},
                ]}),
                None => json!({"role": "user", "content": m.text}),
            }),
            ChatRole::Assistant => {
                let mut content = vec![];
                if !m.text.is_empty() {
                    content.push(json!({"type": "text", "text": m.text}));
                }
                for c in &m.tool_calls {
                    let input = if c.args.is_object() {
                        c.args.clone()
                    } else {
                        json!({})
                    };
                    content.push(
                        json!({"type": "tool_use", "id": c.id, "name": c.name, "input": input}),
                    );
                }
                if content.is_empty() {
                    content.push(json!({"type": "text", "text": "…"}));
                }
                msgs.push(json!({"role": "assistant", "content": content}));
            }
            ChatRole::Tool => {
                let block = json!({"type": "tool_result", "tool_use_id": m.tool_call_id, "content": m.text});
                // consecutive tool results share one user turn
                match msgs.last_mut() {
                    Some(last)
                        if last["role"] == "user"
                            && last["content"]
                                .as_array()
                                .is_some_and(|a| a.iter().all(|b| b["type"] == "tool_result")) =>
                    {
                        last["content"].as_array_mut().expect("checked").push(block);
                    }
                    _ => msgs.push(json!({"role": "user", "content": [block]})),
                }
            }
        }
    }
    let mut b = json!({
        "model": req.model,
        "max_tokens": req.max_tokens,
        "system": req.system,
        "messages": msgs,
        "stream": true,
    });
    if !req.tools.is_empty() {
        b["tools"] = req
            .tools
            .iter()
            .map(
                |t| json!({"name": t.name, "description": t.description, "input_schema": t.schema}),
            )
            .collect();
    }
    b
}

#[derive(Default)]
pub struct Assembler {
    /// content block index → (id, name, partial json)
    tools: Vec<(usize, String, String, String)>,
    usage: Usage,
}

impl Assembler {
    pub fn event(
        &mut self,
        ev: &str,
        data: &str,
        sink: &mut dyn FnMut(ChatEvent) -> bool,
    ) -> Result<bool, ProvError> {
        let v: Value = serde_json::from_str(data).map_err(|_| ProvError::Stream)?;
        let kind = if ev.is_empty() {
            v.get("type").and_then(Value::as_str).unwrap_or("")
        } else {
            ev
        };
        match kind {
            "message_start" => {
                self.usage.input_tokens = get_u32(&v, "/message/usage/input_tokens");
            }
            "content_block_start" => {
                let i = v.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                if v.pointer("/content_block/type").and_then(Value::as_str) == Some("tool_use") {
                    if self.tools.len() >= 16 {
                        return Err(ProvError::Stream);
                    }
                    let id = v
                        .pointer("/content_block/id")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .chars()
                        .take(64)
                        .collect();
                    let name = v
                        .pointer("/content_block/name")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .chars()
                        .take(64)
                        .collect();
                    self.tools.push((i, id, name, String::new()));
                }
            }
            "content_block_delta" => {
                let i = v.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                match v.pointer("/delta/type").and_then(Value::as_str) {
                    Some("text_delta") => {
                        if let Some(t) = v.pointer("/delta/text").and_then(Value::as_str)
                            && !t.is_empty()
                            && !sink(ChatEvent::Text(t.to_owned()))
                        {
                            return Ok(false);
                        }
                    }
                    Some("input_json_delta") => {
                        let part = v
                            .pointer("/delta/partial_json")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        if let Some(e) = self.tools.iter_mut().find(|e| e.0 == i) {
                            if e.3.len() + part.len() > 64 * 1024 {
                                return Err(ProvError::Stream);
                            }
                            e.3.push_str(part);
                        }
                    }
                    _ => {}
                }
            }
            "message_delta" => {
                if let Some(o) = get_u32(&v, "/usage/output_tokens") {
                    self.usage.output_tokens = Some(o);
                }
            }
            "message_stop" => return Ok(false),
            "error" => {
                return Err(match v.pointer("/error/type").and_then(Value::as_str) {
                    Some("overloaded_error") | Some("api_error") => ProvError::Server,
                    Some("rate_limit_error") => ProvError::RateLimit,
                    Some("authentication_error") | Some("permission_error") => ProvError::Auth,
                    Some("not_found_error") => ProvError::NotFound,
                    _ => ProvError::BadRequest,
                });
            }
            _ => {}
        }
        Ok(true)
    }
    pub fn finish(self, sink: &mut dyn FnMut(ChatEvent) -> bool) {
        for (_, id, name, json) in self.tools {
            let args = if json.trim().is_empty() {
                json!({})
            } else {
                serde_json::from_str(&json).unwrap_or(Value::String(json))
            };
            sink(ChatEvent::ToolCall(ToolReq { id, name, args }));
        }
        sink(ChatEvent::Usage(self.usage));
    }
}

impl Provider for Anthropic {
    fn id(&self) -> ProviderId {
        ProviderId::Anthropic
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
            path: "/models?limit=100".into(),
            headers: vec![
                ("x-api-key", key.to_owned()),
                ("anthropic-version", VERSION.into()),
            ],
            body: None,
            timeout: Duration::from_secs(15),
            large: false,
        };
        let v = fetch_json(t, &req, cancel)?;
        Ok(v.get("data")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|m| m.get("id").and_then(Value::as_str))
            .filter(|n| valid_model(n))
            .take(100)
            .map(str::to_owned)
            .collect())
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
        let b = serde_json::to_vec(&body(req)).map_err(|_| ProvError::Stream)?;
        let hr = HttpRequest {
            method: "POST",
            endpoint: &self.ep,
            path: "/messages".into(),
            headers: vec![
                ("x-api-key", key.to_owned()),
                ("anthropic-version", VERSION.into()),
                ("Accept", "text/event-stream".into()),
            ],
            body: Some(&b),
            timeout: req.timeout,
            large: req.messages.iter().any(|m| m.image.is_some()),
        };
        let mut sse = Sse::default();
        let mut asm = Assembler::default();
        stream(t, &hr, cancel, &mut |d| {
            sse.push(d, |ev, data| asm.event(ev, data, sink))
        })?;
        asm.finish(sink);
        Ok(())
    }
}
