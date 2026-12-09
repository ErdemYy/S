//! Images for a model (Phase 23, ADR-0035). One independent request: a prepared text, at most one image, no tools, no
//! conversation, no retry and no other provider if it fails. `visual_plan` returns what would be sent and a single-use
//! token; `visual_run` sends exactly that. The token covers the image (sha256), both texts, the provider, the model and
//! the endpoint; the caller must prove that the image on screen is still the same one.
use crate::engine::{Assistant, AsstError, model_external};
use crate::model::{ProviderId, Usage};
use crate::net::{Cancel, Endpoint, HttpRequest, Transport};
use crate::provider::{self, ChatEvent, ChatMsg, ChatRequest, ImagePart};
use serde::Serialize;
use serde_json::{Value, json};
use specta::Type;
use std::sync::Arc;
use std::time::Duration;

pub const MAX_IMAGE: usize = 5 * 1024 * 1024;
const MAX_PROMPT: usize = 24_000;
const MAX_ANSWER: usize = 64 * 1024;
const ANSWER_TOKENS: u32 = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstVisualSupport")]
pub enum VisualSupport {
    /// the provider's own API said so for this model
    Reported,
    /// the vendor's documentation lists the model; not asked over the network
    Documented,
    No,
    /// nobody said so: treated as "no"
    Unknown,
}
impl VisualSupport {
    pub fn usable(self) -> bool {
        matches!(self, VisualSupport::Reported | VisualSupport::Documented)
    }
}

/// What a local model says about itself (`/api/show`). Nothing is loaded by asking.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstVisualModel")]
pub struct VisualModel {
    pub support: VisualSupport,
    pub external: bool,
    pub family: Option<String>,
    pub parameters: Option<String>,
    pub quantization: Option<String>,
    /// first line of the licence text
    pub license: Option<String>,
}

#[derive(Clone)]
pub struct VisualImage {
    pub bytes: Arc<Vec<u8>>,
    pub mime: &'static str,
    pub w: u32,
    pub h: u32,
    pub sha256: String,
}
#[derive(Clone)]
pub struct VisualRequest {
    pub provider: ProviderId,
    pub model: String,
    pub system: String,
    pub prompt: String,
    pub image: Option<VisualImage>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "AsstVisualPlan")]
pub struct VisualPlan {
    pub token: String,
    pub provider: ProviderId,
    pub model: String,
    /// the data leaves this computer
    pub external: bool,
    /// host that receives it
    pub host: String,
    pub paid: bool,
    /// upper estimate for the image from the vendor's published formula; None = no formula is published
    pub image_tokens: Option<u32>,
    pub max_answer_tokens: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VisualAnswer {
    pub text: String,
    pub usage: Usage,
    pub truncated: bool,
}

pub(crate) struct PendingVisual {
    req: VisualRequest,
    endpoint: Option<Endpoint>,
}

/// OpenAI publishes no per-model answer over the API; these are the models its image guide lists (2026-12).
const OPENAI: [&str; 22] = [
    "gpt-6-astra",
    "gpt-5.6-sol",
    "gpt-5.6-terra",
    "gpt-5.6-luna",
    "gpt-5.5",
    "gpt-5.4",
    "gpt-5.4-mini",
    "gpt-5.4-nano",
    "gpt-5.2",
    "gpt-5.1",
    "gpt-5",
    "gpt-5-mini",
    "gpt-5-nano",
    "gpt-4.1",
    "gpt-4.1-mini",
    "gpt-4.1-nano",
    "gpt-4o",
    "gpt-4o-mini",
    "o1",
    "o1-pro",
    "o3",
    "o4-mini",
];

/// What is known without asking anyone.
pub fn documented(p: ProviderId, model: &str) -> VisualSupport {
    match p {
        ProviderId::Openai => {
            let hit = OPENAI.iter().any(|b| {
                model
                    .strip_prefix(b)
                    .is_some_and(|r| r.is_empty() || r.starts_with("-20"))
            });
            if hit {
                VisualSupport::Documented
            } else {
                VisualSupport::Unknown
            }
        }
        ProviderId::Gemini => {
            let m = model.strip_prefix("models/").unwrap_or(model);
            let other = ["embedding", "tts", "audio", "live", "image", "veo"];
            if m.starts_with("gemini-") && !other.iter().any(|o| m.contains(o)) {
                VisualSupport::Documented
            } else {
                VisualSupport::Unknown
            }
        }
        ProviderId::Local => VisualSupport::No,
        _ => VisualSupport::Unknown,
    }
}

/// Anthropic: one token per started 28 × 28 patch, at most 4784. Gemini: 258 per started 768 px tile.
pub fn image_tokens(p: ProviderId, w: u32, h: u32) -> Option<u32> {
    match p {
        ProviderId::Anthropic => Some((w.div_ceil(28) * h.div_ceil(28)).min(4784)),
        ProviderId::Gemini if w <= 384 && h <= 384 => Some(258),
        ProviderId::Gemini => Some(258 * w.div_ceil(768) * h.div_ceil(768)),
        _ => None,
    }
}

fn line(v: Option<&Value>) -> Option<String> {
    let s = v?.as_str()?;
    let l: String = s
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())?
        .chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect();
    (!l.is_empty()).then_some(l)
}

impl Assistant {
    /// Whether `model` accepts images. Asks the provider only where its API has an answer (Ollama, Anthropic): a free
    /// metadata request, started by the user. `via` replaces the transport in test mode.
    pub fn visual_model(
        &self,
        via: Option<&dyn Transport>,
        p: ProviderId,
        model: &str,
    ) -> Result<VisualModel, AsstError> {
        if !provider::valid_model(model) {
            return Err(AsstError::NoModel);
        }
        let mut m = VisualModel {
            support: documented(p, model),
            external: model_external(p, model),
            family: None,
            parameters: None,
            quantization: None,
            license: None,
        };
        let own = self.transport(p);
        let t = via.unwrap_or(own.as_ref());
        let timeout = Duration::from_secs(15);
        let yes = |b: Option<bool>| match b {
            Some(true) => VisualSupport::Reported,
            Some(false) => VisualSupport::No,
            None => VisualSupport::Unknown,
        };
        let fail = |e: provider::ProvError| AsstError::Provider(e.key());
        match p {
            ProviderId::Ollama => {
                let prov = provider::make(p, None).ok_or(AsstError::Unavailable)?;
                let b = serde_json::to_vec(&json!({"model": model}))
                    .map_err(|_| AsstError::Unavailable)?;
                let v = provider::fetch_json(
                    t,
                    &HttpRequest {
                        method: "POST",
                        endpoint: prov.endpoint(),
                        path: "/api/show".into(),
                        headers: vec![],
                        body: Some(&b),
                        timeout,
                        large: false,
                    },
                    &Cancel::new(),
                )
                .map_err(fail)?;
                let caps = v.get("capabilities").and_then(Value::as_array);
                m.support = yes(caps.map(|c| c.iter().any(|x| x == "vision")));
                m.family = line(v.pointer("/details/family"));
                m.parameters = line(v.pointer("/details/parameter_size"));
                m.quantization = line(v.pointer("/details/quantization_level"));
                m.license = line(v.pointer("/licenses/0").or(v.get("license")));
            }
            ProviderId::Anthropic => {
                if model.contains('/') {
                    return Err(AsstError::NoModel);
                }
                let key = self.secret(p).ok_or(AsstError::NoKey)?;
                let prov = provider::make(p, None).ok_or(AsstError::Unavailable)?;
                let v = provider::fetch_json(
                    t,
                    &HttpRequest {
                        method: "GET",
                        endpoint: prov.endpoint(),
                        path: format!("/models/{model}"),
                        headers: vec![
                            ("x-api-key", key),
                            ("anthropic-version", provider::anthropic::VERSION.into()),
                        ],
                        body: None,
                        timeout,
                        large: false,
                    },
                    &Cancel::new(),
                )
                .map_err(fail)?;
                m.support = yes(v
                    .pointer("/capabilities/image_input/supported")
                    .and_then(Value::as_bool));
            }
            _ => {}
        }
        self.visual_seen(p, model, m.support);
        Ok(m)
    }

    /// The exact request, kept here until the user confirms it. Nothing is sent.
    pub fn visual_plan(&self, req: VisualRequest) -> Result<VisualPlan, AsstError> {
        let p = req.provider;
        if p == ProviderId::Local || !provider::valid_model(&req.model) {
            return Err(AsstError::NoModel);
        }
        if req.prompt.trim().is_empty() || req.prompt.len() + req.system.len() > MAX_PROMPT {
            return Err(AsstError::Invalid("prompt"));
        }
        if p.needs_key() && self.secret(p).is_none() {
            return Err(AsstError::NoKey);
        }
        if let Some(i) = &req.image {
            if i.bytes.is_empty() || i.bytes.len() > MAX_IMAGE || i.sha256.len() != 64 {
                return Err(AsstError::Invalid("image"));
            }
            if !self.visual_known(p, &req.model).usable() {
                return Err(AsstError::Provider("asl.err.noVision"));
            }
        }
        let endpoint = self.compat_endpoint();
        let prov = provider::make(p, endpoint.as_ref()).ok_or(AsstError::Invalid("endpoint"))?;
        let external = model_external(p, &req.model);
        Ok(VisualPlan {
            provider: p,
            model: req.model.clone(),
            external,
            host: prov.endpoint().host.clone(),
            paid: external,
            image_tokens: req.image.as_ref().and_then(|i| image_tokens(p, i.w, i.h)),
            max_answer_tokens: ANSWER_TOKENS,
            token: self.visuals.issue(PendingVisual { req, endpoint }),
        })
    }

    /// Throws a prepared request away.
    pub fn visual_drop(&self, token: &str) {
        let _ = self.visuals.take(token);
    }

    /// Sends the confirmed request. `current` is the hash of the image the user sees now.
    pub fn visual_run(
        &self,
        via: Option<&dyn Transport>,
        token: &str,
        current: Option<&str>,
        cancel: &Cancel,
        on_text: &mut dyn FnMut(&str),
    ) -> Result<VisualAnswer, AsstError> {
        let PendingVisual { req, endpoint } =
            self.visuals.take(token).map_err(|_| AsstError::Confirm)?;
        if req.image.as_ref().map(|i| i.sha256.as_str()) != current
            || (req.provider == ProviderId::OpenaiCompatible && endpoint != self.compat_endpoint())
        {
            return Err(AsstError::Changed);
        }
        let prov = provider::make(req.provider, endpoint.as_ref())
            .ok_or(AsstError::Invalid("endpoint"))?;
        let key = if req.provider.needs_key() {
            Some(self.secret(req.provider).ok_or(AsstError::NoKey)?)
        } else {
            None
        };
        let mut msg = ChatMsg::user(req.prompt);
        msg.image = req
            .image
            .map(|i| Arc::new(ImagePart::new(i.mime, &i.bytes)));
        let mut out = VisualAnswer {
            text: String::new(),
            usage: Usage::default(),
            truncated: false,
        };
        let own = self.transport(req.provider);
        let r = prov.chat(
            via.unwrap_or(own.as_ref()),
            key.as_deref(),
            &ChatRequest {
                model: &req.model,
                system: &req.system,
                messages: &[msg],
                // the model is offered nothing to call; a call it invents anyway is dropped below
                tools: &[],
                max_tokens: ANSWER_TOKENS,
                // a local model may have to be loaded from disk first
                timeout: Duration::from_secs(if req.provider == ProviderId::Ollama {
                    600
                } else {
                    180
                }),
            },
            cancel,
            &mut |e| {
                match e {
                    ChatEvent::Text(t) => {
                        if out.text.len() + t.len() > MAX_ANSWER {
                            out.truncated = true;
                            return false;
                        }
                        out.text.push_str(&t);
                        on_text(&t);
                    }
                    ChatEvent::Usage(u) => out.usage = u,
                    ChatEvent::ToolCall(_) => {}
                }
                !cancel.is()
            },
        );
        if cancel.is() {
            return Err(AsstError::Provider("asl.err.cancelled"));
        }
        match r {
            _ if out.truncated => Ok(out),
            Ok(()) if out.text.trim().is_empty() => Err(AsstError::Provider("asl.err.stream")),
            Ok(()) => Ok(out),
            Err(e) => Err(AsstError::Provider(e.key())),
        }
    }
}
