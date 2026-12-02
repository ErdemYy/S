//! The walk: one thread, depth-first, metadata only, below one validated root. Guarantees:
//! - never leaves the root: reparse points (symlinks, junctions, mount points, cloud-folder roots) are counted and
//!   never followed; the walk only ever joins names returned by the directory listing to the canonical root;
//! - never opens a file and never reads content; cloud placeholders are not hydrated;
//! - bounded memory: at most `max_nodes` folders and `max_file_nodes` files are materialised; deeper folders merge into their
//!   nearest kept ancestor (totals stay exact, only the drill-down depth is reduced); per folder only the largest
//!   files are indexed individually, the rest is one "other files" aggregate;
//! - hard links: the allocation of a file id already seen in this scan is not counted again (NTFS);
//! - cancel flag checked for every folder and every 2 048 entries; wall-clock limit.
//!
//! Nodes are created in depth-first pre-order, so every subtree is the contiguous range `[i, end)`.
use crate::classify::{self, Ctx};
use crate::fsx::{self, ATTR_COMPRESSED, ATTR_SPARSE, Entry, ListError};
use crate::model::{ArtifactKind, Category, Ecosystem, ExtStat, ScanCounts};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub const KIND_DIR: u8 = 0;
pub const KIND_FILE: u8 = 1;
pub const F_DENIED: u8 = 1;
pub const F_COLLAPSED: u8 = 2;
pub const F_PROTECTED: u8 = 4;
pub const F_CLOUD: u8 = 8;

#[derive(Debug, Clone)]
pub struct Node {
    pub name: Box<str>,
    pub parent: u32,
    /// end of this node's subtree range (exclusive)
    pub end: u32,
    /// subtree totals (folders) or the file's own size
    pub logical: u64,
    pub alloc: u64,
    /// direct files of a folder (all of them, indexed or not)
    pub direct_logical: u64,
    pub direct_alloc: u64,
    pub direct_files: u32,
    pub files: u32,
    /// latest last-write time of any entry listed inside (folders) or the file's own (files), Unix ms
    pub mtime: i64,
    pub cat: Category,
    pub eco: Ecosystem,
    pub artifact: Option<ArtifactKind>,
    pub reason: Option<&'static str>,
    pub kind: u8,
    pub flags: u8,
}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_nodes: u32,
    pub max_file_nodes: u32,
    pub keep_per_dir: usize,
    /// smallest file that gets its own node (0 = the largest `keep_per_dir` files of every folder, any size)
    pub keep_min: u64,
    pub timeout: Duration,
    pub dedup_max: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_nodes: 300_000,
            max_file_nodes: 120_000,
            keep_per_dir: 12,
            keep_min: 0,
            timeout: Duration::from_secs(15 * 60),
            dedup_max: 2_000_000,
        }
    }
}

#[derive(Debug, Default)]
pub struct Progress {
    pub files: AtomicU32,
    pub dirs: AtomicU32,
    pub logical: AtomicU64,
}

#[derive(Debug, Default)]
pub struct Walked {
    pub nodes: Vec<Node>,
    pub counts: ScanCounts,
    pub exts: Vec<ExtStat>,
    pub cancelled: bool,
    pub timed_out: bool,
    pub root_denied: bool,
    pub root_gone: bool,
    pub file_index_limited: bool,
    /// `withinScan` · `partial` · `notMeasured`
    pub hardlinks: &'static str,
    pub alloc_known: bool,
}

struct Frame {
    path: PathBuf,
    name: String,
    /// nearest materialised ancestor (u32::MAX for the root)
    parent: u32,
    ctx: Ctx,
    /// the frame lies below a folder that could not be materialised
    collapsed: bool,
}

const EXT_MAX: usize = 2000;

fn ext_of(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, e))
            if !stem.is_empty()
                && !e.is_empty()
                && e.len() <= 10
                && e.bytes().all(|b| b.is_ascii_alphanumeric()) =>
        {
            e.to_ascii_lowercase()
        }
        _ => String::new(),
    }
}

/// Walk `root` (canonical, already validated by the caller). `volume` = the root is a drive root.
/// `dedup` = hard-link de-duplication by file id is meaningful (NTFS).
pub fn walk(
    root: &Path,
    label: &str,
    volume: bool,
    dedup: bool,
    limits: Limits,
    cancel: &AtomicBool,
    progress: &Progress,
) -> Walked {
    let t0 = Instant::now();
    let mut w = Walked {
        hardlinks: if dedup { "withinScan" } else { "notMeasured" },
        alloc_known: cfg!(windows),
        ..Default::default()
    };
    let mut ids: HashSet<u64> = HashSet::new();
    let mut exts: HashMap<String, (u32, u64)> = HashMap::new();
    let mut file_nodes = 0u32;
    let mut entries: Vec<Entry> = Vec::with_capacity(256);
    let mut stack = vec![Frame {
        path: root.to_path_buf(),
        name: label.to_string(),
        parent: u32::MAX,
        ctx: Ctx::root(volume),
        collapsed: false,
    }];
    let mut seen = 0u32;
    while let Some(f) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            w.cancelled = true;
            break;
        }
        if t0.elapsed() > limits.timeout {
            w.timed_out = true;
            break;
        }
        let res = fsx::list_dir(&f.path, &mut entries);
        let is_root = f.parent == u32::MAX;
        if let Err(e) = res {
            match e {
                ListError::Gone => {
                    if is_root {
                        w.root_gone = true;
                    }
                    w.counts.vanished += 1;
                }
                _ => {
                    if is_root {
                        w.root_denied = true;
                    }
                    w.counts.denied += 1;
                    // keep a visible, empty node so the inaccessible folder is shown (size not included)
                    if !f.collapsed && (w.nodes.len() as u32 - file_nodes) < limits.max_nodes {
                        let cls = classify::classify(&f.name, 0, &f.ctx);
                        w.nodes.push(new_dir(&f, &cls, F_DENIED));
                    }
                }
            }
            if is_root {
                break;
            }
            continue;
        }
        let own = classify::markers(&entries);
        let cls = if is_root {
            classify::Class {
                cat: if classify::is_project(own) {
                    Category::Source
                } else {
                    Category::Unknown
                },
                eco: Ecosystem::None,
                artifact: None,
                protected: false,
                reason: classify::is_project(own).then_some("st.r.project"),
            }
        } else {
            classify::classify(&f.name, own, &f.ctx)
        };
        let child_ctx = classify::child_ctx(&f.ctx, &f.name, &cls, own);
        // folder budget counts folders only; files have their own budget (`max_file_nodes`)
        let materialise = !f.collapsed && (w.nodes.len() as u32 - file_nodes) < limits.max_nodes;
        let idx = if materialise {
            w.nodes.push(new_dir(
                &f,
                &cls,
                if cls.protected { F_PROTECTED } else { 0 },
            ));
            (w.nodes.len() - 1) as u32
        } else {
            if !f.collapsed && f.parent != u32::MAX {
                w.nodes[f.parent as usize].flags |= F_COLLAPSED;
                w.counts.collapsed += 1;
            }
            f.parent
        };
        w.counts.dirs += 1;
        let mut keep: Vec<(usize, u64)> = Vec::new();
        for (k, e) in entries.iter().enumerate() {
            seen = seen.wrapping_add(1);
            if seen.is_multiple_of(2048) && cancel.load(Ordering::Relaxed) {
                w.cancelled = true;
                break;
            }
            let node = &mut w.nodes[idx as usize];
            node.mtime = node.mtime.max(e.mtime);
            if e.is_reparse() {
                // symlink / junction / mount point: counted, never followed, no size attributed
                w.counts.reparse += 1;
                continue;
            }
            if e.is_dir() {
                stack.push(Frame {
                    path: f.path.join(&e.name),
                    name: e.name.clone(),
                    parent: idx,
                    ctx: child_ctx,
                    collapsed: !materialise,
                });
                continue;
            }
            w.counts.files += 1;
            if e.is_cloud() {
                w.counts.cloud += 1;
                w.counts.cloud_logical += e.logical as f64;
            }
            if e.attrs & ATTR_SPARSE != 0 {
                w.counts.sparse += 1;
            }
            if e.attrs & ATTR_COMPRESSED != 0 {
                w.counts.compressed += 1;
            }
            let mut alloc = e.alloc.unwrap_or(0);
            if dedup && e.file_id != 0 {
                if ids.contains(&e.file_id) {
                    w.counts.hardlinks += 1;
                    alloc = 0;
                } else if ids.len() < limits.dedup_max {
                    ids.insert(e.file_id);
                } else {
                    w.hardlinks = "partial";
                }
            }
            node.direct_logical += e.logical;
            node.direct_alloc += alloc;
            node.direct_files += 1;
            let x = ext_of(&e.name);
            if exts.len() < EXT_MAX || exts.contains_key(&x) {
                let s = exts.entry(x).or_default();
                s.0 += 1;
                s.1 += e.logical;
            } else {
                let s = exts.entry("*".into()).or_default();
                s.0 += 1;
                s.1 += e.logical;
            }
            if materialise && e.logical >= limits.keep_min {
                keep.push((k, alloc));
            }
        }
        progress.files.store(w.counts.files, Ordering::Relaxed);
        progress.dirs.store(w.counts.dirs, Ordering::Relaxed);
        progress.logical.fetch_add(
            w.nodes[idx as usize].direct_logical.min(u64::MAX / 4),
            Ordering::Relaxed,
        );
        if materialise && !keep.is_empty() {
            keep.sort_by(|a, b| entries[b.0].logical.cmp(&entries[a.0].logical));
            for &(k, alloc) in keep.iter().take(limits.keep_per_dir) {
                if file_nodes >= limits.max_file_nodes
                    || (w.nodes.len() as u32) >= limits.max_nodes + limits.max_file_nodes
                {
                    w.file_index_limited = true;
                    break;
                }
                let e = &entries[k];
                w.nodes.push(Node {
                    name: e.name.as_str().into(),
                    parent: idx,
                    end: 0,
                    logical: e.logical,
                    alloc,
                    direct_logical: 0,
                    direct_alloc: 0,
                    direct_files: 0,
                    files: 1,
                    mtime: e.mtime,
                    cat: cls.cat,
                    eco: cls.eco,
                    artifact: None,
                    reason: None,
                    kind: KIND_FILE,
                    flags: if e.is_cloud() { F_CLOUD } else { 0 },
                });
                file_nodes += 1;
            }
            // files beyond the per-folder index stay in the folder's "other files" aggregate (sizes exact)
        }
        if w.cancelled {
            break;
        }
    }
    finish(&mut w.nodes);
    let mut ex: Vec<ExtStat> = exts
        .into_iter()
        .map(|(ext, (files, logical))| ExtStat {
            ext,
            files,
            logical: logical as f64,
        })
        .collect();
    ex.sort_by(|a, b| b.logical.total_cmp(&a.logical));
    w.exts = ex;
    w
}

fn new_dir(f: &Frame, cls: &classify::Class, flags: u8) -> Node {
    Node {
        name: f.name.as_str().into(),
        parent: f.parent,
        end: 0,
        logical: 0,
        alloc: 0,
        direct_logical: 0,
        direct_alloc: 0,
        direct_files: 0,
        files: 0,
        mtime: 0,
        cat: cls.cat,
        eco: cls.eco,
        artifact: cls.artifact,
        reason: cls.reason,
        kind: KIND_DIR,
        flags,
    }
}

/// Subtree totals and ranges (children always have a higher index than their parent).
fn finish(nodes: &mut [Node]) {
    for (i, n) in nodes.iter_mut().enumerate() {
        n.end = i as u32 + 1;
        if n.kind == KIND_DIR {
            n.logical = n.direct_logical;
            n.alloc = n.direct_alloc;
            n.files = n.direct_files;
        }
    }
    for i in (1..nodes.len()).rev() {
        let p = nodes[i].parent as usize;
        if p >= nodes.len() {
            continue;
        }
        let (end, kind, logical, alloc, files, mtime) = {
            let n = &nodes[i];
            (n.end, n.kind, n.logical, n.alloc, n.files, n.mtime)
        };
        let par = &mut nodes[p];
        par.end = par.end.max(end);
        if kind == KIND_DIR {
            par.logical += logical;
            par.alloc += alloc;
            par.files += files;
            par.mtime = par.mtime.max(mtime);
        }
    }
}
