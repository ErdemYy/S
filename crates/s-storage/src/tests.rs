//! Engine tests on small synthetic trees under %TEMP% (never the user's files; nothing outside the test folders is
//! read or changed). Covers sizes, hierarchy sums, root boundary, junctions, hard links, access denied, cancel,
//! partial results, developer classification, plan verification, changed-after-scan and protected refusals.
use crate::engine::{Engine, EngineError};
use crate::model::*;
use crate::scan::{self, Limits, Progress};
use s_persistence::Db;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("s-storage-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    s_security::scope::canonical(&d).unwrap()
}

fn write(d: &Path, rel: &str, bytes: usize) {
    let p = d.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, vec![b'x'; bytes]).unwrap();
}

fn engine() -> Arc<Engine> {
    Arc::new(Engine::new(Some(Arc::new(
        Db::open_in_memory("t").unwrap(),
    ))))
}

fn scan_folder(e: &Arc<Engine>, d: &Path) -> (u32, DataState) {
    let id = e.add_folder(d).unwrap();
    let r = e
        .roots()
        .unwrap()
        .into_iter()
        .find(|r| r.id as i64 == id)
        .unwrap();
    let row = s_persistence::storage::StorageRootRow {
        id,
        path: r.path,
        kind: "folder".into(),
        project_id: None,
        added_at: 0,
    };
    let (sid, st) = e.run_scan(
        &row,
        d,
        None,
        &AtomicBool::new(false),
        &Progress::default(),
        &std::sync::Mutex::new(StorageScanPhase::Walking),
    );
    (sid.expect("scan stored"), st)
}

fn mk_junction(link: &Path, target: &Path) -> bool {
    // test helper only (same approach as s-security/s-projects tests): junctions need no privilege
    std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(format!(
            "New-Item -ItemType Junction -Path '{}' -Target '{}' | Out-Null",
            link.display(),
            target.display()
        ))
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
        && link.exists()
}

fn child<'a>(n: &'a StorageNode, name: &str) -> &'a StorageNode {
    n.children
        .iter()
        .find(|c| c.name.eq_ignore_ascii_case(name))
        .unwrap_or_else(|| {
            panic!(
                "{name} not in {:?}",
                n.children.iter().map(|c| &c.name).collect::<Vec<_>>()
            )
        })
}

/// Children of every folder add up to the folder (logical and allocated) — the treemap/sunburst invariant.
fn assert_sums(n: &StorageNode) {
    if n.children.is_empty() {
        return;
    }
    let l: f64 = n.children.iter().map(|c| c.sizes.logical).sum();
    assert_eq!(l, n.sizes.logical, "logical sum of {}", n.name);
    if let Some(a) = n.sizes.allocated {
        let s: f64 = n.children.iter().map(|c| c.sizes.allocated.unwrap()).sum();
        assert_eq!(s, a, "allocated sum of {}", n.name);
    }
    n.children.iter().for_each(assert_sums);
}

#[test]
fn sizes_hierarchy_and_developer_classification() {
    let d = tmp("sizes");
    write(&d, "web/package.json", 100);
    write(&d, "web/src/app.ts", 5_000);
    write(&d, "web/node_modules/dep/index.js", 200_000);
    write(&d, "web/.next/cache/x.bin", 70_000);
    write(&d, "api/Cargo.toml", 50);
    write(&d, "api/target/CACHEDIR.TAG", 10);
    write(&d, "api/target/debug/incremental/a.o", 300_000);
    write(&d, "game/Assets/Player.cs", 4_000);
    write(&d, "game/ProjectSettings/ProjectVersion.txt", 30);
    write(&d, "game/Library/ArtifactDB", 900_000);
    write(&d, "game/Temp/lock", 10);
    write(&d, "notes/big.iso", 1_500_000);
    let e = engine();
    let (sid, st) = scan_folder(&e, &d);
    assert_eq!(st, DataState::Available);
    let v = e.view(sid, 0, 3).unwrap();
    let total =
        100 + 5_000 + 200_000 + 70_000 + 50 + 10 + 300_000 + 4_000 + 30 + 900_000 + 10 + 1_500_000;
    assert_eq!(
        v.node.sizes.logical, total as f64,
        "logical = exact sum of file lengths"
    );
    assert!(
        v.node.sizes.allocated.unwrap() >= total as f64,
        "allocation is cluster-rounded"
    );
    assert_eq!(v.scan.counts.files, 12);
    assert_sums(&v.node);

    let web = child(&v.node, "web");
    assert_eq!(web.category, Category::Source);
    let nm = child(web, "node_modules");
    assert_eq!(
        (nm.category, nm.artifact),
        (Category::Dependency, Some(ArtifactKind::NodeModules))
    );
    assert_eq!(child(web, ".next").artifact, Some(ArtifactKind::NextBuild));
    let api = child(&v.node, "api");
    assert_eq!(
        child(api, "target").artifact,
        Some(ArtifactKind::RustTarget)
    );
    let game = child(&v.node, "game");
    assert_eq!(
        child(game, "Library").artifact,
        Some(ArtifactKind::UnityLibrary)
    );
    assert!(
        child(game, "Assets").protected,
        "Unity sources are protected"
    );
    assert_eq!(child(&v.node, "notes").category, Category::Unknown);

    // large file list, search, extension and size filters (paged)
    let q = |search: Option<&str>, ext: Option<&str>, min: Option<f64>| FileQuery {
        node: 0,
        search: search.map(str::to_string),
        ext: ext.map(str::to_string),
        min_size: min,
        older_than_days: None,
        folders: false,
        sort: FileSort::Size,
        offset: 0,
        limit: 50,
    };
    let all = e.files(sid, &q(None, None, None)).unwrap();
    assert_eq!(all.rows[0].name, "big.iso", "largest first");
    assert_eq!(all.rows[0].folder, "notes");
    assert_eq!(
        e.files(sid, &q(Some("ARTIFACT"), None, None))
            .unwrap()
            .total,
        1,
        "case-insensitive search"
    );
    assert_eq!(e.files(sid, &q(None, Some("iso"), None)).unwrap().total, 1);
    assert_eq!(
        e.files(sid, &q(None, None, Some(1_000_000.0)))
            .unwrap()
            .total,
        1
    );
    let page = e
        .files(
            sid,
            &FileQuery {
                limit: 1,
                offset: 1,
                ..q(None, None, None)
            },
        )
        .unwrap();
    assert_eq!(
        (page.rows.len(), page.rows[0].name.as_str()),
        (1, "ArtifactDB")
    );

    // candidates: recognised artifacts with reasons; sources and .git never listed
    let c = e.candidates(sid, &HashSet::new()).unwrap();
    let kinds: Vec<ArtifactKind> = c.iter().map(|x| x.artifact).collect();
    for k in [
        ArtifactKind::NodeModules,
        ArtifactKind::RustTarget,
        ArtifactKind::UnityLibrary,
        ArtifactKind::UnityTemp,
    ] {
        assert!(kinds.contains(&k), "{k:?} in {kinds:?}");
    }
    assert!(c.iter().all(|x| !x.reasons.is_empty()));
    assert!(
        c.iter()
            .any(|x| x.artifact == ArtifactKind::RustIncremental && x.nested)
    );
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn junctions_are_not_followed_and_root_boundary_holds() {
    let d = tmp("junction");
    let outside = tmp("junction-out");
    write(&d, "a/file.bin", 10_000);
    write(&outside, "secret.bin", 5_000_000);
    if !mk_junction(&d.join("escape"), &outside) {
        eprintln!("junction could not be created — test skipped");
        return;
    }
    let e = engine();
    let (sid, _) = scan_folder(&e, &d);
    let v = e.view(sid, 0, 2).unwrap();
    assert_eq!(
        v.node.sizes.logical, 10_000.0,
        "nothing behind the junction is counted"
    );
    assert_eq!(v.scan.counts.reparse, 1);
    assert!(v.node.children.iter().all(|c| c.name != "escape"));
    // a stored root replaced by a junction later is refused
    let root2 = tmp("swap");
    let id = e.add_folder(&root2).unwrap();
    fs::remove_dir_all(&root2).unwrap();
    if mk_junction(&root2, &outside) {
        let r = e.start_scan(id, None, Arc::new(|_, _, _| {}));
        assert_eq!(r.err(), Some(EngineError::OutOfScope));
        let _ = fs::remove_dir(&root2);
    }
    let _ = fs::remove_dir(d.join("escape"));
    let _ = fs::remove_dir_all(&d);
    let _ = fs::remove_dir_all(&outside);
}

#[test]
fn hard_links_are_counted_once_on_disk() {
    let d = tmp("hardlink");
    write(&d, "a/data.bin", 1_000_000);
    fs::create_dir_all(d.join("b")).unwrap();
    fs::hard_link(d.join("a/data.bin"), d.join("b/data.bin")).unwrap();
    let e = engine();
    let (sid, _) = scan_folder(&e, &d);
    let v = e.view(sid, 0, 2).unwrap();
    assert_eq!(v.scan.counts.hardlinks, 1);
    assert_eq!(
        v.node.sizes.logical, 2_000_000.0,
        "logical counts every name (like Explorer)"
    );
    let alloc = v.node.sizes.allocated.unwrap();
    assert!(
        (1_000_000.0..1_100_000.0).contains(&alloc),
        "physical space counted once: {alloc}"
    );
    assert_eq!(v.scan.measure.hardlinks, "withinScan");
    assert_sums(&v.node);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn denied_folder_gives_partial_result() {
    let d = tmp("denied");
    write(&d, "open/a.bin", 1000);
    write(&d, "locked/b.bin", 1000);
    let locked = d.join("locked");
    let deny = std::process::Command::new("icacls.exe")
        .arg(&locked)
        .args(["/deny", "*S-1-1-0:(OI)(CI)(RD)"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !deny {
        eprintln!("ACL could not be changed — test skipped");
        return;
    }
    let e = engine();
    let (sid, st) = scan_folder(&e, &d);
    let _ = std::process::Command::new("icacls.exe")
        .arg(&locked)
        .args(["/remove:d", "*S-1-1-0"])
        .output();
    assert_eq!(
        st,
        DataState::Partial,
        "an unreadable folder makes the result partial"
    );
    let v = e.view(sid, 0, 2).unwrap();
    assert_eq!(v.scan.counts.denied, 1);
    assert!(child(&v.node, "locked").denied);
    assert_eq!(
        v.node.sizes.logical, 1000.0,
        "inaccessible size is not guessed"
    );
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn cancel_and_limits() {
    let d = tmp("cancel");
    for i in 0..40 {
        write(&d, &format!("d{i}/sub/f.bin"), 100);
    }
    let w = scan::walk(
        &d,
        "x",
        false,
        true,
        Limits::default(),
        &AtomicBool::new(true),
        &Progress::default(),
    );
    assert!(w.cancelled && w.counts.files == 0);
    // node limit: deeper folders merge into their ancestor, totals stay exact
    let small = Limits {
        max_nodes: 5,
        ..Limits::default()
    };
    let w = scan::walk(
        &d,
        "x",
        false,
        true,
        small,
        &AtomicBool::new(false),
        &Progress::default(),
    );
    assert!(w.counts.collapsed > 0);
    assert_eq!(
        w.nodes.iter().filter(|n| n.kind == scan::KIND_DIR).count(),
        5
    );
    let root_total: u64 = w.nodes[0].logical;
    assert_eq!(root_total, 40 * 100, "collapsed folders still counted");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn cleanup_plan_verifies_and_never_deletes() {
    let d = tmp("plan");
    write(&d, "web/package.json", 10);
    write(&d, "web/node_modules/a/index.js", 50_000);
    write(&d, "web/.git/HEAD", 20);
    write(&d, "py/x/__pycache__/m.cpython-312.pyc", 3_000);
    write(&d, "game/Game.uproject", 10);
    write(&d, "game/Saved/Autosave.umap", 9_000);
    let e = engine();
    let (sid, _) = scan_folder(&e, &d);
    let v = e.view(sid, 0, 3).unwrap();
    let web = child(&v.node, "web");
    let nm = child(web, "node_modules").id.unwrap();
    let git = child(web, ".git").id.unwrap();
    let saved = child(child(&v.node, "game"), "Saved").id.unwrap();
    let pyc = child(child(child(&v.node, "py"), "x"), "__pycache__")
        .id
        .unwrap();
    let web_id = web.id.unwrap();

    let plan = e
        .plan_cleanup(
            sid,
            &[nm, git, saved, web_id, pyc, 9_999_999],
            &HashSet::new(),
        )
        .unwrap();
    let st = |id: u32| plan.items.iter().find(|i| i.id == id).unwrap().status;
    assert_eq!(st(nm), ItemStatus::Ok);
    assert_eq!(st(pyc), ItemStatus::Ok);
    assert_eq!(st(git), ItemStatus::Protected, ".git is never a candidate");
    assert_eq!(
        st(saved),
        ItemStatus::HighRisk,
        "Unreal Saved may hold user data"
    );
    assert_eq!(
        st(web_id),
        ItemStatus::NotCandidate,
        "a project folder is not a candidate"
    );
    assert_eq!(plan.items.len(), 5, "unknown ids are dropped");
    assert_eq!(plan.mode, CleanupMode::DryRun);
    let token = plan.token.clone().unwrap();

    // dry run: verified again, nothing removed
    let r = e.execute_cleanup(&token).unwrap();
    assert_eq!((r.verified, r.moved), (2, 0));
    assert!(d.join("web/node_modules/a/index.js").exists() && d.join("py/x/__pycache__").exists());
    assert!(
        matches!(e.execute_cleanup(&token), Err(EngineError::Token(_))),
        "single use"
    );
    assert!(matches!(
        e.execute_cleanup("zz"),
        Err(EngineError::Token(_))
    ));

    // changed after the scan → refused at plan time
    write(&d, "web/node_modules/a/new.js", 10);
    let p2 = e.plan_cleanup(sid, &[nm], &HashSet::new()).unwrap();
    assert_eq!(p2.items[0].status, ItemStatus::Changed);
    assert!(p2.token.is_none(), "nothing verified → no token");

    // changed after confirmation → refused at execution time
    let p3 = e.plan_cleanup(sid, &[pyc], &HashSet::new()).unwrap();
    write(&d, "py/x/__pycache__/m.cpython-312.pyc", 3_001);
    let r3 = e.execute_cleanup(p3.token.as_deref().unwrap()).unwrap();
    assert_eq!((r3.verified, r3.items[0].status), (0, ItemStatus::Changed));

    // replaced by a junction after confirmation → out of scope
    let (sid2, _) = scan_folder(&e, &d);
    let v2 = e.view(sid2, 0, 3).unwrap();
    let nm2 = child(child(&v2.node, "web"), "node_modules").id.unwrap();
    let p4 = e.plan_cleanup(sid2, &[nm2], &HashSet::new()).unwrap();
    assert_eq!(p4.items[0].status, ItemStatus::Ok);
    let outside = tmp("plan-out");
    fs::rename(d.join("web/node_modules"), d.join("web/nm-moved")).unwrap();
    if mk_junction(&d.join("web/node_modules"), &outside) {
        let r4 = e.execute_cleanup(p4.token.as_deref().unwrap()).unwrap();
        assert_eq!(r4.items[0].status, ItemStatus::OutOfScope);
        let _ = fs::remove_dir(d.join("web/node_modules"));
    }
    let _ = fs::remove_dir_all(&d);
    let _ = fs::remove_dir_all(&outside);
}

#[test]
fn running_project_raises_risk_and_blocks_the_plan() {
    let d = tmp("running");
    write(&d, "web/package.json", 10);
    write(&d, "web/node_modules/a/index.js", 50_000);
    let e = engine();
    let (sid, _) = scan_folder(&e, &d);
    let t = e.tree(sid).unwrap();
    let web = t.find(&["web".into()]).unwrap();
    let nm = t.find(&["web".into(), "node_modules".into()]).unwrap();
    let mut pm = crate::cleanup::ProjectMap::new();
    pm.insert(
        web,
        ProjectRef {
            id: "p0000000000000001".into(),
            name: "web".into(),
        },
    );
    let running: HashSet<String> = ["p0000000000000001".to_string()].into();
    let now = crate::engine::now_ms() + 2.0 * 86_400_000.0; // not "recent"
    let idle = crate::cleanup::assess(&t, nm, &pm, &HashSet::new(), now).unwrap();
    assert_eq!(idle.risk, Risk::Caution);
    assert!(
        idle.reasons.iter().any(|r| r == "st.why.activeProject"),
        "build may break: stated"
    );
    let c = crate::cleanup::assess(&t, nm, &pm, &running, now).unwrap();
    assert_eq!((c.risk, c.project_running), (Risk::High, true));
    let (rec, items) = crate::cleanup::plan(&t, &[nm], &pm, &running, now, &AtomicBool::new(false));
    assert!(rec.items.is_empty());
    assert_eq!(items[0].status, ItemStatus::HighRisk);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn history_comparison_and_root_removal() {
    let d = tmp("history");
    write(&d, "a/x.bin", 1000);
    let e = engine();
    let (s1, _) = scan_folder(&e, &d);
    write(&d, "a/y.bin", 4000);
    let (s2, _) = scan_folder(&e, &d);
    assert!(
        e.tree(s1).is_err(),
        "only the newest tree of a root stays in memory"
    );
    assert!(e.tree(s2).is_ok());
    let root = e.roots().unwrap()[0].id as i64;
    let c = e.compare(root).unwrap().unwrap();
    assert_eq!(c.after.sizes.logical - c.before.sizes.logical, 4000.0);
    assert_eq!(c.folders[0].name, "a");
    assert_eq!(e.scan_history(Some(root)).unwrap().len(), 2);
    assert_eq!(e.remove_root(root).unwrap(), 2);
    assert!(
        e.tree(s2).is_err(),
        "removing the permission drops the cached tree"
    );
    assert!(e.roots().unwrap().is_empty());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn roots_are_validated() {
    let e = engine();
    assert!(
        matches!(
            e.add_folder(Path::new(r"C:\")),
            Err(EngineError::Invalid(_))
        ),
        "drive via add_volume only"
    );
    assert!(e.add_folder(Path::new(r"\\server\share")).is_err());
    assert!(e.add_folder(Path::new("relative")).is_err());
    for bad in ["C:", "c:\\", "C:\\x", "CC:\\", "\\\\?\\C:\\", ""] {
        assert!(
            matches!(e.add_volume(bad), Err(EngineError::Invalid(_))),
            "{bad}"
        );
    }
    assert!(matches!(
        e.add_project("p0000000000000001"),
        Err(EngineError::NotFound)
    ));
    assert!(matches!(e.view(1, 0, 1), Err(EngineError::NotLoaded)));
    let none = Engine::new(None);
    assert_eq!(none.roots().err(), Some(EngineError::NoDatabase));
}
