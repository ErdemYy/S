//! Line comparison of two texts (longest common subsequence, bounded). Read-only.
use serde::Serialize;
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtDiffOp")]
pub enum Op {
    Same,
    Add,
    Remove,
    /// unchanged lines left out; `text` = how many
    Skip,
}
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtDiffLine")]
pub struct Line {
    pub op: Op,
    pub text: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtDiff")]
pub struct Diff {
    pub lines: Vec<Line>,
    pub added: u32,
    pub removed: u32,
    /// the changed part was too long to align line by line; it is shown as removed and added
    pub coarse: bool,
}

const MAX_CELLS: usize = 4_000_000;
const CONTEXT: usize = 3;

pub fn diff(a: &str, b: &str) -> Diff {
    let (a, b): (Vec<&str>, Vec<&str>) = (a.lines().collect(), b.lines().collect());
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..]
        .iter()
        .rev()
        .zip(b[head..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (ma, mb) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    let mut raw: Vec<(Op, &str)> = a[..head].iter().map(|l| (Op::Same, *l)).collect();
    let coarse = (ma.len() + 1) * (mb.len() + 1) > MAX_CELLS;
    if coarse {
        raw.extend(ma.iter().map(|l| (Op::Remove, *l)));
        raw.extend(mb.iter().map(|l| (Op::Add, *l)));
    } else {
        let w = mb.len() + 1;
        let mut t = vec![0u16; (ma.len() + 1) * w];
        for i in (0..ma.len()).rev() {
            for j in (0..mb.len()).rev() {
                t[i * w + j] = if ma[i] == mb[j] {
                    t[(i + 1) * w + j + 1].saturating_add(1)
                } else {
                    t[(i + 1) * w + j].max(t[i * w + j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < ma.len() || j < mb.len() {
            if i < ma.len() && j < mb.len() && ma[i] == mb[j] {
                raw.push((Op::Same, ma[i]));
                i += 1;
                j += 1;
            } else if i < ma.len() && (j == mb.len() || t[(i + 1) * w + j] >= t[i * w + j + 1]) {
                raw.push((Op::Remove, ma[i]));
                i += 1;
            } else {
                raw.push((Op::Add, mb[j]));
                j += 1;
            }
        }
    }
    raw.extend(a[a.len() - tail..].iter().map(|l| (Op::Same, *l)));
    let count = |op| raw.iter().filter(|x| x.0 == op).count() as u32;
    let (added, removed) = (count(Op::Add), count(Op::Remove));
    let mut near = vec![false; raw.len()];
    for (i, x) in raw.iter().enumerate() {
        if x.0 != Op::Same {
            let end = (i + CONTEXT + 1).min(raw.len());
            near[i.saturating_sub(CONTEXT)..end].fill(true);
        }
    }
    let mut lines = Vec::new();
    let mut skipped = 0;
    for (i, (op, l)) in raw.into_iter().enumerate() {
        if !near[i] {
            skipped += 1;
            continue;
        }
        flush(&mut lines, &mut skipped);
        lines.push(Line {
            op,
            text: l.chars().take(2000).collect(),
        });
    }
    flush(&mut lines, &mut skipped);
    Diff {
        lines,
        added,
        removed,
        coarse,
    }
}

fn flush(lines: &mut Vec<Line>, skipped: &mut usize) {
    if *skipped > 0 {
        lines.push(Line {
            op: Op::Skip,
            text: skipped.to_string(),
        });
        *skipped = 0;
    }
}
