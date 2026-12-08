//! GitHub Center through the official `gh` program. S never sees a token: `gh` keeps its own sign-in, and S runs only
//! the fixed read requests below (`gh auth token` does not exist here). Each call is one the user asked for, goes to
//! github.com, and names nothing but the repository's owner and name.
use crate::exec::{capture, neutral_dir};
use crate::{line, refuse};
use s_core::SError;
use serde::Serialize;
use serde_json::Value;
use specta::Type;
use std::path::Path;
use std::time::Duration;

const ENV: [(&str, &str); 7] = [
    ("GH_PROMPT_DISABLED", "1"),
    ("GH_NO_UPDATE_NOTIFIER", "1"),
    ("GH_NO_EXTENSION_UPDATE_NOTIFIER", "1"),
    ("GH_HOST", "github.com"),
    ("GH_PAGER", ""),
    ("NO_COLOR", "1"),
    ("GH_DEBUG", ""),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoName {
    owner: String,
    name: String,
}
impl RepoName {
    /// From a remote URL without credentials (`s_projects::git::redact_url`). github.com only.
    pub fn from_url(u: &str) -> Option<Self> {
        let rest = [
            "https://github.com/",
            "http://github.com/",
            "ssh://git@github.com/",
            "ssh://github.com/",
            "git@github.com:",
            "github.com:",
        ]
        .iter()
        .find_map(|p| u.strip_prefix(p))?;
        let (owner, name) = rest.trim_end_matches('/').split_once('/')?;
        let name = name.strip_suffix(".git").unwrap_or(name);
        let ok = |s: &str| {
            (1..=100).contains(&s.len())
                && !s.starts_with(['-', '.'])
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        };
        (ok(owner) && ok(name)).then(|| RepoName {
            owner: owner.into(),
            name: name.into(),
        })
    }
    pub fn full(&self) -> String {
        format!("{}/{}", self.owner, self.name)
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GhItem {
    pub number: u32,
    pub title: String,
    pub author: String,
    pub state: String,
    pub updated: String,
    pub url: String,
    pub draft: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GhRun {
    pub id: String,
    pub workflow: String,
    pub title: String,
    pub branch: String,
    pub event: String,
    /// queued · in_progress · completed …
    pub status: String,
    /// success · failure · cancelled … ; empty while running
    pub conclusion: String,
    pub created: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GhRelease {
    pub tag: String,
    pub name: String,
    pub published: String,
    pub prerelease: bool,
    pub draft: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GhRepo {
    pub name: String,
    pub description: String,
    pub visibility: String,
    pub default_branch: String,
    pub stars: u32,
    pub url: String,
    /// `None`: not readable with this account
    pub protected: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GhOverview {
    pub repo: GhRepo,
    pub pulls: Option<Vec<GhItem>>,
    pub issues: Option<Vec<GhItem>>,
    pub runs: Option<Vec<GhRun>>,
    pub releases: Option<Vec<GhRelease>>,
    pub at: f64,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GhJob {
    pub name: String,
    pub conclusion: String,
    pub failed_steps: Vec<String>,
}

fn s(v: &Value, max: usize) -> String {
    line(v.as_str().unwrap_or(""), max)
}
/// Links are only shown and opened when they are GitHub's own.
fn url(v: &Value) -> String {
    let u = s(v, 400);
    if u.starts_with("https://github.com/") {
        u
    } else {
        String::new()
    }
}
fn rows<T>(v: &Value, f: impl Fn(&Value) -> T) -> Vec<T> {
    v.as_array().into_iter().flatten().take(50).map(f).collect()
}

pub fn items(v: &Value) -> Vec<GhItem> {
    rows(v, |x| GhItem {
        number: x["number"].as_u64().unwrap_or(0) as u32,
        title: s(&x["title"], 300),
        author: s(&x["author"]["login"], 80),
        state: s(&x["state"], 20),
        updated: s(&x["updatedAt"], 30),
        url: url(&x["url"]),
        draft: x["isDraft"].as_bool().unwrap_or(false),
    })
}
pub fn runs(v: &Value) -> Vec<GhRun> {
    rows(v, |x| GhRun {
        id: x["databaseId"]
            .as_u64()
            .map(|n| n.to_string())
            .unwrap_or_default(),
        workflow: s(&x["workflowName"], 120),
        title: s(&x["displayTitle"], 300),
        branch: s(&x["headBranch"], 200),
        event: s(&x["event"], 40),
        status: s(&x["status"], 40),
        conclusion: s(&x["conclusion"], 40),
        created: s(&x["createdAt"], 30),
        url: url(&x["url"]),
    })
}
pub fn releases(v: &Value) -> Vec<GhRelease> {
    rows(v, |x| GhRelease {
        tag: s(&x["tagName"], 100),
        name: s(&x["name"], 200),
        published: s(&x["publishedAt"], 30),
        prerelease: x["isPrerelease"].as_bool().unwrap_or(false),
        draft: x["isDraft"].as_bool().unwrap_or(false),
    })
}
pub fn repo(v: &Value) -> GhRepo {
    GhRepo {
        name: s(&v["nameWithOwner"], 200),
        description: s(&v["description"], 400),
        visibility: s(&v["visibility"], 20).to_lowercase(),
        default_branch: s(&v["defaultBranchRef"]["name"], 200),
        stars: v["stargazerCount"].as_u64().unwrap_or(0) as u32,
        url: url(&v["url"]),
        protected: None,
    }
}
pub fn jobs(v: &Value) -> Vec<GhJob> {
    rows(&v["jobs"], |j| GhJob {
        name: s(&j["name"], 200),
        conclusion: s(&j["conclusion"], 40),
        failed_steps: rows(&j["steps"], |st| {
            (s(&st["conclusion"], 40), s(&st["name"], 200))
        })
        .into_iter()
        .filter(|(c, _)| c == "failure")
        .map(|(_, n)| n)
        .collect(),
    })
}

fn gh(exe: &Path, args: &[&str]) -> Result<Value, SError> {
    let o = capture(
        exe,
        args,
        &neutral_dir(),
        &ENV,
        Duration::from_secs(25),
        2 * 1024 * 1024,
    )
    .ok_or_else(|| refuse("dev.err.timeout"))?;
    match o.code {
        Some(0) if !o.cut => serde_json::from_str(&o.text).map_err(|_| refuse("dev.err.ghFailed")),
        // gh's documented exit code for "authentication required"
        Some(4) => Err(refuse("dev.err.ghLogin")),
        _ => Err(refuse("dev.err.ghFailed")),
    }
}

/// Signed in to github.com? Only the exit code is used; the text names the account and is dropped.
pub fn signed_in(exe: &Path) -> Option<bool> {
    let args = ["auth", "status", "--hostname", "github.com"];
    capture(
        exe,
        &args,
        &neutral_dir(),
        &ENV,
        Duration::from_secs(20),
        64 * 1024,
    )
    .and_then(|o| o.code)
    .map(|c| c == 0)
}

pub fn overview(exe: &Path, r: &RepoName) -> Result<GhOverview, SError> {
    let full = r.full();
    const ITEM: &str = "number,title,author,state,updatedAt,url";
    let mut rp = repo(&gh(
        exe,
        &[
            "repo",
            "view",
            &full,
            "--json",
            "nameWithOwner,description,visibility,defaultBranchRef,stargazerCount,url",
        ],
    )?);
    let list = |what: &str, fields: &str| {
        gh(
            exe,
            &[
                what, "list", "--repo", &full, "--limit", "20", "--json", fields,
            ],
        )
        .ok()
    };
    // the branch object says whether it is protected without needing administration rights
    if s_security::git_hub::BranchName::parse(&rp.default_branch).is_some() {
        let path = format!(
            "repos/{full}/branches/{}",
            rp.default_branch.replace('#', "%23")
        );
        rp.protected = gh(exe, &["api", "--method", "GET", &path])
            .ok()
            .and_then(|v| v["protected"].as_bool());
    }
    Ok(GhOverview {
        repo: rp,
        pulls: list("pr", &format!("{ITEM},isDraft")).map(|v| items(&v)),
        issues: list("issue", ITEM).map(|v| items(&v)),
        runs: list(
            "run",
            "databaseId,workflowName,displayTitle,headBranch,event,status,conclusion,createdAt,url",
        )
        .map(|v| runs(&v)),
        releases: list("release", "tagName,name,publishedAt,isPrerelease,isDraft")
            .map(|v| releases(&v)),
        at: crate::now_ms(),
    })
}

/// Jobs of one workflow run and the steps that failed (no log text).
pub fn run_jobs(exe: &Path, r: &RepoName, id: &str) -> Result<Vec<GhJob>, SError> {
    if id.is_empty() || id.len() > 20 || !id.bytes().all(|b| b.is_ascii_digit()) {
        return Err(SError::invalid("errors.input.invalid", "run"));
    }
    gh(
        exe,
        &["run", "view", id, "--repo", &r.full(), "--json", "jobs"],
    )
    .map(|v| jobs(&v))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn repository_names_come_only_from_github_remotes() {
        for (u, n) in [
            ("https://github.com/o/r.git", "o/r"),
            ("git@github.com:o/r.git", "o/r"),
            ("ssh://git@github.com/o/my.repo", "o/my.repo"),
        ] {
            assert_eq!(RepoName::from_url(u).unwrap().full(), n);
        }
        for bad in [
            "https://github.com.evil.example/o/r",
            "https://gitlab.com/o/r",
            "https://github.com/o",
            "https://github.com/-R/x",
            "https://github.com/o/r/../../user",
            "https://github.com/o/r?x=1",
            "C:/repos/r",
        ] {
            assert!(RepoName::from_url(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn answers_are_reduced_to_known_fields() {
        let r = runs(
            &json!([{"databaseId":12,"workflowName":"CI","displayTitle":"a\u{1b}[2Jb","status":"completed","conclusion":"failure","url":"https://evil.example/x"}]),
        );
        assert_eq!((r[0].id.as_str(), r[0].url.as_str()), ("12", ""));
        assert!(!r[0].title.contains('\u{1b}'));
        let j = jobs(
            &json!({"jobs":[{"name":"t","conclusion":"failure","steps":[{"name":"build","conclusion":"success"},{"name":"test","conclusion":"failure"}]}]}),
        );
        assert_eq!(j[0].failed_steps, ["test"]);
        assert!(items(&json!({"message":"no"})).is_empty());
        assert!(
            run_jobs(
                Path::new("x"),
                &RepoName::from_url("git@github.com:o/r").unwrap(),
                "1 --log"
            )
            .is_err()
        );
    }
}
