//! Typed contracts of the Knowledge engine (IPC_CONTRACTS §15). Numbers that may exceed `u32` are `f64`
//! (JavaScript numbers). Inputs use `deny_unknown_fields`: no path, command or SQL can be smuggled in.
pub use crate::fold::Seg;
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum SourceKind {
    File,
    Folder,
    Project,
}

/// What a source grants. `projectDocs` = README/CHANGELOG/top-level Markdown + doc folders (`docs`, `adr`,
/// `reports` …); `projectAll` = every supported document in the project (never source code).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum SourceScope {
    File,
    Folder,
    ProjectDocs,
    ProjectAll,
}

impl SourceScope {
    pub fn as_str(self) -> &'static str {
        match self {
            SourceScope::File => "file",
            SourceScope::Folder => "folder",
            SourceScope::ProjectDocs => "projectDocs",
            SourceScope::ProjectAll => "projectAll",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "file" => SourceScope::File,
            "folder" => SourceScope::Folder,
            "projectDocs" => SourceScope::ProjectDocs,
            "projectAll" => SourceScope::ProjectAll,
            _ => return None,
        })
    }
    pub fn kind(self) -> SourceKind {
        match self {
            SourceScope::File => SourceKind::File,
            SourceScope::Folder => SourceKind::Folder,
            _ => SourceKind::Project,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DocKind {
    Markdown,
    Text,
    Pdf,
    Docx,
    Pptx,
    Xlsx,
    /// listed with metadata only (legacy Office, macro-enabled, OpenDocument, RTF …): content is never read
    Other,
}

impl DocKind {
    pub fn as_str(self) -> &'static str {
        match self {
            DocKind::Markdown => "markdown",
            DocKind::Text => "text",
            DocKind::Pdf => "pdf",
            DocKind::Docx => "docx",
            DocKind::Pptx => "pptx",
            DocKind::Xlsx => "xlsx",
            DocKind::Other => "other",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "markdown" => DocKind::Markdown,
            "text" => DocKind::Text,
            "pdf" => DocKind::Pdf,
            "docx" => DocKind::Docx,
            "pptx" => DocKind::Pptx,
            "xlsx" => DocKind::Xlsx,
            _ => DocKind::Other,
        }
    }
    /// Parsed outside S's process (isolated helper with memory/time limits).
    pub fn isolated(self) -> bool {
        matches!(
            self,
            DocKind::Pdf | DocKind::Docx | DocKind::Pptx | DocKind::Xlsx
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DocCategory {
    Document,
    Readme,
    Adr,
    Report,
    Architecture,
}

impl DocCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            DocCategory::Document => "document",
            DocCategory::Readme => "readme",
            DocCategory::Adr => "adr",
            DocCategory::Report => "report",
            DocCategory::Architecture => "architecture",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "readme" => DocCategory::Readme,
            "adr" => DocCategory::Adr,
            "report" => DocCategory::Report,
            "architecture" => DocCategory::Architecture,
            _ => DocCategory::Document,
        }
    }
}

/// Content extraction state of one document. Only `indexed` documents have stored text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DocState {
    Pending,
    Indexed,
    /// readable, but no text (empty file)
    Empty,
    /// a PDF without a text layer (probably scanned; OCR is not part of S)
    NoText,
    PasswordProtected,
    Corrupt,
    Unsupported,
    TooLarge,
    /// a cloud placeholder whose content is not on this computer: never downloaded by S
    CloudOnly,
    /// looks like it holds secrets (by name or content): not indexed, nothing stored
    Sensitive,
    Timeout,
    Failed,
    Denied,
    /// no longer found at its place; text and index entry removed
    Missing,
}

impl DocState {
    pub fn as_str(self) -> &'static str {
        match self {
            DocState::Pending => "pending",
            DocState::Indexed => "indexed",
            DocState::Empty => "empty",
            DocState::NoText => "noText",
            DocState::PasswordProtected => "passwordProtected",
            DocState::Corrupt => "corrupt",
            DocState::Unsupported => "unsupported",
            DocState::TooLarge => "tooLarge",
            DocState::CloudOnly => "cloudOnly",
            DocState::Sensitive => "sensitive",
            DocState::Timeout => "timeout",
            DocState::Failed => "failed",
            DocState::Denied => "denied",
            DocState::Missing => "missing",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "indexed" => DocState::Indexed,
            "empty" => DocState::Empty,
            "noText" => DocState::NoText,
            "passwordProtected" => DocState::PasswordProtected,
            "corrupt" => DocState::Corrupt,
            "unsupported" => DocState::Unsupported,
            "tooLarge" => DocState::TooLarge,
            "cloudOnly" => DocState::CloudOnly,
            "sensitive" => DocState::Sensitive,
            "timeout" => DocState::Timeout,
            "failed" => DocState::Failed,
            "denied" => DocState::Denied,
            "missing" => DocState::Missing,
            _ => DocState::Pending,
        }
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeSource {
    pub id: u32,
    pub kind: SourceKind,
    pub scope: SourceScope,
    /// folder/file name (display)
    pub label: String,
    /// redacted location (`%USERPROFILE%\…`) so the user sees exactly what was granted
    pub location: String,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub added_at: f64,
    pub last_indexed: Option<f64>,
    /// `ok` · `cancelled` · `limit` · `failed` · `unavailable`
    pub last_result: Option<String>,
    pub docs: u32,
    pub indexed: u32,
    pub failed: u32,
    pub text_bytes: f64,
    pub file_bytes: f64,
    /// the granted location still exists and is inside its scope
    pub available: bool,
}

#[derive(Debug, Clone, Default, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct KindCount {
    pub kind: Option<DocKind>,
    pub count: u32,
}

/// Preview of a source before content access is granted (nothing has been read yet — metadata only).
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SourcePlan {
    pub token: String,
    pub kind: SourceKind,
    pub scope: SourceScope,
    pub label: String,
    pub location: String,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    /// a very broad folder (Documents, Desktop, Downloads, OneDrive …): shown with a warning
    pub broad: bool,
    pub already: bool,
    pub documents: u32,
    pub by_kind: Vec<KindCount>,
    /// files listed with metadata only (unsupported types)
    pub metadata_only: u32,
    pub excluded_dirs: u32,
    pub sensitive: u32,
    pub cloud_only: u32,
    pub links_skipped: u32,
    pub too_large: u32,
    /// the per-source document limit was reached while counting
    pub limited: bool,
    /// folders a project scope includes (names only)
    pub included: Vec<String>,
    pub expires_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum IndexPhase {
    Idle,
    Discovering,
    Extracting,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct IndexStatus {
    pub phase: IndexPhase,
    pub source_id: Option<u32>,
    pub sources_left: u32,
    pub discovered: u32,
    pub processed: u32,
    pub indexed: u32,
    pub unchanged: u32,
    pub skipped: u32,
    pub failed: u32,
    pub elapsed_ms: f64,
    pub cancelling: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeLimits {
    pub max_docs_per_source: u32,
    pub max_file_mb: u32,
    pub max_text_chars: u32,
    pub max_index_mb: u32,
    pub parse_timeout_s: u32,
    pub workers: u32,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DocSummary {
    pub id: u32,
    pub source_id: u32,
    pub name: String,
    /// path inside the source (`docs/adr/0001-x.md`)
    pub rel_path: String,
    pub kind: DocKind,
    pub category: DocCategory,
    pub state: DocState,
    pub size: f64,
    pub mtime: f64,
    pub indexed_at: Option<f64>,
    pub project_id: Option<String>,
    pub title: Option<String>,
    pub text_len: u32,
    pub truncated: bool,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeOverview {
    pub available: bool,
    /// i18n key when the index cannot be used
    pub reason: Option<String>,
    pub sources: Vec<KnowledgeSource>,
    pub status: IndexStatus,
    pub docs: u32,
    pub indexed: u32,
    pub failed: u32,
    pub notes: u32,
    pub tags: u32,
    pub index_bytes: f64,
    pub text_bytes: f64,
    pub last_indexed: Option<f64>,
    pub limits: KnowledgeLimits,
    pub recent: Vec<DocSummary>,
    pub favorite_notes: Vec<NoteSummary>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DocMeta {
    pub pages: Option<u32>,
    pub slides: Option<u32>,
    pub sheets: Option<u32>,
    pub words: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DocRef {
    pub id: u32,
    pub name: String,
    pub kind: DocKind,
    pub state: DocState,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NoteRef {
    pub id: u32,
    pub title: String,
    /// user link id (0 = derived from a `[[wiki link]]`)
    pub link_id: u32,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DocDetail {
    pub doc: DocSummary,
    pub meta: DocMeta,
    pub source_label: String,
    /// plain text preview (never HTML); the UI renders it as text
    pub preview: Option<String>,
    pub preview_truncated: bool,
    pub refs: Vec<DocRef>,
    pub backrefs: Vec<DocRef>,
    pub notes: Vec<NoteRef>,
    /// the document can be opened in its default app (supported type, still inside its granted scope)
    pub can_open: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NoteSummary {
    pub id: u32,
    pub title: String,
    pub project_id: Option<String>,
    pub favorite: bool,
    pub created_at: f64,
    pub updated_at: f64,
    pub tags: Vec<String>,
    pub excerpt: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum TargetKind {
    Note,
    Document,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum LinkOrigin {
    /// created by the user
    User,
    /// `[[Note title]]` in a note body
    Wiki,
    /// a verified relative Markdown link between two indexed documents
    Markdown,
    /// where a document or note belongs (source / project membership)
    Structure,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NoteLink {
    /// user link id (0 for wiki links)
    pub id: u32,
    pub kind: TargetKind,
    pub target_id: Option<u32>,
    pub title: String,
    pub origin: LinkOrigin,
    /// the target no longer exists (document missing / not indexed, note deleted)
    pub broken: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NoteDetail {
    pub note: NoteSummary,
    pub body: String,
    pub links: Vec<NoteLink>,
    pub backlinks: Vec<NoteRef>,
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NoteInput {
    pub title: String,
    pub body: String,
    pub project_id: Option<String>,
    pub favorite: bool,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum SearchScope {
    All,
    Documents,
    Notes,
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SearchQuery {
    pub text: String,
    pub scope: SearchScope,
    pub project_id: Option<String>,
    pub kind: Option<DocKind>,
    pub tag: Option<String>,
    pub source_id: Option<u32>,
    /// modified/updated at or after (Unix ms)
    pub from: Option<f64>,
    pub to: Option<f64>,
    pub offset: u32,
    pub limit: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum HitKind {
    Document,
    Note,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub kind: HitKind,
    pub id: u32,
    pub title: String,
    pub doc_kind: Option<DocKind>,
    pub category: Option<DocCategory>,
    pub project_id: Option<String>,
    pub mtime: f64,
    /// relevance: higher is better (negated bm25)
    pub score: f64,
    pub title_segs: Vec<Seg>,
    pub snippet: Vec<Seg>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SearchPage {
    pub hits: Vec<SearchHit>,
    pub total: u32,
    /// more matches exist than were ranked (`total` is a lower bound)
    pub capped: bool,
    pub took_ms: f64,
    /// folded words that were searched (for the "searched for" line)
    pub terms: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DocSort {
    Recent,
    Name,
    Size,
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocQuery {
    pub source_id: Option<u32>,
    pub project_id: Option<String>,
    pub kind: Option<DocKind>,
    pub state: Option<DocState>,
    pub tag: Option<String>,
    pub sort: DocSort,
    pub offset: u32,
    pub limit: u32,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DocPage {
    pub docs: Vec<DocSummary>,
    pub total: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum GraphNodeKind {
    Project,
    Source,
    Document,
    Adr,
    Note,
    Tag,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum GraphRel {
    /// project → document / note, source → document
    Contains,
    /// document → document (verified Markdown link)
    References,
    /// note → note / document (user link or `[[wiki link]]`)
    Links,
    /// document / note → tag
    Tagged,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GraphNode {
    /// `p:<project>` · `s:<id>` · `d:<id>` · `n:<id>` · `t:<tag>`
    pub id: String,
    pub kind: GraphNodeKind,
    pub label: String,
    pub ref_id: Option<u32>,
    pub project_id: Option<String>,
    pub degree: u32,
    pub state: Option<DocState>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GraphEdge {
    pub a: String,
    pub b: String,
    pub rel: GraphRel,
    pub origin: LinkOrigin,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeGraph {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
    /// nodes that existed before the limit was applied
    pub total_nodes: u32,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectKnowledge {
    pub project_id: String,
    pub sources: Vec<KnowledgeSource>,
    pub docs: u32,
    pub indexed: u32,
    pub adrs: Vec<DocSummary>,
    pub reports: Vec<DocSummary>,
    pub recent: Vec<DocSummary>,
    pub notes: Vec<NoteSummary>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TagCount {
    pub name: String,
    pub notes: u32,
    pub docs: u32,
}

/// Phase 11 retrieval adapter output: a bounded local passage. Nothing is sent anywhere by this engine.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RetrievedPassage {
    pub kind: HitKind,
    pub id: u32,
    pub title: String,
    pub passage: String,
    pub score: f64,
    pub project_id: Option<String>,
}
