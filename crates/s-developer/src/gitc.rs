//! Git Center: typed reads of a registered project's repository and the preparation of the few writes S offers.
//! Everything goes through `s_security::git_hub`; the repository was vetted for this call.
use crate::{line, refuse, sha};
use s_core::SError;
use s_projects::engine::TaskRepo;
use s_security::git::{CommitId, VettedRepo};
use s_security::git_hub::{BranchName, HubRead, HubWrite, PATHS_MAX, RepoPath, read};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GitRef {
    pub name: String,
    /// branch · remote · tag
    pub kind: String,
    pub commit: String,
    pub time: Option<f64>,
    pub current: bool,
    pub upstream: Option<String>,
    /// "ahead 1, behind 2" / "gone"; from local refs only
    pub track: Option<String>,
    pub subject: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GitFile {
    pub path: String,
    /// status letter in the index / in the working tree (" " = unchanged, "?" = untracked)
    pub index: String,
    pub work: String,
    pub conflicted: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GitCommit {
    pub id: String,
    pub time: Option<f64>,
    pub author: String,
    pub subject: String,
    pub merge: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GitWorktree {
    pub path: String,
    pub branch: Option<String>,
    pub head: Option<String>,
    pub locked: bool,
    pub prunable: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GitOverview {
    pub head: Option<String>,
    pub branch: Option<String>,
    pub refs: Vec<GitRef>,
    pub files: Vec<GitFile>,
    pub commits: Vec<GitCommit>,
    pub worktrees: Vec<GitWorktree>,
    /// merge · rebase · cherryPick · revert · bisect in progress
    pub operation: Option<String>,
    /// another git program left or holds the index lock
    pub index_locked: bool,
    pub loose_objects: Option<f64>,
    pub pack_bytes: Option<f64>,
    /// lists that were longer than S shows
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GitPatch {
    pub text: String,
    pub cut: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CommitFile {
    pub path: String,
    /// `None` for binary files
    pub added: Option<u32>,
    pub removed: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CommitDetail {
    pub id: String,
    pub time: Option<f64>,
    pub author: String,
    pub message: String,
    pub files: Vec<CommitFile>,
    pub patch: GitPatch,
}

/// What the user asks for; S turns it into a plan.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", tag = "op")]
pub enum GitChange {
    CreateBranch { name: String },
    Switch { name: String },
    Stage { paths: Vec<String> },
    Unstage { paths: Vec<String> },
    Commit { message: String },
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GitPlan {
    pub token: String,
    pub project: String,
    pub repository: String,
    /// git's exact arguments
    pub command: Vec<String>,
    /// files this touches (for a commit: the staged files)
    pub files: Vec<String>,
    /// i18n keys: `dev.gitw.hooks`, `dev.gitw.signing`, `dev.gitw.dirty`, …
    pub warnings: Vec<String>,
}

/// A plan as it is kept until the user confirms.
pub struct Pending {
    pub project_id: String,
    pub write: HubWrite,
    /// state the user saw; a different state refuses the write
    pub state: String,
}

pub struct Repo<'a> {
    r: &'a TaskRepo,
    v: &'a VettedRepo,
    common: &'a PathBuf,
}

impl<'a> Repo<'a> {
    pub fn new(r: &'a TaskRepo) -> Result<Self, SError> {
        match &r.git {
            Ok((v, common)) => Ok(Self { r, v, common }),
            Err(why) if why == "notRepository" => Err(refuse("dev.err.notRepo")),
            Err(why) => Err(refuse("dev.err.repoRestricted").with("why", why)),
        }
    }
    fn raw(&self, op: &HubRead) -> Result<(Option<i32>, Vec<u8>, bool), SError> {
        use s_security::command::CmdError;
        match read(op, &self.r.dir, self.v) {
            Ok((o, cut)) => Ok((o.code, o.stdout, cut)),
            Err(CmdError::NotFound) => Err(refuse("dev.err.gitMissing")),
            Err(CmdError::Timeout) => Err(refuse("dev.err.timeout")),
            Err(_) => Err(refuse("dev.err.gitFailed")),
        }
    }
    fn text(&self, op: &HubRead) -> Result<(String, bool), SError> {
        let (code, b, cut) = self.raw(op)?;
        // a cut output ends git early, so its exit code says nothing then
        if code != Some(0) && !cut {
            return Err(refuse("dev.err.gitFailed"));
        }
        Ok((String::from_utf8_lossy(&b).into_owned(), cut))
    }
    pub fn head(&self) -> Option<CommitId> {
        self.text(&HubRead::Head)
            .ok()
            .and_then(|t| CommitId::parse(&t.0))
    }
    pub fn files(&self) -> Result<(Vec<GitFile>, bool), SError> {
        let (t, cut) = self.text(&HubRead::Files)?;
        let mut f = parse_files(&t);
        let long = f.len() > 2000;
        f.truncate(2000);
        Ok((f, cut || long))
    }
    /// HEAD commit and whether anything is uncommitted: recorded with every run.
    pub fn stamp(&self) -> (Option<String>, Option<bool>) {
        (
            self.head().map(|h| h.as_str().to_owned()),
            self.files().ok().map(|f| !f.0.is_empty()),
        )
    }

    pub fn overview(&self) -> Result<GitOverview, SError> {
        let (files, c1) = self.files()?;
        let (refs, c2) = self.text(&HubRead::Refs)?;
        let refs = parse_refs(&refs);
        let head = self.head();
        let commits = if head.is_some() {
            parse_log(&self.text(&HubRead::Log)?.0)
        } else {
            vec![]
        };
        let worktrees = self
            .text(&HubRead::Worktrees)
            .map(|t| parse_worktrees(&t.0))
            .unwrap_or_default();
        let objects = self
            .text(&HubRead::Objects)
            .map(|t| t.0)
            .unwrap_or_default();
        let num = |k: &str| {
            let l = objects.lines().find_map(|l| l.strip_prefix(k))?;
            l.trim().parse::<f64>().ok()
        };
        let gd = self.r.dir.as_path().join(".git");
        let gd = if gd.is_dir() { gd } else { self.common.clone() };
        Ok(GitOverview {
            branch: self.branch(&gd),
            head: head.map(|h| h.as_str().to_owned()),
            truncated: c1 || c2 || refs.len() >= 400,
            refs,
            files,
            commits,
            worktrees,
            operation: [
                ("MERGE_HEAD", "merge"),
                ("rebase-merge", "rebase"),
                ("rebase-apply", "rebase"),
                ("CHERRY_PICK_HEAD", "cherryPick"),
                ("REVERT_HEAD", "revert"),
                ("BISECT_LOG", "bisect"),
            ]
            .iter()
            .find(|(f, _)| gd.join(f).exists())
            .map(|(_, o)| o.to_string()),
            index_locked: gd.join("index.lock").exists(),
            loose_objects: num("count:"),
            pack_bytes: num("size-pack:").map(|k| k * 1024.0),
        })
    }
    fn branch(&self, gd: &std::path::Path) -> Option<String> {
        let h = std::fs::read_to_string(gd.join("HEAD")).ok()?;
        h.trim()
            .strip_prefix("ref: refs/heads/")
            .map(|b| line(b, 200))
    }

    pub fn diff(&self, staged: bool, path: Option<&str>) -> Result<GitPatch, SError> {
        let path = match path {
            Some(p) => Some(
                RepoPath::parse(p)
                    .ok_or_else(|| SError::invalid("errors.input.invalid", "path"))?,
            ),
            None => None,
        };
        let (t, cut) = self.text(&HubRead::Diff { staged, path })?;
        Ok(patch(&t, cut))
    }

    pub fn commit(&self, id: &str) -> Result<CommitDetail, SError> {
        let id =
            CommitId::parse(id).ok_or_else(|| SError::invalid("errors.input.invalid", "commit"))?;
        let (t, _) = self.text(&HubRead::Commit(id.clone()))?;
        let (head, rest) = t
            .split_once('\u{1e}')
            .ok_or_else(|| refuse("dev.err.gitFailed"))?;
        let mut f = head.splitn(5, '\u{1f}');
        let mut next = || f.next().unwrap_or("").to_owned();
        let (cid, time, author, _parents, msg) = (next(), next(), next(), next(), next());
        let (p, cut) = self.text(&HubRead::CommitPatch(id))?;
        Ok(CommitDetail {
            id: cid,
            time: time.parse::<f64>().ok().map(|t| t * 1000.0),
            author: line(&author, 120),
            message: crate::results::plain(msg.trim())
                .chars()
                .take(4000)
                .collect(),
            files: parse_numstat(rest),
            patch: patch(&p, cut),
        })
    }

    // ── changes ──

    /// Fingerprint of what a write depends on: HEAD, branch, index and (for staging) the chosen files.
    pub fn state(&self, w: &HubWrite) -> Result<String, SError> {
        let head = self
            .head()
            .map(|h| h.as_str().to_owned())
            .unwrap_or_default();
        let branch =
            std::fs::read(self.r.dir.as_path().join(".git").join("HEAD")).unwrap_or_default();
        let extra = match w {
            HubWrite::CreateBranch { .. } => vec![],
            HubWrite::Commit { .. } => self.raw(&HubRead::StagedRaw)?.1,
            _ => self.raw(&HubRead::Files)?.1,
        };
        Ok(sha(&[head.as_bytes(), &branch, &extra]))
    }

    pub fn prepare(&self, c: &GitChange) -> Result<(HubWrite, Vec<String>, Vec<String>), SError> {
        let bad = |f: &str| SError::invalid("errors.input.invalid", f);
        let gd = self.r.dir.as_path().join(".git");
        if gd.join("index.lock").exists() {
            return Err(refuse("dev.err.indexLocked"));
        }
        let (files, cut) = self.files()?;
        if cut {
            return Err(refuse("dev.err.tooManyFiles"));
        }
        let mut warn = vec![];
        let paths = |p: &[String]| -> Result<Vec<RepoPath>, SError> {
            if p.is_empty() || p.len() > PATHS_MAX {
                return Err(bad("paths"));
            }
            let mut v = p
                .iter()
                .map(|p| {
                    // only files git itself just listed can be chosen
                    files
                        .iter()
                        .any(|f| &f.path == p)
                        .then(|| RepoPath::parse(p))
                        .flatten()
                        .ok_or_else(|| bad("paths"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            v.sort();
            v.dedup();
            Ok(v)
        };
        let names = |p: &[RepoPath]| p.iter().map(|p| p.as_str().to_owned()).collect::<Vec<_>>();
        let exists = |n: &str| -> Result<bool, SError> {
            let refs = parse_refs(&self.text(&HubRead::Refs)?.0);
            Ok(refs
                .iter()
                .any(|r| r.kind == "branch" && r.name.eq_ignore_ascii_case(n)))
        };
        let (w, shown) = match c {
            GitChange::CreateBranch { name } => {
                let name = BranchName::parse(name)
                    .ok_or_else(|| SError::invalid("dev.err.branchName", "name"))?;
                let at = self.head().ok_or_else(|| refuse("dev.err.noCommit"))?;
                if exists(name.as_str())? {
                    return Err(refuse("dev.err.branchExists"));
                }
                (HubWrite::CreateBranch { name, at }, vec![])
            }
            GitChange::Switch { name } => {
                let name = BranchName::parse(name)
                    .ok_or_else(|| SError::invalid("dev.err.branchName", "name"))?;
                if !exists(name.as_str())? {
                    return Err(refuse("dev.err.branchMissing"));
                }
                if files.iter().any(|f| f.conflicted) {
                    return Err(refuse("dev.err.conflicts"));
                }
                let dirty: Vec<_> = files
                    .iter()
                    .map(|f| f.path.clone())
                    .take(PATHS_MAX)
                    .collect();
                if !dirty.is_empty() {
                    warn.push("dev.gitw.dirty".to_owned());
                }
                (HubWrite::Switch { name }, dirty)
            }
            GitChange::Stage { paths: p } => {
                let p = paths(p)?;
                let shown = names(&p);
                let conflicted = |x: &String| files.iter().any(|f| &f.path == x && f.conflicted);
                if shown.iter().any(conflicted) {
                    warn.push("dev.gitw.conflict".into());
                }
                let secret = |x: &String| {
                    let n = x.rsplit('/').next().unwrap_or(x).to_ascii_lowercase();
                    n == ".env"
                        || n.starts_with(".env.")
                        || n.ends_with(".pem")
                        || n.ends_with(".key")
                        || n.contains("credential")
                };
                if shown.iter().any(secret) {
                    warn.push("dev.gitw.secret".into());
                }
                (HubWrite::Stage { paths: p }, shown)
            }
            GitChange::Unstage { paths: p } => {
                if self.head().is_none() {
                    return Err(refuse("dev.err.noCommit"));
                }
                let p = paths(p)?;
                let shown = names(&p);
                (HubWrite::Unstage { paths: p }, shown)
            }
            GitChange::Commit { message } => {
                let w = HubWrite::Commit {
                    message: message.trim().to_owned(),
                };
                if !w.valid() {
                    return Err(SError::invalid("dev.err.message", "message"));
                }
                if files.iter().any(|f| f.conflicted) {
                    return Err(refuse("dev.err.conflicts"));
                }
                let staged: Vec<_> = files
                    .iter()
                    .filter(|f| f.index != " " && f.index != "?")
                    .map(|f| f.path.clone())
                    .collect();
                if staged.is_empty() {
                    return Err(refuse("dev.err.nothingStaged"));
                }
                if self.signs() {
                    warn.push("dev.gitw.signing".into());
                }
                if files
                    .iter()
                    .any(|f| f.work != " " && f.index != "?" && f.index != " ")
                {
                    warn.push("dev.gitw.partial".into());
                }
                (w, staged)
            }
        };
        if matches!(w, HubWrite::Commit { .. } | HubWrite::Switch { .. }) && self.has_hooks() {
            warn.push("dev.gitw.hooks".into());
        }
        Ok((w, shown, warn))
    }
    fn signs(&self) -> bool {
        self.raw(&HubRead::SignConfig)
            .is_ok_and(|r| String::from_utf8_lossy(&r.1).trim() == "true")
    }
    /// Hook files that would run in a terminal but not through S.
    fn has_hooks(&self) -> bool {
        let own = std::fs::read_dir(self.common.join("hooks"))
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| e.path().is_file() && e.path().extension().is_none_or(|x| x != "sample"));
        own || self.r.dir.as_path().join(".husky").is_dir()
    }
    pub fn apply(&self, p: &Pending) -> Result<(), SError> {
        if self.state(&p.write)? != p.state {
            return Err(refuse("dev.err.repoChanged"));
        }
        match s_security::git_hub::write(&p.write, &self.r.dir, self.v) {
            Ok(true) => Ok(()),
            Ok(false) => Err(refuse("dev.err.gitRefused")),
            Err(s_security::command::CmdError::Timeout) => Err(refuse("dev.err.timeout")),
            Err(_) => Err(refuse("dev.err.gitFailed")),
        }
    }
}

fn patch(t: &str, cut: bool) -> GitPatch {
    GitPatch {
        text: crate::results::plain(t),
        cut,
    }
}

pub fn parse_files(t: &str) -> Vec<GitFile> {
    let mut out = vec![];
    let mut it = t.split('\0');
    while let Some(e) = it.next() {
        let (Some(xy), Some(path)) = (e.get(..2), e.get(3..)) else {
            continue;
        };
        let (x, y) = (&xy[..1], &xy[1..]);
        if matches!(x, "R" | "C") {
            it.next(); // the old name
        }
        out.push(GitFile {
            path: path.to_owned(),
            index: x.into(),
            work: y.into(),
            conflicted: x == "U" || y == "U" || xy == "AA" || xy == "DD",
        });
    }
    out
}

fn some(s: &str) -> Option<String> {
    (!s.is_empty()).then(|| line(s, 200))
}

pub fn parse_refs(t: &str) -> Vec<GitRef> {
    t.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.splitn(8, '\u{1f}').collect();
            let [name, commit, time, up, track, cur, sym, subject] = f[..] else {
                return None;
            };
            // refs/remotes/origin/HEAD only points at another ref
            if !sym.is_empty() {
                return None;
            }
            let (kind, short) = [
                ("refs/heads/", "branch"),
                ("refs/remotes/", "remote"),
                ("refs/tags/", "tag"),
            ]
            .iter()
            .find_map(|(p, k)| Some((*k, name.strip_prefix(p)?)))?;
            Some(GitRef {
                name: line(short, 200),
                kind: kind.into(),
                commit: commit.chars().take(12).collect(),
                time: time.parse::<f64>().ok().map(|t| t * 1000.0),
                current: cur == "*",
                upstream: some(up),
                track: some(track),
                subject: line(subject, 200),
            })
        })
        .collect()
}

pub fn parse_log(t: &str) -> Vec<GitCommit> {
    t.split('\u{1e}')
        .filter_map(|r| {
            let f: Vec<&str> = r.trim_start_matches(['\n', '\r']).split('\u{1f}').collect();
            let [id, time, author, subject, parents] = f[..] else {
                return None;
            };
            Some(GitCommit {
                id: id.to_owned(),
                time: time.parse::<f64>().ok().map(|t| t * 1000.0),
                author: line(author, 120),
                subject: line(subject, 300),
                merge: parents.contains(' '),
            })
        })
        .collect()
}

fn parse_worktrees(t: &str) -> Vec<GitWorktree> {
    let mut out: Vec<GitWorktree> = vec![];
    for l in t.split('\0') {
        let (k, v) = l.split_once(' ').unwrap_or((l, ""));
        match (k, out.last_mut()) {
            ("worktree", _) => out.push(GitWorktree {
                path: s_security::redact::redact(&v.replace('/', "\\")),
                branch: None,
                head: None,
                locked: false,
                prunable: false,
            }),
            ("HEAD", Some(w)) => w.head = Some(v.chars().take(12).collect()),
            ("branch", Some(w)) => w.branch = Some(line(v.trim_start_matches("refs/heads/"), 200)),
            ("locked", Some(w)) => w.locked = true,
            ("prunable", Some(w)) => w.prunable = true,
            _ => {}
        }
    }
    out.truncate(50);
    out
}

fn parse_numstat(t: &str) -> Vec<CommitFile> {
    t.split('\0')
        .filter_map(|l| {
            let mut f = l.trim_start_matches(['\n', '\r']).splitn(3, '\t');
            let (a, r, p) = (f.next()?, f.next()?, f.next()?);
            Some(CommitFile {
                path: line(p, 1000),
                added: a.parse().ok(),
                removed: r.parse().ok(),
            })
        })
        .take(1000)
        .collect()
}
