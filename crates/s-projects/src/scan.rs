//! Discovery below one user-granted root. Breadth-first, single-threaded on purpose (one disk walk at a time keeps
//! S light; detection is the expensive part and is bounded per project). Guarantees:
//! - never leaves the root: reparse points (symlinks, junctions, mount points) are counted, never followed, and
//!   every project path is re-checked with `ScopedPath` against the root;
//! - generated / vendored folders (`node_modules`, `target`, `.git`, Unity `Library`, …) are not descended;
//! - limits: depth, visited directories, wall time; a cancel flag is checked for every directory.
//!
//! A folder that is a project is not searched for further top-level projects (nested folders are components).
use crate::detect::{self, Listing};
use crate::model::{RootKind, ScanReport};
use s_security::scope::ScopedPath;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_depth: u32,
    pub max_dirs: u32,
    pub timeout: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_depth: 5,
            max_dirs: 20_000,
            timeout: Duration::from_secs(45),
        }
    }
}

/// Live counters a UI can poll while the walk runs.
#[derive(Debug, Default)]
pub struct Progress {
    pub visited: AtomicU32,
    pub found: AtomicU32,
}

/// Project folders found below `root` (canonical, inside the root) and a report. Nothing is written.
pub fn discover(
    root: &ScopedPath,
    kind: RootKind,
    limits: Limits,
    cancel: &AtomicBool,
    progress: &Arc<Progress>,
) -> (Vec<PathBuf>, ScanReport) {
    let t0 = Instant::now();
    let mut rep = ScanReport::default();
    let root_path = root.as_path().to_path_buf();
    let roots = [root_path.clone()];
    let mut found: Vec<PathBuf> = Vec::new();

    if kind == RootKind::Single {
        // the folder is the project, whatever it contains
        rep.dirs_visited = 1;
        found.push(root_path);
        rep.projects = 1;
        progress.found.store(1, Ordering::Relaxed);
        rep.ms = t0.elapsed().as_millis() as u32;
        return (found, rep);
    }

    let mut q: VecDeque<(PathBuf, u32)> = VecDeque::from([(root_path.clone(), 0)]);
    while let Some((dir, depth)) = q.pop_front() {
        if cancel.load(Ordering::Relaxed) {
            rep.cancelled = true;
            break;
        }
        if t0.elapsed() > limits.timeout {
            rep.timed_out = true;
            break;
        }
        if rep.dirs_visited >= limits.max_dirs {
            rep.truncated = true;
            break;
        }
        rep.dirs_visited += 1;
        progress.visited.store(rep.dirs_visited, Ordering::Relaxed);
        let l: Listing = detect::list(&dir);
        if l.denied {
            rep.skipped_denied += 1;
            continue;
        }
        rep.skipped_reparse += l.reparse;
        let is_root = depth == 0;
        if !is_root && (detect::is_project(&dir, &l) || detect::is_component_group(&dir, &l)) {
            if ScopedPath::new(&dir, &roots).is_ok() {
                found.push(dir);
                progress.found.store(found.len() as u32, Ordering::Relaxed);
            }
            continue;
        }
        if is_root && detect::is_project(&dir, &l) {
            // the granted parent folder is itself a project (e.g. a repository picked as "parent")
            found.push(dir);
            progress.found.store(found.len() as u32, Ordering::Relaxed);
            continue;
        }
        if depth >= limits.max_depth {
            continue;
        }
        for d in &l.dirs {
            if d.starts_with('.') || detect::is_excluded(d) || is_system_dir(d) {
                rep.skipped_excluded += 1;
                continue;
            }
            q.push_back((dir.join(d), depth + 1));
        }
    }
    rep.projects = found.len() as u32;
    rep.ms = t0.elapsed().as_millis() as u32;
    (found, rep)
}

/// Windows / profile folders that never hold projects and should not be walked even inside a granted root.
fn is_system_dir(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "$recycle.bin"
            | "system volume information"
            | "appdata"
            | "windows"
            | "program files"
            | "program files (x86)"
            | "programdata"
    )
}

/// Display name for a project folder.
pub fn project_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.to_string_lossy().into_owned())
}

/// Stable record id from the canonical path (FNV-1a 64, lowercase) — no path in URLs.
pub fn project_id(p: &Path) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in p.to_string_lossy().to_lowercase().bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("p{h:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tree(name: &str, files: &[&str]) -> PathBuf {
        let d = std::env::temp_dir().join(format!("s-scan-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        for f in files {
            let p = d.join(f);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, "{}").unwrap();
        }
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn run(d: &Path, limits: Limits) -> (Vec<String>, ScanReport) {
        let root = ScopedPath::root(d).unwrap();
        let (f, r) = discover(
            &root,
            RootKind::Parent,
            limits,
            &AtomicBool::new(false),
            &Arc::new(Progress::default()),
        );
        let mut names: Vec<String> = f
            .iter()
            .map(|p| {
                p.strip_prefix(root.as_path())
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        names.sort();
        (names, r)
    }

    #[test]
    fn finds_projects_skips_generated_folders_and_nested_parts() {
        let d = tree(
            "find",
            &[
                "web/package.json",
                "web/node_modules/dep/package.json",
                "api/Cargo.toml",
                "api/target/debug/build/x/Cargo.toml",
                "group/shop/frontend/package.json",
                "group/shop/backend/requirements.txt",
                "tools/deep/a/b/c/d/e/go.mod",
                "notes/readme.txt",
                ".hidden/package.json",
            ],
        );
        let (names, rep) = run(&d, Limits::default());
        assert_eq!(names, vec!["api", "group/shop", "web"], "{rep:?}");
        assert!(rep.skipped_excluded >= 1 && !rep.truncated && !rep.cancelled);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn depth_dir_limit_and_cancel() {
        let d = tree(
            "limits",
            &["a/b/c/package.json", "x/y/z/w/v/u/package.json"],
        );
        let (names, _) = run(
            &d,
            Limits {
                max_depth: 3,
                ..Limits::default()
            },
        );
        assert_eq!(
            names,
            vec!["a/b/c"],
            "the depth-6 project is beyond the limit"
        );
        let (_, rep) = run(
            &d,
            Limits {
                max_dirs: 2,
                ..Limits::default()
            },
        );
        assert!(rep.truncated);
        let root = ScopedPath::root(&d).unwrap();
        let (f, rep) = discover(
            &root,
            RootKind::Parent,
            Limits::default(),
            &AtomicBool::new(true),
            &Arc::new(Progress::default()),
        );
        assert!(f.is_empty() && rep.cancelled);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn junction_inside_root_is_not_followed() {
        let d = tree("junction", &["real/package.json"]);
        let outside = tree("junction-out", &["secret/package.json"]);
        let link = d.join("link");
        let ok = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command"])
            .arg(format!(
                "New-Item -ItemType Junction -Path '{}' -Target '{}' | Out-Null",
                link.display(),
                outside.display()
            ))
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok || !link.exists() {
            eprintln!("junction could not be created — test skipped");
            return;
        }
        let (names, rep) = run(&d, Limits::default());
        assert_eq!(
            names,
            vec!["real"],
            "projects behind the junction are outside the root"
        );
        assert_eq!(rep.skipped_reparse, 1);
        let _ = fs::remove_dir(&link);
        let _ = fs::remove_dir_all(&d);
        let _ = fs::remove_dir_all(&outside);
    }

    #[test]
    fn ids_are_stable_and_case_insensitive() {
        assert_eq!(
            project_id(Path::new(r"C:\Proje\S")),
            project_id(Path::new(r"c:\proje\s"))
        );
        assert_ne!(
            project_id(Path::new(r"C:\Proje\S")),
            project_id(Path::new(r"C:\Proje\T"))
        );
        assert!(project_id(Path::new(r"C:\x")).starts_with('p'));
    }

    /// Larger controlled tree: 150 projects at depths 1–3, 600 noise folders, generated-folder decoys, one
    /// project beyond the depth limit. Everything expected is found once, nothing inside a project is listed
    /// separately, decoys are skipped, and the walk stays well inside its limits.
    #[test]
    fn larger_synthetic_tree() {
        let d = std::env::temp_dir().join(format!("s-scan-big-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let mut expected = Vec::new();
        for i in 0..150 {
            let rel = match i % 3 {
                0 => format!("p{i}"),
                1 => format!("group{}/p{i}", i % 7),
                _ => format!("area{}/team{}/p{i}", i % 5, i % 4),
            };
            let manifest = [
                "package.json",
                "Cargo.toml",
                "pyproject.toml",
                "go.mod",
                "CMakeLists.txt",
            ][i % 5];
            let p = d.join(&rel);
            fs::create_dir_all(p.join("src")).unwrap();
            fs::write(p.join(manifest), "{}").unwrap();
            fs::create_dir_all(p.join("node_modules").join("dep")).unwrap();
            fs::write(
                p.join("node_modules").join("dep").join("package.json"),
                "{}",
            )
            .unwrap();
            fs::create_dir_all(p.join("target").join("debug")).unwrap();
            fs::write(p.join("target").join("debug").join("Cargo.toml"), "").unwrap();
            expected.push(rel);
        }
        for j in 0..600 {
            fs::create_dir_all(d.join(format!("noise{}/n{j}", j % 30))).unwrap();
        }
        fs::create_dir_all(d.join("deep/a/b/c/d/e/too-deep")).unwrap();
        fs::write(d.join("deep/a/b/c/d/e/too-deep/package.json"), "{}").unwrap();
        let t0 = std::time::Instant::now();
        let (mut names, rep) = run(&d, Limits::default());
        let ms = t0.elapsed().as_millis();
        names.sort();
        expected.sort();
        assert_eq!(
            names, expected,
            "every project once; nested node_modules/target never listed"
        );
        assert!(
            !rep.truncated && !rep.timed_out && !rep.cancelled,
            "{rep:?}"
        );
        assert!(
            rep.dirs_visited < 1200,
            "walk does not descend into projects or decoys: {} dirs",
            rep.dirs_visited
        );
        eprintln!(
            "larger_synthetic_tree: {} projects, {} dirs visited, {ms} ms",
            names.len(),
            rep.dirs_visited
        );
        let _ = fs::remove_dir_all(&d);
    }
}
