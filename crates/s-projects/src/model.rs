//! Typed contracts shared with the frontend (specta → `bindings.ts`). Live project data only: demo projects
//! stay in the frontend prototype data and never pass through these types.
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type,
)]
#[serde(rename_all = "camelCase")]
pub enum Tech {
    Node,
    React,
    NextJs,
    Vue,
    Python,
    FastApi,
    Django,
    Flask,
    Rust,
    Tauri,
    Unity,
    Unreal,
    DotNet,
    Java,
    Go,
    Cpp,
    DockerCompose,
    Flutter,
    Git,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ProjectStatus {
    Available,
    Discovering,
    Updating,
    Missing,
    PermissionDenied,
    Unsupported,
    Error,
}

impl ProjectStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            ProjectStatus::Available => "available",
            ProjectStatus::Discovering => "discovering",
            ProjectStatus::Updating => "updating",
            ProjectStatus::Missing => "missing",
            ProjectStatus::PermissionDenied => "permissionDenied",
            ProjectStatus::Unsupported => "unsupported",
            ProjectStatus::Error => "error",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "available" => ProjectStatus::Available,
            "discovering" => ProjectStatus::Discovering,
            "updating" => ProjectStatus::Updating,
            "missing" => ProjectStatus::Missing,
            "permissionDenied" => ProjectStatus::PermissionDenied,
            "unsupported" => ProjectStatus::Unsupported,
            _ => ProjectStatus::Error,
        }
    }
}

/// Why a technology was detected: the file (relative to the project root) that proves it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    pub tech: Tech,
    pub file: String,
}

/// A part of a multi-component project (monorepo package, `backend/`, `src-tauri/`, …). `path` is relative.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Component {
    pub path: String,
    pub techs: Vec<Tech>,
}

/// Detection result stored with the project record (JSON) — facts read from manifests and file signatures.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScanInfo {
    pub techs: Vec<Tech>,
    pub evidence: Vec<Evidence>,
    pub components: Vec<Component>,
    pub languages: Vec<String>,
    pub package_managers: Vec<String>,
    pub build_systems: Vec<String>,
    pub manifests: Vec<String>,
    /// first paragraph of README / manifest description — plain text, ≤ 240 chars, rendered as text only
    pub description: Option<String>,
    pub unity_version: Option<String>,
    /// `.sln` directly in the root (relative)
    pub solution: Option<String>,
    pub has_git: bool,
    /// top-level folders and file count seen during detection (structure summary, bounded)
    pub top_dirs: Vec<String>,
    pub top_files: u32,
    /// last known Git state (computed at scan time and whenever Project Details reads Git; never per card)
    #[serde(default)]
    pub git_summary: Option<GitSummary>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum GitState {
    Clean,
    Modified,
    /// the last read failed or timed out
    Unknown,
    /// Git not installed, repository config restricted (ADR-0014), or git dir outside scope
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GitSummary {
    pub state: GitState,
    /// staged + unstaged + untracked + conflicted (when known)
    pub changes: Option<u32>,
    /// when S read it (ms)
    pub at: f64,
}

impl GitSummary {
    /// `None` for a folder that is not a repository.
    pub fn from_info(g: &GitInfo) -> Option<Self> {
        let state = match g.availability {
            GitAvailability::NotRepository => return None,
            GitAvailability::GitNotInstalled
            | GitAvailability::Restricted
            | GitAvailability::Unsupported => GitState::Unavailable,
            GitAvailability::Error => GitState::Unknown,
            GitAvailability::Available => match (g.staged, g.unstaged, g.untracked, g.conflicted) {
                (Some(a), Some(b), Some(c), Some(d)) => {
                    let n = a + b + c + d;
                    return Some(GitSummary {
                        state: if n == 0 {
                            GitState::Clean
                        } else {
                            GitState::Modified
                        },
                        changes: Some(n),
                        at: g.at,
                    });
                }
                _ => GitState::Unknown,
            },
        };
        Some(GitSummary {
            state,
            changes: None,
            at: g.at,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum RootKind {
    /// the folder is one project
    Single,
    /// projects are discovered below the folder
    Parent,
}

impl RootKind {
    pub fn as_str(self) -> &'static str {
        match self {
            RootKind::Single => "single",
            RootKind::Parent => "parent",
        }
    }
    pub fn parse(s: &str) -> Self {
        if s == "single" {
            RootKind::Single
        } else {
            RootKind::Parent
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub projects: u32,
    pub dirs_visited: u32,
    pub skipped_reparse: u32,
    pub skipped_excluded: u32,
    pub skipped_denied: u32,
    /// the directory limit was reached before the walk finished
    pub truncated: bool,
    pub cancelled: bool,
    pub timed_out: bool,
    pub ms: u32,
    /// i18n key when the root itself could not be scanned
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RootInfo {
    pub id: u32,
    pub path: String,
    pub kind: RootKind,
    pub added_at: f64,
    pub last_scan: Option<f64>,
    pub last: Option<ScanReport>,
    /// the folder is currently reachable
    pub available: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub id: String,
    pub root_id: u32,
    pub name: String,
    pub path: String,
    pub status: ProjectStatus,
    pub techs: Vec<Tech>,
    pub languages: Vec<String>,
    pub description: Option<String>,
    pub has_git: bool,
    /// cached Git state (`None` = not a repository)
    pub git: Option<GitSummary>,
    pub favorite: bool,
    pub archived: bool,
    pub hidden: bool,
    pub category: String,
    /// last interaction S itself performed or observed (opened from S, tool launched) — not general activity
    pub last_interaction: Option<f64>,
    pub last_scan: f64,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDetail {
    pub summary: ProjectSummary,
    pub scan: ScanInfo,
    pub notes: String,
    pub first_seen: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ScanPhase {
    Idle,
    Discovering,
    Updating,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScanStatus {
    pub phase: ScanPhase,
    pub root_id: Option<u32>,
    pub dirs_visited: u32,
    pub found: u32,
}

// ── Git ──
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum GitAvailability {
    Available,
    NotRepository,
    /// git.exe not installed: file-based facts only, counts unknown
    GitNotInstalled,
    /// e.g. gitdir outside the granted root
    Unsupported,
    /// the repository's own config could make git run a program (filter, fsmonitor, include, …): S runs no git
    /// there; file-based facts only, counts and last commit unavailable
    Restricted,
    Error,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RemoteInfo {
    pub name: String,
    /// credentials (user:token@) removed
    pub url: String,
    /// github | gitlab | bitbucket | azure | other
    pub provider: String,
    pub owner: Option<String>,
    pub repo: Option<String>,
    /// https web page built from validated owner/repo (known providers only)
    pub web_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GitInfo {
    pub availability: GitAvailability,
    pub branch: Option<String>,
    pub detached: bool,
    pub head: Option<String>,
    pub commit_time: Option<f64>,
    pub commit_subject: Option<String>,
    pub staged: Option<u32>,
    pub unstaged: Option<u32>,
    pub untracked: Option<u32>,
    pub conflicted: Option<u32>,
    /// merge | rebase | cherryPick | revert | bisect
    pub operation: Option<String>,
    pub upstream: Option<String>,
    /// relative to the last fetch (local refs only — S never fetches)
    pub ahead: Option<u32>,
    pub behind: Option<u32>,
    /// FETCH_HEAD modification time (when the user last fetched), if any
    pub last_fetch: Option<f64>,
    pub remotes: Vec<RemoteInfo>,
    /// first config entry that prevented git from running (`filter.clean`, `core.fsmonitor`, `include`, …)
    pub restricted: Option<String>,
    pub at: f64,
}

// ── Runtime ──
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Confidence {
    Verified,
    Probable,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum RuntimeState {
    Running,
    /// nothing verified — not proof that the project is stopped
    NoVerified,
    Partial,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeProcess {
    pub pid: u32,
    pub start: f64,
    pub name: String,
    pub confidence: Confidence,
    /// i18n key of the evidence (`proj.ev.exeUnderRoot`, …)
    pub evidence: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RuntimePort {
    pub port: u16,
    pub proto: String,
    pub bind: String,
    pub pid: u32,
    pub confidence: Confidence,
    pub evidence: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeContainer {
    pub name: String,
    pub state: String,
    pub published: Vec<u16>,
    pub confidence: Confidence,
    pub evidence: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeInfo {
    pub state: RuntimeState,
    pub processes: Vec<RuntimeProcess>,
    pub ports: Vec<RuntimePort>,
    pub containers: Vec<RuntimeContainer>,
    /// which inputs were missing (`proj.rt.noProcesses`, `proj.rt.noDocker`, …)
    pub gaps: Vec<String>,
    pub at: f64,
}

/// Runtime state per project (gallery filter); one process walk for all projects.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RunningRow {
    pub id: String,
    pub state: RuntimeState,
}

// ── Tools ──
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ToolInfo {
    pub id: s_security::launch::ToolId,
    pub available: bool,
    pub label: String,
    pub reason: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(a: GitAvailability, counts: Option<(u32, u32, u32, u32)>) -> GitInfo {
        let (s, u, t, c) = counts
            .map(|(a, b, c, d)| (Some(a), Some(b), Some(c), Some(d)))
            .unwrap_or((None, None, None, None));
        GitInfo {
            availability: a,
            branch: None,
            detached: false,
            head: None,
            commit_time: None,
            commit_subject: None,
            staged: s,
            unstaged: u,
            untracked: t,
            conflicted: c,
            operation: None,
            upstream: None,
            ahead: None,
            behind: None,
            last_fetch: None,
            remotes: vec![],
            restricted: None,
            at: 7.0,
        }
    }

    #[test]
    fn git_summary_states() {
        let st = |a, c| GitSummary::from_info(&info(a, c)).map(|s| (s.state, s.changes));
        assert_eq!(
            st(GitAvailability::Available, Some((0, 0, 0, 0))),
            Some((GitState::Clean, Some(0)))
        );
        assert_eq!(
            st(GitAvailability::Available, Some((1, 2, 3, 0))),
            Some((GitState::Modified, Some(6)))
        );
        assert_eq!(
            st(GitAvailability::Available, None),
            Some((GitState::Unknown, None)),
            "counts missing → unknown, never clean"
        );
        assert_eq!(
            st(GitAvailability::Error, None),
            Some((GitState::Unknown, None))
        );
        for a in [
            GitAvailability::GitNotInstalled,
            GitAvailability::Restricted,
            GitAvailability::Unsupported,
        ] {
            assert_eq!(st(a, None), Some((GitState::Unavailable, None)));
        }
        assert_eq!(st(GitAvailability::NotRepository, None), None);
    }
}
