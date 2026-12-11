//! Every bound of the engine in one place (docs/WEB_INTELLIGENCE_ARCHITECTURE.md §6 lists them for the user).
use crate::model::{Budget, Mode};

pub const QUESTION: usize = 500;
pub const PURPOSE: usize = 500;
pub const SUBTOPIC: usize = 160;
pub const SUBTOPICS: usize = 6;
pub const QUERY: usize = 200;
pub const URLS: usize = 10;
pub const URL: usize = 2000;
pub const PAGE_TEXT: usize = 60_000;
pub const TITLE: usize = 300;
pub const SNIPPET: usize = 600;
pub const ABSTRACT: usize = 3000;
pub const AUTHORS: usize = 12;
pub const AUTHOR: usize = 120;
pub const HEADINGS: usize = 40;
pub const HEADING: usize = 160;
/// extracted text kept per source
pub const TEXT: usize = 120_000;
pub const QUOTE: usize = 300;
pub const EVIDENCE_PER_SOURCE: usize = 4;
pub const LOG: usize = 200;
pub const NOTES: usize = 20_000;
pub const CLAIMS: usize = 60;
pub const CLAIM: usize = 1200;
pub const ANSWERS: usize = 20;
pub const COLLECTION_TITLE: usize = 120;
pub const COLLECTION_DESC: usize = 1000;
pub const TAGS: usize = 12;
pub const TAG: usize = 40;
/// research kept in S; the oldest finished one is refused to be pushed out silently: a new one is refused instead
pub const SESSIONS: u32 = 500;
pub const COLLECTIONS: u32 = 200;
/// redirects followed for one address
pub const REDIRECTS: u32 = 5;
/// response header block
pub const HEADER_BYTES: usize = 32 * 1024;
/// raw (compressed) bytes read for one response, before decompression limits apply
pub const RAW_FACTOR: u32 = 1;
/// AI request size (the Assistant's own single-request cap is 24 000 characters)
pub const AI_PROMPT: usize = 23_000;

/// The limits of a mode. Values were chosen so that a run stays small on RAM (sources are streamed and capped) and
/// inside the published free limits of the keyless providers.
pub fn budget(mode: Mode) -> Budget {
    const MB: u32 = 1024 * 1024;
    match mode {
        Mode::Quick => Budget {
            queries: 1,
            sources: 8,
            fetches: 0,
            concurrency: 1,
            max_response: 2 * MB,
            max_total: 2 * MB,
            seconds: 30,
            requests: 3,
            ai_requests: 0,
        },
        Mode::Standard => Budget {
            queries: 3,
            sources: 12,
            fetches: 8,
            concurrency: 3,
            max_response: 2 * MB,
            max_total: 16 * MB,
            seconds: 120,
            requests: 24,
            ai_requests: 2,
        },
        Mode::Deep => Budget {
            queries: 8,
            sources: 25,
            fetches: 20,
            concurrency: 3,
            max_response: 4 * MB,
            max_total: 48 * MB,
            seconds: 600,
            requests: 70,
            ai_requests: 4,
        },
        Mode::Developer => Budget {
            queries: 4,
            sources: 15,
            fetches: 8,
            concurrency: 3,
            max_response: 2 * MB,
            max_total: 16 * MB,
            seconds: 180,
            requests: 30,
            ai_requests: 2,
        },
        Mode::Academic => Budget {
            queries: 4,
            sources: 25,
            fetches: 6,
            concurrency: 2,
            max_response: 8 * MB,
            max_total: 40 * MB,
            seconds: 300,
            requests: 36,
            ai_requests: 2,
        },
        Mode::Page => Budget {
            queries: 1,
            sources: 6,
            fetches: 4,
            concurrency: 2,
            max_response: 2 * MB,
            max_total: 8 * MB,
            seconds: 90,
            requests: 12,
            ai_requests: 2,
        },
    }
}

/// Deep research: the user may lower the source count and the time, never raise them.
pub fn narrowed(mode: Mode, max_sources: Option<u32>, max_minutes: Option<u32>) -> Budget {
    let mut b = budget(mode);
    if let Some(s) = max_sources {
        b.sources = s.clamp(1, b.sources);
        b.fetches = b.fetches.min(b.sources);
    }
    if let Some(m) = max_minutes {
        b.seconds = (m.saturating_mul(60)).clamp(30, b.seconds);
    }
    b
}
