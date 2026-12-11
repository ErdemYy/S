//! The typed contract between SBrowser.exe and S (docs/BROWSER_SECURITY_MODEL.md §7).
//!
//! Two per-user named pipes, one request per connection, 4-byte little-endian length + JSON:
//! - **link** (S is the server): the browser asks S for a closed list of things. S accepts a client only if its image
//!   is the `SBrowser.exe` next to `S.exe`; the browser talks only to a server whose image is the `S.exe` next to it.
//!   Same-user ACL alone is not treated as identity.
//! - **command** (the browser is the server, one per profile window): S or a second SBrowser start hands over a typed
//!   command. The client must be the sibling `S.exe` or `SBrowser.exe`.
//!
//! Web pages never see either pipe: page content reaches S only after the user picked it in the trusted browser UI,
//! and every request below carries data, never an instruction S would execute.
//! Variants without data are written `Name {}` so that `deny_unknown_fields` also rejects extra keys on them.
use serde::{Deserialize, Serialize};

pub const MAX_LINK_FRAME: usize = 12 * 1024 * 1024;
/// a set of saved tabs (Phase 26) is the largest command
pub const MAX_CMD_FRAME: usize = 192 * 1024;
pub const MAX_SET_TABS: usize = 40;
pub const MAX_SET_URL: usize = 2048;
pub const MAX_TEXT: usize = 60_000;
pub const BROWSER_EXE: &str = "SBrowser.exe";
pub const S_EXE: &str = "S.exe";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AskTask {
    /// a question the user typed about the shared text
    Ask,
    Summarize,
    Explain,
    Translate,
    KeyPoints,
    Research,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "op",
    deny_unknown_fields
)]
pub enum ToS {
    Hello {
        version: String,
    },
    /// registered S projects (id + name only) for linking a Project Space
    Projects {},
    /// localhost ports registered in Developer Hub profiles
    DevLinks {},
    /// a note the user confirmed in the browser: selected text or page text and its address
    SaveNote {
        title: String,
        url: String,
        text: String,
    },
    /// prepare a one-shot, tool-less request with the user's chosen content; nothing is sent yet
    AskPlan {
        task: AskTask,
        question: String,
        /// the content the user chose to share (selection or page text); untrusted page data
        content: String,
        /// shared only if the user ticked "include address"
        url: Option<String>,
        /// target language for Translate
        target: Option<String>,
        lang: String,
    },
    /// send the prepared request; `digest` must match the plan the user saw
    AskRun {
        token: String,
        digest: String,
    },
    AskDrop {
        token: String,
    },
    /// a page image the user captured or selected, handed to S Vision Studio (PNG, base64)
    Vision {
        png: String,
        origin: String,
    },
    /// a download finished (no file name, no address)
    DownloadDone {},
    /// Phase 25: hand a page the user chose to S Web Intelligence as a research DRAFT (nothing is sent anywhere;
    /// the user reviews and approves the plan in S). Never from a private window.
    Research {
        title: String,
        /// address with its query and fragment removed
        url: String,
        /// the selection or page text the user chose (no form values, no hidden DOM)
        text: String,
        /// also search for related sources (the plan lists the provider and the exact queries)
        related: bool,
        private: bool,
        lang: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRef {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DevLink {
    pub port: u16,
    pub project: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind",
    deny_unknown_fields
)]
pub enum FromS {
    Hello {
        version: String,
        assistant: bool,
        vision: bool,
        knowledge: bool,
        developer: bool,
        #[serde(default)]
        research: bool,
    },
    Projects {
        items: Vec<ProjectRef>,
    },
    DevLinks {
        items: Vec<DevLink>,
    },
    Saved {
        id: i64,
    },
    Plan {
        token: String,
        /// sha256 of the exact prompt + provider + model + host; echoed back with AskRun
        digest: String,
        provider: String,
        model: String,
        host: String,
        external: bool,
        paid: bool,
        max_answer_tokens: u32,
        /// exactly what the model will receive (system text + prompt)
        payload: String,
    },
    Answer {
        text: String,
        truncated: bool,
    },
    Done,
    Err {
        key: String,
    },
}

/// Phase 26: chosen tabs of the normal window, or the tabs of a saved S session. Addresses and arrangement only: no
/// titles, cookies, history, form data or page content.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TabSet {
    pub space: Option<String>,
    pub tabs: Vec<SetTab>,
    pub groups: Vec<SetGroup>,
    pub active: Option<u32>,
    pub split: Option<(u32, u32)>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetTab {
    pub url: String,
    pub pinned: bool,
    pub group: Option<u32>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetGroup {
    pub name: String,
    pub color: String,
}
impl TabSet {
    pub fn valid(&self) -> bool {
        let n = self.tabs.len() as u32;
        self.tabs.len() <= MAX_SET_TABS
            && self.groups.len() <= 12
            && self
                .space
                .as_ref()
                .is_none_or(|s| s.chars().count() <= 60 && !s.chars().any(char::is_control))
            && self.groups.iter().all(|g| {
                g.name.chars().count() <= 60
                    && !g.name.chars().any(char::is_control)
                    && g.color.len() <= 20
            })
            && self.tabs.iter().all(|t| {
                t.url.len() <= MAX_SET_URL
                    && Command::Open { url: t.url.clone() }.valid()
                    && t.group.is_none_or(|g| (g as usize) < self.groups.len())
            })
            && self.active.is_none_or(|a| a < n)
            && self.split.is_none_or(|(a, b)| a < n && b < n && a != b)
    }
}

/// What the browser answers to a command. Plain commands answer `Done`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind",
    deny_unknown_fields
)]
pub enum CmdReply {
    Done {},
    Tabs {
        set: TabSet,
        /// tabs that are not listed (internal pages, over the limit)
        left_out: u32,
    },
    Restored {
        opened: u32,
        /// already open: used as they are
        reused: u32,
        /// no room in the window
        refused: u32,
    },
}

/// Typed commands for a running browser window. No free text is executed; `Open` accepts web addresses only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "cmd", deny_unknown_fields)]
pub enum Command {
    Open {
        url: String,
    },
    NewTab {},
    Focus {},
    LastTab {},
    Space {
        name: String,
    },
    /// open the AI panel with "summarize this page" prepared — the user still chooses what to share and confirms
    Summarize {},
    /// open the AI panel with "translate the selection" prepared
    TranslateSelection {
        target: String,
    },
    /// Phase 26: the addresses open in this window (the user is saving an S session; a private window has no pipe)
    TabList {},
    /// Phase 26: open the tabs of a saved session; only the active one loads (two in a split)
    RestoreTabs {
        set: TabSet,
    },
}

impl Command {
    /// The sender waits for more than "received".
    pub fn answers(&self) -> bool {
        matches!(self, Command::TabList {} | Command::RestoreTabs { .. })
    }
    pub fn valid(&self) -> bool {
        match self {
            Command::Open { url } => {
                url.len() <= crate::addr::MAX_URL
                    && url.starts_with("http")
                    && crate::addr::nav_policy(url) == crate::addr::Nav::Allow
            }
            Command::Space { name } => !name.trim().is_empty() && name.chars().count() <= 60,
            Command::TranslateSelection { target } => valid_lang(target),
            Command::RestoreTabs { set } => !set.tabs.is_empty() && set.valid(),
            _ => true,
        }
    }
}

pub fn valid_lang(t: &str) -> bool {
    (2..=8).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-')
}

impl ToS {
    /// Bounds on what the browser may send.
    pub fn valid(&self) -> bool {
        match self {
            ToS::Hello { version } => version.len() <= 40,
            ToS::SaveNote { title, url, text } => {
                title.chars().count() <= 300
                    && url.len() <= crate::addr::MAX_URL
                    && (url.is_empty() || crate::addr::origin(url).is_some())
                    && !text.trim().is_empty()
                    && text.len() <= MAX_TEXT
            }
            ToS::AskPlan {
                question,
                content,
                url,
                target,
                lang,
                ..
            } => {
                question.chars().count() <= 2000
                    && content.len() <= MAX_TEXT
                    && (!content.trim().is_empty() || !question.trim().is_empty())
                    && url.as_ref().is_none_or(|u| {
                        u.len() <= crate::addr::MAX_URL && crate::addr::origin(u).is_some()
                    })
                    && target.as_ref().is_none_or(|t| valid_lang(t))
                    && matches!(lang.as_str(), "tr" | "en")
            }
            ToS::AskRun { token, digest } => {
                token.len() <= 128
                    && digest.len() == 64
                    && digest.bytes().all(|b| b.is_ascii_hexdigit())
            }
            ToS::AskDrop { token } => token.len() <= 128,
            ToS::Vision { png, origin } => {
                !png.is_empty()
                    && png.len() <= MAX_LINK_FRAME - 1024
                    && (origin.is_empty()
                        || crate::addr::origin(origin).as_deref() == Some(origin.as_str()))
            }
            ToS::Research {
                title,
                url,
                text,
                private,
                lang,
                ..
            } => {
                !private
                    && title.chars().count() <= 300
                    && url.len() <= crate::addr::MAX_URL
                    && crate::addr::origin(url).is_some()
                    && !text.trim().is_empty()
                    && text.len() <= MAX_TEXT
                    && matches!(lang.as_str(), "tr" | "en")
            }
            ToS::Projects {} | ToS::DevLinks {} | ToS::DownloadDone {} => true,
        }
    }
}

/// FNV-1a 64 → 16 hex characters (naming only; the ACL and the peer image check are the security property).
pub fn short_hash(parts: &[&str]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in parts {
        for b in p.bytes().chain(std::iter::once(0)) {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    format!("{h:016x}")
}

/// `\\.\pipe\s-browser-link-…` — per user, and per test data folder in test mode.
pub fn link_pipe(sid: &str, test_dir: Option<&str>) -> String {
    match test_dir {
        Some(t) => format!(r"\\.\pipe\s-browser-link-{}-t", short_hash(&[sid, t])),
        None => format!(r"\\.\pipe\s-browser-link-{}", short_hash(&[sid])),
    }
}
/// `\\.\pipe\s-browser-cmd-…` — per user, browser data folder and profile window.
pub fn cmd_pipe(sid: &str, data_dir: &str, profile: &str) -> String {
    format!(
        r"\\.\pipe\s-browser-cmd-{}",
        short_hash(&[sid, &data_dir.to_lowercase(), profile])
    )
}

/// sha256 hex of the request the user approves (provider, model, host and the exact payload).
pub fn digest(provider: &str, model: &str, host: &str, payload: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    for p in [provider, model, host, payload] {
        h.update((p.len() as u64).to_le_bytes());
        h.update(p.as_bytes());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Strict standard base64 decoder for the page image (no whitespace, correct padding); `None` on anything else.
pub fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let b = s.as_bytes();
    if !b.len().is_multiple_of(4) {
        return None;
    }
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let mut out = Vec::with_capacity(b.len() / 4 * 3);
    for (i, q) in b.chunks(4).enumerate() {
        let last = i == b.len() / 4 - 1;
        let pad = q.iter().rev().take_while(|c| **c == b'=').count();
        if pad > 2 || (pad > 0 && !last) {
            return None;
        }
        let mut n = 0u32;
        for (j, c) in q.iter().enumerate() {
            let v = if j >= 4 - pad { 0 } else { val(*c)? };
            n = (n << 6) | v;
        }
        out.push((n >> 16) as u8);
        if pad < 2 {
            out.push((n >> 8) as u8);
        }
        if pad < 1 {
            out.push(n as u8);
        }
    }
    Some(out)
}

/// Length-prefixed frame.
pub fn frame(json: &[u8]) -> Vec<u8> {
    let mut v = (json.len() as u32).to_le_bytes().to_vec();
    v.extend_from_slice(json);
    v
}

/// Reads one frame of at most `max` bytes.
pub fn read_frame(r: &mut impl std::io::Read, max: usize) -> std::io::Result<Vec<u8>> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len)?;
    let n = u32::from_le_bytes(len) as usize;
    if n == 0 || n > max {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "frame size",
        ));
    }
    let mut buf = vec![0u8; n];
    r.read_exact(&mut buf)?;
    Ok(buf)
}
