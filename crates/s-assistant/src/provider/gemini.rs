//! Google Gemini API (`POST /v1beta/models/{model}:streamGenerateContent?alt=sse`, header `x-goog-api-key`).
//! Each SSE `data:` is a `GenerateContentResponse`: `candidates[0].content.parts[]` (`text` | `functionCall{name,
//! args}`), `usageMetadata{promptTokenCount, candidatesTokenCount}`. Function results go back as a `user` turn
//! with `functionResponse{name, response}` parts. The schema subset Gemini accepts has no `additionalProperties`
//! (removed here; Rust still rejects unknown fields). Models: `GET /v1beta/models` (generateContent capable).
use super::*;
use serde_json::json;

pub struct Gemini {
    ep: Endpoint,
}

impl Gemini {
    pub fn new() -> Self {
        Self {
            ep: Endpoint::official("generativelanguage.googleapis.com", "/v1beta"),
        }
    }
}

impl Default for Gemini {
    fn default() -> Self {
        Self::new()
    }
}

fn strip_additional(v: &Value) -> Value {
    match v {
        Value::Object(m) => Value::Object(
            m.iter()
                .filter(|(k, _)| k.as_str() != "additionalProperties")
                .map(|(k, v)| (k.clone(), strip_additional(v)))
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().map(strip_additional).collect()),
        x => x.clone(),
    }
}

pub fn body(req: &ChatRequest<'_>) -> Value {
    let mut contents: Vec<Value> = vec![];
    for m in req.messages {
        match m.role {
            ChatRole::User => contents.push(match &m.image {
                Some(i) => json!({"role": "user", "parts": [
                    {"inlineData": {"mimeType": i.mime, "data": i.data}},
                    {"text": m.text},
                ]}),
                None => json!({"role": "user", "parts": [{"text": m.text}]}),
            }),
            ChatRole::Assistant => {
                let mut parts = vec![];
                if !m.text.is_empty() {
                    parts.push(json!({"text": m.text}));
                }
                for c in &m.tool_calls {
                    let args = if c.args.is_object() {
                        c.args.clone()
                    } else {
                        json!({})
                    };
                    parts.push(json!({"functionCall": {"name": c.name, "args": args}}));
                }
                if parts.is_empty() {
                    parts.push(json!({"text": "…"}));
                }
                contents.push(json!({"role": "model", "parts": parts}));
            }
            ChatRole::Tool => {
                let part = json!({"functionResponse": {"name": m.tool_name, "response": {"content": m.text}}});
                match contents.last_mut() {
                    Some(last)
                        if last["role"] == "user"
                            && last["parts"].as_array().is_some_and(|a| {
                                a.iter().all(|p| p.get("functionResponse").is_some())
                            }) =>
                    {
                        last["parts"].as_array_mut().expect("checked").push(part);
                    }
                    _ => contents.push(json!({"role": "user", "parts": [part]})),
                }
            }
        }
    }
    let mut b = json!({
        "systemInstruction": {"parts": [{"text": req.system}]},
        "contents": contents,
        "generationConfig": {"maxOutputTokens": req.max_tokens},
    });
    if !req.tools.is_empty() {
        b["tools"] = json!([{"functionDeclarations": req.tools.iter().map(|t| json!({
            "name": t.name, "description": t.description, "parameters": strip_additional(&t.schema),
        })).collect::<Vec<_>>()}]);
    }
    b
}

#[derive(Default)]
pub struct Assembler {
    n: u32,
    usage: Usage,
}

impl Assembler {
    pub fn data(
        &mut self,
        data: &str,
        sink: &mut dyn FnMut(ChatEvent) -> bool,
    ) -> Result<bool, ProvError> {
        let v: Value = serde_json::from_str(data).map_err(|_| ProvError::Stream)?;
        if v.get("error").is_some() {
            return Err(ProvError::Server);
        }
        if let Some(u) = v.get("usageMetadata") {
            self.usage = Usage {
                input_tokens: get_u32(u, "/promptTokenCount"),
                output_tokens: get_u32(u, "/candidatesTokenCount"),
            };
        }
        for p in v
            .pointer("/candidates/0/content/parts")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let Some(t) = p.get("text").and_then(Value::as_str)
                && !t.is_empty()
                && !sink(ChatEvent::Text(t.to_owned()))
            {
                return Ok(false);
            }
            if let Some(fc) = p.get("functionCall") {
                self.n += 1;
                if self.n > 16 {
                    return Err(ProvError::Stream);
                }
                let name = fc
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .chars()
                    .take(64)
                    .collect();
                let args = fc.get("args").cloned().unwrap_or(Value::Null);
                if !sink(ChatEvent::ToolCall(ToolReq {
                    id: format!("call_{}", self.n),
                    name,
                    args,
                })) {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }
}

impl Provider for Gemini {
    fn id(&self) -> ProviderId {
        ProviderId::Gemini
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
            path: "/models?pageSize=200".into(),
            headers: vec![("x-goog-api-key", key.to_owned())],
            body: None,
            timeout: Duration::from_secs(15),
            large: false,
        };
        let v = fetch_json(t, &req, cancel)?;
        Ok(v.get("models")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|m| {
                m.get("supportedGenerationMethods")
                    .and_then(Value::as_array)
                    .is_some_and(|a| a.iter().any(|x| x == "generateContent"))
            })
            .filter_map(|m| m.get("name").and_then(Value::as_str))
            .map(|n| n.trim_start_matches("models/"))
            .filter(|n| valid_model(n) && !n.contains('/'))
            .take(200)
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
        let model = req.model.trim_start_matches("models/");
        if !valid_model(model) || model.contains('/') || model.contains(':') {
            return Err(ProvError::NoModel);
        }
        let b = serde_json::to_vec(&body(req)).map_err(|_| ProvError::Stream)?;
        let hr = HttpRequest {
            method: "POST",
            endpoint: &self.ep,
            path: format!("/models/{model}:streamGenerateContent?alt=sse"),
            headers: vec![
                ("x-goog-api-key", key.to_owned()),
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
        sink(ChatEvent::Usage(asm.usage));
        Ok(())
    }
}
