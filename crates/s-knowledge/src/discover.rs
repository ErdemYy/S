//! Bounded, cancellable discovery inside one granted source. Metadata only: no file is opened here.
//! Junctions, symlinks and mount points are never entered or read (counted as `links`); hidden/system folders,
//! dependency/build folders and (inside Unity projects) generated folders are skipped; cloud placeholders are
//! listed but never read; files with a sensitive name are listed as `sensitive` without reading them.
use crate::fsx::{self, ATTR_HIDDEN, ATTR_SYSTEM};
use crate::model::{DocKind, SourceScope};
use crate::rules;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct Limits {
    pub max_docs: usize,
    pub max_depth: usize,
    /// PDF / Office files (read into memory, parsed by the helper)
    pub max_file: u64,
    /// text / Markdown files
    pub max_text_file: u64,
    /// characters of text stored per document
    pub max_text_chars: usize,
    /// total stored text across the index (bytes)
    pub max_index_bytes: i64,
    pub timeout: Duration,
    pub memory: usize,
    pub workers: usize,
    /// time budget of a preview count before content access is granted
    pub preview_budget: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_docs: 20_000,
            max_depth: 24,
            max_file: 64 * 1024 * 1024,
            max_text_file: 8 * 1024 * 1024,
            max_text_chars: 1_000_000,
            max_index_bytes: 512 * 1024 * 1024,
            timeout: Duration::from_secs(20),
            memory: 512 * 1024 * 1024,
            workers: 2,
            preview_budget: Duration::from_secs(4),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Found {
    /// `/`-separated path inside the source
    pub rel: String,
    pub name: String,
    pub ext: String,
    pub kind: DocKind,
    pub size: u64,
    pub mtime: i64,
    pub cloud: bool,
    pub sensitive: bool,
    pub too_large: bool,
}

#[derive(Debug, Clone, Default)]
pub struct WalkStats {
    pub excluded_dirs: u32,
    pub links: u32,
    pub cloud: u32,
    pub sensitive: u32,
    pub too_large: u32,
    pub metadata_only: u32,
    pub denied: u32,
    /// the document limit or the time budget stopped the walk (missing documents are then not inferred)
    pub limited: bool,
    pub cancelled: bool,
}

fn found(rel: String, e: &fsx::DirEntry, kind: DocKind, l: &Limits, st: &mut WalkStats) -> Found {
    let ext = e
        .name
        .rsplit_once('.')
        .map(|x| x.1.to_ascii_lowercase())
        .unwrap_or_default();
    let max = if kind.isolated() {
        l.max_file
    } else {
        l.max_text_file
    };
    let f = Found {
        rel,
        name: e.name.clone(),
        ext,
        kind,
        size: e.size,
        mtime: e.mtime,
        cloud: e.is_cloud(),
        sensitive: rules::sensitive_name(&e.name),
        too_large: e.size > max,
    };
    if kind == DocKind::Other {
        st.metadata_only += 1;
    }
    if f.cloud {
        st.cloud += 1;
    }
    if f.sensitive {
        st.sensitive += 1;
    }
    if f.too_large {
        st.too_large += 1;
    }
    f
}

fn kind_of_name(name: &str) -> Option<DocKind> {
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    rules::kind_of(&ext)
}

/// Walk `root` (a folder, or for `SourceScope::File` the file itself). `deadline`: stop (limited) when reached.
pub fn walk(
    root: &Path,
    scope: SourceScope,
    l: &Limits,
    cancel: &AtomicBool,
    deadline: Option<Instant>,
    out: &mut Vec<Found>,
    st: &mut WalkStats,
) {
    if scope == SourceScope::File {
        let (Some(dir), Some(name)) = (root.parent(), root.file_name()) else {
            return;
        };
        let name = name.to_string_lossy();
        if let Ok(es) = fsx::list_dir(dir)
            && let Some(e) = es.iter().find(|e| e.name.eq_ignore_ascii_case(&name))
        {
            if e.is_reparse() || e.is_dir() {
                st.links += u32::from(e.is_reparse());
                return;
            }
            if let Some(k) = kind_of_name(&e.name) {
                out.push(found(e.name.clone(), e, k, l, st));
            }
        }
        return;
    }
    let mut stack: Vec<(PathBuf, String, usize)> = vec![(root.to_path_buf(), String::new(), 0)];
    while let Some((dir, prefix, depth)) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            st.cancelled = true;
            return;
        }
        if deadline.is_some_and(|d| Instant::now() > d) {
            st.limited = true;
            return;
        }
        let entries = match fsx::list_dir(&dir) {
            Ok(e) => e,
            Err(fsx::ReadError::Denied) => {
                st.denied += 1;
                continue;
            }
            Err(_) => continue,
        };
        let unity = entries
            .iter()
            .any(|e| e.is_dir() && e.name.eq_ignore_ascii_case("ProjectSettings"))
            && entries
                .iter()
                .any(|e| e.is_dir() && e.name.eq_ignore_ascii_case("Assets"));
        let top_docs_only = depth == 0 && scope == SourceScope::ProjectDocs;
        for e in &entries {
            if e.is_reparse() {
                st.links += 1;
                continue;
            }
            if top_docs_only && !rules::project_docs_top(&e.name, e.is_dir()) {
                continue;
            }
            let rel = if prefix.is_empty() {
                e.name.clone()
            } else {
                format!("{prefix}/{}", e.name)
            };
            if e.is_dir() {
                if rules::excluded_dir(&e.name)
                    || e.attrs & (ATTR_HIDDEN | ATTR_SYSTEM) != 0
                    || (unity && rules::unity_generated(&e.name))
                    || depth + 1 >= l.max_depth
                {
                    st.excluded_dirs += 1;
                    continue;
                }
                stack.push((dir.join(&e.name), rel, depth + 1));
                continue;
            }
            let Some(kind) = kind_of_name(&e.name) else {
                continue;
            };
            if e.attrs & ATTR_SYSTEM != 0 {
                continue;
            }
            if out.len() >= l.max_docs {
                st.limited = true;
                return;
            }
            out.push(found(rel, e, kind, l, st));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walk_respects_scope_exclusions_and_limits() {
        let d = std::env::temp_dir().join(format!("s-kdisc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for p in [
            "docs/adr",
            "src",
            "node_modules/x",
            ".git",
            "target",
            "notes",
            "Assets",
            "ProjectSettings",
            "Library",
        ] {
            std::fs::create_dir_all(d.join(p)).unwrap();
        }
        for (p, s) in [
            ("README.md", "r"),
            ("main.rs", "fn"),
            ("docs/adr/0001-a.md", "a"),
            ("docs/guide.pdf", "%PDF"),
            ("docs/old.doc", "x"),
            ("src/notes.md", "inside src"),
            ("node_modules/x/readme.md", "dep"),
            (".git/description.txt", "git"),
            ("target/out.txt", "build"),
            ("notes/secrets.md", "x"),
            ("notes/.env", "A=1"),
            ("Library/cache.txt", "unity"),
            (".env", "A=1"),
        ] {
            std::fs::write(d.join(p), s).unwrap();
        }
        let l = Limits::default();
        let no = AtomicBool::new(false);
        let rels = |scope| {
            let (mut out, mut st) = (Vec::new(), WalkStats::default());
            walk(&d, scope, &l, &no, None, &mut out, &mut st);
            let mut r: Vec<String> = out.iter().map(|f| f.rel.clone()).collect();
            r.sort();
            (r, out, st)
        };
        let (r, _, _) = rels(SourceScope::ProjectDocs);
        assert_eq!(
            r,
            vec![
                "README.md",
                "docs/adr/0001-a.md",
                "docs/guide.pdf",
                "docs/old.doc",
                "notes/secrets.md"
            ]
        );
        let (r, out, st) = rels(SourceScope::ProjectAll);
        assert!(
            r.contains(&"src/notes.md".to_string())
                && !r.iter().any(|x| x.contains("node_modules")
                    || x.contains(".git")
                    || x.starts_with("target")
                    || x.starts_with("Library")),
            "{r:?}"
        );
        assert!(
            !r.iter()
                .any(|x| x.ends_with("main.rs") || x.ends_with(".env")),
            "code and env files are not documents"
        );
        assert!(
            out.iter()
                .find(|f| f.rel == "notes/secrets.md")
                .unwrap()
                .sensitive
        );
        assert_eq!(
            out.iter().find(|f| f.rel == "docs/old.doc").unwrap().kind,
            DocKind::Other
        );
        assert!(st.excluded_dirs >= 4 && st.sensitive == 1 && st.metadata_only == 1);
        // limit
        let small = Limits {
            max_docs: 2,
            ..Limits::default()
        };
        let (mut out, mut st) = (Vec::new(), WalkStats::default());
        walk(
            &d,
            SourceScope::Folder,
            &small,
            &no,
            None,
            &mut out,
            &mut st,
        );
        assert!(out.len() == 2 && st.limited);
        // cancel
        let yes = AtomicBool::new(true);
        let (mut out, mut st) = (Vec::new(), WalkStats::default());
        walk(&d, SourceScope::Folder, &l, &yes, None, &mut out, &mut st);
        assert!(out.is_empty() && st.cancelled);
        // single file
        let (mut out, mut st) = (Vec::new(), WalkStats::default());
        walk(
            &d.join("README.md"),
            SourceScope::File,
            &l,
            &no,
            None,
            &mut out,
            &mut st,
        );
        assert_eq!(out.len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }
}
