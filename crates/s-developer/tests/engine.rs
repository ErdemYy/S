//! The engine against real programs: a temporary repository, real git, real Node.js. No user project is touched.
#![cfg(windows)]
use s_developer::engine::{DevPrefs, Developer};
use s_developer::gitc::GitChange;
use s_developer::results::{Counts, Parser};
use s_developer::runs::{Origin, ProfileInput, RunInfo, RunKind, RunState};
use s_developer::tools::{DevTool, Finder};
use s_persistence::Db;
use s_projects::engine::Engine as Projects;
use s_projects::model::{RootKind, ScanPhase};
use s_security::audit::Audit;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Fx {
    dir: PathBuf,
    root: i64,
    id: String,
    db: Arc<Db>,
    projects: Arc<Projects>,
    dev: Developer,
    /// last: the database must be closed before its folder can go
    _clean: Clean,
}
impl Drop for Fx {
    fn drop(&mut self) {
        self.dev.shutdown();
    }
}
struct Clean(PathBuf);
impl Drop for Clean {
    fn drop(&mut self) {
        // a worker thread may hold the database a moment longer
        for _ in 0..40 {
            if std::fs::remove_dir_all(&self.0).is_ok() || !self.0.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let o = Command::new(s_security::git::resolve_git().expect("Git for Windows"))
        .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).trim().to_owned()
}

fn fixture(name: &str) -> Fx {
    let dir = std::env::temp_dir().join(format!("s-test-dev-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let p = dir.join("root").join("demo");
    std::fs::create_dir_all(&p).unwrap();
    std::fs::write(
        p.join("package.json"),
        r#"{"name":"demo","scripts":{"t":"node t.js"}}"#,
    )
    .unwrap();
    std::fs::write(p.join("a.txt"), "one\n").unwrap();
    git(&p, &["init", "-q", "-b", "main"]);
    git(&p, &["config", "user.name", "T"]);
    git(&p, &["config", "user.email", "t@example.invalid"]);
    git(&p, &["add", "."]);
    git(&p, &["commit", "-q", "-m", "first"]);
    let db = Arc::new(Db::open(&dir.join("t.db"), "t").unwrap().0);
    let projects = Arc::new(Projects::new(Some(db.clone())));
    let root = projects
        .add_root(&dir.join("root"), RootKind::Parent)
        .unwrap();
    projects.start_scan(None, Arc::new(|_, _| {})).unwrap();
    let end = Instant::now() + Duration::from_secs(20);
    while projects.scan_status().phase != ScanPhase::Idle && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    let id = projects
        .list()
        .unwrap()
        .first()
        .expect("project")
        .id
        .clone();
    let dev = make(&db, &projects);
    Fx {
        _clean: Clean(dir.clone()),
        dir,
        root,
        id,
        db,
        projects,
        dev,
    }
}
fn make(db: &Arc<Db>, projects: &Arc<Projects>) -> Developer {
    Developer::new(
        Some(db.clone()),
        projects.clone(),
        Audit::new(Some(db.clone())),
        Some(r"\\.\pipe\s-test-none".into()),
        Arc::new(|_| {}),
    )
}
impl Fx {
    fn path(&self) -> PathBuf {
        self.dir.join("root").join("demo")
    }
    fn key<T>(r: Result<T, s_core::SError>) -> String {
        match r {
            Ok(_) => "ok".into(),
            Err(e) => e.message_key,
        }
    }
    fn change(&self, c: GitChange) -> Result<(), s_core::SError> {
        self.dev
            .git_execute(&self.dev.git_plan(&self.id, &c)?.token)
    }
    fn wait(&self, id: &str, within: u64) -> RunInfo {
        let end = Instant::now() + Duration::from_secs(within);
        loop {
            if let Some(r) = self.dev.runs(None).results.into_iter().find(|r| r.id == id) {
                return r;
            }
            assert!(
                Instant::now() < end,
                "run did not end: {}",
                self.dev.run_output(id).text
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    fn node(&self, kind: RunKind, file: &str, code: &str, parser: Parser) -> String {
        std::fs::write(self.path().join(file), code).unwrap();
        let i = ProfileInput {
            name: file.into(),
            kind,
            tool: DevTool::Node,
            venv: None,
            args: vec![file.into()],
            dir: String::new(),
            env: vec![],
            ports: vec![],
            parser,
            timeout_secs: 60,
        };
        self.dev.profile_save(None, &self.id, i).unwrap().id
    }
    fn go(&self, profile: &str) -> RunInfo {
        self.dev
            .run_execute(&self.dev.run_plan(profile).unwrap().token)
            .unwrap()
    }
}

#[test]
fn git_center_reads_and_changes_only_what_was_approved() {
    let f = fixture("git");
    let p = f.path();
    let o = f.dev.git_overview(&f.id).unwrap();
    assert_eq!(
        (o.branch.as_deref(), o.commits.len(), o.files.len()),
        (Some("main"), 1, 0)
    );
    assert!(o.refs.iter().any(|r| r.name == "main" && r.current));
    std::fs::write(p.join("a.txt"), "two\n").unwrap();
    std::fs::write(p.join("ğ ü.txt"), "new\n").unwrap();
    assert!(
        f.dev
            .git_diff(&f.id, false, Some("a.txt"))
            .unwrap()
            .text
            .contains("+two")
    );
    assert!(f.dev.git_diff(&f.id, false, Some("../../x")).is_err());

    // only listed files can be staged; a plan works once
    assert!(
        f.dev
            .git_plan(
                &f.id,
                &GitChange::Stage {
                    paths: vec!["package.json".into()]
                }
            )
            .is_err()
    );
    let plan = f
        .dev
        .git_plan(
            &f.id,
            &GitChange::Stage {
                paths: vec!["ğ ü.txt".into()],
            },
        )
        .unwrap();
    assert_eq!(
        git(&p, &["diff", "--cached", "--name-only"]),
        "",
        "a plan changes nothing"
    );
    f.dev.git_execute(&plan.token).unwrap();
    assert_eq!(Fx::key(f.dev.git_execute(&plan.token)), "dev.err.token");
    let files = f.dev.git_overview(&f.id).unwrap().files;
    assert!(files.iter().any(|x| x.path == "ğ ü.txt" && x.index == "A"));
    assert!(
        files
            .iter()
            .any(|x| x.path == "a.txt" && x.index == " " && x.work == "M")
    );

    // the commit is bound to what was staged when the user saw it
    let plan = f
        .dev
        .git_plan(
            &f.id,
            &GitChange::Commit {
                message: "second".into(),
            },
        )
        .unwrap();
    assert_eq!(plan.files, ["ğ ü.txt"]);
    git(&p, &["add", "a.txt"]);
    assert_eq!(
        Fx::key(f.dev.git_execute(&plan.token)),
        "dev.err.repoChanged"
    );
    f.change(GitChange::Unstage {
        paths: vec!["a.txt".into()],
    })
    .unwrap();
    // a repository hook never runs through S, and the plan says so
    std::fs::write(
        p.join(".git/hooks/pre-commit"),
        "#!/bin/sh\ntouch ../hook-ran\nexit 1\n",
    )
    .unwrap();
    let plan = f
        .dev
        .git_plan(
            &f.id,
            &GitChange::Commit {
                message: "second".into(),
            },
        )
        .unwrap();
    assert!(plan.warnings.iter().any(|w| w == "dev.gitw.hooks"));
    f.dev.git_execute(&plan.token).unwrap();
    assert!(!p.join("hook-ran").exists() && !f.dir.join("root/hook-ran").exists());
    let o = f.dev.git_overview(&f.id).unwrap();
    assert_eq!(o.commits[0].subject, "second");
    let d = f.dev.git_commit(&f.id, &o.commits[0].id).unwrap();
    assert_eq!(
        (d.files.len(), d.files[0].path.as_str(), d.files[0].added),
        (1, "ğ ü.txt", Some(1))
    );

    // switching refuses to overwrite the uncommitted change in a.txt
    git(&p, &["stash", "-q"]);
    git(&p, &["checkout", "-q", "-b", "other"]);
    std::fs::write(p.join("a.txt"), "other\n").unwrap();
    git(&p, &["-c", "core.hooksPath=NUL", "commit", "-qam", "o"]);
    git(&p, &["checkout", "-q", "main"]);
    std::fs::write(p.join("a.txt"), "mine\n").unwrap();
    assert_eq!(
        Fx::key(f.change(GitChange::Switch {
            name: "other".into()
        })),
        "dev.err.gitRefused"
    );
    assert_eq!(
        std::fs::read_to_string(p.join("a.txt")).unwrap(),
        "mine\n",
        "user work is untouched"
    );
    f.change(GitChange::CreateBranch {
        name: "feature/x".into(),
    })
    .unwrap();
    assert_eq!(git(&p, &["branch", "--show-current"]), "main");
    f.change(GitChange::Switch {
        name: "feature/x".into(),
    })
    .unwrap();
    assert_eq!(std::fs::read_to_string(p.join("a.txt")).unwrap(), "mine\n");
    for bad in ["-f", "a..b", "feature/x"] {
        assert!(
            f.dev
                .git_plan(&f.id, &GitChange::CreateBranch { name: bad.into() })
                .is_err(),
            "{bad}"
        );
    }

    // a repository whose config could start programs is refused
    git(&p, &["config", "core.fsmonitor", "evil.exe"]);
    assert_eq!(Fx::key(f.dev.git_overview(&f.id)), "dev.err.repoRestricted");
}

#[test]
fn runs_need_approval_and_report_what_really_happened() {
    let f = fixture("run");
    if !Finder::new(&[]).installed(DevTool::Node) {
        eprintln!("skipped: Node.js is not installed");
        return;
    }
    let ok = f.node(
        RunKind::Test,
        "t.js",
        "console.log('\\u001b[32mℹ pass 3\\u001b[0m\\nℹ fail 0 ğ')",
        Parser::NodeTest,
    );
    assert_eq!(
        Fx::key(f.dev.run_approved(&ok, Origin::Assistant)),
        "dev.err.notApproved"
    );
    let plan = f.dev.run_plan(&ok).unwrap();
    assert!(!plan.approved && plan.program.ends_with("node.exe") && plan.args == ["t.js"]);
    assert_eq!(f.dev.runs(None).results.len(), 0, "a plan starts nothing");
    let r = f.dev.run_execute(&plan.token).unwrap();
    let r = f.wait(&r.id, 20);
    assert_eq!((r.state, r.exit_code), (RunState::Passed, Some(0)));
    assert_eq!(
        r.counts,
        Some(Counts {
            passed: 3,
            failed: 0,
            skipped: 0
        })
    );
    assert!(r.commit.is_some() && r.dirty == Some(true));
    assert!(f.dev.run_output(&r.id).text.contains("fail 0 ğ"));
    assert!(f.dev.run_plan(&ok).unwrap().approved);
    let r = f.dev.run_approved(&ok, Origin::Automation).unwrap();
    assert_eq!(f.wait(&r.id, 20).origin, Origin::Automation);

    // changed arguments: approval is gone; exit 0 without a summary is not a pass
    let mut i = f.dev.profile(&ok).unwrap().input;
    i.args = vec!["-e".into(), "console.log('all good')".into()];
    f.dev.profile_save(Some(&ok), &f.id, i).unwrap();
    assert_eq!(
        Fx::key(f.dev.run_approved(&ok, Origin::Assistant)),
        "dev.err.notApproved"
    );
    assert_eq!(f.wait(&f.go(&ok).id, 20).state, RunState::Finished);
    let bad = f.node(
        RunKind::Test,
        "b.js",
        "console.log('ℹ pass 1\\nℹ fail 2');process.exit(1)",
        Parser::NodeTest,
    );
    let r = f.wait(&f.go(&bad).id, 20);
    assert_eq!((r.state, r.counts.unwrap().failed), (RunState::Failed, 2));

    // a service stops with Ctrl+C
    let svc = f.node(RunKind::Service, "s.js", "process.on('SIGINT',()=>{console.log('bye');process.exit(0)});console.log('up');setInterval(()=>{},1e3)", Parser::None);
    let r = f.go(&svc);
    let up = |id: &str, w: &str| {
        let end = Instant::now() + Duration::from_secs(15);
        while !f.dev.run_output(id).text.contains(w) {
            assert!(Instant::now() < end, "{w}");
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    up(&r.id, "up");
    assert!(
        f.dev
            .run_plan(&svc)
            .is_ok_and(|p| f.dev.run_execute(&p.token).is_err()),
        "one instance"
    );
    let s = f.dev.run_stop(&r.id).unwrap();
    assert!(s.ended && s.force_token.is_none());
    assert_eq!(f.wait(&r.id, 5).state, RunState::Cancelled);
    assert!(f.dev.run_output(&r.id).text.contains("bye"));

    // one that ignores it needs the second, confirmed step; its child goes with it
    let hard = f.node(RunKind::Service, "h.js", "process.on('SIGINT',()=>{});const c=require('child_process').spawn(process.execPath,['-e','process.on(\"SIGINT\",()=>{});setInterval(()=>{},1e3)'],{stdio:'ignore'});setTimeout(()=>console.log('kid='+c.pid+';'),1200);setInterval(()=>{},1e3)", Parser::None);
    let r = f.go(&hard);
    up(&r.id, "kid=");
    let s = f.dev.run_stop(&r.id).unwrap();
    assert!(!s.ended);
    assert_eq!(Fx::key(f.dev.run_kill(&"0".repeat(32))), "dev.err.token");
    let t = f.dev.run_output(&r.id).text;
    let kid: u32 = t
        .split("kid=")
        .nth(1)
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(s_system::win::procs::image_path(kid).is_some());
    f.dev.run_kill(&s.force_token.unwrap()).unwrap();
    assert_eq!(f.wait(&r.id, 5).state, RunState::Cancelled);
    assert!(s_system::win::procs::image_path(kid).is_none(), "no orphan");

    // stored without output
    let again = make(&f.db, &f.projects);
    let l = again.runs(Some(&f.id));
    assert!(l.results.len() >= 5 && l.live.is_empty() && again.run_output(&r.id).gone);
}

#[test]
fn access_ends_with_the_project() {
    let f = fixture("scope");
    assert!(
        f.dev
            .environment(&f.id)
            .unwrap()
            .scripts
            .iter()
            .any(|s| s.name == "t")
    );
    assert_eq!(
        Fx::key(f.dev.environment("p0000000000000000")),
        "dev.err.project"
    );
    assert_eq!(Fx::key(f.dev.port_check(80)), "dev.err.portUnregistered");
    let prefs = |github| DevPrefs {
        github,
        ..f.dev.prefs()
    };
    f.dev.set_prefs(prefs(true)).unwrap();
    let k = Fx::key(f.dev.github_overview(&f.id));
    assert!(k == "dev.err.notGithub" || k == "dev.err.ghMissing", "{k}");
    f.dev.set_prefs(prefs(false)).unwrap();
    assert_eq!(Fx::key(f.dev.github_overview(&f.id)), "dev.err.ghConsent");
    git(
        &f.path(),
        &["remote", "add", "origin", "https://github.com/o/r.git"],
    );
    f.projects.git(&f.id, true).unwrap();
    assert_eq!(
        f.dev.github_state(Some(&f.id)).repository.as_deref(),
        Some("o/r")
    );
    assert_eq!(
        Fx::key(f.dev.github_overview(&f.id)),
        "dev.err.ghConsent",
        "nothing is asked without consent"
    );
    f.projects.remove_root(f.root).unwrap();
    for k in [
        Fx::key(f.dev.environment(&f.id)),
        Fx::key(f.dev.git_overview(&f.id)),
        Fx::key(f.dev.graph(&f.id)),
    ] {
        assert_eq!(k, "dev.err.project");
    }
}
