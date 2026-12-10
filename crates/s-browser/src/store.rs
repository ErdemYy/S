//! The browser's own SQLite file (`<browser data>\browser.db`), separate from S's database and from the engine's
//! profile folders. Holds only what S Browser itself records: history, bookmarks, new-tab favorites, download list,
//! site permission decisions, Project Spaces, profiles, settings. Cookies, passwords, site storage and cache stay in
//! the engine's profile folders and are never copied here. Every list is per profile and bounded.
use crate::perm::{Decision, Kind};
use crate::settings::Settings;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const MAX_HISTORY: i64 = 200_000;
pub const MAX_BOOKMARKS: i64 = 50_000;
pub const MAX_TILES: i64 = 24;
pub const MAX_SPACES: i64 = 64;
pub const MAX_LINKS: i64 = 500;
pub const MAX_DOWNLOADS: i64 = 2_000;
pub const MAX_PROFILES: i64 = 12;

#[derive(Debug)]
pub enum StoreError {
    Db(rusqlite::Error),
    Invalid(&'static str),
    NotFound,
    Limit,
}
impl From<rusqlite::Error> for StoreError {
    fn from(e: rusqlite::Error) -> Self {
        StoreError::Db(e)
    }
}
impl StoreError {
    pub fn key(&self) -> &'static str {
        match self {
            StoreError::Db(_) => "brw.err.store",
            StoreError::Invalid(k) => k,
            StoreError::NotFound => "brw.err.notFound",
            StoreError::Limit => "brw.err.limit",
        }
    }
}
type R<T> = Result<T, StoreError>;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Visit {
    pub id: i64,
    pub url: String,
    pub title: String,
    pub at: i64,
    pub space: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bookmark {
    pub id: i64,
    pub parent: Option<i64>,
    pub folder: bool,
    pub title: String,
    pub url: String,
    pub pos: i64,
    pub bar: bool,
    pub space: Option<i64>,
    pub created: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tile {
    pub id: i64,
    pub title: String,
    pub url: String,
    pub pos: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    pub id: i64,
    pub origin: String,
    pub file: String,
    pub path: String,
    pub state: String,
    pub received: i64,
    pub total: Option<i64>,
    pub started: i64,
    pub ended: Option<i64>,
    pub risk: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SitePerm {
    pub origin: String,
    pub kind: Kind,
    pub decision: Decision,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Space {
    pub id: i64,
    pub name: String,
    pub color: String,
    pub icon: String,
    /// an S project the user linked explicitly (id and the name S reported at that time)
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    /// a real browser profile used when the Space is opened in its own window; `None` = visual grouping only (no
    /// separate cookies or logins)
    pub profile: Option<String>,
    pub pos: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceLink {
    pub id: i64,
    pub space: i64,
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub name: String,
    pub label: String,
    pub color: String,
    pub created: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub url: String,
    pub title: String,
    pub bookmark: bool,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS meta(k TEXT PRIMARY KEY, v TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS history(id INTEGER PRIMARY KEY, profile TEXT NOT NULL, url TEXT NOT NULL, title TEXT NOT NULL, at INTEGER NOT NULL, space INTEGER);
CREATE INDEX IF NOT EXISTS history_at ON history(profile, at);
CREATE INDEX IF NOT EXISTS history_url ON history(profile, url);
CREATE TABLE IF NOT EXISTS bookmarks(id INTEGER PRIMARY KEY, profile TEXT NOT NULL, parent INTEGER, folder INTEGER NOT NULL, title TEXT NOT NULL, url TEXT NOT NULL, pos INTEGER NOT NULL, bar INTEGER NOT NULL DEFAULT 0, space INTEGER, created INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS bookmarks_parent ON bookmarks(profile, parent, pos);
CREATE TABLE IF NOT EXISTS tiles(id INTEGER PRIMARY KEY, profile TEXT NOT NULL, title TEXT NOT NULL, url TEXT NOT NULL, pos INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS downloads(id INTEGER PRIMARY KEY, profile TEXT NOT NULL, origin TEXT NOT NULL, file TEXT NOT NULL, path TEXT NOT NULL, state TEXT NOT NULL, received INTEGER NOT NULL, total INTEGER, started INTEGER NOT NULL, ended INTEGER, risk TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS perms(profile TEXT NOT NULL, origin TEXT NOT NULL, kind TEXT NOT NULL, decision TEXT NOT NULL, PRIMARY KEY(profile, origin, kind));
CREATE TABLE IF NOT EXISTS spaces(id INTEGER PRIMARY KEY, profile TEXT NOT NULL, name TEXT NOT NULL, color TEXT NOT NULL, icon TEXT NOT NULL, project_id TEXT, project_name TEXT, space_profile TEXT, pos INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS space_links(id INTEGER PRIMARY KEY, space INTEGER NOT NULL, title TEXT NOT NULL, url TEXT NOT NULL, pos INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS profiles(name TEXT PRIMARY KEY, label TEXT NOT NULL, color TEXT NOT NULL, created INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS notes(profile TEXT PRIMARY KEY, text TEXT NOT NULL);
";

pub const COLORS: [&str; 8] = [
    "orange", "slate", "green", "blue", "violet", "red", "amber", "teal",
];
pub fn valid_color(c: &str) -> bool {
    COLORS.contains(&c)
}
/// Profile folder names: lower-case letters, digits and `-`, 1–32 characters.
pub fn valid_profile(n: &str) -> bool {
    (1..=32).contains(&n.len())
        && n.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !n.starts_with('-')
}
fn web_url(u: &str) -> bool {
    u.len() <= crate::addr::MAX_URL && crate::addr::origin(u).is_some()
}
fn text(s: &str, max: usize) -> String {
    crate::clean_text(s, max)
}

pub struct Store {
    db: Connection,
    profile: String,
}

impl Store {
    /// Opens (creates) the store for one profile. `default` always exists.
    pub fn open(path: &Path, profile: &str) -> R<Store> {
        if !valid_profile(profile) {
            return Err(StoreError::Invalid("brw.err.profile"));
        }
        let db = Connection::open(path)?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "foreign_keys", "ON")?;
        db.busy_timeout(std::time::Duration::from_secs(3))?;
        db.execute_batch(SCHEMA)?;
        db.execute("INSERT OR IGNORE INTO meta(k, v) VALUES('schema', '1')", [])?;
        db.execute(
            "INSERT OR IGNORE INTO profiles(name, label, color, created) VALUES('default', '', 'orange', ?1)",
            [crate::now_ms()],
        )?;
        Ok(Store {
            db,
            profile: profile.to_string(),
        })
    }
    pub fn in_memory(profile: &str) -> R<Store> {
        Store::open(Path::new(":memory:"), profile)
    }
    pub fn profile(&self) -> &str {
        &self.profile
    }

    // ── settings (shared by all profiles) ──

    pub fn settings(&self) -> Settings {
        self.db
            .query_row("SELECT v FROM meta WHERE k = 'settings'", [], |r| {
                r.get::<_, String>(0)
            })
            .optional()
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .map(Settings::sanitized)
            .unwrap_or_default()
    }
    pub fn set_settings(&self, s: &Settings) -> R<Settings> {
        let s = s.clone().sanitized();
        let j = serde_json::to_string(&s).map_err(|_| StoreError::Invalid("brw.err.settings"))?;
        self.db.execute(
            "INSERT INTO meta(k, v) VALUES('settings', ?1) ON CONFLICT(k) DO UPDATE SET v = excluded.v",
            [j],
        )?;
        Ok(s)
    }

    // ── history ──

    /// Records a visit (address already redacted by the caller). Consecutive visits of the same address within a
    /// minute update the title instead of adding a row.
    pub fn add_visit(&self, url: &str, title: &str, space: Option<i64>) -> R<()> {
        if !web_url(url) {
            return Err(StoreError::Invalid("brw.err.url"));
        }
        let now = crate::now_ms();
        let recent: Option<i64> = self
            .db
            .query_row(
                "SELECT id FROM history WHERE profile = ?1 AND url = ?2 AND at > ?3 ORDER BY at DESC LIMIT 1",
                params![self.profile, url, now - 60_000],
                |r| r.get(0),
            )
            .optional()?;
        match recent {
            Some(id) => {
                self.db.execute(
                    "UPDATE history SET title = ?1, at = ?2 WHERE id = ?3",
                    params![text(title, 300), now, id],
                )?;
            }
            None => {
                self.db.execute(
                    "INSERT INTO history(profile, url, title, at, space) VALUES(?1, ?2, ?3, ?4, ?5)",
                    params![self.profile, url, text(title, 300), now, space],
                )?;
                let n: i64 = self.db.query_row(
                    "SELECT COUNT(*) FROM history WHERE profile = ?1",
                    [&self.profile],
                    |r| r.get(0),
                )?;
                if n > MAX_HISTORY {
                    self.db.execute(
                        "DELETE FROM history WHERE id IN (SELECT id FROM history WHERE profile = ?1 ORDER BY at ASC LIMIT ?2)",
                        params![self.profile, n - MAX_HISTORY],
                    )?;
                }
            }
        }
        Ok(())
    }
    pub fn set_visit_title(&self, url: &str, title: &str) -> R<()> {
        self.db.execute(
            "UPDATE history SET title = ?1 WHERE id = (SELECT id FROM history WHERE profile = ?2 AND url = ?3 ORDER BY at DESC LIMIT 1)",
            params![text(title, 300), self.profile, url],
        )?;
        Ok(())
    }
    /// Newest first; `q` matches title or address; `from..to` in ms (inclusive start, exclusive end).
    pub fn history(
        &self,
        q: &str,
        from: Option<i64>,
        to: Option<i64>,
        limit: u32,
        offset: u32,
    ) -> R<Vec<Visit>> {
        let like = format!("%{}%", q.trim().replace(['%', '_'], ""));
        let mut st = self.db.prepare(
            "SELECT id, url, title, at, space FROM history WHERE profile = ?1 AND (url LIKE ?2 OR title LIKE ?2) AND at >= ?3 AND at < ?4 ORDER BY at DESC LIMIT ?5 OFFSET ?6",
        )?;
        let rows = st.query_map(
            params![
                self.profile,
                like,
                from.unwrap_or(0),
                to.unwrap_or(i64::MAX),
                limit.min(500),
                offset
            ],
            |r| {
                Ok(Visit {
                    id: r.get(0)?,
                    url: r.get(1)?,
                    title: r.get(2)?,
                    at: r.get(3)?,
                    space: r.get(4)?,
                })
            },
        )?;
        Ok(rows.filter_map(Result::ok).collect())
    }
    pub fn delete_visit(&self, id: i64) -> R<()> {
        let n = self.db.execute(
            "DELETE FROM history WHERE id = ?1 AND profile = ?2",
            params![id, self.profile],
        )?;
        if n == 0 {
            Err(StoreError::NotFound)
        } else {
            Ok(())
        }
    }
    /// Removes visits in `from..to` (ms); returns how many.
    pub fn clear_history(&self, from: i64, to: i64) -> R<usize> {
        Ok(self.db.execute(
            "DELETE FROM history WHERE profile = ?1 AND at >= ?2 AND at < ?3",
            params![self.profile, from, to],
        )?)
    }
    pub fn prune_history(&self, days: u32) -> R<usize> {
        let cut = crate::now_ms() - i64::from(days) * 86_400_000;
        self.clear_history(0, cut)
    }
    pub fn history_count(&self) -> R<i64> {
        Ok(self.db.query_row(
            "SELECT COUNT(*) FROM history WHERE profile = ?1",
            [&self.profile],
            |r| r.get(0),
        )?)
    }

    /// Local suggestions only: bookmarks first, then frequently visited history. Nothing leaves the computer.
    pub fn suggest(&self, input: &str, limit: usize) -> R<Vec<Suggestion>> {
        let q = input.trim().to_lowercase().replace(['%', '_'], "");
        if q.is_empty() {
            return Ok(vec![]);
        }
        let like = format!("%{q}%");
        let mut out: Vec<Suggestion> = vec![];
        let mut st = self.db.prepare(
            "SELECT url, title FROM bookmarks WHERE profile = ?1 AND folder = 0 AND (lower(url) LIKE ?2 OR lower(title) LIKE ?2) LIMIT ?3",
        )?;
        for r in st
            .query_map(params![self.profile, like, limit as i64], |r| {
                Ok(Suggestion {
                    url: r.get(0)?,
                    title: r.get(1)?,
                    bookmark: true,
                })
            })?
            .flatten()
        {
            out.push(r);
        }
        let mut st = self.db.prepare(
            "SELECT url, MAX(title), COUNT(*) AS n FROM history WHERE profile = ?1 AND (lower(url) LIKE ?2 OR lower(title) LIKE ?2) GROUP BY url ORDER BY n DESC, MAX(at) DESC LIMIT ?3",
        )?;
        for r in st
            .query_map(params![self.profile, like, limit as i64], |r| {
                Ok(Suggestion {
                    url: r.get(0)?,
                    title: r.get(1)?,
                    bookmark: false,
                })
            })?
            .flatten()
        {
            if !out.iter().any(|x| x.url == r.url) {
                out.push(r);
            }
        }
        out.truncate(limit);
        Ok(out)
    }

    // ── bookmarks ──

    fn bm_count(&self) -> R<i64> {
        Ok(self.db.query_row(
            "SELECT COUNT(*) FROM bookmarks WHERE profile = ?1",
            [&self.profile],
            |r| r.get(0),
        )?)
    }
    fn check_parent(&self, parent: Option<i64>) -> R<()> {
        if let Some(p) = parent {
            let ok: bool = self.db.query_row(
                "SELECT COUNT(*) > 0 FROM bookmarks WHERE id = ?1 AND profile = ?2 AND folder = 1",
                params![p, self.profile],
                |r| r.get(0),
            )?;
            if !ok {
                return Err(StoreError::NotFound);
            }
        }
        Ok(())
    }
    fn next_pos(&self, parent: Option<i64>) -> R<i64> {
        Ok(self.db.query_row(
            "SELECT COALESCE(MAX(pos), -1) + 1 FROM bookmarks WHERE profile = ?1 AND parent IS ?2",
            params![self.profile, parent],
            |r| r.get(0),
        )?)
    }
    pub fn bm_add(
        &self,
        parent: Option<i64>,
        title: &str,
        url: &str,
        space: Option<i64>,
    ) -> R<i64> {
        if !web_url(url) {
            return Err(StoreError::Invalid("brw.err.url"));
        }
        if self.bm_count()? >= MAX_BOOKMARKS {
            return Err(StoreError::Limit);
        }
        self.check_parent(parent)?;
        let pos = self.next_pos(parent)?;
        let t = text(title, 300);
        self.db.execute(
            "INSERT INTO bookmarks(profile, parent, folder, title, url, pos, bar, space, created) VALUES(?1, ?2, 0, ?3, ?4, ?5, 0, ?6, ?7)",
            params![self.profile, parent, if t.is_empty() { url.to_string() } else { t }, url, pos, space, crate::now_ms()],
        )?;
        Ok(self.db.last_insert_rowid())
    }
    pub fn bm_folder(&self, parent: Option<i64>, title: &str) -> R<i64> {
        let t = text(title, 120);
        if t.is_empty() {
            return Err(StoreError::Invalid("brw.err.name"));
        }
        if self.bm_count()? >= MAX_BOOKMARKS {
            return Err(StoreError::Limit);
        }
        self.check_parent(parent)?;
        let pos = self.next_pos(parent)?;
        self.db.execute(
            "INSERT INTO bookmarks(profile, parent, folder, title, url, pos, bar, space, created) VALUES(?1, ?2, 1, ?3, '', ?4, 0, NULL, ?5)",
            params![self.profile, parent, t, pos, crate::now_ms()],
        )?;
        Ok(self.db.last_insert_rowid())
    }
    pub fn bm_get(&self, id: i64) -> R<Bookmark> {
        self.db
            .query_row(
                "SELECT id, parent, folder, title, url, pos, bar, space, created FROM bookmarks WHERE id = ?1 AND profile = ?2",
                params![id, self.profile],
                row_bm,
            )
            .optional()?
            .ok_or(StoreError::NotFound)
    }
    pub fn bm_update(&self, id: i64, title: &str, url: Option<&str>) -> R<()> {
        let b = self.bm_get(id)?;
        if let Some(u) = url
            && (b.folder || !web_url(u))
        {
            return Err(StoreError::Invalid("brw.err.url"));
        }
        let t = text(title, 300);
        if t.is_empty() {
            return Err(StoreError::Invalid("brw.err.name"));
        }
        self.db.execute(
            "UPDATE bookmarks SET title = ?1, url = ?2 WHERE id = ?3",
            params![t, url.unwrap_or(&b.url), id],
        )?;
        Ok(())
    }
    pub fn bm_set_bar(&self, id: i64, bar: bool) -> R<()> {
        self.bm_get(id)?;
        self.db.execute(
            "UPDATE bookmarks SET bar = ?1 WHERE id = ?2",
            params![bar, id],
        )?;
        Ok(())
    }
    pub fn bm_set_space(&self, id: i64, space: Option<i64>) -> R<()> {
        self.bm_get(id)?;
        if let Some(s) = space {
            self.space(s)?;
        }
        self.db.execute(
            "UPDATE bookmarks SET space = ?1 WHERE id = ?2",
            params![space, id],
        )?;
        Ok(())
    }
    /// Deletes a bookmark, or a folder with everything inside it. Returns the number of removed rows.
    pub fn bm_delete(&self, id: i64) -> R<usize> {
        self.bm_get(id)?;
        let n = self.db.execute(
            "WITH RECURSIVE sub(id) AS (SELECT ?1 UNION ALL SELECT b.id FROM bookmarks b JOIN sub ON b.parent = sub.id) DELETE FROM bookmarks WHERE id IN sub AND profile = ?2",
            params![id, self.profile],
        )?;
        Ok(n)
    }
    /// Moves to `parent` at position `pos` (others shift). A folder cannot move into itself or its descendants.
    pub fn bm_move(&self, id: i64, parent: Option<i64>, pos: i64) -> R<()> {
        self.bm_get(id)?;
        self.check_parent(parent)?;
        if let Some(p) = parent {
            let cyclic: bool = self.db.query_row(
                "WITH RECURSIVE sub(id) AS (SELECT ?1 UNION ALL SELECT b.id FROM bookmarks b JOIN sub ON b.parent = sub.id) SELECT COUNT(*) > 0 FROM sub WHERE id = ?2",
                params![id, p],
                |r| r.get(0),
            )?;
            if cyclic {
                return Err(StoreError::Invalid("brw.err.cycle"));
            }
        }
        let mut ids: Vec<i64> = self
            .bm_list(parent)?
            .into_iter()
            .map(|b| b.id)
            .filter(|x| *x != id)
            .collect();
        let at = (pos.max(0) as usize).min(ids.len());
        ids.insert(at, id);
        let tx = self.db.unchecked_transaction()?;
        for (i, x) in ids.iter().enumerate() {
            tx.execute(
                "UPDATE bookmarks SET parent = ?1, pos = ?2 WHERE id = ?3",
                params![parent, i as i64, x],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn bm_list(&self, parent: Option<i64>) -> R<Vec<Bookmark>> {
        let mut st = self.db.prepare(
            "SELECT id, parent, folder, title, url, pos, bar, space, created FROM bookmarks WHERE profile = ?1 AND parent IS ?2 ORDER BY pos",
        )?;
        let rows = st.query_map(params![self.profile, parent], row_bm)?;
        Ok(rows.filter_map(Result::ok).collect())
    }
    pub fn bm_all(&self) -> R<Vec<Bookmark>> {
        let mut st = self.db.prepare(
            "SELECT id, parent, folder, title, url, pos, bar, space, created FROM bookmarks WHERE profile = ?1 ORDER BY parent, pos",
        )?;
        let rows = st.query_map([&self.profile], row_bm)?;
        Ok(rows.filter_map(Result::ok).collect())
    }
    pub fn bm_search(&self, q: &str) -> R<Vec<Bookmark>> {
        let like = format!("%{}%", q.trim().to_lowercase().replace(['%', '_'], ""));
        let mut st = self.db.prepare(
            "SELECT id, parent, folder, title, url, pos, bar, space, created FROM bookmarks WHERE profile = ?1 AND folder = 0 AND (lower(title) LIKE ?2 OR lower(url) LIKE ?2) ORDER BY title LIMIT 500",
        )?;
        let rows = st.query_map(params![self.profile, like], row_bm)?;
        Ok(rows.filter_map(Result::ok).collect())
    }
    pub fn bm_find(&self, url: &str) -> R<Option<i64>> {
        Ok(self
            .db
            .query_row(
                "SELECT id FROM bookmarks WHERE profile = ?1 AND folder = 0 AND url = ?2 LIMIT 1",
                params![self.profile, url],
                |r| r.get(0),
            )
            .optional()?)
    }
    /// Adds parsed import items under a new folder; returns how many links were added.
    pub fn bm_import(&self, folder_title: &str, items: &[crate::bookmarks_html::Item]) -> R<usize> {
        let root = self.bm_folder(None, folder_title)?;
        let mut folders: std::collections::HashMap<Vec<String>, i64> = Default::default();
        let mut n = 0;
        for it in items {
            let mut parent = root;
            for depth in 1..=it.path.len() {
                let key = it.path[..depth].to_vec();
                parent = match folders.get(&key) {
                    Some(f) => *f,
                    None => {
                        let f = self.bm_folder(Some(parent), &it.path[depth - 1])?;
                        folders.insert(key, f);
                        f
                    }
                };
            }
            match self.bm_add(Some(parent), &it.title, &it.url, None) {
                Ok(_) => n += 1,
                Err(StoreError::Limit) => break,
                Err(StoreError::Invalid(_)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(n)
    }
    /// The whole tree for HTML export.
    pub fn bm_tree(&self) -> R<Vec<crate::bookmarks_html::Node>> {
        use crate::bookmarks_html::Node;
        let all = self.bm_all()?;
        fn build(all: &[Bookmark], parent: Option<i64>, depth: usize) -> Vec<Node> {
            if depth > crate::bookmarks_html::MAX_DEPTH {
                return vec![];
            }
            let mut kids: Vec<&Bookmark> = all.iter().filter(|b| b.parent == parent).collect();
            kids.sort_by_key(|b| b.pos);
            kids.into_iter()
                .map(|b| {
                    if b.folder {
                        Node::Folder {
                            title: b.title.clone(),
                            children: build(all, Some(b.id), depth + 1),
                        }
                    } else {
                        Node::Link {
                            title: b.title.clone(),
                            url: b.url.clone(),
                            added_s: b.created / 1000,
                        }
                    }
                })
                .collect()
        }
        Ok(build(&all, None, 0))
    }

    // ── new tab favorites ──

    pub fn tiles(&self) -> R<Vec<Tile>> {
        let mut st = self
            .db
            .prepare("SELECT id, title, url, pos FROM tiles WHERE profile = ?1 ORDER BY pos")?;
        let rows = st.query_map([&self.profile], |r| {
            Ok(Tile {
                id: r.get(0)?,
                title: r.get(1)?,
                url: r.get(2)?,
                pos: r.get(3)?,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }
    pub fn tile_add(&self, title: &str, url: &str) -> R<i64> {
        if !web_url(url) {
            return Err(StoreError::Invalid("brw.err.url"));
        }
        let t = self.tiles()?;
        if t.len() as i64 >= MAX_TILES {
            return Err(StoreError::Limit);
        }
        self.db.execute(
            "INSERT INTO tiles(profile, title, url, pos) VALUES(?1, ?2, ?3, ?4)",
            params![self.profile, text(title, 60), url, t.len() as i64],
        )?;
        Ok(self.db.last_insert_rowid())
    }
    pub fn tile_update(&self, id: i64, title: &str, url: &str) -> R<()> {
        if !web_url(url) {
            return Err(StoreError::Invalid("brw.err.url"));
        }
        let n = self.db.execute(
            "UPDATE tiles SET title = ?1, url = ?2 WHERE id = ?3 AND profile = ?4",
            params![text(title, 60), url, id, self.profile],
        )?;
        if n == 0 {
            Err(StoreError::NotFound)
        } else {
            Ok(())
        }
    }
    pub fn tile_delete(&self, id: i64) -> R<()> {
        let n = self.db.execute(
            "DELETE FROM tiles WHERE id = ?1 AND profile = ?2",
            params![id, self.profile],
        )?;
        if n == 0 {
            Err(StoreError::NotFound)
        } else {
            Ok(())
        }
    }
    /// New order of all tiles (ids); unknown or missing ids are refused.
    pub fn tile_order(&self, ids: &[i64]) -> R<()> {
        let mut have: Vec<i64> = self.tiles()?.into_iter().map(|t| t.id).collect();
        let mut want = ids.to_vec();
        have.sort_unstable();
        want.sort_unstable();
        if have != want {
            return Err(StoreError::Invalid("brw.err.order"));
        }
        let tx = self.db.unchecked_transaction()?;
        for (i, id) in ids.iter().enumerate() {
            tx.execute(
                "UPDATE tiles SET pos = ?1 WHERE id = ?2",
                params![i as i64, id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    // ── quick note ──

    pub fn note(&self) -> R<String> {
        Ok(self
            .db
            .query_row(
                "SELECT text FROM notes WHERE profile = ?1",
                [&self.profile],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or_default())
    }
    pub fn set_note(&self, t: &str) -> R<()> {
        if t.len() > 20_000 {
            return Err(StoreError::Invalid("brw.err.tooLong"));
        }
        self.db.execute(
            "INSERT INTO notes(profile, text) VALUES(?1, ?2) ON CONFLICT(profile) DO UPDATE SET text = excluded.text",
            params![self.profile, t],
        )?;
        Ok(())
    }

    // ── downloads ──

    pub fn dl_add(&self, origin: &str, file: &str, path: &str, risk: &str) -> R<i64> {
        self.db.execute(
            "INSERT INTO downloads(profile, origin, file, path, state, received, total, started, ended, risk) VALUES(?1, ?2, ?3, ?4, 'inProgress', 0, NULL, ?5, NULL, ?6)",
            params![self.profile, origin, text(file, 260), path, crate::now_ms(), risk],
        )?;
        let id = self.db.last_insert_rowid();
        self.db.execute(
            "DELETE FROM downloads WHERE id IN (SELECT id FROM downloads WHERE profile = ?1 ORDER BY started DESC LIMIT -1 OFFSET ?2)",
            params![self.profile, MAX_DOWNLOADS],
        )?;
        Ok(id)
    }
    pub fn dl_update(
        &self,
        id: i64,
        state: &str,
        received: i64,
        total: Option<i64>,
        path: Option<&str>,
    ) -> R<()> {
        let ended = (!matches!(state, "inProgress" | "paused")).then(crate::now_ms);
        self.db.execute(
            "UPDATE downloads SET state = ?1, received = ?2, total = ?3, ended = COALESCE(?4, ended), path = COALESCE(?5, path) WHERE id = ?6 AND profile = ?7",
            params![state, received, total, ended, path, id, self.profile],
        )?;
        Ok(())
    }
    pub fn downloads(&self) -> R<Vec<Download>> {
        let mut st = self.db.prepare(
            "SELECT id, origin, file, path, state, received, total, started, ended, risk FROM downloads WHERE profile = ?1 ORDER BY started DESC LIMIT 500",
        )?;
        let rows = st.query_map([&self.profile], |r| {
            Ok(Download {
                id: r.get(0)?,
                origin: r.get(1)?,
                file: r.get(2)?,
                path: r.get(3)?,
                state: r.get(4)?,
                received: r.get(5)?,
                total: r.get(6)?,
                started: r.get(7)?,
                ended: r.get(8)?,
                risk: r.get(9)?,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }
    pub fn dl_get(&self, id: i64) -> R<Download> {
        self.downloads()?
            .into_iter()
            .find(|d| d.id == id)
            .ok_or(StoreError::NotFound)
    }
    /// Removes list entries only; files on disk stay.
    pub fn dl_remove(&self, id: Option<i64>) -> R<usize> {
        Ok(match id {
            Some(i) => self.db.execute(
                "DELETE FROM downloads WHERE id = ?1 AND profile = ?2 AND state NOT IN ('inProgress', 'paused')",
                params![i, self.profile],
            )?,
            None => self.db.execute(
                "DELETE FROM downloads WHERE profile = ?1 AND state NOT IN ('inProgress', 'paused')",
                [&self.profile],
            )?,
        })
    }
    /// After a crash, downloads recorded as running did not finish.
    pub fn dl_mark_interrupted(&self) -> R<usize> {
        Ok(self.db.execute(
            "UPDATE downloads SET state = 'interrupted', ended = ?1 WHERE profile = ?2 AND state IN ('inProgress', 'paused')",
            params![crate::now_ms(), self.profile],
        )?)
    }

    // ── site permissions ──

    pub fn perm(&self, origin: &str, k: Kind) -> R<Option<Decision>> {
        let d: Option<String> = self
            .db
            .query_row(
                "SELECT decision FROM perms WHERE profile = ?1 AND origin = ?2 AND kind = ?3",
                params![self.profile, origin, k.key()],
                |r| r.get(0),
            )
            .optional()?;
        Ok(d.and_then(|d| serde_json::from_value(serde_json::Value::String(d)).ok()))
    }
    pub fn set_perm(&self, origin: &str, k: Kind, d: Option<Decision>) -> R<()> {
        if crate::addr::origin(origin).as_deref() != Some(origin) {
            return Err(StoreError::Invalid("brw.err.origin"));
        }
        match d {
            Some(Decision::Allow) | Some(Decision::Block) => {
                let v = if d == Some(Decision::Allow) {
                    "allow"
                } else {
                    "block"
                };
                self.db.execute(
                    "INSERT INTO perms(profile, origin, kind, decision) VALUES(?1, ?2, ?3, ?4) ON CONFLICT(profile, origin, kind) DO UPDATE SET decision = excluded.decision",
                    params![self.profile, origin, k.key(), v],
                )?;
            }
            _ => {
                self.db.execute(
                    "DELETE FROM perms WHERE profile = ?1 AND origin = ?2 AND kind = ?3",
                    params![self.profile, origin, k.key()],
                )?;
            }
        }
        Ok(())
    }
    pub fn perms(&self) -> R<Vec<SitePerm>> {
        let mut st = self.db.prepare(
            "SELECT origin, kind, decision FROM perms WHERE profile = ?1 ORDER BY origin, kind",
        )?;
        let rows = st.query_map([&self.profile], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        Ok(rows
            .filter_map(Result::ok)
            .filter_map(|(o, k, d)| {
                Some(SitePerm {
                    origin: o,
                    kind: Kind::parse(&k)?,
                    decision: serde_json::from_value(serde_json::Value::String(d)).ok()?,
                })
            })
            .collect())
    }
    pub fn clear_perms(&self, origin: Option<&str>) -> R<usize> {
        Ok(match origin {
            Some(o) => self.db.execute(
                "DELETE FROM perms WHERE profile = ?1 AND origin = ?2",
                params![self.profile, o],
            )?,
            None => self
                .db
                .execute("DELETE FROM perms WHERE profile = ?1", [&self.profile])?,
        })
    }

    // ── Project Spaces ──

    pub fn spaces(&self) -> R<Vec<Space>> {
        let mut st = self.db.prepare(
            "SELECT id, name, color, icon, project_id, project_name, space_profile, pos FROM spaces WHERE profile = ?1 ORDER BY pos",
        )?;
        let rows = st.query_map([&self.profile], |r| {
            Ok(Space {
                id: r.get(0)?,
                name: r.get(1)?,
                color: r.get(2)?,
                icon: r.get(3)?,
                project_id: r.get(4)?,
                project_name: r.get(5)?,
                profile: r.get(6)?,
                pos: r.get(7)?,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }
    pub fn space(&self, id: i64) -> R<Space> {
        self.spaces()?
            .into_iter()
            .find(|s| s.id == id)
            .ok_or(StoreError::NotFound)
    }
    fn check_space_fields(name: &str, color: &str, icon: &str) -> R<String> {
        let n = text(name, 60);
        if n.is_empty() {
            return Err(StoreError::Invalid("brw.err.name"));
        }
        if !valid_color(color) {
            return Err(StoreError::Invalid("brw.err.color"));
        }
        if icon.chars().count() > 2 || icon.chars().any(char::is_control) {
            return Err(StoreError::Invalid("brw.err.icon"));
        }
        Ok(n)
    }
    pub fn space_add(&self, name: &str, color: &str, icon: &str) -> R<i64> {
        let n = Self::check_space_fields(name, color, icon)?;
        let all = self.spaces()?;
        if all.len() as i64 >= MAX_SPACES {
            return Err(StoreError::Limit);
        }
        if all.iter().any(|s| s.name.eq_ignore_ascii_case(&n)) {
            return Err(StoreError::Invalid("brw.err.duplicate"));
        }
        self.db.execute(
            "INSERT INTO spaces(profile, name, color, icon, project_id, project_name, space_profile, pos) VALUES(?1, ?2, ?3, ?4, NULL, NULL, NULL, ?5)",
            params![self.profile, n, color, icon, all.len() as i64],
        )?;
        Ok(self.db.last_insert_rowid())
    }
    pub fn space_update(&self, id: i64, name: &str, color: &str, icon: &str) -> R<()> {
        let n = Self::check_space_fields(name, color, icon)?;
        if self
            .spaces()?
            .iter()
            .any(|s| s.id != id && s.name.eq_ignore_ascii_case(&n))
        {
            return Err(StoreError::Invalid("brw.err.duplicate"));
        }
        let c = self.db.execute(
            "UPDATE spaces SET name = ?1, color = ?2, icon = ?3 WHERE id = ?4 AND profile = ?5",
            params![n, color, icon, id, self.profile],
        )?;
        if c == 0 {
            Err(StoreError::NotFound)
        } else {
            Ok(())
        }
    }
    /// Links an S project chosen by the user (id + name as S reported it) or removes the link.
    pub fn space_project(&self, id: i64, project: Option<(&str, &str)>) -> R<()> {
        self.space(id)?;
        if let Some((pid, name)) = project
            && (pid.is_empty()
                || pid.len() > 64
                || !pid
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
        {
            let _ = name;
            return Err(StoreError::Invalid("brw.err.project"));
        }
        self.db.execute(
            "UPDATE spaces SET project_id = ?1, project_name = ?2 WHERE id = ?3",
            params![project.map(|p| p.0), project.map(|p| text(p.1, 120)), id],
        )?;
        Ok(())
    }
    /// Associates a real browser profile (separate cookies and logins) or clears it.
    pub fn space_profile(&self, id: i64, profile: Option<&str>) -> R<()> {
        self.space(id)?;
        if let Some(p) = profile
            && !self.profiles()?.iter().any(|x| x.name == p)
        {
            return Err(StoreError::NotFound);
        }
        self.db.execute(
            "UPDATE spaces SET space_profile = ?1 WHERE id = ?2",
            params![profile, id],
        )?;
        Ok(())
    }
    /// Deletes the Space and its saved links; tabs and bookmarks keep existing without it.
    pub fn space_delete(&self, id: i64) -> R<()> {
        self.space(id)?;
        let tx = self.db.unchecked_transaction()?;
        tx.execute("DELETE FROM space_links WHERE space = ?1", [id])?;
        tx.execute("UPDATE bookmarks SET space = NULL WHERE space = ?1", [id])?;
        tx.execute("UPDATE history SET space = NULL WHERE space = ?1", [id])?;
        tx.execute("DELETE FROM spaces WHERE id = ?1", [id])?;
        tx.commit()?;
        Ok(())
    }
    pub fn links(&self, space: i64) -> R<Vec<SpaceLink>> {
        let mut st = self.db.prepare(
            "SELECT id, space, title, url FROM space_links WHERE space = ?1 ORDER BY pos",
        )?;
        let rows = st.query_map([space], |r| {
            Ok(SpaceLink {
                id: r.get(0)?,
                space: r.get(1)?,
                title: r.get(2)?,
                url: r.get(3)?,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }
    pub fn link_add(&self, space: i64, title: &str, url: &str) -> R<i64> {
        self.space(space)?;
        if !web_url(url) {
            return Err(StoreError::Invalid("brw.err.url"));
        }
        let n = self.links(space)?.len() as i64;
        if n >= MAX_LINKS {
            return Err(StoreError::Limit);
        }
        self.db.execute(
            "INSERT INTO space_links(space, title, url, pos) VALUES(?1, ?2, ?3, ?4)",
            params![space, text(title, 200), url, n],
        )?;
        Ok(self.db.last_insert_rowid())
    }
    pub fn link_delete(&self, id: i64) -> R<()> {
        let n = self.db.execute(
            "DELETE FROM space_links WHERE id = ?1 AND space IN (SELECT id FROM spaces WHERE profile = ?2)",
            params![id, self.profile],
        )?;
        if n == 0 {
            Err(StoreError::NotFound)
        } else {
            Ok(())
        }
    }

    // ── profiles (shared list) ──

    pub fn profiles(&self) -> R<Vec<Profile>> {
        let mut st = self
            .db
            .prepare("SELECT name, label, color, created FROM profiles ORDER BY created")?;
        let rows = st.query_map([], |r| {
            Ok(Profile {
                name: r.get(0)?,
                label: r.get(1)?,
                color: r.get(2)?,
                created: r.get(3)?,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }
    pub fn profile_add(&self, label: &str, color: &str) -> R<String> {
        let l = text(label, 40);
        if l.is_empty() {
            return Err(StoreError::Invalid("brw.err.name"));
        }
        if !valid_color(color) {
            return Err(StoreError::Invalid("brw.err.color"));
        }
        let all = self.profiles()?;
        if all.len() as i64 >= MAX_PROFILES {
            return Err(StoreError::Limit);
        }
        // folder name derived from a counter, never from the label (labels are free text)
        let name = (1..1000)
            .map(|i| format!("p{i}"))
            .find(|n| !all.iter().any(|p| &p.name == n))
            .ok_or(StoreError::Limit)?;
        self.db.execute(
            "INSERT INTO profiles(name, label, color, created) VALUES(?1, ?2, ?3, ?4)",
            params![name, l, color, crate::now_ms()],
        )?;
        Ok(name)
    }
    /// Removes the profile's records from this store. The caller deletes the engine profile (cookies, storage) and
    /// refuses the default profile and any profile with an open window.
    pub fn profile_forget(&self, name: &str) -> R<()> {
        if name == "default" || !valid_profile(name) {
            return Err(StoreError::Invalid("brw.err.profile"));
        }
        let tx = self.db.unchecked_transaction()?;
        for t in [
            "history",
            "bookmarks",
            "tiles",
            "downloads",
            "perms",
            "notes",
        ] {
            tx.execute(&format!("DELETE FROM {t} WHERE profile = ?1"), [name])?;
        }
        tx.execute(
            "DELETE FROM space_links WHERE space IN (SELECT id FROM spaces WHERE profile = ?1)",
            [name],
        )?;
        tx.execute("DELETE FROM spaces WHERE profile = ?1", [name])?;
        tx.execute(
            "UPDATE spaces SET space_profile = NULL WHERE space_profile = ?1",
            [name],
        )?;
        let n = tx.execute("DELETE FROM profiles WHERE name = ?1", [name])?;
        tx.commit()?;
        if n == 0 {
            Err(StoreError::NotFound)
        } else {
            Ok(())
        }
    }
}

fn row_bm(r: &rusqlite::Row) -> rusqlite::Result<Bookmark> {
    Ok(Bookmark {
        id: r.get(0)?,
        parent: r.get(1)?,
        folder: r.get::<_, i64>(2)? == 1,
        title: r.get(3)?,
        url: r.get(4)?,
        pos: r.get(5)?,
        bar: r.get::<_, i64>(6)? == 1,
        space: r.get(7)?,
        created: r.get(8)?,
    })
}
