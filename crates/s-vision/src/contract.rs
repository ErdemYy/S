//! Phase 24 contract (types only, no browser here). S Browser will hand over an image **the user selected**; the page
//! itself never gets a handle, a command or an S capability, and the image then follows the same review, redaction and
//! approval steps as any capture. See docs/VISION_ARCHITECTURE.md §11.
use crate::model::{Analysis, Rect};
use serde::{Deserialize, Serialize};

/// What the user pointed at. There is no variant for "the whole browser" or a background tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind", deny_unknown_fields)]
pub enum PageSelection {
    /// one image element; the bytes are an untrusted file and go through the decode helper
    Image { bytes: Vec<u8> },
    /// an area of the visible page, in page pixels
    Region { rect: Rect },
}

/// Always produced by S from rendered pixels, never by the page. No URL query, cookies, DOM or form values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSnapshot {
    /// scheme and host only
    pub origin: String,
    pub w: u32,
    pub h: u32,
    /// sha256 of the flattened image
    pub sha256: String,
    pub redactions: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageAnalysisRequest {
    pub snapshot: PageSnapshot,
    pub analysis: Analysis,
    pub question: String,
}
impl PageAnalysisRequest {
    /// The origin is display text from an untrusted source: http(s), a host, nothing else.
    pub fn valid(&self) -> bool {
        let host = self
            .snapshot
            .origin
            .strip_prefix("https://")
            .or_else(|| self.snapshot.origin.strip_prefix("http://"));
        host.is_some_and(|h| {
            !h.is_empty()
                && h.len() <= 260
                && h.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'))
        }) && self.snapshot.sha256.len() == 64
            && self.snapshot.sha256.bytes().all(|b| b.is_ascii_hexdigit())
            && (1..=crate::decode::MAX_SIDE).contains(&self.snapshot.w)
            && (1..=crate::decode::MAX_SIDE).contains(&self.snapshot.h)
            && self.question.chars().count() <= crate::prompt::MAX_QUESTION
    }
}
