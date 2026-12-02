//! Cleanup intelligence. Candidates are recognised developer artifacts (never a decision by folder name alone,
//! see `classify`). A plan is built in Rust from node ids the user selected; every item is re-verified against the
//! disk: canonical path inside the root (no junction/symlink anywhere on the way), not a reparse point, file
//! identity recorded, and a fresh content fingerprint (files, folders, sizes, newest change, names) must match the
//! scan. Only Low / Caution items can be part of a plan; High, Protected and Unknown never are.
//!
//! **Phase 06 executes in dry-run mode only.** The Windows shell cannot guarantee "Recycle Bin or fail" (an item too
//! large for the bin is deleted permanently or the user is prompted to do so), and recycling a whole folder cannot
//! exclude files written into it after verification. Until both can be guaranteed, `execute` re-verifies the
//! confirmed plan and reports what *would* move to the Recycle Bin; it never moves, renames or deletes anything.
use crate::classify;
use crate::fsx::{self, Identity, ListError};
use crate::model::*;
use crate::scan::{F_PROTECTED, KIND_DIR};
use crate::tree::ScanTree;
use s_security::scope::{ScopedPath, canonical, is_within};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const VERIFY_MAX_ENTRIES: u32 = 400_000;
pub const VERIFY_TIMEOUT: Duration = Duration::from_secs(90);
pub const MAX_PLAN_ITEMS: usize = 200;
/// hard-link counts are checked for at most this many files per plan (one metadata open each)
pub const LINK_CHECK_MAX: u32 = 20_000;
const RECENT_MS: f64 = 24.0 * 3600.0 * 1000.0;

pub fn capability() -> CleanupCapability {
    CleanupCapability {
        mode: CleanupMode::DryRun,
        reason: "st.clean.dryRunReason".into(),
        recycle_bin_only: true,
        permanent_delete: false,
    }
}

/// Project nodes of a scan: node → project.
pub type ProjectMap = HashMap<u32, ProjectRef>;

fn project_of(t: &ScanTree, i: u32, projects: &ProjectMap) -> Option<ProjectRef> {
    t.ancestors(i)
        .into_iter()
        .rev()
        .find_map(|a| projects.get(&a).cloned())
}

fn nested(t: &ScanTree, i: u32) -> bool {
    t.ancestors(i)
        .into_iter()
        .rev()
        .skip(1)
        .any(|a| t.nodes[a as usize].artifact.is_some())
}

/// Risk of a candidate with every reason that led to it.
pub fn assess(
    t: &ScanTree,
    i: u32,
    projects: &ProjectMap,
    running: &HashSet<String>,
    now: f64,
) -> Option<CleanupCandidate> {
    let n = &t.nodes[i as usize];
    let a = n.artifact?;
    if n.kind != KIND_DIR || n.flags & F_PROTECTED != 0 {
        return None;
    }
    let (cat, eco, base, rebuild, hint) = classify::info(a);
    let mut risk = base;
    let mut reasons = vec![
        n.reason.unwrap_or("st.r.artifact").to_string(),
        hint.to_string(),
    ];
    match base {
        Risk::High => reasons.push(format!("st.why.high.{}", ser(a))),
        Risk::Caution => reasons.push(format!("st.why.caution.{}", ser(a))),
        _ => {}
    }
    let project = project_of(t, i, projects);
    let project_running = project.as_ref().is_some_and(|p| running.contains(&p.id));
    if project.is_some()
        && matches!(
            cat,
            Category::Dependency | Category::GeneratedBuild | Category::Cache
        )
    {
        reasons.push("st.why.activeProject".into());
    }
    if project_running {
        risk = Risk::High;
        reasons.push("st.why.running".into());
    }
    if n.mtime > 0 && now - (n.mtime as f64) < RECENT_MS {
        if risk == Risk::Low {
            risk = Risk::Caution;
        }
        reasons.push("st.why.recent".into());
    }
    if n.flags & crate::scan::F_DENIED != 0 {
        risk = Risk::Unknown;
        reasons.push("st.why.denied".into());
    }
    Some(CleanupCandidate {
        id: i,
        name: n.name.to_string(),
        rel_path: t.rel_path(i),
        sizes: t.sizes(i),
        files: n.files,
        category: cat,
        ecosystem: eco,
        artifact: a,
        rebuild,
        risk,
        reasons,
        project,
        project_running,
        modified: (n.mtime > 0).then_some(n.mtime as f64),
        nested: nested(t, i),
    })
}

fn ser(a: ArtifactKind) -> String {
    serde_json::to_value(a)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

pub fn candidates(
    t: &ScanTree,
    projects: &ProjectMap,
    running: &HashSet<String>,
    now: f64,
) -> Vec<CleanupCandidate> {
    let mut v: Vec<CleanupCandidate> = (0..t.nodes.len() as u32)
        .filter_map(|i| assess(t, i, projects, running, now))
        .collect();
    v.sort_by(|a, b| {
        b.sizes
            .allocated
            .unwrap_or(b.sizes.logical)
            .total_cmp(&a.sizes.allocated.unwrap_or(a.sizes.logical))
    });
    v
}

/// Content fingerprint of a folder (metadata only, reparse points not followed).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Fingerprint {
    pub files: u32,
    pub dirs: u32,
    pub logical: u64,
    pub alloc: u64,
    pub max_mtime: i64,
    pub names: u64,
    pub links: u32,
    pub shared: u32,
}

/// Walk `p` and fingerprint it. `budget` counts entries across a whole plan; `check_links` opens each file's
/// metadata to count hard links (bounded by `LINK_CHECK_MAX`).
pub fn fingerprint(
    p: &Path,
    cancel: &AtomicBool,
    deadline: Instant,
    budget: &mut u32,
    links_checked: &mut u32,
) -> Result<Fingerprint, ItemStatus> {
    let mut fp = Fingerprint::default();
    let mut stack = vec![(p.to_path_buf(), String::new())];
    let mut buf = Vec::new();
    while let Some((dir, rel)) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            return Err(ItemStatus::Cancelled);
        }
        if Instant::now() > deadline {
            return Err(ItemStatus::TooLarge);
        }
        match fsx::list_dir(&dir, &mut buf) {
            Ok(()) => {}
            Err(ListError::Gone) => {
                return Err(if rel.is_empty() {
                    ItemStatus::Gone
                } else {
                    ItemStatus::Changed
                });
            }
            Err(_) => return Err(ItemStatus::Inaccessible),
        }
        for e in &buf {
            if *budget == 0 {
                return Err(ItemStatus::TooLarge);
            }
            *budget -= 1;
            fp.max_mtime = fp.max_mtime.max(e.mtime);
            let name = format!("{rel}\\{}", e.name.to_lowercase());
            fp.names ^= fnv(&name);
            if e.is_reparse() {
                fp.links += 1;
                continue;
            }
            if e.is_dir() {
                fp.dirs += 1;
                stack.push((dir.join(&e.name), name));
                continue;
            }
            fp.files += 1;
            fp.logical += e.logical;
            fp.alloc += e.alloc.unwrap_or(0);
            if *links_checked < LINK_CHECK_MAX {
                *links_checked += 1;
                if let Ok(id) = fsx::identity(&dir.join(&e.name))
                    && id.links > 1
                {
                    fp.shared += 1;
                }
            }
        }
    }
    Ok(fp)
}

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// Path checks shared by plan and execute: canonical form equals the path built from the scan (so no component
/// was replaced by a junction or symlink), inside the root, and the item itself is not a reparse point.
pub fn check_path(path: &Path, root: &Path) -> Result<Identity, ItemStatus> {
    let meta = std::fs::symlink_metadata(path).map_err(|_| ItemStatus::Gone)?;
    if s_security::scope::is_reparse_point(&meta) || !meta.is_dir() {
        return Err(ItemStatus::OutOfScope);
    }
    let c = canonical(path).map_err(|_| ItemStatus::Gone)?;
    if !c
        .to_string_lossy()
        .eq_ignore_ascii_case(&path.to_string_lossy())
    {
        return Err(ItemStatus::OutOfScope);
    }
    ScopedPath::new(path, &[root.to_path_buf()]).map_err(|_| ItemStatus::OutOfScope)?;
    if !is_within(&c, root) || c.as_path() == root {
        return Err(ItemStatus::OutOfScope);
    }
    fsx::identity(path).map_err(|e| match e {
        ListError::Gone => ItemStatus::Gone,
        _ => ItemStatus::Inaccessible,
    })
}

/// One verified plan entry kept server-side (the frontend only ever sees the view and the token).
#[derive(Debug, Clone)]
pub struct Planned {
    pub path: PathBuf,
    pub identity: Identity,
    pub fp: Fingerprint,
    pub view: PlanItem,
}

#[derive(Debug, Clone)]
pub struct PlanRecord {
    pub scan_id: u32,
    pub root: PathBuf,
    pub items: Vec<Planned>,
}

fn item_view(c: &CleanupCandidate, status: ItemStatus) -> PlanItem {
    PlanItem {
        id: c.id,
        name: c.name.clone(),
        rel_path: c.rel_path.clone(),
        status,
        sizes: c.sizes,
        files: c.files,
        risk: c.risk,
        rebuild: c.rebuild,
        artifact: Some(c.artifact),
        reasons: c.reasons.clone(),
        shared_files: 0,
        links_inside: 0,
        project: c.project.clone(),
    }
}

/// Build a plan from selected node ids. Returns the record (for the token) and the item views (all items, with a
/// status; only `Ok` items are executable).
#[allow(clippy::too_many_arguments)]
pub fn plan(
    t: &ScanTree,
    ids: &[u32],
    projects: &ProjectMap,
    running: &HashSet<String>,
    now: f64,
    cancel: &AtomicBool,
) -> (PlanRecord, Vec<PlanItem>) {
    let mut sel: Vec<u32> = ids.iter().copied().filter(|&i| t.valid(i)).collect();
    sel.sort_unstable();
    sel.dedup();
    // only a selected *candidate* covers its descendants (a selected project folder is refused, not a cover)
    let chosen: HashSet<u32> = sel
        .iter()
        .copied()
        .filter(|&i| {
            assess(t, i, projects, running, now)
                .is_some_and(|c| matches!(c.risk, Risk::Low | Risk::Caution))
        })
        .collect();
    let deadline = Instant::now() + VERIFY_TIMEOUT;
    let mut budget = VERIFY_MAX_ENTRIES;
    let mut links_checked = 0u32;
    let mut rec = PlanRecord {
        scan_id: t.scan_id,
        root: t.root_path.clone(),
        items: vec![],
    };
    let mut views = vec![];
    for i in sel {
        let n = &t.nodes[i as usize];
        let Some(c) = assess(t, i, projects, running, now) else {
            let status = if n.flags & F_PROTECTED != 0 {
                ItemStatus::Protected
            } else {
                ItemStatus::NotCandidate
            };
            views.push(PlanItem {
                id: i,
                name: n.name.to_string(),
                rel_path: t.rel_path(i),
                status,
                sizes: t.sizes(i),
                files: n.files,
                risk: if status == ItemStatus::Protected {
                    Risk::Protected
                } else {
                    Risk::Unknown
                },
                rebuild: RebuildCost::NotRebuildable,
                artifact: None,
                reasons: vec![n.reason.unwrap_or("st.why.notCandidate").to_string()],
                shared_files: 0,
                links_inside: 0,
                project: project_of(t, i, projects),
            });
            continue;
        };
        if t.ancestors(i)
            .iter()
            .rev()
            .skip(1)
            .any(|a| chosen.contains(a))
        {
            views.push(item_view(&c, ItemStatus::Duplicate));
            continue;
        }
        if !matches!(c.risk, Risk::Low | Risk::Caution) {
            let st = if c.risk == Risk::Protected {
                ItemStatus::Protected
            } else {
                ItemStatus::HighRisk
            };
            views.push(item_view(&c, st));
            continue;
        }
        let path = t.abs_path(i);
        let identity = match check_path(&path, &t.root_path) {
            Ok(id) => id,
            Err(st) => {
                views.push(item_view(&c, st));
                continue;
            }
        };
        let fp = match fingerprint(&path, cancel, deadline, &mut budget, &mut links_checked) {
            Ok(f) => f,
            Err(st) => {
                views.push(item_view(&c, st));
                continue;
            }
        };
        // compare with the scan: files, per-name logical total and newest change inside
        let unchanged = fp.files == n.files && fp.logical == n.logical && fp.max_mtime == n.mtime;
        let mut v = item_view(
            &c,
            if unchanged {
                ItemStatus::Ok
            } else {
                ItemStatus::Changed
            },
        );
        v.shared_files = fp.shared;
        v.links_inside = fp.links;
        v.sizes = Sizes {
            logical: fp.logical as f64,
            allocated: t.alloc_known.then_some(fp.alloc as f64),
        };
        if fp.shared > 0 {
            v.reasons.push("st.why.hardlinks".into());
        }
        if fp.links > 0 {
            v.reasons.push("st.why.linksInside".into());
        }
        if links_checked >= LINK_CHECK_MAX {
            v.reasons.push("st.why.linksUnchecked".into());
        }
        if unchanged && rec.items.len() < MAX_PLAN_ITEMS {
            rec.items.push(Planned {
                path,
                identity,
                fp,
                view: v.clone(),
            });
        } else if unchanged {
            v.status = ItemStatus::TooLarge;
        }
        views.push(v);
    }
    (rec, views)
}

/// Execute a confirmed plan — **dry run**: every item is verified again (path, identity, fingerprint); nothing is
/// moved, renamed or deleted.
pub fn execute(rec: &PlanRecord, cancel: &AtomicBool) -> CleanupResult {
    let deadline = Instant::now() + VERIFY_TIMEOUT;
    let mut budget = VERIFY_MAX_ENTRIES;
    let mut links = LINK_CHECK_MAX; // link counts were reported at plan time
    let mut out = CleanupResult {
        mode: CleanupMode::DryRun,
        verified: 0,
        would_move: Sizes {
            logical: 0.0,
            allocated: Some(0.0),
        },
        moved: 0,
        items: vec![],
        cancelled: false,
    };
    for p in &rec.items {
        let mut v = p.view.clone();
        if cancel.load(Ordering::Relaxed) {
            out.cancelled = true;
            v.status = ItemStatus::Cancelled;
            out.items.push(v);
            continue;
        }
        let status = match check_path(&p.path, &rec.root) {
            Err(st) => st,
            Ok(id) if id.volume != p.identity.volume || id.index != p.identity.index => {
                ItemStatus::Changed
            }
            Ok(_) => match fingerprint(&p.path, cancel, deadline, &mut budget, &mut links) {
                Err(st) => st,
                Ok(fp)
                    if fp.files == p.fp.files
                        && fp.dirs == p.fp.dirs
                        && fp.logical == p.fp.logical
                        && fp.max_mtime == p.fp.max_mtime
                        && fp.names == p.fp.names =>
                {
                    ItemStatus::Ok
                }
                Ok(_) => ItemStatus::Changed,
            },
        };
        v.status = status;
        if status == ItemStatus::Ok {
            out.verified += 1;
            out.would_move.logical += v.sizes.logical;
            out.would_move.allocated = match (out.would_move.allocated, v.sizes.allocated) {
                (Some(a), Some(b)) => Some(a + b),
                _ => None,
            };
        } else if status == ItemStatus::Cancelled {
            out.cancelled = true;
        }
        out.items.push(v);
    }
    out
}
