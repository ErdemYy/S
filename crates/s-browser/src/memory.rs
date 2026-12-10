//! Memory Saver (docs/BROWSER_PERFORMANCE_BUDGET.md §4). Pure decisions; the host carries them out with the engine's
//! real mechanisms and reports a state only after the engine confirmed it:
//! - **sleep** = `ICoreWebView2_3::TrySuspend` on a hidden view (scripts, timers and animations pause, the renderer
//!   process stays; the engine may decline);
//! - **discard** = the engine view is closed; only address and title remain, opening the tab loads the page again;
//! - **low memory** = `MemoryUsageTargetLevel = LOW` for protected background tabs that must keep running (media,
//!   downloads). Never combined with sleep (the WebView2 documentation advises against mixing them).
//!
//! The policy is conservative: unsaved form input and web-app state cannot be detected reliably, so automatic discard
//! is off unless the user chose Maximum Savings or turned it on, and every tab can be kept awake.
use crate::tabs::{Life, TabId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Balanced,
    MaxSavings,
    Performance,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Background {
    /// background tabs run normally until they sleep
    Normal,
    /// background tabs that cannot sleep get the engine's low memory target
    Reduced,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Saver {
    pub mode: Mode,
    pub sleep: bool,
    /// minutes a hidden tab waits before it may sleep
    pub sleep_after_min: u32,
    pub discard: bool,
    /// minutes a hidden tab waits before it may be discarded
    pub discard_after_min: u32,
    /// at most this many tabs keep an engine view (0 = no limit); only applied when discard is on
    pub max_live: u32,
    pub protect_media: bool,
    pub protect_downloads: bool,
    /// hosts never put to sleep or discarded (exact host or a parent domain)
    pub never: Vec<String>,
    pub lazy_restore: bool,
    pub background: Background,
}

impl Saver {
    pub fn preset(mode: Mode) -> Saver {
        let base = Saver {
            mode,
            sleep: true,
            sleep_after_min: 15,
            discard: false,
            discard_after_min: 120,
            max_live: 0,
            protect_media: true,
            protect_downloads: true,
            never: vec![],
            lazy_restore: true,
            background: Background::Reduced,
        };
        match mode {
            Mode::Balanced | Mode::Custom => base,
            Mode::MaxSavings => Saver {
                sleep_after_min: 5,
                discard: true,
                discard_after_min: 30,
                max_live: 6,
                ..base
            },
            Mode::Performance => Saver {
                sleep_after_min: 60,
                background: Background::Normal,
                ..base
            },
        }
    }
    /// Bounds every value; a preset mode keeps the preset's numbers and only the user's lists.
    pub fn sanitized(mut self) -> Saver {
        self.never = self
            .never
            .into_iter()
            .filter_map(|h| host_rule(&h))
            .take(200)
            .collect();
        self.never.sort();
        self.never.dedup();
        if self.mode != Mode::Custom {
            let keep_never = std::mem::take(&mut self.never);
            let lazy = self.lazy_restore;
            self = Saver {
                never: keep_never,
                lazy_restore: lazy,
                ..Saver::preset(self.mode)
            };
        }
        self.sleep_after_min = self.sleep_after_min.clamp(1, 24 * 60);
        self.discard_after_min = self.discard_after_min.clamp(5, 7 * 24 * 60);
        self.max_live = self.max_live.min(100);
        if self.max_live != 0 {
            self.max_live = self.max_live.max(2);
        }
        self
    }
}

/// `Example.COM.` → `example.com`; refuses anything that is not a plain host name.
pub fn host_rule(h: &str) -> Option<String> {
    let h = h.trim().trim_end_matches('.').to_ascii_lowercase();
    let h = h
        .strip_prefix("https://")
        .or_else(|| h.strip_prefix("http://"))
        .unwrap_or(&h)
        .split('/')
        .next()?
        .to_string();
    (!h.is_empty()
        && h.len() <= 253
        && h.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':')))
    .then_some(h)
}

/// What the host knows about a tab when it asks.
#[derive(Debug, Clone, PartialEq)]
pub struct Facts {
    pub id: TabId,
    pub life: Life,
    /// shown now (the active tab or a split pane)
    pub visible: bool,
    pub pinned: bool,
    pub hidden_since_ms: i64,
    pub audible: bool,
    pub capturing: bool,
    pub downloading: bool,
    pub keep_awake: bool,
    /// host of the page
    pub host: String,
    /// devtools window open for this tab
    pub devtools: bool,
    /// web pages only; internal pages have no view to manage
    pub web: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Act {
    Sleep,
    Discard,
    /// protected background tab: engine low memory target (never together with sleep)
    LowMemory,
}

/// Why a tab is left alone (shown next to the tab and in the task manager).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Keep {
    Visible,
    Media,
    Capture,
    Download,
    KeptAwake,
    SiteException,
    DevTools,
    NotWeb,
    TooRecent,
}

fn never_matches(never: &[String], host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    never
        .iter()
        .any(|n| host == *n || host.ends_with(&format!(".{n}")))
}

/// The protection that stops a tab from sleeping, if any. Capture (camera, microphone, screen) always protects.
pub fn protection(s: &Saver, f: &Facts) -> Option<Keep> {
    if !f.web {
        return Some(Keep::NotWeb);
    }
    if f.visible {
        return Some(Keep::Visible);
    }
    if f.capturing {
        return Some(Keep::Capture);
    }
    if f.keep_awake {
        return Some(Keep::KeptAwake);
    }
    if f.devtools {
        return Some(Keep::DevTools);
    }
    if s.protect_media && f.audible {
        return Some(Keep::Media);
    }
    if s.protect_downloads && f.downloading {
        return Some(Keep::Download);
    }
    if never_matches(&s.never, &f.host) {
        return Some(Keep::SiteException);
    }
    None
}

/// The automatic actions due now. Each tab gets at most one action; pinned tabs may sleep but are never discarded
/// automatically.
pub fn decide(s: &Saver, tabs: &[Facts], now_ms: i64) -> Vec<(TabId, Act)> {
    let mut out = vec![];
    let minutes = |f: &Facts| (now_ms - f.hidden_since_ms).max(0) / 60_000;
    for f in tabs {
        match protection(s, f) {
            Some(Keep::Media | Keep::Download)
                if s.background == Background::Reduced && matches!(f.life, Life::Background) =>
            {
                out.push((f.id, Act::LowMemory));
            }
            Some(_) => {}
            None => match f.life {
                Life::Background | Life::Sleeping
                    if s.discard && !f.pinned && minutes(f) >= s.discard_after_min as i64 =>
                {
                    out.push((f.id, Act::Discard));
                }
                Life::Background if s.sleep && minutes(f) >= s.sleep_after_min as i64 => {
                    out.push((f.id, Act::Sleep));
                }
                _ => {}
            },
        }
    }
    // tab limit: discard the least recently shown unprotected tabs beyond `max_live`
    if s.discard && s.max_live > 0 {
        let planned: Vec<TabId> = out
            .iter()
            .filter(|(_, a)| *a == Act::Discard)
            .map(|(i, _)| *i)
            .collect();
        let live: Vec<&Facts> = tabs
            .iter()
            .filter(|f| f.life.has_view() && !planned.contains(&f.id))
            .collect();
        let excess = live.len().saturating_sub(s.max_live as usize);
        if excess > 0 {
            let mut cands: Vec<&&Facts> = live
                .iter()
                .filter(|f| !f.pinned && protection(s, f).is_none())
                .collect();
            cands.sort_by_key(|f| f.hidden_since_ms);
            for f in cands.into_iter().take(excess) {
                out.retain(|(i, _)| *i != f.id);
                out.push((f.id, Act::Discard));
            }
        }
    }
    out
}

/// Whether the user's manual "sleep this tab" may run, and why not.
pub fn manual_sleep(s: &Saver, f: &Facts) -> Result<(), Keep> {
    match protection(s, f) {
        // the user's own choice overrides the media/download/site protections, never capture or visibility
        Some(k @ (Keep::Visible | Keep::Capture | Keep::NotWeb)) => Err(k),
        _ if !matches!(f.life, Life::Background) => Err(Keep::TooRecent),
        _ => Ok(()),
    }
}
