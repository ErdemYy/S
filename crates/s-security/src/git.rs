//! Read-only Git calls (SECURITY_MODEL §4). `git.exe` is resolved from Git for Windows' registered install
//! location or its default folders — never from PATH (a project folder on PATH could plant a `git.exe`).
//! Only the operations in [`GitOp`] exist; each has a constant argument list. The working directory is a
//! [`ScopedPath`] repository root. No fetch, pull, push, commit, checkout, reset, clean, merge or rebase can be
//! expressed. Calls run with prompts disabled, optional locks off, fsmonitor off, a timeout and an output limit.
use crate::command::{CmdError, CmdOutput, run_captured};
use crate::scope::ScopedPath;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitOp {
    /// `status --porcelain=v2 --branch` — counts, branch, upstream and ahead/behind (from local refs only)
    Status,
    /// `log -1 --format=%H%x1f%ct%x1f%s` — last commit id, time and subject
    LastCommit,
}

impl GitOp {
    pub fn args(self) -> &'static [&'static str] {
        match self {
            GitOp::Status => &[
                "status",
                "--porcelain=v2",
                "--branch",
                "--untracked-files=normal",
                "--ignore-submodules=all",
            ],
            GitOp::LastCommit => &[
                "log",
                "-1",
                "--no-show-signature",
                "--format=%H%x1f%ct%x1f%s",
            ],
        }
    }
}

/// Global options placed before every operation (constant).
const SAFE_OPTS: &[&str] = &[
    "--no-pager",
    "--no-optional-locks",
    "-c",
    "core.fsmonitor=false",
    "-c",
    "core.untrackedCache=false",
    "-c",
    "core.hooksPath=NUL",
    "-c",
    "color.ui=false",
    // no transport of any kind (a partial clone must never lazily fetch missing objects)
    "-c",
    "protocol.allow=never",
];

/// Absolute path of Git for Windows' `git.exe`, or `None` when Git is not installed.
pub fn resolve_git() -> Option<PathBuf> {
    let mut c: Vec<PathBuf> = Vec::new();
    #[cfg(windows)]
    if let Ok(k) = windows_registry::LOCAL_MACHINE.open(r"SOFTWARE\GitForWindows")
        && let Ok(dir) = k.get_string("InstallPath")
    {
        c.push(PathBuf::from(dir).join(r"cmd\git.exe"));
    }
    for (var, sub) in [
        ("ProgramFiles", r"Git\cmd\git.exe"),
        ("LOCALAPPDATA", r"Programs\Git\cmd\git.exe"),
    ] {
        if let Some(v) = std::env::var_os(var) {
            c.push(PathBuf::from(v).join(sub));
        }
    }
    c.into_iter().find(|p| p.is_absolute() && p.is_file())
}

/// Proof that a repository's own configuration was checked and cannot make `git status` / `git log` execute
/// anything (ADR-0014 rev. 2). Only [`vet_repo`] creates it; [`run`] requires it.
#[derive(Debug)]
pub struct VettedRepo(());

/// Why a repository was not vetted (shown as "unavailable" with this reason; S then runs no git program).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unvetted(pub String);

const MAX_CONFIG: u64 = 256 * 1024;

/// Keys a repository's local config may contain for S to run git there. Everything else — filter / diff / merge
/// drivers, `core.fsmonitor`, `core.sshCommand`, `core.worktree`, `include` / `includeIf`, credential helpers,
/// `gpg.*`, `http.*`, partial clone / promisor settings, unknown sections — makes the repository unvetted.
/// The user's global and system configuration are the user's own environment and are not restricted.
fn allowed(section: &str, has_sub: bool, key: &str) -> bool {
    match (section, has_sub) {
        ("core", false) => matches!(
            key,
            "repositoryformatversion"
                | "filemode"
                | "bare"
                | "logallrefupdates"
                | "symlinks"
                | "ignorecase"
                | "precomposeunicode"
                | "autocrlf"
                | "eol"
                | "safecrlf"
                | "longpaths"
                | "quotepath"
                | "checkstat"
                | "trustctime"
                | "abbrev"
                | "compression"
                | "loosecompression"
                | "sparsecheckout"
                | "sparsecheckoutcone"
                | "hidedotfiles"
                | "preloadindex"
                | "fscache"
                | "multipackindex"
                | "commitgraph"
                | "splitindex"
                | "untrackedcache"
                | "protecthfs"
                | "protectntfs"
                | "warnambiguousrefs"
                | "filesreflocktimeout"
                | "packedrefstimeout"
        ),
        ("remote", true) => matches!(
            key,
            "url"
                | "pushurl"
                | "fetch"
                | "push"
                | "tagopt"
                | "prune"
                | "prunetags"
                | "mirror"
                | "skipdefaultupdate"
                | "skipfetchall"
        ),
        ("branch", true) => matches!(
            key,
            "remote" | "pushremote" | "merge" | "rebase" | "description"
        ),
        ("submodule", true) => matches!(key, "url" | "active" | "branch" | "shallow" | "ignore"),
        ("url", true) => matches!(key, "insteadof" | "pushinsteadof"),
        ("user", false) => matches!(key, "name" | "email"),
        ("init", false) => key == "defaultbranch",
        ("pull", false) => matches!(key, "rebase" | "ff"),
        ("push", false) => matches!(key, "default" | "autosetupremote" | "followtags"),
        ("fetch", false) => matches!(key, "prune" | "prunetags"),
        ("merge", false) => matches!(key, "ff" | "conflictstyle"),
        ("rebase", false) => matches!(key, "autostash" | "autosquash" | "updaterefs"),
        ("gc", false) => matches!(key, "auto" | "autopacklimit"),
        ("status", false) => matches!(key, "showuntrackedfiles" | "short" | "branch"),
        ("extensions", false) => matches!(key, "worktreeconfig" | "objectformat" | "refstorage"),
        ("lfs", false) => !key.contains("transfer"),
        ("lfs", true) => matches!(key, "access" | "locksverify"),
        (
            "advice" | "color" | "alias" | "maintenance" | "rerere" | "i18n" | "worktree"
            | "column" | "help",
            false,
        ) => true,
        _ => false,
    }
}

/// Check the repository's own configuration files (`config`, `config.worktree`) before any git call.
pub fn vet_repo(
    git_dir: &std::path::Path,
    common_dir: &std::path::Path,
) -> Result<VettedRepo, Unvetted> {
    let mut files = vec![common_dir.join("config")];
    for wt in [
        git_dir.join("config.worktree"),
        common_dir.join("config.worktree"),
    ] {
        if !files.contains(&wt) {
            files.push(wt);
        }
    }
    for f in files {
        let Ok(meta) = std::fs::symlink_metadata(&f) else {
            continue;
        };
        if crate::scope::is_reparse_point(&meta) || !meta.is_file() || meta.len() > MAX_CONFIG {
            return Err(Unvetted("config-file".into()));
        }
        let text = std::fs::read_to_string(&f).map_err(|_| Unvetted("config-unreadable".into()))?;
        check_config(&text)?;
    }
    Ok(VettedRepo(()))
}

/// Allow-list check of one config file (git-config syntax: `[section]`, `[section "sub"]`, `[section.sub]`,
/// `key = value`, boolean `key`, `#` / `;` comments). Continuation lines are refused rather than interpreted.
pub fn check_config(text: &str) -> Result<(), Unvetted> {
    let mut section = String::new();
    let mut has_sub = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.ends_with('\\') {
            return Err(Unvetted("continuation".into()));
        }
        if let Some(rest) = line.strip_prefix('[') {
            let Some(end) = rest.find(']') else {
                return Err(Unvetted("syntax".into()));
            };
            let head = rest[..end].trim();
            let (name, sub) = match head.split_once(char::is_whitespace) {
                Some((n, s)) => (n, Some(s.trim())),
                None => match head.split_once('.') {
                    Some((n, s)) => (n, Some(s)),
                    None => (head, None),
                },
            };
            section = name.to_ascii_lowercase();
            has_sub = sub.is_some();
            if section == "include" || section == "includeif" {
                return Err(Unvetted(section));
            }
            // `[section] key = value` on the header line
            let tail = rest[end + 1..].trim();
            if !tail.is_empty() && !tail.starts_with('#') && !tail.starts_with(';') {
                let key = tail
                    .split(['=', ' ', '\t'])
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_ascii_lowercase();
                if !allowed(&section, has_sub, &key) {
                    return Err(Unvetted(format!("{section}.{key}")));
                }
            }
            continue;
        }
        if section.is_empty() {
            return Err(Unvetted("syntax".into()));
        }
        let key = line
            .split(['=', ' ', '\t'])
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        if !allowed(&section, has_sub, &key) {
            return Err(Unvetted(format!("{section}.{key}")));
        }
    }
    Ok(())
}

/// Run `op` in `repo` (vetted). Errors map to Unknown/Unavailable in the UI, never to guessed values.
pub fn run(op: GitOp, repo: &ScopedPath, _vetted: &VettedRepo) -> Result<CmdOutput, CmdError> {
    let exe = resolve_git().ok_or(CmdError::NotFound)?;
    let mut cmd = Command::new(exe);
    cmd.args(SAFE_OPTS)
        .args(op.args())
        .current_dir(repo.as_path());
    // the repository is the working directory: never an inherited GIT_DIR/GIT_WORK_TREE, never an interactive prompt
    for k in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_CEILING_DIRECTORIES",
        "GIT_EXTERNAL_DIFF",
        "GIT_PAGER",
        "PAGER",
        "GIT_CONFIG_PARAMETERS",
        "GIT_CONFIG_COUNT",
        "GIT_CONFIG",
        "GIT_EXEC_PATH",
        "GIT_ASKPASS",
        "SSH_ASKPASS",
        "GIT_SSH",
        "GIT_SSH_COMMAND",
    ] {
        cmd.env_remove(k);
    }
    cmd.env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GCM_INTERACTIVE", "never")
        .env("LC_ALL", "C");
    run_captured(cmd, Duration::from_secs(6), 512 * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_config_allow_list() {
        let ok = "[core]\n\trepositoryformatversion = 0\n\tfilemode = false\n\tbare = false\n\tlogallrefupdates = true\n\tsymlinks = false\n\tignorecase = true\n[remote \"origin\"]\n\turl = https://github.com/o/r.git\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n[branch \"main\"]\n\tremote = origin\n\tmerge = refs/heads/main\n[lfs]\n\trepositoryformatversion = 0\n";
        assert!(check_config(ok).is_ok());
        for bad in [
            "[filter \"x\"]\n\tclean = touch pwned",
            "[filter.x]\n\tprocess = evil",
            "[core]\n\tfsmonitor = evil.exe",
            "[core]\n\tFSMonitor = evil.exe",
            "[core]\n\tsshCommand = evil",
            "[core]\n\tworktree = C:/elsewhere",
            "[include]\n\tpath = ../../evil.cfg",
            "[includeIf \"gitdir:C:/\"]\n\tpath = x",
            "[diff \"x\"]\n\ttextconv = evil",
            "[credential]\n\thelper = evil",
            "[gpg]\n\tprogram = evil",
            "[extensions]\n\tpartialclone = origin",
            "[remote \"origin\"]\n\tpromisor = true",
            "[lfs]\n\tstandalonetransferagent = evil",
            "[core] fsmonitor = evil",
            "[core]\n\tpager = less \\\n  evil",
            "key = before-any-section",
        ] {
            assert!(check_config(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_read_operations_exist() {
        const WRITE: [&str; 12] = [
            "fetch", "pull", "push", "commit", "checkout", "switch", "reset", "clean", "merge",
            "rebase", "gc", "config",
        ];
        for op in [GitOp::Status, GitOp::LastCommit] {
            for a in op.args() {
                assert!(!WRITE.contains(a), "{a} is a write operation");
            }
        }
        // hooks, fsmonitor and pagers are disabled for every call
        assert!(
            SAFE_OPTS.contains(&"core.hooksPath=NUL")
                && SAFE_OPTS.contains(&"core.fsmonitor=false")
                && SAFE_OPTS.contains(&"--no-pager")
        );
    }
}
