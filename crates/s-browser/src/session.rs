//! Saved session and crash-loop guard. Written atomically (temporary file + rename) so a crash never leaves half a
//! session. Private windows write nothing. Restoring recreates tab records only: the active tab loads, every other tab
//! stays discarded until it is opened (lazy restore). Unsaved form input and page state are not restored.
use crate::tabs::{Life, Tabs};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const MAX_SAVED: usize = 300;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SavedTab {
    pub url: String,
    pub title: String,
    pub pinned: bool,
    /// index into `groups`
    pub group: Option<usize>,
    pub space: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SavedGroup {
    pub name: String,
    pub color: String,
    pub collapsed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TabLayout {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Snapshot {
    pub version: u32,
    pub tabs: Vec<SavedTab>,
    pub groups: Vec<SavedGroup>,
    pub active: Option<usize>,
    pub layout: TabLayout,
    pub sidebar_collapsed: bool,
    /// window rectangle in screen pixels (x, y, w, h)
    pub window: Option<(i32, i32, i32, i32)>,
    pub maximized: bool,
    pub space: Option<i64>,
    pub saved_ms: i64,
}

fn restorable(url: &str) -> bool {
    url.len() <= crate::addr::MAX_URL
        && (matches!(crate::addr::nav_policy(url), crate::addr::Nav::Allow)
            && url.starts_with("http")
            || crate::addr::internal_page(url).is_some())
}

impl Snapshot {
    pub fn capture(
        t: &Tabs,
        layout: TabLayout,
        sidebar_collapsed: bool,
        window: Option<(i32, i32, i32, i32)>,
        maximized: bool,
        space: Option<i64>,
    ) -> Snapshot {
        let groups: Vec<SavedGroup> = t
            .groups
            .iter()
            .map(|g| SavedGroup {
                name: g.name.clone(),
                color: g.color.clone(),
                collapsed: g.collapsed,
            })
            .collect();
        let mut tabs = vec![];
        let mut active = None;
        for tab in t.tabs.iter().filter(|x| restorable(&x.url)).take(MAX_SAVED) {
            if t.active == Some(tab.id) {
                active = Some(tabs.len());
            }
            tabs.push(SavedTab {
                url: tab.url.clone(),
                title: tab.title.clone(),
                pinned: tab.pinned,
                group: tab
                    .group
                    .and_then(|g| t.groups.iter().position(|x| x.id == g)),
                space: tab.space,
            });
        }
        Snapshot {
            version: 1,
            tabs,
            groups,
            active,
            layout,
            sidebar_collapsed,
            window,
            maximized,
            space,
            saved_ms: crate::now_ms(),
        }
    }

    /// Drops anything that is not a restorable address; bounds every list.
    pub fn sanitized(mut self) -> Option<Snapshot> {
        if self.version != 1 {
            return None;
        }
        self.groups.truncate(crate::tabs::MAX_GROUPS);
        let ng = self.groups.len();
        let active_url = self
            .active
            .and_then(|i| self.tabs.get(i))
            .map(|t| t.url.clone());
        self.tabs.retain(|t| restorable(&t.url));
        self.tabs.truncate(MAX_SAVED);
        for t in &mut self.tabs {
            t.title = crate::clean_text(&t.title, 300);
            t.group = t.group.filter(|g| *g < ng);
        }
        self.active = active_url
            .and_then(|u| self.tabs.iter().position(|t| t.url == u))
            .or((!self.tabs.is_empty()).then_some(0));
        if let Some((x, y, w, h)) = self.window
            && (w < 200 || h < 150 || w > 20000 || h > 20000 || x.abs() > 50000 || y.abs() > 50000)
        {
            self.window = None;
        }
        Some(self)
    }

    /// Rebuilds the tab list. Every tab starts discarded and unloaded; `skip` leaves one saved tab out (the tab
    /// that was active when the browser crashed repeatedly).
    pub fn restore(&self, skip: Option<usize>) -> Tabs {
        let mut t = Tabs::new();
        // groups are created on first use: an empty group is dropped by the tab model
        let mut gids: Vec<Option<u32>> = vec![None; self.groups.len()];
        let mut active = None;
        for (i, s) in self.tabs.iter().enumerate() {
            if Some(i) == skip {
                continue;
            }
            let Ok(id) = t.open(&s.url, &s.title, None) else {
                break;
            };
            if s.pinned {
                let _ = t.set_pinned(id, true);
            } else if let Some(gi) = s.group.filter(|g| *g < gids.len()) {
                let g = *gids[gi].get_or_insert_with(|| {
                    let sg = &self.groups[gi];
                    t.restore_group(&sg.name, &sg.color, sg.collapsed)
                });
                let _ = t.set_group(id, Some(g));
            }
            if let Some(x) = t.get_mut(id) {
                x.space = s.space;
                x.life = Life::Discarded;
            }
            if Some(i) == self.active {
                active = Some(id);
            }
        }
        t.prune_groups();
        if let Some(a) = active.or_else(|| t.tabs.first().map(|x| x.id)) {
            let _ = t.activate(a);
        }
        t
    }
}

/// Crash-loop guard, stored next to the session.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Guard {
    /// set at start, cleared on a normal exit
    pub running: bool,
    /// starts in a row that did not end normally
    pub unclean: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Recovery {
    /// the last run ended normally
    Clean,
    /// the last run did not end normally: offer to restore
    Crashed,
    /// two or more runs in a row did not end normally: start without restoring and offer to restore without the
    /// tab that was active
    Loop,
}

impl Guard {
    /// Call once at start; returns what happened last time and the guard to store now.
    pub fn start(prev: Option<Guard>) -> (Recovery, Guard) {
        let p = prev.unwrap_or_default();
        let unclean = if p.running { p.unclean + 1 } else { 0 };
        let r = match unclean {
            0 => Recovery::Clean,
            1 => Recovery::Crashed,
            _ => Recovery::Loop,
        };
        (
            r,
            Guard {
                running: true,
                unclean,
            },
        )
    }
    pub fn clean_exit() -> Guard {
        Guard {
            running: false,
            unclean: 0,
        }
    }
}

/// Writes `bytes` to `path` through a temporary sibling and a rename.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

/// Reads a JSON file of at most `max` bytes; anything unreadable or malformed is `None`.
pub fn read_json<T: for<'de> Deserialize<'de>>(path: &Path, max: u64) -> Option<T> {
    let m = std::fs::metadata(path).ok()?;
    if m.len() > max {
        return None;
    }
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}
