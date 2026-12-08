//! Git Center (Phase 22, ADR-0033). Same gate as `git`: the repository's own config was vetted, hooks / fsmonitor /
//! external diff / textconv / transports are off, the program is Git for Windows only.
//!
//! [`HubWrite`] is the complete list of changes S can make in a user's repository. None of them can discard work:
//! `switch` without `--force` / `--discard-changes` refuses when local changes would be overwritten, and paths are
//! literal (no pathspec magic). There is no reset --hard, clean, stash, merge, rebase, amend, branch delete, fetch,
//! pull or push. Callers run a write only for a plan the user approved.
use crate::command::{CmdError, CmdOutput, run_captured};
use crate::git::{CommitId, VettedRepo, base_cmd};
use crate::scope::ScopedPath;
use std::time::Duration;

/// Output limit of patch reads; a longer patch is cut and marked.
pub const PATCH_MAX: usize = 400 * 1024;
const LIST_MAX: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HubRead {
    /// branches, remote refs and tags: newest first, at most 400
    Refs,
    /// `status --porcelain=v1 -z` with every untracked file
    Files,
    /// index entries that differ from HEAD, with blob ids (binds an approved commit to what is staged)
    StagedRaw,
    /// newest 60 commits of the current branch
    Log,
    /// message and changed files of one commit
    Commit(CommitId),
    CommitPatch(CommitId),
    /// unified diff of the index (`staged`) or of the working tree, optionally of one file
    Diff {
        staged: bool,
        path: Option<RepoPath>,
    },
    Worktrees,
    Head,
    /// loose / packed object counts
    Objects,
    /// the user's effective `commit.gpgSign` and `core.hooksPath` (names only matter, values are not shown)
    SignConfig,
}

/// A path relative to the repository: no drive, no `..`, no control characters, not inside `.git`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RepoPath(String);
impl RepoPath {
    pub fn parse(s: &str) -> Option<Self> {
        let ok = !s.is_empty()
            && s.len() <= 1000
            && !s.starts_with('/')
            && !s.contains(['\\', ':'])
            && !s.chars().any(char::is_control)
            && s.trim_end_matches('/')
                .split('/')
                .all(|c| !c.is_empty() && c != "." && c != ".." && !c.eq_ignore_ascii_case(".git"));
        ok.then(|| RepoPath(s.to_owned()))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A branch name S accepts (a strict subset of `git check-ref-format`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchName(String);
impl BranchName {
    pub fn parse(s: &str) -> Option<Self> {
        let ok = (1..=120).contains(&s.len())
            && s != "HEAD"
            && !s.starts_with("refs/")
            && s.bytes().all(|b| {
                b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'/' | b'#')
            })
            && !s.contains("..")
            && s.split('/').all(|c| {
                !c.is_empty()
                    && !c.starts_with(['.', '-'])
                    && !c.ends_with('.')
                    && !c.ends_with(".lock")
            });
        ok.then(|| BranchName(s.to_owned()))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HubWrite {
    /// new branch at a known commit; the working tree does not change
    CreateBranch {
        name: BranchName,
        at: CommitId,
    },
    /// refuses when uncommitted or ignored files would be overwritten
    Switch {
        name: BranchName,
    },
    Stage {
        paths: Vec<RepoPath>,
    },
    /// takes files out of the next commit; their content stays as it is
    Unstage {
        paths: Vec<RepoPath>,
    },
    /// commits exactly what is staged, with the user's text; no hooks, no signature, never an amend
    Commit {
        message: String,
    },
}

pub const PATHS_MAX: usize = 100;
pub const MESSAGE_MAX: usize = 8000;

const DIFF: [&str; 4] = [
    "--no-ext-diff",
    "--no-textconv",
    "--no-color",
    "--ignore-submodules=all",
];

impl HubRead {
    fn args(&self) -> Vec<String> {
        let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        match self {
            HubRead::Refs => v(&[
                "for-each-ref",
                "--count=400",
                "--sort=-creatordate",
                "--format=%(refname)%1f%(objectname)%1f%(creatordate:unix)%1f%(upstream:short)%1f%(upstream:track,nobracket)%1f%(HEAD)%1f%(symref)%1f%(contents:subject)",
                "refs/heads",
                "refs/remotes",
                "refs/tags",
            ]),
            HubRead::Files => v(&[
                "status",
                "--porcelain=v1",
                "-z",
                "--untracked-files=all",
                "--ignore-submodules=all",
            ]),
            HubRead::StagedRaw => {
                let mut a = v(&[
                    "diff",
                    "--cached",
                    "--raw",
                    "-z",
                    "--no-abbrev",
                    "--no-renames",
                ]);
                a.extend(v(&DIFF));
                a
            }
            HubRead::Log => v(&[
                "log",
                "-60",
                "--no-show-signature",
                "--no-color",
                "--format=%H%x1f%ct%x1f%an%x1f%s%x1f%P%x1e",
            ]),
            HubRead::Commit(c) => {
                let mut a = v(&[
                    "show",
                    "--no-show-signature",
                    "--numstat",
                    "-z",
                    "--no-renames",
                ]);
                a.extend(v(&DIFF));
                a.push("--format=%H%x1f%ct%x1f%an%x1f%P%x1f%B%x1e".into());
                a.extend(v(&["--end-of-options", c.as_str(), "--"]));
                a
            }
            HubRead::CommitPatch(c) => {
                let mut a = v(&["show", "--no-show-signature", "--format=", "--unified=3"]);
                a.extend(v(&DIFF));
                a.extend(v(&["--end-of-options", c.as_str(), "--"]));
                a
            }
            HubRead::Diff { staged, path } => {
                let mut a = v(&["diff", "--unified=3"]);
                a.extend(v(&DIFF));
                if *staged {
                    a.push("--cached".into());
                }
                a.push("--".into());
                a.extend(path.iter().map(|p| p.0.clone()));
                a
            }
            HubRead::Worktrees => v(&["worktree", "list", "--porcelain", "-z"]),
            HubRead::Head => v(&["rev-parse", "--verify", "--quiet", "HEAD^{commit}"]),
            HubRead::Objects => v(&["count-objects", "-v"]),
            HubRead::SignConfig => v(&["config", "--type=bool", "--get", "commit.gpgSign"]),
        }
    }
    fn limit(&self) -> usize {
        match self {
            HubRead::CommitPatch(_) | HubRead::Diff { .. } => PATCH_MAX,
            _ => LIST_MAX,
        }
    }
}

/// Run a read. The flag says that the output reached its limit and was cut.
pub fn read(
    op: &HubRead,
    repo: &ScopedPath,
    _vetted: &VettedRepo,
) -> Result<(CmdOutput, bool), CmdError> {
    let mut cmd = base_cmd(repo.as_path())?;
    cmd.env("GIT_LITERAL_PATHSPECS", "1").args(op.args());
    let limit = op.limit();
    let o = run_captured(cmd, Duration::from_secs(20), limit as u64)?;
    let cut = o.stdout.len() >= limit;
    Ok((o, cut))
}

impl HubWrite {
    pub fn valid(&self) -> bool {
        match self {
            HubWrite::Stage { paths } | HubWrite::Unstage { paths } => {
                (1..=PATHS_MAX).contains(&paths.len())
            }
            HubWrite::Commit { message } => {
                !message.trim().is_empty()
                    && message.len() <= MESSAGE_MAX
                    && !message
                        .chars()
                        .any(|c| c.is_control() && c != '\n' && c != '\t')
            }
            _ => true,
        }
    }
    /// The exact arguments after S's fixed safety options; shown to the user in the plan.
    pub fn args(&self) -> Vec<String> {
        let with = |a: &[&str], p: &[RepoPath]| {
            a.iter()
                .map(|s| s.to_string())
                .chain(p.iter().map(|p| p.0.clone()))
                .collect::<Vec<_>>()
        };
        match self {
            HubWrite::CreateBranch { name, at } => {
                with(&["branch", "--no-track", name.as_str(), at.as_str()], &[])
            }
            HubWrite::Switch { name } => with(
                &[
                    "switch",
                    "--no-guess",
                    "--no-overwrite-ignore",
                    "--no-recurse-submodules",
                    name.as_str(),
                ],
                &[],
            ),
            HubWrite::Stage { paths } => with(&["add", "--all", "--"], paths),
            HubWrite::Unstage { paths } => with(&["restore", "--staged", "--"], paths),
            HubWrite::Commit { message } => with(
                &[
                    "commit",
                    "--no-gpg-sign",
                    "--cleanup=whitespace",
                    "-m",
                    message,
                ],
                &[],
            ),
        }
    }
}

/// Run one approved write. `Ok(false)`: git refused and changed nothing it would have had to discard.
pub fn write(op: &HubWrite, repo: &ScopedPath, _vetted: &VettedRepo) -> Result<bool, CmdError> {
    if !op.valid() {
        return Err(CmdError::Spawn);
    }
    let mut cmd = base_cmd(repo.as_path())?;
    cmd.args([
        "-c",
        "gc.auto=0",
        "-c",
        "maintenance.auto=false",
        "-c",
        "submodule.recurse=false",
    ])
    .env("GIT_LITERAL_PATHSPECS", "1")
    .env("GIT_EDITOR", "false")
    .args(op.args());
    Ok(run_captured(cmd, Duration::from_secs(120), 64 * 1024)?.code == Some(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_paths() {
        for ok in ["main", "feature/x-1", "fix/#12", "v1.2"] {
            assert!(BranchName::parse(ok).is_some(), "{ok}");
        }
        for bad in [
            "",
            "-f",
            "a..b",
            "a//b",
            "/a",
            "a/",
            "a b",
            "a~1",
            "a^",
            "a:b",
            "x.lock",
            "x/.y",
            "HEAD",
            "refs/heads/x",
            "a/-b",
            "@{u}",
            "a\\b",
            "x.",
        ] {
            assert!(BranchName::parse(bad).is_none(), "{bad}");
        }
        for ok in ["a.txt", "src/ğ ü.rs", "-x", "dir/"] {
            assert!(RepoPath::parse(ok).is_some(), "{ok}");
        }
        for bad in [
            "",
            "/a",
            "../a",
            "a/../b",
            "C:/x",
            "a\\b",
            ".git/config",
            "x/.GIT/hooks",
            ":(top)x",
            "a\nb",
            "a//b",
        ] {
            assert!(RepoPath::parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn writes_cannot_discard_work_or_reach_a_remote() {
        let p = vec![RepoPath::parse("-x").unwrap()];
        let b = BranchName::parse("b").unwrap();
        let at = CommitId::parse(&"a".repeat(40)).unwrap();
        for w in [
            HubWrite::CreateBranch {
                name: b.clone(),
                at,
            },
            HubWrite::Switch { name: b },
            HubWrite::Stage { paths: p.clone() },
            HubWrite::Unstage { paths: p },
            HubWrite::Commit {
                message: "m".into(),
            },
        ] {
            let a = w.args();
            for bad in [
                "--force",
                "-f",
                "--hard",
                "--discard-changes",
                "--amend",
                "--worktree",
                "push",
                "fetch",
                "pull",
                "clean",
                "stash",
                "reset",
                "merge",
                "rebase",
                "-D",
                "-C",
            ] {
                assert!(!a.iter().any(|x| x == bad), "{bad} in {a:?}");
            }
            // user paths only ever follow `--`
            if let Some(i) = a.iter().position(|x| x == "-x") {
                assert!(a[..i].contains(&"--".to_string()));
            }
        }
        assert!(
            !HubWrite::Commit {
                message: " \n".into()
            }
            .valid()
        );
        assert!(
            !HubWrite::Commit {
                message: "a\u{1b}[2J".into()
            }
            .valid()
        );
        assert!(!HubWrite::Stage { paths: vec![] }.valid());
    }
}
