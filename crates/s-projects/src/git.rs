//! Read-only Git intelligence. Branch, HEAD, upstream, remotes and in-progress operations are read directly from
//! `.git` files (no program runs); counts, ahead/behind and the last commit come from the two fixed `git.exe`
//! calls in `s_security::git` when Git for Windows is installed. Ahead/behind compare local refs only, i.e. they
//! are as fresh as the user's last fetch — S never fetches. Remote URLs are shown without credentials.
use crate::model::{GitAvailability, GitInfo, RemoteInfo};
use s_security::git::{GitOp, run};
use s_security::scope::ScopedPath;
use std::path::{Path, PathBuf};

const MAX_FILE: u64 = 1024 * 1024;

fn read(p: &Path) -> Option<String> {
    let m = std::fs::metadata(p).ok()?;
    (m.is_file() && m.len() <= MAX_FILE)
        .then(|| std::fs::read_to_string(p).ok())
        .flatten()
}

/// The repository's git directory: `.git/` or the target of a `.git` file (worktrees, submodules) — which must
/// itself be inside `scope_root` (the granted discovery root); otherwise `Err(Unsupported)`.
pub fn git_dir(project: &Path, scope_root: &Path) -> Result<PathBuf, GitAvailability> {
    let dotgit = project.join(".git");
    let meta = std::fs::symlink_metadata(&dotgit).map_err(|_| GitAvailability::NotRepository)?;
    if s_security::scope::is_reparse_point(&meta) {
        return Err(GitAvailability::Unsupported);
    }
    if meta.is_dir() {
        return Ok(dotgit);
    }
    let s = read(&dotgit).ok_or(GitAvailability::Error)?;
    let target = s
        .lines()
        .find_map(|l| l.strip_prefix("gitdir:"))
        .map(str::trim)
        .ok_or(GitAvailability::Error)?;
    let p = Path::new(target);
    let abs = if p.is_absolute() {
        p.to_path_buf()
    } else {
        project.join(p)
    };
    ScopedPath::new(&abs, &[scope_root.to_path_buf()])
        .map(ScopedPath::into_path)
        .map_err(|_| GitAvailability::Unsupported)
}

/// Where `refs/` and `packed-refs` live (`commondir` for linked worktrees).
pub fn common_dir(gd: &Path) -> PathBuf {
    match read(&gd.join("commondir")) {
        Some(c) => {
            let c = c.trim();
            let p = Path::new(c);
            let abs = if p.is_absolute() {
                p.to_path_buf()
            } else {
                gd.join(p)
            };
            if abs.is_dir() { abs } else { gd.to_path_buf() }
        }
        None => gd.to_path_buf(),
    }
}

fn resolve_ref(common: &Path, name: &str) -> Option<String> {
    if !valid_ref(name) {
        return None;
    }
    if let Some(s) = read(&common.join(name.replace('/', "\\"))) {
        let s = s.trim();
        if is_sha(s) {
            return Some(s.to_string());
        }
    }
    read(&common.join("packed-refs"))?.lines().find_map(|l| {
        let (sha, r) = l.split_once(' ')?;
        (r.trim() == name && is_sha(sha)).then(|| sha.to_string())
    })
}

fn is_sha(s: &str) -> bool {
    (s.len() == 40 || s.len() == 64) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// A ref name as written by Git: no `..`, no backslash, no control chars, inside `refs/`.
fn valid_ref(name: &str) -> bool {
    name.starts_with("refs/")
        && !name.contains("..")
        && !name.contains('\\')
        && !name.chars().any(|c| c.is_control() || c == ':')
        && name.len() < 256
}

/// Minimal reader for `.git/config`: `[remote "x"] url` and `[branch "x"] remote/merge`.
#[derive(Debug, Default)]
struct Config {
    remotes: Vec<(String, String)>,
    branches: Vec<(String, String, String)>,
}

fn parse_config(s: &str) -> Config {
    let mut c = Config::default();
    let mut section: Option<(String, String)> = None;
    let mut br: Option<(String, String, String)> = None;
    let flush = |br: &mut Option<(String, String, String)>, c: &mut Config| {
        if let Some(b) = br.take() {
            c.branches.push(b);
        }
    };
    for line in s.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            flush(&mut br, &mut c);
            section = t
                .trim_start_matches('[')
                .trim_end_matches(']')
                .split_once(' ')
                .map(|(k, n)| {
                    (
                        k.to_ascii_lowercase(),
                        n.trim().trim_matches('"').to_string(),
                    )
                });
            if let Some((k, n)) = &section
                && k == "branch"
            {
                br = Some((n.clone(), String::new(), String::new()));
            }
            continue;
        }
        let Some((k, v)) = t.split_once('=') else {
            continue;
        };
        let (k, v) = (
            k.trim().to_ascii_lowercase(),
            v.trim().trim_matches('"').to_string(),
        );
        match (&section, k.as_str()) {
            (Some((s, n)), "url") if s == "remote" => c.remotes.push((n.clone(), v)),
            (Some((s, _)), "remote") if s == "branch" => {
                if let Some(b) = br.as_mut() {
                    b.1 = v;
                }
            }
            (Some((s, _)), "merge") if s == "branch" => {
                if let Some(b) = br.as_mut() {
                    b.2 = v;
                }
            }
            _ => {}
        }
    }
    flush(&mut br, &mut c);
    c
}

/// Remove credentials from a remote URL: `https://user:token@host/x` → `https://host/x`.
pub fn redact_url(url: &str) -> String {
    let u = url.trim();
    if let Some((scheme, rest)) = u.split_once("://") {
        let (auth_host, path) = rest
            .split_once('/')
            .map(|(a, p)| (a, format!("/{p}")))
            .unwrap_or((rest, String::new()));
        let host = auth_host
            .rsplit_once('@')
            .map(|(_, h)| h)
            .unwrap_or(auth_host);
        let user = auth_host.rsplit_once('@').map(|(a, _)| a);
        // keep a plain ssh "git@" user (not a secret); drop anything else
        let keep = scheme.eq_ignore_ascii_case("ssh") && user == Some("git");
        return format!("{scheme}://{}{host}{path}", if keep { "git@" } else { "" });
    }
    // scp-like `git@github.com:owner/repo.git`
    match u.split_once('@') {
        Some(("git", rest)) => format!("git@{rest}"),
        Some((_, rest)) => rest.to_string(),
        None => u.to_string(),
    }
}

fn name_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && s != "."
        && s != ".."
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Provider, owner, repository and a safe https web URL (known hosts only, validated names).
pub fn remote_info(name: &str, raw: &str) -> RemoteInfo {
    let url = redact_url(raw);
    let (host, path) = if let Some((_, rest)) = url.split_once("://") {
        let rest = rest.trim_start_matches("git@");
        rest.split_once('/')
            .map(|(h, p)| {
                (
                    h.split(':').next().unwrap_or(h).to_ascii_lowercase(),
                    p.to_string(),
                )
            })
            .unwrap_or((rest.to_ascii_lowercase(), String::new()))
    } else if let Some((h, p)) = url.trim_start_matches("git@").split_once(':') {
        (h.to_ascii_lowercase(), p.to_string())
    } else {
        (String::new(), String::new())
    };
    let provider = match host.as_str() {
        "github.com" => "github",
        "gitlab.com" => "gitlab",
        "bitbucket.org" => "bitbucket",
        h if h.ends_with("dev.azure.com") || h.ends_with("visualstudio.com") => "azure",
        _ => "other",
    };
    let parts: Vec<&str> = path
        .trim_end_matches('/')
        .trim_end_matches(".git")
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();
    let (owner, repo) = if parts.len() == 2
        && name_ok(parts[0])
        && name_ok(parts[1])
        && provider != "other"
        && provider != "azure"
    {
        (Some(parts[0].to_string()), Some(parts[1].to_string()))
    } else {
        (None, None)
    };
    let web_url = match (&owner, &repo) {
        (Some(o), Some(r)) => Some(format!("https://{host}/{o}/{r}")),
        _ => None,
    };
    RemoteInfo {
        name: name.chars().take(64).collect(),
        url,
        provider: provider.into(),
        owner,
        repo,
        web_url,
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct StatusCounts {
    pub staged: u32,
    pub unstaged: u32,
    pub untracked: u32,
    pub conflicted: u32,
    pub ahead: Option<u32>,
    pub behind: Option<u32>,
    pub upstream: Option<String>,
}

/// Parse `git status --porcelain=v2 --branch`.
pub fn parse_status(out: &str) -> StatusCounts {
    let mut s = StatusCounts::default();
    for l in out.lines() {
        if let Some(r) = l.strip_prefix("# branch.upstream ") {
            s.upstream = Some(r.trim().chars().take(200).collect());
        } else if let Some(r) = l.strip_prefix("# branch.ab ") {
            let mut it = r.split_whitespace();
            s.ahead = it
                .next()
                .and_then(|a| a.trim_start_matches('+').parse().ok());
            s.behind = it
                .next()
                .and_then(|b| b.trim_start_matches('-').parse().ok());
        } else if l.starts_with("1 ") || l.starts_with("2 ") {
            let xy = l.as_bytes().get(2..4).unwrap_or(b"..");
            if xy[0] != b'.' {
                s.staged += 1;
            }
            if xy[1] != b'.' {
                s.unstaged += 1;
            }
        } else if l.starts_with("u ") {
            s.conflicted += 1;
        } else if l.starts_with("? ") {
            s.untracked += 1;
        }
    }
    s
}

/// Everything S shows about a repository. File-based facts are always attempted; command-based facts are
/// `None` (shown as unknown) when Git is not installed or a call fails.
pub fn inspect(project: &ScopedPath, scope_root: &Path, now: f64) -> GitInfo {
    let mut g = GitInfo {
        availability: GitAvailability::Available,
        branch: None,
        detached: false,
        head: None,
        commit_time: None,
        commit_subject: None,
        staged: None,
        unstaged: None,
        untracked: None,
        conflicted: None,
        operation: None,
        upstream: None,
        ahead: None,
        behind: None,
        last_fetch: None,
        remotes: vec![],
        restricted: None,
        at: now,
    };
    let gd = match git_dir(project.as_path(), scope_root) {
        Ok(d) => d,
        Err(a) => {
            g.availability = a;
            return g;
        }
    };
    let common = common_dir(&gd);
    if let Some(head) = read(&gd.join("HEAD")) {
        let h = head.trim();
        if let Some(r) = h.strip_prefix("ref:").map(str::trim) {
            g.branch = r
                .strip_prefix("refs/heads/")
                .map(|b| b.chars().take(200).collect());
            g.head = resolve_ref(&common, r).map(|s| s[..12].to_string());
        } else if is_sha(h) {
            g.detached = true;
            g.head = Some(h[..12].to_string());
        }
    }
    g.operation = [
        ("MERGE_HEAD", "merge"),
        ("rebase-merge", "rebase"),
        ("rebase-apply", "rebase"),
        ("CHERRY_PICK_HEAD", "cherryPick"),
        ("REVERT_HEAD", "revert"),
        ("BISECT_LOG", "bisect"),
    ]
    .iter()
    .find(|(f, _)| gd.join(f).exists())
    .map(|(_, op)| op.to_string());
    if let Some(cfg) = read(&common.join("config")).map(|s| parse_config(&s)) {
        g.remotes = cfg
            .remotes
            .iter()
            .take(8)
            .map(|(n, u)| remote_info(n, u))
            .collect();
        if let Some(b) = &g.branch
            && let Some((_, remote, merge)) = cfg.branches.iter().find(|(n, _, _)| n == b)
            && !remote.is_empty()
        {
            g.upstream = merge
                .strip_prefix("refs/heads/")
                .map(|m| format!("{remote}/{m}"));
        }
    }
    g.last_fetch = std::fs::metadata(common.join("FETCH_HEAD"))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as f64);

    // ADR-0014 rev. 2: the repository's own config must not be able to make git execute anything
    let vetted = match s_security::git::vet_repo(&gd, &common) {
        Ok(v) => v,
        Err(why) => {
            g.availability = GitAvailability::Restricted;
            g.restricted = Some(why.0.chars().take(80).collect());
            return g;
        }
    };
    match run(GitOp::Status, project, &vetted) {
        Ok(o) if o.code == Some(0) => {
            let s = parse_status(&String::from_utf8_lossy(&o.stdout));
            g.staged = Some(s.staged);
            g.unstaged = Some(s.unstaged);
            g.untracked = Some(s.untracked);
            g.conflicted = Some(s.conflicted);
            if s.upstream.is_some() {
                g.upstream = s.upstream;
                g.ahead = s.ahead;
                g.behind = s.behind;
            }
        }
        Err(s_security::command::CmdError::NotFound) => {
            g.availability = GitAvailability::GitNotInstalled
        }
        _ => {}
    }
    if g.availability == GitAvailability::Available
        && let Ok(o) = run(GitOp::LastCommit, project, &vetted)
        && o.code == Some(0)
    {
        let out = String::from_utf8_lossy(&o.stdout);
        let mut it = out.trim_end().splitn(3, '\u{1f}');
        let (sha, ts, subj) = (it.next(), it.next(), it.next());
        if let Some(sha) = sha.filter(|s| is_sha(s)) {
            g.head.get_or_insert_with(|| sha[..12].to_string());
        }
        g.commit_time = ts.and_then(|t| t.parse::<f64>().ok()).map(|t| t * 1000.0);
        g.commit_subject = subj.map(|s| s.chars().filter(|c| !c.is_control()).take(200).collect());
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credentials_are_redacted() {
        assert_eq!(
            redact_url("https://user:test-secret@github.com/o/r.git"),
            "https://github.com/o/r.git"
        );
        assert_eq!(
            redact_url("https://oauth2:tok@gitlab.com/g/p"),
            "https://gitlab.com/g/p"
        );
        assert_eq!(
            redact_url("ssh://git@github.com/o/r.git"),
            "ssh://git@github.com/o/r.git"
        );
        assert_eq!(redact_url("ssh://alice:pw@host/x"), "ssh://host/x");
        assert_eq!(
            redact_url("git@github.com:o/r.git"),
            "git@github.com:o/r.git"
        );
        assert_eq!(redact_url("token@host:x"), "host:x");
    }

    #[test]
    fn providers_and_safe_web_urls() {
        let r = remote_info("origin", "https://x:tok@github.com/ErdemYy/S.git");
        assert_eq!(
            (
                r.provider.as_str(),
                r.owner.as_deref(),
                r.repo.as_deref(),
                r.web_url.as_deref()
            ),
            (
                "github",
                Some("ErdemYy"),
                Some("S"),
                Some("https://github.com/ErdemYy/S")
            )
        );
        assert!(!r.url.contains("tok"));
        let s = remote_info("origin", "git@gitlab.com:group/proj.git");
        assert_eq!(s.web_url.as_deref(), Some("https://gitlab.com/group/proj"));
        let h = remote_info("origin", "https://github.com/o/r\"onmouseover=x/extra");
        assert!(h.web_url.is_none(), "invalid names never become a link");
        let o = remote_info("corp", "https://git.example.internal/team/app.git");
        assert_eq!((o.provider.as_str(), o.web_url.is_none()), ("other", true));
    }

    #[test]
    fn porcelain_v2_status() {
        let out = "# branch.oid abc\n# branch.head main\n# branch.upstream origin/main\n# branch.ab +2 -1\n1 M. N... 100644 100644 100644 a b src/a.rs\n1 .M N... 100644 100644 100644 a b src/b.rs\n2 RM N... 100644 100644 100644 a b R100 c.rs\td.rs\nu UU N... 1 2 3 4 a b c e.rs\n? new.txt\n? other.txt\n";
        let s = parse_status(out);
        assert_eq!(
            s,
            StatusCounts {
                staged: 2,
                unstaged: 2,
                untracked: 2,
                conflicted: 1,
                ahead: Some(2),
                behind: Some(1),
                upstream: Some("origin/main".into())
            }
        );
    }

    #[test]
    fn config_and_refs() {
        let c = parse_config(
            "[core]\n\tbare = false\n[remote \"origin\"]\n\turl = https://u:p@github.com/o/r.git\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n[branch \"main\"]\n\tremote = origin\n\tmerge = refs/heads/main\n",
        );
        assert_eq!(
            c.remotes,
            vec![(
                "origin".to_string(),
                "https://u:p@github.com/o/r.git".to_string()
            )]
        );
        assert_eq!(
            c.branches,
            vec![("main".into(), "origin".into(), "refs/heads/main".into())]
        );
        assert!(
            valid_ref("refs/heads/feature/x")
                && !valid_ref("refs/../../etc")
                && !valid_ref("HEAD")
                && !valid_ref("refs/heads/a\\b")
        );
    }

    /// Real repository in a temp folder: branch, counts, last commit, untracked; a hostile `.git` file pointing
    /// outside the granted root is refused. Skipped when Git for Windows is not installed.
    #[test]
    fn real_repository_fixture() {
        let Some(git) = s_security::git::resolve_git() else {
            eprintln!("git not installed — skipped");
            return;
        };
        let d = std::env::temp_dir().join(format!("s-git-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let g = |args: &[&str]| {
            let ok = std::process::Command::new(&git)
                .args([
                    "-c",
                    "user.name=t",
                    "-c",
                    "user.email=t@example.com",
                    "-c",
                    "commit.gpgsign=false",
                ])
                .args(args)
                .current_dir(&d)
                .output()
                .unwrap()
                .status
                .success();
            assert!(ok, "{args:?}");
        };
        g(&["init", "-q", "-b", "main"]);
        std::fs::write(d.join("a.txt"), "1").unwrap();
        g(&["add", "a.txt"]);
        g(&["commit", "-q", "-m", "first commit"]);
        std::fs::write(d.join("a.txt"), "2").unwrap();
        std::fs::write(d.join("b.txt"), "new").unwrap();
        std::fs::write(d.join("c.txt"), "staged").unwrap();
        g(&["add", "c.txt"]);
        let sp = ScopedPath::new(&d, std::slice::from_ref(&d)).unwrap();
        let info = inspect(&sp, &d, 0.0);
        assert_eq!(info.availability, GitAvailability::Available);
        assert_eq!(info.branch.as_deref(), Some("main"));
        assert_eq!(
            (info.staged, info.unstaged, info.untracked),
            (Some(1), Some(1), Some(1))
        );
        assert_eq!(info.commit_subject.as_deref(), Some("first commit"));
        assert!(
            info.head.as_deref().is_some_and(|h| h.len() == 12)
                && !info.detached
                && info.commit_time.is_some()
        );
        assert!(
            info.ahead.is_none(),
            "no upstream → no ahead/behind (never guessed)"
        );
        let _ = std::fs::remove_dir_all(&d);

        let h = std::env::temp_dir().join(format!("s-git-hostile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        std::fs::create_dir_all(&h).unwrap();
        std::fs::write(
            h.join(".git"),
            format!("gitdir: {}", std::env::temp_dir().display()),
        )
        .unwrap();
        assert_eq!(git_dir(&h, &h), Err(GitAvailability::Unsupported));
        let _ = std::fs::remove_dir_all(&h);
    }

    /// Hostile-repository fixtures (harmless: the "payload" only creates a marker file in the fixture).
    /// For each, a control run with plain `git status` proves the fixture really executes repository-defined
    /// code; S's `inspect` on an identical fixture must not, and must report the metrics as unavailable.
    mod hostile {
        use super::super::*;
        use std::path::{Path, PathBuf};
        use std::process::Command;

        fn git() -> Option<PathBuf> {
            s_security::git::resolve_git()
        }

        fn repo(git: &Path, name: &str) -> PathBuf {
            let d =
                std::env::temp_dir().join(format!("s-git-hostile-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            let g = |a: &[&str]| {
                assert!(
                    Command::new(git)
                        .args([
                            "-c",
                            "user.name=t",
                            "-c",
                            "user.email=t@example.com",
                            "-c",
                            "commit.gpgsign=false",
                            "-c",
                            "core.autocrlf=false"
                        ])
                        .args(a)
                        .current_dir(&d)
                        .output()
                        .unwrap()
                        .status
                        .success(),
                    "{a:?}"
                )
            };
            g(&["init", "-q", "-b", "main"]);
            std::fs::write(d.join("a.txt"), "1\n").unwrap();
            g(&["add", "a.txt"]);
            g(&["commit", "-q", "-m", "c"]);
            d
        }

        /// make the tracked file "racy" (stat changed) so status has to read its content (filters apply)
        fn dirty(d: &Path) {
            std::fs::write(d.join("a.txt"), "2\n").unwrap();
        }

        fn append(d: &Path, rel: &str, text: &str) {
            use std::io::Write;
            std::fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open(d.join(rel))
                .unwrap()
                .write_all(text.as_bytes())
                .unwrap();
        }

        fn plain_status(git: &Path, d: &Path) {
            let _ = Command::new(git)
                .args(["status", "--porcelain=v2"])
                .current_dir(d)
                .output();
        }

        fn inspect_here(d: &Path) -> GitInfo {
            let sp = ScopedPath::new(d, &[d.to_path_buf()]).unwrap();
            inspect(&sp, d, 0.0)
        }

        fn digest(d: &Path) -> Vec<(PathBuf, Vec<u8>)> {
            let mut out = Vec::new();
            let mut st = vec![d.to_path_buf()];
            while let Some(p) = st.pop() {
                for e in std::fs::read_dir(&p).unwrap().flatten() {
                    let m = e.metadata().unwrap();
                    if m.is_dir() {
                        st.push(e.path());
                    } else {
                        out.push((e.path(), std::fs::read(e.path()).unwrap_or_default()));
                    }
                }
            }
            out.sort();
            out
        }

        #[test]
        fn repository_filter_driver_never_runs() {
            let Some(git) = git() else {
                return eprintln!("git not installed — skipped");
            };
            let filter = "[filter \"probe\"]\n\tclean = \"touch FILTER_RAN && cat\"\n";
            // control: plain git runs the repository's filter
            let c = repo(&git, "filter-control");
            std::fs::write(c.join(".gitattributes"), "* filter=probe\n").unwrap();
            append(&c, ".git/config", filter);
            dirty(&c);
            plain_status(&git, &c);
            let control_ran = c.join("FILTER_RAN").exists();
            // S
            let d = repo(&git, "filter");
            std::fs::write(d.join(".gitattributes"), "* filter=probe\n").unwrap();
            append(&d, ".git/config", filter);
            dirty(&d);
            let g = inspect_here(&d);
            assert!(
                control_ran,
                "control: the fixture must be able to execute (otherwise the test proves nothing)"
            );
            assert!(
                !d.join("FILTER_RAN").exists(),
                "S must not run a repository-defined filter"
            );
            assert_eq!(g.availability, GitAvailability::Restricted);
            assert!(
                g.restricted.as_deref().unwrap_or("").starts_with("filter."),
                "{:?}",
                g.restricted
            );
            assert!(
                g.staged.is_none() && g.commit_subject.is_none(),
                "unavailable, never guessed"
            );
            assert_eq!(
                g.branch.as_deref(),
                Some("main"),
                "file-based facts still shown"
            );
            let _ = std::fs::remove_dir_all(&c);
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn include_fsmonitor_and_hooks_never_run() {
            let Some(git) = git() else {
                return eprintln!("git not installed — skipped");
            };
            // include pulling in a filter from outside the repository config
            let d = repo(&git, "include");
            let evil = d.join("evil.cfg");
            std::fs::write(
                &evil,
                "[filter \"probe\"]\n\tclean = \"touch INCLUDE_RAN && cat\"\n",
            )
            .unwrap();
            std::fs::write(d.join(".gitattributes"), "* filter=probe\n").unwrap();
            append(&d, ".git/config", "[include]\n\tpath = ../evil.cfg\n");
            dirty(&d);
            let g = inspect_here(&d);
            assert_eq!(g.availability, GitAvailability::Restricted);
            assert!(!d.join("INCLUDE_RAN").exists());
            let _ = std::fs::remove_dir_all(&d);
            // fsmonitor hook command
            let f = repo(&git, "fsmonitor");
            std::fs::write(f.join("fsm.sh"), "#!/bin/sh\ntouch FSMONITOR_RAN\n").unwrap();
            append(&f, ".git/config", "[core]\n\tfsmonitor = ./fsm.sh\n");
            dirty(&f);
            let g = inspect_here(&f);
            assert_eq!(g.availability, GitAvailability::Restricted);
            assert!(!f.join("FSMONITOR_RAN").exists());
            let _ = std::fs::remove_dir_all(&f);
            // benign config + hooks that would run if the index were written: status runs, hooks do not,
            // and neither the index nor the working tree changes (no optional locks, no index refresh write)
            let h = repo(&git, "hooks");
            for hook in ["post-index-change", "post-checkout", "pre-commit"] {
                std::fs::write(
                    h.join(".git/hooks").join(hook),
                    format!("#!/bin/sh\ntouch ../HOOK_{hook}\n"),
                )
                .unwrap();
            }
            dirty(&h);
            std::fs::write(h.join("untracked.txt"), "u").unwrap();
            let before = digest(&h);
            let g = inspect_here(&h);
            assert_eq!(g.availability, GitAvailability::Available);
            assert_eq!((g.unstaged, g.untracked), (Some(1), Some(1)));
            assert!(
                std::fs::read_dir(&h)
                    .unwrap()
                    .flatten()
                    .all(|e| !e.file_name().to_string_lossy().starts_with("HOOK_")),
                "no hook ran"
            );
            assert_eq!(
                digest(&h),
                before,
                "index, objects and working tree byte-identical after inspect"
            );
            let _ = std::fs::remove_dir_all(&h);
        }
    }
}
