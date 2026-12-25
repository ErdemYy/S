//! Transient notifications on the Island (the in-app notification surface) and the policy that admits them:
//! per-type switches, quiet hours, fullscreen suppression, duplicate suppression, a per-minute rate limit and
//! redaction. Nothing here stores a notification; the queue lives in memory only.
use crate::settings::{FullscreenNotify, NotifySettings};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::{HashMap, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum NoticeKind {
    FocusDone,
    BreakDone,
    AutomationDone,
    AutomationFailed,
    Approval,
    AiDone,
    AiFailed,
    AiWaiting,
    SystemAlert,
    BatteryCharging,
    BatteryUnplugged,
    BatteryFull,
    BatteryLow,
    DeviceConnected,
    DeviceRemoved,
    DefaultDevice,
    Volume,
    // Phase 14 — Windows Control Engine live activities
    Brightness,
    Screenshot,
    PowerPending,
    NetworkChanged,
    DisplayPending,
    ControlDone,
    // Phase 17 — Remote Command Center (device name only; never tokens, prompts or paths)
    RemotePairing,
    RemoteConnected,
    RemoteApproval,
    RemoteDone,
    RemoteRevoked,
    // Phase 21 — S Backup (result only; never a path, a password or archive content)
    BackupDone,
    BackupFailed,
    BackupAttention,
    // Phase 22 — Developer Hub (profile name only; never output)
    DevDone,
    DevFailed,
    DevStopped,
    // Phase 23 — S Vision (state only; never a picture, recognised text or an answer)
    VisionDone,
    VisionFailed,
    // Phase 24 — S Browser (opt-in in the browser; never a file name, an address or a page title)
    BrowserDownload,
    // Phase 25 — S Web Intelligence (state only; never the question, a source or an address)
    ResearchDone,
    ResearchFailed,
    // Phase 26 — S Session Studio (opt-in; state only, never a session's name or content)
    SessionDone,
    SessionFailed,
    // Phase 27 — S Note Studio (opt-in; result only, never a title or text)
    NoteDone,
    NoteFailed,
}

impl NoticeKind {
    fn enabled(self, s: &NotifySettings) -> bool {
        use NoticeKind as K;
        match self {
            K::FocusDone | K::BreakDone => s.focus,
            K::AutomationDone | K::AutomationFailed => s.automation,
            K::Approval => s.approval,
            K::AiDone | K::AiFailed | K::AiWaiting => s.ai,
            K::SystemAlert => s.system,
            K::BatteryCharging | K::BatteryUnplugged | K::BatteryFull | K::BatteryLow => s.battery,
            K::DeviceConnected | K::DeviceRemoved | K::DefaultDevice => s.devices,
            K::Volume | K::Brightness => s.volume_hud,
            K::Screenshot
            | K::PowerPending
            | K::NetworkChanged
            | K::DisplayPending
            | K::ControlDone => s.control,
            K::RemotePairing | K::RemoteConnected | K::RemoteRevoked => s.devices,
            K::RemoteApproval => s.approval,
            K::RemoteDone => s.control,
            // S Backup has its own switch (Backup › Settings)
            K::BackupDone | K::BackupFailed | K::BackupAttention => true,
            // so has the Developer Hub (off until the user turns it on)
            K::DevDone | K::DevFailed | K::DevStopped => true,
            K::VisionDone | K::VisionFailed => s.ai,
            // the browser's own switch (off by default) decides
            K::BrowserDownload => true,
            // Research › Privacy has its own switch; the AI group setting also applies
            K::ResearchDone | K::ResearchFailed => s.ai,
            // Session Studio › Settings has its own switch (off by default)
            K::SessionDone | K::SessionFailed => true,
            // Note Studio › Settings has its own switch (off by default)
            K::NoteDone | K::NoteFailed => true,
        }
    }
    /// Always shown even in quiet hours (the user must act).
    fn urgent(self) -> bool {
        matches!(
            self,
            NoticeKind::Approval
                | NoticeKind::RemotePairing
                | NoticeKind::BatteryLow
                | NoticeKind::PowerPending
                | NoticeKind::DisplayPending
        )
    }
    /// HUD-like: replaces itself, not rate limited (direct feedback to a user action).
    pub fn hud(self) -> bool {
        matches!(self, NoticeKind::Volume | NoticeKind::Brightness)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    pub id: u32,
    pub kind: NoticeKind,
    /// redacted, ≤ 80 chars
    pub title: String,
    /// redacted, ≤ 80 chars
    pub detail: String,
    /// 0–100 for progress-like notices (volume, battery), else None
    pub value: Option<u32>,
    pub until_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Refusal {
    Disabled,
    Quiet,
    Fullscreen,
    Duplicate,
    RateLimited,
}

/// Is `minute` (0–1439) inside the quiet range? A range may cross midnight; start == end means "never".
pub fn in_quiet(minute: u32, start: u32, end: u32) -> bool {
    if start == end {
        return false;
    }
    if start < end {
        minute >= start && minute < end
    } else {
        minute >= start || minute < end
    }
}

/// Remove anything that could leak private data into a notification: file paths, URLs, long token-like words
/// and control characters; collapse whitespace; at most 80 characters.
pub fn redact(s: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for w in s.split_whitespace() {
        let w: String = w.chars().filter(|c| !c.is_control()).collect();
        let lower = w.to_ascii_lowercase();
        let b = w.as_bytes();
        let pathy = (b.len() >= 3
            && b[0].is_ascii_alphabetic()
            && b[1] == b':'
            && (b[2] == b'\\' || b[2] == b'/'))
            || w.starts_with("\\\\")
            || w.starts_with('/') && w[1..].contains('/')
            || w.contains('\\')
            || lower.starts_with("%userprofile%")
            || lower.starts_with("%appdata%");
        let url = lower.contains("://") || lower.starts_with("www.");
        let tokeny = w.len() >= 24
            && w.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '='));
        if pathy || url {
            out.push("…".into());
        } else if tokeny {
            out.push("•••".into());
        } else if !w.is_empty() {
            out.push(w);
        }
    }
    let joined = out.join(" ");
    if joined.chars().count() > 80 {
        let mut t: String = joined.chars().take(79).collect();
        t.push('…');
        t
    } else {
        joined
    }
}

/// Context at the time a notice is offered.
#[derive(Debug, Clone, Copy, Default)]
pub struct Moment {
    pub now_ms: f64,
    /// local minute of day 0–1439
    pub minute: u32,
    pub fullscreen: bool,
}

const DEDUP_MS: f64 = 60_000.0;
const QUEUE_MAX: usize = 8;

#[derive(Debug, Default)]
pub struct Queue {
    next: u32,
    items: VecDeque<Notice>,
    last_key: HashMap<String, f64>,
    sent: VecDeque<f64>,
}

impl Queue {
    pub fn new() -> Self {
        Self::default()
    }

    /// Offer a notice. `key` identifies "the same thing" for duplicate suppression (e.g. `alert:ram`).
    #[allow(clippy::too_many_arguments)]
    pub fn offer(
        &mut self,
        s: &NotifySettings,
        show_ms: u32,
        at: Moment,
        kind: NoticeKind,
        key: &str,
        title: &str,
        detail: &str,
        value: Option<u32>,
    ) -> Result<u32, Refusal> {
        if !kind.enabled(s) {
            return Err(Refusal::Disabled);
        }
        if at.fullscreen && s.fullscreen == FullscreenNotify::Suppress && !kind.urgent() {
            return Err(Refusal::Fullscreen);
        }
        if s.quiet && !kind.urgent() && in_quiet(at.minute, s.quiet_start, s.quiet_end) {
            return Err(Refusal::Quiet);
        }
        self.expire(at.now_ms);
        let until_ms = at.now_ms + show_ms as f64;
        if kind.hud() {
            // replace the visible HUD of the same key in place (a volume drag is one notice)
            if let Some(n) = self.items.iter_mut().find(|n| n.kind == kind) {
                n.value = value;
                n.title = redact(title);
                n.detail = redact(detail);
                n.until_ms = until_ms;
                return Ok(n.id);
            }
        } else {
            if self
                .last_key
                .get(key)
                .is_some_and(|t| at.now_ms - t < DEDUP_MS)
            {
                return Err(Refusal::Duplicate);
            }
            while self.sent.front().is_some_and(|t| at.now_ms - t >= 60_000.0) {
                self.sent.pop_front();
            }
            if self.sent.len() as u32 >= s.per_minute && !kind.urgent() {
                return Err(Refusal::RateLimited);
            }
            self.sent.push_back(at.now_ms);
            self.last_key.insert(key.to_owned(), at.now_ms);
            if self.last_key.len() > 256 {
                let now = at.now_ms;
                self.last_key.retain(|_, t| now - *t < DEDUP_MS);
            }
        }
        self.next = self.next.wrapping_add(1).max(1);
        let n = Notice {
            id: self.next,
            kind,
            title: redact(title),
            detail: redact(detail),
            value: value.map(|v| v.min(100)),
            until_ms,
        };
        if kind.urgent() {
            self.items.push_front(n);
        } else {
            self.items.push_back(n);
        }
        while self.items.len() > QUEUE_MAX {
            self.items.pop_back();
        }
        Ok(self.next)
    }

    pub fn expire(&mut self, now_ms: f64) {
        self.items.retain(|n| n.until_ms > now_ms);
    }

    /// The notice to show now (first in queue), after dropping expired ones. Only the head counts down: a queued
    /// notice gets its full time once it reaches the head.
    pub fn current(&mut self, now_ms: f64) -> Option<&Notice> {
        self.expire(now_ms);
        self.items.front()
    }

    pub fn dismiss(&mut self, id: u32) -> bool {
        let before = self.items.len();
        self.items.retain(|n| n.id != id);
        before != self.items.len()
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    /// Earliest expiry, for the shell's single wake-up timer (no polling).
    pub fn next_expiry(&self) -> Option<f64> {
        self.items.iter().map(|n| n.until_ms).reduce(f64::min)
    }
}
