//! A finished scan held in memory (bounded, see `scan::Limits`) and its read-only, paginated queries. Treemap and
//! sunburst read the same `view` (children sorted by size; the remainder merged into one "others" node), so their
//! totals are identical by construction: a folder's children always add up to the folder.
use crate::model::*;
use crate::scan::{F_COLLAPSED, F_DENIED, F_PROTECTED, KIND_DIR, KIND_FILE, Node};
use std::path::PathBuf;

pub const MAX_PAGE: u32 = 200;
pub const MAX_CHILDREN: u32 = 60;
pub const MAX_DEPTH: u32 = 3;

#[derive(Debug)]
pub struct ScanTree {
    pub scan_id: u32,
    pub root_id: u32,
    pub root_path: PathBuf,
    pub volume: bool,
    pub nodes: Vec<Node>,
    pub counts: ScanCounts,
    pub measure: MeasureInfo,
    pub state: DataState,
    pub started_at: f64,
    pub finished_at: f64,
    pub exts: Vec<ExtStat>,
    pub alloc_known: bool,
    /// drive capacity and used bytes at scan time (volume scans)
    pub volume_total: Option<u64>,
    pub volume_used: Option<u64>,
}

impl ScanTree {
    pub fn sizes_of(&self, logical: u64, alloc: u64) -> Sizes {
        Sizes {
            logical: logical as f64,
            allocated: self.alloc_known.then_some(alloc as f64),
        }
    }
    pub fn sizes(&self, i: u32) -> Sizes {
        let n = &self.nodes[i as usize];
        self.sizes_of(n.logical, n.alloc)
    }
    fn basis(&self, n: &Node) -> u64 {
        if self.alloc_known { n.alloc } else { n.logical }
    }
    pub fn valid(&self, i: u32) -> bool {
        (i as usize) < self.nodes.len()
    }
    /// Direct children (folders and indexed files).
    pub fn children(&self, i: u32) -> Vec<u32> {
        let mut out = Vec::new();
        let end = self.nodes[i as usize].end;
        let mut c = i + 1;
        while c < end {
            out.push(c);
            c = self.nodes[c as usize].end;
        }
        out
    }
    pub fn ancestors(&self, i: u32) -> Vec<u32> {
        let mut p = vec![i];
        let mut c = self.nodes[i as usize].parent;
        while (c as usize) < self.nodes.len() {
            p.push(c);
            c = self.nodes[c as usize].parent;
        }
        p.reverse();
        p
    }
    /// Path relative to the scan root, `\`-separated (display only).
    pub fn rel_path(&self, i: u32) -> String {
        self.ancestors(i)
            .iter()
            .skip(1)
            .map(|&a| &*self.nodes[a as usize].name)
            .collect::<Vec<_>>()
            .join("\\")
    }
    /// Absolute path built only from listed names below the canonical root (validated again before any use).
    pub fn abs_path(&self, i: u32) -> PathBuf {
        let mut p = self.root_path.clone();
        for a in self.ancestors(i).iter().skip(1) {
            p.push(&*self.nodes[*a as usize].name);
        }
        p
    }

    pub fn brief(&self, explorable: bool, now: f64) -> ScanBrief {
        ScanBrief {
            scan_id: self.scan_id,
            root_id: self.root_id,
            state: self.state,
            started_at: self.started_at,
            finished_at: self.finished_at,
            sizes: if self.nodes.is_empty() {
                self.sizes_of(0, 0)
            } else {
                self.sizes(0)
            },
            counts: self.counts.clone(),
            measure: self.measure.clone(),
            explorable,
            old: now - self.finished_at > 24.0 * 3600.0 * 1000.0,
        }
    }

    fn leaf(&self, i: u32) -> StorageNode {
        let n = &self.nodes[i as usize];
        StorageNode {
            id: Some(i),
            name: n.name.to_string(),
            kind: if n.kind == KIND_FILE {
                NodeKind::File
            } else {
                NodeKind::Dir
            },
            sizes: self.sizes(i),
            files: n.files,
            category: n.cat,
            ecosystem: n.eco,
            artifact: n.artifact,
            reason: n.reason.map(str::to_string),
            protected: n.flags & F_PROTECTED != 0,
            denied: n.flags & F_DENIED != 0,
            collapsed: n.flags & F_COLLAPSED != 0,
            modified: (n.mtime > 0).then_some(n.mtime as f64),
            has_children: n.kind == KIND_DIR && (n.end > i + 1 || n.direct_files > 0),
            children: vec![],
        }
    }

    fn synthetic(
        &self,
        name: &str,
        kind: NodeKind,
        logical: u64,
        alloc: u64,
        files: u32,
        cat: Category,
    ) -> StorageNode {
        StorageNode {
            id: None,
            name: name.into(),
            kind,
            sizes: self.sizes_of(logical, alloc),
            files,
            category: cat,
            ecosystem: Ecosystem::None,
            artifact: None,
            reason: None,
            protected: false,
            denied: false,
            collapsed: false,
            modified: None,
            has_children: false,
            children: vec![],
        }
    }

    /// Node `i` with children down to `depth` levels; at most `max` children per level (rest merged).
    pub fn view(&self, i: u32, depth: u32, max: u32) -> StorageNode {
        let mut v = self.leaf(i);
        let n = &self.nodes[i as usize];
        if n.kind != KIND_DIR || depth == 0 {
            return v;
        }
        let mut kids = self.children(i);
        let (mut kept_l, mut kept_a) = (0u64, 0u64);
        for &c in &kids {
            let cn = &self.nodes[c as usize];
            if cn.kind == KIND_FILE {
                kept_l += cn.logical;
                kept_a += cn.alloc;
            }
        }
        kids.sort_by(|a, b| {
            self.basis(&self.nodes[*b as usize])
                .cmp(&self.basis(&self.nodes[*a as usize]))
        });
        let max = max.clamp(1, MAX_CHILDREN) as usize;
        let mut out: Vec<StorageNode> = Vec::new();
        let (mut ol, mut oa, mut of) = (0u64, 0u64, 0u32);
        for (k, &c) in kids.iter().enumerate() {
            if k < max {
                out.push(self.view(c, depth - 1, max as u32));
            } else {
                let cn = &self.nodes[c as usize];
                ol += cn.logical;
                oa += cn.alloc;
                of += cn.files;
            }
        }
        let rest_files = n.direct_files.saturating_sub(
            kids.iter()
                .filter(|&&c| self.nodes[c as usize].kind == KIND_FILE)
                .count() as u32,
        );
        let (rl, ra) = (
            n.direct_logical.saturating_sub(kept_l),
            n.direct_alloc.saturating_sub(kept_a),
        );
        if rl > 0 || ra > 0 || rest_files > 0 {
            out.push(self.synthetic("", NodeKind::OtherFiles, rl, ra, rest_files, n.cat));
        }
        if ol > 0 || oa > 0 || of > 0 {
            out.push(self.synthetic("", NodeKind::Others, ol, oa, of, Category::Unknown));
        }
        if i == 0
            && self.volume
            && let (Some(_), Some(used)) = (self.volume_total, self.volume_used)
        {
            let unscanned = used.saturating_sub(n.alloc);
            if unscanned > 0 {
                // the drive total then equals the sum of what is shown (scanned + unscanned)
                out.push(self.synthetic(
                    "",
                    NodeKind::Unscanned,
                    0,
                    unscanned,
                    0,
                    Category::System,
                ));
                v.sizes.allocated = v.sizes.allocated.map(|a| a + unscanned as f64);
            }
        }
        out.sort_by(|a, b| {
            let k = |s: &StorageNode| s.sizes.allocated.unwrap_or(s.sizes.logical);
            k(b).total_cmp(&k(a))
        });
        v.children = out;
        v
    }

    pub fn crumbs(&self, i: u32) -> Vec<Crumb> {
        self.ancestors(i)
            .into_iter()
            .map(|a| Crumb {
                id: a,
                name: self.nodes[a as usize].name.to_string(),
            })
            .collect()
    }

    pub fn files(&self, q: &FileQuery, now_ms: f64) -> FilePage {
        let n = &self.nodes[q.node as usize];
        let needle = q
            .search
            .as_deref()
            .map(|s| s.to_lowercase())
            .filter(|s| !s.is_empty());
        let cutoff = q.older_than_days.map(|d| now_ms - d as f64 * 86_400_000.0);
        let mut hits: Vec<u32> = (q.node + 1..n.end)
            .filter(|&c| {
                let x = &self.nodes[c as usize];
                (x.kind == KIND_FILE || (q.folders && x.kind == KIND_DIR))
                    && q.min_size.is_none_or(|m| x.logical as f64 >= m)
                    && cutoff.is_none_or(|t| x.mtime > 0 && (x.mtime as f64) < t)
                    && q.ext
                        .as_deref()
                        .is_none_or(|e| x.kind == KIND_FILE && ext_lower(&x.name) == e)
                    && needle
                        .as_deref()
                        .is_none_or(|s| x.name.to_lowercase().contains(s))
            })
            .collect();
        match q.sort {
            FileSort::Size => hits.sort_by(|a, b| {
                self.basis(&self.nodes[*b as usize])
                    .cmp(&self.basis(&self.nodes[*a as usize]))
            }),
            FileSort::Name => {
                hits.sort_by_cached_key(|a| self.nodes[*a as usize].name.to_lowercase())
            }
            FileSort::Modified => hits.sort_by(|a, b| {
                self.nodes[*b as usize]
                    .mtime
                    .cmp(&self.nodes[*a as usize].mtime)
            }),
        }
        let total = hits.len() as u32;
        let rows = hits
            .into_iter()
            .skip(q.offset as usize)
            .take(q.limit.clamp(1, MAX_PAGE) as usize)
            .map(|c| {
                let x = &self.nodes[c as usize];
                FileRow {
                    id: c,
                    name: x.name.to_string(),
                    folder: self.rel_path(x.parent),
                    is_dir: x.kind == KIND_DIR,
                    ext: (x.kind == KIND_FILE)
                        .then(|| ext_lower(&x.name))
                        .filter(|e| !e.is_empty()),
                    sizes: self.sizes(c),
                    modified: (x.mtime > 0).then_some(x.mtime as f64),
                    category: x.cat,
                    artifact: x.artifact,
                }
            })
            .collect();
        FilePage {
            total,
            rows,
            index_note: true,
        }
    }

    /// Per-category totals inside node `i` (folders' direct files carry the folder's category).
    pub fn categories(&self, i: u32) -> Vec<CatSize> {
        let mut acc = [(0u64, 0u64); 8];
        let end = self.nodes[i as usize].end;
        for c in i..end {
            let x = &self.nodes[c as usize];
            if x.kind == KIND_DIR {
                let k = x.cat.idx();
                acc[k].0 += x.direct_logical;
                acc[k].1 += x.direct_alloc;
            }
        }
        Category::ALL
            .iter()
            .zip(acc)
            .filter(|(_, (l, a))| *l > 0 || *a > 0)
            .map(|(c, (l, a))| CatSize {
                category: *c,
                logical: l as f64,
                allocated: self.alloc_known.then_some(a as f64),
            })
            .collect()
    }

    /// Indexed files inside node `i`, largest first.
    pub fn large_files(&self, i: u32, n: usize) -> Vec<NamedSize> {
        let end = self.nodes[i as usize].end;
        let mut f: Vec<u32> = (i + 1..end)
            .filter(|&c| self.nodes[c as usize].kind == KIND_FILE)
            .collect();
        f.sort_by(|a, b| {
            self.nodes[*b as usize]
                .logical
                .cmp(&self.nodes[*a as usize].logical)
        });
        f.into_iter()
            .take(n)
            .map(|c| NamedSize {
                name: self.rel_path(c),
                logical: self.nodes[c as usize].logical as f64,
                allocated: self
                    .alloc_known
                    .then_some(self.nodes[c as usize].alloc as f64),
                artifact: None,
            })
            .collect()
    }

    /// Find the node for `rel` (components below the root, case-insensitive).
    pub fn find(&self, rel: &[String]) -> Option<u32> {
        let mut cur = 0u32;
        for part in rel {
            cur = self.children(cur).into_iter().find(|&c| {
                self.nodes[c as usize].kind == KIND_DIR
                    && self.nodes[c as usize].name.eq_ignore_ascii_case(part)
            })?;
        }
        Some(cur)
    }
}

pub fn ext_lower(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() && !e.is_empty() && e.len() <= 10 => e.to_ascii_lowercase(),
        _ => String::new(),
    }
}
