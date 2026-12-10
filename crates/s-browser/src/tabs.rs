//! The tab model of one browser window: order, pinning, groups, Spaces, recently closed tabs and the lifecycle state
//! Memory Saver works on. The host owns the engine objects; this only records what exists and in which order.
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub type TabId = u32;
pub const MAX_TABS: usize = 500;
pub const MAX_CLOSED: usize = 25;
pub const MAX_GROUPS: usize = 64;

/// Lifecycle of a tab's web content (docs/BROWSER_ARCHITECTURE.md §6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Life {
    /// visible, the engine view exists
    Active,
    /// hidden, the engine view exists and runs
    Background,
    /// hidden and suspended by the engine (`TrySuspend` succeeded): scripts and timers paused, process kept
    Sleeping,
    /// no engine view: only the address and title are kept; opening it loads the page again
    Discarded,
    /// a view is being created for a discarded tab
    Restoring,
    /// the page's renderer process ended unexpectedly
    Crashed,
}
impl Life {
    pub fn has_view(self) -> bool {
        matches!(
            self,
            Life::Active | Life::Background | Life::Sleeping | Life::Crashed
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tab {
    pub id: TabId,
    pub url: String,
    pub title: String,
    pub life: Life,
    pub pinned: bool,
    pub group: Option<u32>,
    pub space: Option<i64>,
    pub muted: bool,
    pub audible: bool,
    /// camera, microphone or screen capture is in use
    pub capturing: bool,
    pub downloading: u32,
    /// the user said "never put this tab to sleep"
    pub keep_awake: bool,
    pub loading: bool,
    pub last_active_ms: i64,
    /// the page was loaded at least once in this session (a lazily restored tab has not)
    pub loaded: bool,
    pub crashes: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: u32,
    pub name: String,
    /// one of the token colour names; validated by the caller
    pub color: String,
    pub collapsed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Closed {
    pub url: String,
    pub title: String,
    pub index: usize,
    pub pinned: bool,
    pub group: Option<u32>,
    pub space: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tabs {
    pub tabs: Vec<Tab>,
    pub active: Option<TabId>,
    pub groups: Vec<Group>,
    #[serde(skip)]
    pub closed: VecDeque<Closed>,
    /// most recently used first (for "back to the last tab")
    #[serde(skip)]
    mru: Vec<TabId>,
    #[serde(skip)]
    next_id: TabId,
    #[serde(skip)]
    next_group: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabError {
    Limit,
    NotFound,
}

impl Tabs {
    pub fn new() -> Tabs {
        Tabs {
            next_id: 1,
            next_group: 1,
            ..Default::default()
        }
    }
    pub fn get(&self, id: TabId) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == id)
    }
    pub fn get_mut(&mut self, id: TabId) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }
    pub fn index(&self, id: TabId) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }
    fn pinned_count(&self) -> usize {
        self.tabs.iter().take_while(|t| t.pinned).count()
    }

    /// A new tab record. `after` places it right of that tab (links opened from a page), otherwise at the end.
    /// The record starts `Discarded` and unloaded: the host creates an engine view only when it is shown.
    pub fn open(
        &mut self,
        url: &str,
        title: &str,
        after: Option<TabId>,
    ) -> Result<TabId, TabError> {
        if self.tabs.len() >= MAX_TABS {
            return Err(TabError::Limit);
        }
        let id = self.next_id;
        self.next_id += 1;
        let t = Tab {
            id,
            url: url.to_string(),
            title: crate::clean_text(title, 300),
            life: Life::Discarded,
            pinned: false,
            group: None,
            space: None,
            muted: false,
            audible: false,
            capturing: false,
            downloading: 0,
            keep_awake: false,
            loading: false,
            last_active_ms: crate::now_ms(),
            loaded: false,
            crashes: 0,
        };
        let at = after
            .and_then(|a| self.index(a))
            .map_or(self.tabs.len(), |i| (i + 1).max(self.pinned_count()));
        let group = after.and_then(|a| self.get(a)).and_then(|t| t.group);
        let space = after.and_then(|a| self.get(a)).and_then(|t| t.space);
        self.tabs.insert(at, Tab { group, space, ..t });
        Ok(id)
    }

    /// Makes `id` the visible tab; returns the previously active one.
    pub fn activate(&mut self, id: TabId) -> Result<Option<TabId>, TabError> {
        if self.get(id).is_none() {
            return Err(TabError::NotFound);
        }
        let prev = self.active.replace(id);
        self.mru.retain(|x| *x != id);
        self.mru.insert(0, id);
        self.mru.truncate(MAX_TABS);
        if let Some(t) = self.get_mut(id) {
            t.last_active_ms = crate::now_ms();
            if let Some(g) = t.group
                && let Some(gr) = self.groups.iter_mut().find(|x| x.id == g)
            {
                gr.collapsed = false;
            }
        }
        Ok(prev.filter(|p| *p != id))
    }

    /// Removes the tab and remembers it for "reopen closed tab". Returns the tab to show next if it was active.
    pub fn close(&mut self, id: TabId, remember: bool) -> Result<Option<TabId>, TabError> {
        let i = self.index(id).ok_or(TabError::NotFound)?;
        let t = self.tabs.remove(i);
        if remember && t.url.starts_with("http") {
            self.closed.push_front(Closed {
                url: t.url,
                title: t.title,
                index: i,
                pinned: t.pinned,
                group: t.group,
                space: t.space,
            });
            self.closed.truncate(MAX_CLOSED);
        }
        self.mru.retain(|x| *x != id);
        self.drop_empty_groups();
        if self.active != Some(id) {
            return Ok(None);
        }
        self.active = None;
        // the most recently used remaining tab, else the neighbour
        let next = self.mru.first().copied().or_else(|| {
            self.tabs
                .get(i.min(self.tabs.len().saturating_sub(1)))
                .map(|t| t.id)
        });
        Ok(next)
    }

    /// Reopens the last closed tab at its old position. Returns its new id.
    pub fn reopen(&mut self) -> Result<Option<TabId>, TabError> {
        let Some(c) = self.closed.pop_front() else {
            return Ok(None);
        };
        let id = self.open(&c.url, &c.title, None)?;
        let i = self.index(id).ok_or(TabError::NotFound)?;
        let mut t = self.tabs.remove(i);
        t.pinned = c.pinned;
        t.group = c.group.filter(|g| self.groups.iter().any(|x| x.id == *g));
        t.space = c.space;
        let at = if t.pinned {
            c.index.min(self.pinned_count())
        } else {
            c.index.clamp(self.pinned_count(), self.tabs.len())
        };
        self.tabs.insert(at, t);
        Ok(Some(id))
    }

    pub fn duplicate(&mut self, id: TabId) -> Result<TabId, TabError> {
        let t = self.get(id).ok_or(TabError::NotFound)?.clone();
        let n = self.open(&t.url, &t.title, Some(id))?;
        if let Some(x) = self.get_mut(n) {
            x.space = t.space;
        }
        Ok(n)
    }

    /// Moves a tab to display position `to`; pinned tabs stay before unpinned ones.
    pub fn move_to(&mut self, id: TabId, to: usize) -> Result<(), TabError> {
        let i = self.index(id).ok_or(TabError::NotFound)?;
        let t = self.tabs.remove(i);
        let p = self.pinned_count();
        let to = if t.pinned {
            to.min(p)
        } else {
            to.clamp(p, self.tabs.len())
        };
        self.tabs.insert(to, t);
        Ok(())
    }

    pub fn set_pinned(&mut self, id: TabId, pinned: bool) -> Result<(), TabError> {
        let i = self.index(id).ok_or(TabError::NotFound)?;
        let mut t = self.tabs.remove(i);
        t.pinned = pinned;
        if pinned {
            t.group = None;
        }
        let p = self.pinned_count();
        self.tabs.insert(p, t);
        self.drop_empty_groups();
        Ok(())
    }

    /// Ids of the tabs "close other tabs" removes (pinned tabs stay).
    pub fn others(&self, id: TabId) -> Vec<TabId> {
        self.tabs
            .iter()
            .filter(|t| t.id != id && !t.pinned)
            .map(|t| t.id)
            .collect()
    }
    /// Ids right of `id` (pinned tabs stay).
    pub fn right_of(&self, id: TabId) -> Vec<TabId> {
        let Some(i) = self.index(id) else {
            return vec![];
        };
        self.tabs[i + 1..]
            .iter()
            .filter(|t| !t.pinned)
            .map(|t| t.id)
            .collect()
    }

    /// The tab used before the current one (Ctrl+Tab MRU / "son sekmeye dön").
    pub fn last_used(&self) -> Option<TabId> {
        self.mru.iter().copied().find(|x| Some(*x) != self.active)
    }
    /// Next or previous tab in display order, wrapping around (Ctrl+Tab / Ctrl+Shift+Tab).
    pub fn cycle(&self, forward: bool) -> Option<TabId> {
        let n = self.tabs.len();
        if n == 0 {
            return None;
        }
        let i = self.active.and_then(|a| self.index(a)).unwrap_or(0);
        let j = if forward {
            (i + 1) % n
        } else {
            (i + n - 1) % n
        };
        Some(self.tabs[j].id)
    }

    /// Case-insensitive search in title and address.
    pub fn search(&self, q: &str) -> Vec<TabId> {
        let q = q.trim().to_lowercase();
        if q.is_empty() {
            return self.tabs.iter().map(|t| t.id).collect();
        }
        self.tabs
            .iter()
            .filter(|t| t.title.to_lowercase().contains(&q) || t.url.to_lowercase().contains(&q))
            .map(|t| t.id)
            .collect()
    }

    // ── groups ──

    pub fn group_new(&mut self, ids: &[TabId], name: &str, color: &str) -> Result<u32, TabError> {
        if self.groups.len() >= MAX_GROUPS {
            return Err(TabError::Limit);
        }
        if ids.is_empty() || ids.iter().any(|i| self.get(*i).is_none()) {
            return Err(TabError::NotFound);
        }
        let id = self.next_group;
        self.next_group += 1;
        self.groups.push(Group {
            id,
            name: crate::clean_text(name, 60),
            color: color.to_string(),
            collapsed: false,
        });
        for t in ids {
            self.set_group(*t, Some(id))?;
        }
        Ok(id)
    }
    /// Puts a tab into a group (tabs of a group stay next to each other) or takes it out.
    pub fn set_group(&mut self, id: TabId, group: Option<u32>) -> Result<(), TabError> {
        if group.is_some_and(|g| !self.groups.iter().any(|x| x.id == g)) {
            return Err(TabError::NotFound);
        }
        let i = self.index(id).ok_or(TabError::NotFound)?;
        let mut t = self.tabs.remove(i);
        if t.pinned && group.is_some() {
            t.pinned = false;
        }
        t.group = group;
        let at = match group {
            Some(g) => self
                .tabs
                .iter()
                .rposition(|x| x.group == Some(g))
                .map_or(self.tabs.len(), |p| p + 1),
            None => i.min(self.tabs.len()),
        };
        let at = at.max(self.pinned_count());
        self.tabs.insert(at, t);
        self.drop_empty_groups();
        Ok(())
    }
    pub fn group_rename(
        &mut self,
        g: u32,
        name: &str,
        color: Option<&str>,
    ) -> Result<(), TabError> {
        let gr = self
            .groups
            .iter_mut()
            .find(|x| x.id == g)
            .ok_or(TabError::NotFound)?;
        gr.name = crate::clean_text(name, 60);
        if let Some(c) = color {
            gr.color = c.to_string();
        }
        Ok(())
    }
    pub fn group_collapse(&mut self, g: u32, collapsed: bool) -> Result<(), TabError> {
        let gr = self
            .groups
            .iter_mut()
            .find(|x| x.id == g)
            .ok_or(TabError::NotFound)?;
        gr.collapsed = collapsed;
        Ok(())
    }
    pub fn ungroup(&mut self, g: u32) {
        for t in self.tabs.iter_mut().filter(|t| t.group == Some(g)) {
            t.group = None;
        }
        self.groups.retain(|x| x.id != g);
    }
    fn drop_empty_groups(&mut self) {
        let used: Vec<u32> = self.tabs.iter().filter_map(|t| t.group).collect();
        self.groups.retain(|g| used.contains(&g.id));
    }
    /// For session restore: recreate a group with its saved attributes.
    pub fn restore_group(&mut self, name: &str, color: &str, collapsed: bool) -> u32 {
        let id = self.next_group;
        self.next_group += 1;
        self.groups.push(Group {
            id,
            name: crate::clean_text(name, 60),
            color: color.to_string(),
            collapsed,
        });
        id
    }
    /// Groups are dropped once empty; a restored group gets its tabs right after creation.
    pub fn prune_groups(&mut self) {
        self.drop_empty_groups();
    }
}
