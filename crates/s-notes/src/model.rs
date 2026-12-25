//! Types and limits of Note Studio. Everything that crosses IPC is a closed type.
use s_knowledge::fold::Seg;
use serde::{Deserialize, Serialize};
use specta::Type;

pub const MAX_BODY: usize = 200_000;
pub const MAX_TITLE: usize = 200;
pub const MAX_NAME: usize = 60;
pub const MAX_SPACES: usize = 50;
pub const MAX_FOLDERS: usize = 1000;
pub const MAX_DEPTH: usize = 8;
pub const MAX_TEMPLATES: usize = 60;
pub const MAX_TEMPLATE: usize = 20_000;
pub const MAX_SOURCES: usize = 60;
pub const MAX_PAGE: u32 = 100;
pub const SEARCH_CAP: i64 = 200;
/// one copied attachment / all of them / per note
pub const MAX_FILE: u64 = 10 * 1024 * 1024;
pub const MAX_FILES_TOTAL: u64 = 200 * 1024 * 1024;
pub const MAX_ATTACHMENTS: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NoteError {
    #[error("no database")]
    NoDatabase,
    #[error("not found")]
    NotFound,
    #[error("invalid {0}")]
    Invalid(&'static str),
    /// the note was saved elsewhere since; its current revision
    #[error("conflict {0}")]
    Conflict(i64),
    #[error("approval refused")]
    Confirm,
    #[error("limit {0}")]
    Limit(&'static str),
    #[error("file {0}")]
    File(&'static str),
    #[error("busy")]
    Busy,
    #[error("cancelled")]
    Cancelled,
    #[error("storage: {0}")]
    Storage(String),
}
impl NoteError {
    /// i18n key; never a path, a title or raw error text.
    pub fn key(&self) -> &'static str {
        match self {
            NoteError::NoDatabase => "nt.err.noDb",
            NoteError::NotFound => "nt.err.notFound",
            NoteError::Invalid(k) | NoteError::Limit(k) | NoteError::File(k) => k,
            NoteError::Conflict(_) => "nt.err.conflict",
            NoteError::Confirm => "nt.err.confirm",
            NoteError::Busy => "nt.err.busy",
            NoteError::Cancelled => "nt.err.cancelled",
            NoteError::Storage(_) => "nt.err.storage",
        }
    }
}
impl From<s_persistence::PersistError> for NoteError {
    fn from(e: s_persistence::PersistError) -> Self {
        NoteError::Storage(e.to_string())
    }
}
impl From<s_knowledge::EngineError> for NoteError {
    fn from(e: s_knowledge::EngineError) -> Self {
        use s_knowledge::EngineError as E;
        match e {
            E::NotFound => NoteError::NotFound,
            E::Invalid(k) | E::Unavailable(k) => NoteError::Invalid(k),
            E::NoDatabase => NoteError::NoDatabase,
            _ => NoteError::Storage("knowledge".into()),
        }
    }
}
pub type Res<T> = Result<T, NoteError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtView")]
pub enum View {
    All,
    Favorites,
    Pinned,
    Daily,
    Archived,
    Trash,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtSort")]
pub enum Sort {
    Updated,
    Created,
    Title,
}
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "NtQuery")]
pub struct Query {
    pub view: View,
    pub space_id: Option<String>,
    pub folder_id: Option<String>,
    pub project_id: Option<String>,
    pub tag: Option<String>,
    pub from: Option<f64>,
    pub to: Option<f64>,
    pub sort: Sort,
    pub offset: u32,
    pub limit: u32,
    /// full-text search; empty = list
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtSummary")]
pub struct Summary {
    pub id: u32,
    pub title: String,
    pub project_id: Option<String>,
    pub favorite: bool,
    pub pinned: bool,
    pub archived: bool,
    pub trashed_at: Option<f64>,
    pub created_at: f64,
    pub updated_at: f64,
    pub space_id: Option<String>,
    pub folder_id: Option<String>,
    pub daily: Option<String>,
    pub tags: Vec<String>,
    pub excerpt: String,
    pub chars: u32,
    pub revision: u32,
    /// search only: the marked passage
    pub hits: Vec<Seg>,
}
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtPage")]
pub struct Page {
    pub items: Vec<Summary>,
    pub total: u32,
    /// more matches exist than are counted
    pub capped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtLinkState")]
pub enum LinkState {
    Ok,
    Archived,
    Trashed,
    Ambiguous,
    Broken,
}
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtLink")]
pub struct Link {
    pub key: String,
    pub label: String,
    pub target_id: Option<u32>,
    pub target_title: Option<String>,
    pub state: LinkState,
    pub candidates: Vec<Ref>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtRef")]
pub struct Ref {
    pub id: u32,
    pub title: String,
    pub updated_at: f64,
}

/// Where (a part of) a note came from. Typed; an address is http/https only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind",
    deny_unknown_fields
)]
#[serde(rename = "NtSource")]
pub enum Source {
    Web {
        title: String,
        url: String,
        doi: Option<String>,
        /// when the page was read; None = cited, not read
        accessed_at: Option<f64>,
    },
    Research {
        id: String,
        title: String,
    },
    /// a work session and the session revision the text was taken from
    Session {
        id: String,
        name: String,
        revision: u32,
    },
    Vision {
        title: String,
    },
    Voice {
        at: f64,
    },
}
impl Source {
    pub fn valid(&self) -> bool {
        let text = |s: &str, n: usize| s.chars().count() <= n && !s.chars().any(char::is_control);
        let id = |s: &str| {
            !s.is_empty()
                && s.len() <= 40
                && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        };
        match self {
            Source::Web {
                title, url, doi, ..
            } => {
                text(title, 300)
                    && web_url(url)
                    && doi.as_ref().is_none_or(|d| {
                        d.starts_with("10.")
                            && d.len() <= 200
                            && !d.contains(char::is_whitespace)
                            && !d.chars().any(char::is_control)
                    })
            }
            Source::Research { id: i, title } => id(i) && text(title, 300),
            Source::Session { id: i, name, .. } => id(i) && text(name, 120),
            Source::Vision { title } => text(title, 300),
            Source::Voice { .. } => true,
        }
    }
}
/// An address a note may keep as a source: http/https, no user name or password in it.
pub fn web_url(u: &str) -> bool {
    let Some(rest) = u
        .strip_prefix("https://")
        .or_else(|| u.strip_prefix("http://"))
    else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    u.len() <= 2000
        && !host.is_empty()
        && !host.contains('@')
        && !u
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"'))
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtAttachment")]
pub struct Attachment {
    pub id: String,
    pub name: String,
    pub mime: String,
    pub size: f64,
    /// `copy` = inside S, `reference` = the user's own file stays where it is
    pub copy: bool,
    pub path: Option<String>,
    pub available: bool,
    /// the file no longer has the size it had when it was referenced
    pub changed: bool,
    pub previewable: bool,
    pub created_at: f64,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtDetail")]
pub struct Detail {
    pub note: Summary,
    pub body: String,
    pub links: Vec<Link>,
    pub backlinks: Vec<Ref>,
    /// other notes with a tag in common (never guessed from the text)
    pub related: Vec<Ref>,
    /// links made in Knowledge (documents, notes)
    pub knowledge: Vec<s_knowledge::model::NoteLink>,
    pub attachments: Vec<Attachment>,
    pub sources: Vec<Source>,
    pub template_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "NtNew")]
pub struct New {
    pub title: String,
    pub body: String,
    pub space_id: Option<String>,
    pub folder_id: Option<String>,
    pub project_id: Option<String>,
    pub tags: Vec<String>,
    pub sources: Vec<Source>,
}
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "NtSave")]
pub struct Save {
    pub id: u32,
    /// the revision the edit is based on
    pub base: u32,
    pub title: String,
    pub body: String,
    /// keep what is overwritten in the history, whatever the interval (an accepted suggestion, an explicit save)
    pub keep: bool,
}
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtSaved")]
pub struct Saved {
    pub revision: u32,
    pub updated_at: f64,
    /// somebody else saved the note: nothing was written, this is its revision now
    pub conflict: bool,
}
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields, tag = "kind")]
#[serde(rename = "NtChange")]
pub enum Change {
    Favorite {
        on: bool,
    },
    Pinned {
        on: bool,
    },
    Archived {
        on: bool,
    },
    Project {
        id: Option<String>,
    },
    Place {
        space: Option<String>,
        folder: Option<String>,
    },
    Tags {
        tags: Vec<String>,
    },
    AddSource {
        source: Source,
    },
    RemoveSource {
        index: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtSpace")]
pub struct Space {
    pub id: String,
    pub name: String,
    pub color: String,
    pub icon: String,
    pub notes: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtFolder")]
pub struct Folder {
    pub id: String,
    pub space_id: String,
    pub parent_id: Option<String>,
    pub name: String,
    pub notes: u32,
}
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "NtSpaceInput")]
pub struct SpaceInput {
    pub id: Option<String>,
    pub name: String,
    pub color: String,
    pub icon: String,
}
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "NtFolderInput")]
pub struct FolderInput {
    pub id: Option<String>,
    pub space_id: String,
    pub parent_id: Option<String>,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
#[serde(rename = "NtSettings")]
pub struct Settings {
    pub autosave_ms: u32,
    /// at most one automatic revision per this many minutes
    pub revision_minutes: u32,
    pub revision_keep: u32,
    /// 0 = the trash is never emptied by itself (default)
    pub trash_days: u32,
    pub font_size: u32,
    /// percent
    pub line_height: u32,
    /// reading width in characters
    pub width: u32,
    pub line_numbers: bool,
    /// Home shows note titles (off: counts and links only)
    pub home_titles: bool,
    pub timeline: bool,
    pub island: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Settings {
            autosave_ms: 900,
            revision_minutes: 5,
            revision_keep: s_knowledge::engine::NOTE_REVISIONS as u32,
            trash_days: 0,
            font_size: 16,
            line_height: 165,
            width: 76,
            line_numbers: false,
            home_titles: false,
            timeline: false,
            island: false,
        }
    }
}
impl Settings {
    pub fn clamped(mut self) -> Self {
        self.autosave_ms = self.autosave_ms.clamp(300, 10_000);
        self.revision_minutes = self.revision_minutes.clamp(1, 120);
        self.revision_keep = self.revision_keep.clamp(5, 100);
        if self.trash_days != 0 {
            self.trash_days = self.trash_days.clamp(7, 365);
        }
        self.font_size = self.font_size.clamp(13, 24);
        self.line_height = self.line_height.clamp(120, 220);
        self.width = self.width.clamp(48, 140);
        self
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtStatus")]
pub struct Status {
    pub all: u32,
    pub favorites: u32,
    pub pinned: u32,
    pub daily: u32,
    pub archived: u32,
    pub trash: u32,
    pub spaces: Vec<Space>,
    pub folders: Vec<Folder>,
    pub tags: Vec<Tag>,
    pub settings: Settings,
    pub file_bytes: f64,
    pub file_limit: f64,
}
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtTag")]
pub struct Tag {
    pub name: String,
    pub notes: u32,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtRevision")]
pub struct Revision {
    pub id: u32,
    pub revision: u32,
    pub created_at: f64,
    pub title: String,
    /// why it was kept: auto, save, ai, restore, knowledge, label
    pub reason: String,
    pub label: String,
    pub chars: u32,
}
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtRevisionText")]
pub struct RevisionText {
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtTemplate")]
pub struct Template {
    /// the user's own record; None = built in
    pub id: Option<String>,
    /// built-in key (a user record may replace a built-in one)
    pub base: Option<String>,
    pub name: String,
    pub body: String,
}
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "NtTemplateInput")]
pub struct TemplateInput {
    pub id: Option<String>,
    pub base: Option<String>,
    pub name: String,
    pub body: String,
}
/// Values a template may use. The window formats date and time in the user's language.
#[derive(Debug, Clone, Default, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "NtVars")]
pub struct Vars {
    pub date: String,
    pub time: String,
    pub title: String,
    pub project: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtGraph")]
pub struct Graph {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
    pub total: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtGraphNode")]
pub struct GraphNode {
    pub id: String,
    /// note, tag, project, document, research, web
    pub kind: String,
    pub label: String,
    pub ref_id: String,
    pub degree: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtGraphEdge")]
pub struct GraphEdge {
    pub a: String,
    pub b: String,
    /// links, tagged, project, cites
    pub rel: String,
}
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields, tag = "kind")]
#[serde(rename = "NtGraphScope")]
pub enum GraphScope {
    All {},
    Note { id: u32 },
    Space { id: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtDay")]
pub struct Day {
    pub day: String,
    pub id: u32,
}

/// `prefix` + 16 lowercase hex digits.
pub fn valid_id(id: &str, prefix: &str) -> bool {
    id.len() == 18
        && id.starts_with(prefix)
        && id.as_bytes()[2..]
            .iter()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b))
}
/// `YYYY-MM-DD`, a day that exists.
pub fn valid_day(d: &str) -> bool {
    let b = d.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let n = |r: std::ops::Range<usize>| {
        d.get(r)
            .filter(|s| s.bytes().all(|c| c.is_ascii_digit()))
            .and_then(|s| s.parse::<u32>().ok())
    };
    let (Some(y), Some(m), Some(day)) = (n(0..4), n(5..7), n(8..10)) else {
        return false;
    };
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let last = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => 28 + leap as u32,
        _ => return false,
    };
    (1970..=2200).contains(&y) && (1..=last).contains(&day)
}
