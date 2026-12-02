//! Typed storage contracts shared with the frontend (tauri-specta). Sizes and times are `f64` (exact up to 2^53,
//! i.e. 8 PiB / year 287 396) because JavaScript numbers cannot carry 64-bit integers.
use serde::{Deserialize, Serialize};
use specta::Type;

/// Data state of a scan or view (ADR-0007: incomplete data is never presented as complete).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DataState {
    /// complete within the root: every folder was read
    Available,
    Scanning,
    /// finished, but some folders were inaccessible, skipped or the time limit was reached
    Partial,
    Cancelled,
    /// older than a day, or the explorable tree is no longer in memory (summary only)
    Stale,
    PermissionDenied,
    Unsupported,
    Error,
}

impl DataState {
    pub fn as_str(self) -> &'static str {
        match self {
            DataState::Available => "available",
            DataState::Scanning => "scanning",
            DataState::Partial => "partial",
            DataState::Cancelled => "cancelled",
            DataState::Stale => "stale",
            DataState::PermissionDenied => "permissionDenied",
            DataState::Unsupported => "unsupported",
            DataState::Error => "error",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "available" => DataState::Available,
            "partial" => DataState::Partial,
            "cancelled" => DataState::Cancelled,
            "permissionDenied" => DataState::PermissionDenied,
            "unsupported" => DataState::Unsupported,
            "stale" => DataState::Stale,
            _ => DataState::Error,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum StorageRootKind {
    /// a folder the user picked in the native folder dialog
    Folder,
    /// a whole drive the user chose explicitly (fixed or removable; never network)
    Volume,
    /// a registered project (Phase 04 id), inside its granted project root
    Project,
}

impl StorageRootKind {
    pub fn as_str(self) -> &'static str {
        match self {
            StorageRootKind::Folder => "folder",
            StorageRootKind::Volume => "volume",
            StorageRootKind::Project => "project",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "volume" => StorageRootKind::Volume,
            "project" => StorageRootKind::Project,
            _ => StorageRootKind::Folder,
        }
    }
}

/// What a folder holds. Every classification carries a reason (`StorageNode.reason`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    Source,
    UserData,
    Dependency,
    GeneratedBuild,
    Cache,
    Temporary,
    /// Windows / program folders (volume scans): reported, never a cleanup candidate
    System,
    Unknown,
}

impl Category {
    pub const ALL: [Category; 8] = [
        Category::Source,
        Category::UserData,
        Category::Dependency,
        Category::GeneratedBuild,
        Category::Cache,
        Category::Temporary,
        Category::System,
        Category::Unknown,
    ];
    pub fn idx(self) -> usize {
        Self::ALL.iter().position(|c| *c == self).unwrap_or(7)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Ecosystem {
    Node,
    Rust,
    Python,
    Unity,
    Unreal,
    Git,
    None,
}

/// A recognised developer artifact folder. The table in `classify.rs` gives its category, base risk and rebuild
/// cost; recognition always needs evidence beyond the folder name (a sibling manifest or a marker file inside).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ArtifactKind {
    NodeModules,
    NextBuild,
    FrameworkBuild,
    BundlerCache,
    NodeDist,
    PnpmStore,
    RustTarget,
    RustProfile,
    RustIncremental,
    PythonVenv,
    PythonBytecode,
    PythonToolCache,
    UnityLibrary,
    UnityShaderCache,
    UnityTemp,
    UnityLogs,
    UnityObj,
    UnityBuild,
    UnrealIntermediate,
    UnrealDdc,
    UnrealBinaries,
    UnrealSaved,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Type,
)]
#[serde(rename_all = "camelCase")]
pub enum Risk {
    Low,
    Caution,
    High,
    Protected,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum RebuildCost {
    /// recreated automatically, near-instant
    Seconds,
    /// one install / build command
    Minutes,
    /// long rebuild (Unity reimport, full engine build)
    Long,
    /// not reproducible from source (user data, deliverables)
    NotRebuildable,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Sizes {
    /// sum of file lengths (what Explorer calls "Size")
    pub logical: f64,
    /// bytes allocated on disk (cluster-rounded, compressed/sparse aware), hard links counted once within the
    /// scan; `None` when the filesystem did not report it — never substituted with `logical`
    pub allocated: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScanCounts {
    pub files: u32,
    pub dirs: u32,
    /// folders S could not read (access denied); their size is not included
    pub denied: u32,
    /// symlinks / junctions / mount points seen and not followed
    pub reparse: u32,
    /// cloud placeholder files (content not downloaded; their local allocation is counted)
    pub cloud: u32,
    pub cloud_logical: f64,
    /// entries that disappeared while the scan ran
    pub vanished: u32,
    /// additional names of an already counted file (hard links) — counted once
    pub hardlinks: u32,
    pub sparse: u32,
    pub compressed: u32,
    /// folders whose sub-folders were merged into them because the in-memory node limit was reached
    pub collapsed: u32,
}

/// How sizes were measured — shown in the UI so nothing is implied.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MeasureInfo {
    /// `dirIndex` (allocation from the directory index) · `notMeasured`
    pub allocated: String,
    /// `withinScan` · `partial` (id set limit reached) · `notMeasured` (non-NTFS)
    pub hardlinks: String,
    pub filesystem: Option<String>,
    /// the per-file index kept in memory is limited; search covers indexed files only
    pub file_index_limited: bool,
    pub timed_out: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScanBrief {
    pub scan_id: u32,
    pub root_id: u32,
    pub state: DataState,
    pub started_at: f64,
    pub finished_at: f64,
    pub sizes: Sizes,
    pub counts: ScanCounts,
    pub measure: MeasureInfo,
    /// the explorable tree is in memory (this session); otherwise only the stored summary exists
    pub explorable: bool,
    /// older than 24 h
    pub old: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StorageRoot {
    pub id: u32,
    pub kind: StorageRootKind,
    /// shown to the user (local UI only; never logged)
    pub path: String,
    pub label: String,
    pub project_id: Option<String>,
    pub available: bool,
    pub added_at: f64,
    pub last: Option<ScanBrief>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum StorageScanPhase {
    Idle,
    Walking,
    Summarising,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StorageScanStatus {
    pub phase: StorageScanPhase,
    pub root_id: Option<u32>,
    pub files: u32,
    pub dirs: u32,
    pub logical: f64,
    pub elapsed_ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum NodeKind {
    Dir,
    File,
    /// remaining direct files of a folder that are not individually indexed
    OtherFiles,
    /// small children merged for display
    Others,
    /// volume space the scan did not see (system areas, other users, no access, metadata)
    Unscanned,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StorageNode {
    /// arena index (navigable for `dir`; files can be selected); synthetic nodes use `null`
    pub id: Option<u32>,
    pub name: String,
    pub kind: NodeKind,
    pub sizes: Sizes,
    pub files: u32,
    pub category: Category,
    pub ecosystem: Ecosystem,
    pub artifact: Option<ArtifactKind>,
    /// i18n key explaining the classification
    pub reason: Option<String>,
    pub protected: bool,
    pub denied: bool,
    pub collapsed: bool,
    /// latest change inside (folders) or last write (files), Unix ms
    pub modified: Option<f64>,
    pub has_children: bool,
    pub children: Vec<StorageNode>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Crumb {
    pub id: u32,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TreeView {
    pub scan: ScanBrief,
    pub path: Vec<Crumb>,
    pub node: StorageNode,
    /// volume scans: capacity of the drive (to show unscanned space); `None` for folders
    pub volume_total: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum FileSort {
    Size,
    Name,
    Modified,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FileQuery {
    pub node: u32,
    pub search: Option<String>,
    /// lowercase extension without the dot
    pub ext: Option<String>,
    pub min_size: Option<f64>,
    /// only entries not changed for at least this many days
    pub older_than_days: Option<u32>,
    pub folders: bool,
    pub sort: FileSort,
    pub offset: u32,
    pub limit: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FileRow {
    pub id: u32,
    pub name: String,
    /// folder path relative to the scan root (display only)
    pub folder: String,
    pub is_dir: bool,
    pub ext: Option<String>,
    pub sizes: Sizes,
    pub modified: Option<f64>,
    pub category: Category,
    pub artifact: Option<ArtifactKind>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FilePage {
    pub total: u32,
    pub rows: Vec<FileRow>,
    /// files below the per-folder index threshold are not individually listed
    pub index_note: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExtStat {
    pub ext: String,
    pub files: u32,
    pub logical: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRef {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CleanupCandidate {
    pub id: u32,
    pub name: String,
    /// relative to the scan root (display only)
    pub rel_path: String,
    pub sizes: Sizes,
    pub files: u32,
    pub category: Category,
    pub ecosystem: Ecosystem,
    pub artifact: ArtifactKind,
    pub rebuild: RebuildCost,
    pub risk: Risk,
    /// i18n keys: why it is a candidate, and every caution
    pub reasons: Vec<String>,
    pub project: Option<ProjectRef>,
    /// processes of the owning project are verifiably running (Phase 04 runtime evidence)
    pub project_running: bool,
    pub modified: Option<f64>,
    /// nested inside another candidate (e.g. `incremental` inside `target`)
    pub nested: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ItemStatus {
    /// verified: path, identity and content unchanged since the scan
    Ok,
    Protected,
    HighRisk,
    NotCandidate,
    /// files were added, removed or modified since the scan — rescan first
    Changed,
    /// the item or something inside could not be read
    Inaccessible,
    /// path now resolves elsewhere (junction / symlink) or outside the root
    OutOfScope,
    /// too many entries to verify within the limit
    TooLarge,
    /// already covered by a selected parent folder
    Duplicate,
    Gone,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanItem {
    pub id: u32,
    pub name: String,
    pub rel_path: String,
    pub status: ItemStatus,
    pub sizes: Sizes,
    pub files: u32,
    pub risk: Risk,
    pub rebuild: RebuildCost,
    pub artifact: Option<ArtifactKind>,
    pub reasons: Vec<String>,
    /// files with more than one name (hard links): removing this item frees less than its size
    pub shared_files: u32,
    /// links (junctions/symlinks) inside: the links would be removed, never their targets
    pub links_inside: u32,
    pub project: Option<ProjectRef>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum CleanupMode {
    /// verification only — nothing is moved or deleted
    DryRun,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CleanupCapability {
    pub mode: CleanupMode,
    /// i18n key: why real cleanup is not enabled
    pub reason: String,
    pub recycle_bin_only: bool,
    pub permanent_delete: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CleanupPlan {
    /// single-use, 120 s, bound to exactly these verified items
    pub token: Option<String>,
    pub expires_in_ms: u32,
    pub mode: CleanupMode,
    pub items: Vec<PlanItem>,
    /// verified items only
    pub total: Sizes,
    /// i18n keys (rebuild steps, Recycle Bin note, …)
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CleanupResult {
    pub mode: CleanupMode,
    /// items re-verified at execution time
    pub verified: u32,
    /// what a real cleanup would have moved to the Recycle Bin
    pub would_move: Sizes,
    pub moved: u32,
    pub items: Vec<PlanItem>,
    pub cancelled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CatSize {
    pub category: Category,
    pub logical: f64,
    pub allocated: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NamedSize {
    pub name: String,
    pub logical: f64,
    pub allocated: Option<f64>,
    pub artifact: Option<ArtifactKind>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectStorage {
    pub project: ProjectRef,
    pub scan_id: u32,
    pub root_id: u32,
    pub measured_at: f64,
    pub state: DataState,
    pub total: Sizes,
    pub by_category: Vec<CatSize>,
    pub artifacts: Vec<NamedSize>,
    pub large_files: Vec<NamedSize>,
    /// change of the logical total since the previous scan that covered the project
    pub delta: Option<f64>,
    pub previous_at: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VolumeInfo {
    /// `C:\`
    pub root: String,
    pub label: Option<String>,
    pub filesystem: Option<String>,
    pub kind: String,
    pub total: Option<f64>,
    pub free: Option<f64>,
    /// a whole-volume scan may be started (fixed/removable, local)
    pub scannable: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VolumePoint {
    pub at: f64,
    pub total: f64,
    pub free: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScanHistoryRow {
    pub scan_id: u32,
    pub root_id: u32,
    pub started_at: f64,
    pub finished_at: f64,
    pub state: DataState,
    pub sizes: Sizes,
    pub files: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub name: String,
    pub before: f64,
    pub after: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    pub root_id: u32,
    pub before: ScanHistoryRow,
    pub after: ScanHistoryRow,
    /// top-level folders whose logical size changed the most (two separately measured scans)
    pub folders: Vec<Change>,
    pub categories: Vec<Change>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StorageLimits {
    pub max_nodes: u32,
    pub max_file_nodes: u32,
    pub scan_timeout_s: u32,
    pub verify_max_entries: u32,
    pub scans_per_root: u32,
    pub volume_history_days: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub volumes: Vec<VolumeInfo>,
    pub roots: Vec<StorageRoot>,
    pub scan: StorageScanStatus,
    pub cleanup: CleanupCapability,
    pub history_scans: u32,
    pub history_samples: u32,
    pub limits: StorageLimits,
}
