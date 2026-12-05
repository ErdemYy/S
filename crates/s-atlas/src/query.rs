//! Bounded views over a graph snapshot. The UI never receives the whole graph: it asks for layers, a project's
//! mission view, a node's neighbourhood or a search, and gets at most `limit` nodes. What does not fit is
//! collapsed into one group node per kind (with the count) instead of being silently dropped.
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use crate::graph::Graph;
use crate::ids;
use crate::model::*;

pub const DEFAULT_LIMIT: u32 = 400;
pub const MAX_LIMIT: u32 = 600;
pub const MIN_LIMIT: u32 = 20;
const MAX_DETAIL_EDGES: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryError {
    Invalid(&'static str),
    NotFound,
}

pub fn fold(s: &str) -> String {
    s.chars()
        // 'İ'.to_lowercase() is "i" + U+0307 (combining dot): fold it to a plain 'i'
        .flat_map(|c| {
            if c == 'İ' {
                'i'.to_lowercase()
            } else {
                c.to_lowercase()
            }
        })
        .filter(|c| *c != '\u{307}')
        .map(|c| match c {
            'ı' => 'i',
            'ş' => 's',
            'ğ' => 'g',
            'ü' => 'u',
            'ö' => 'o',
            'ç' => 'c',
            'â' | 'à' | 'á' => 'a',
            'î' => 'i',
            'û' => 'u',
            c => c,
        })
        .collect()
}

pub fn validate(q: &Query) -> Result<(), QueryError> {
    if q.layers.len() > Layer::ALL.len() {
        return Err(QueryError::Invalid("layers"));
    }
    if let Some(s) = &q.search
        && (s.chars().count() > 80 || s.chars().any(char::is_control))
    {
        return Err(QueryError::Invalid("search"));
    }
    if let Some(f) = &q.focus
        && !ids::valid(f)
    {
        return Err(QueryError::Invalid("focus"));
    }
    if let Some(d) = q.depth
        && !(1..=3).contains(&d)
    {
        return Err(QueryError::Invalid("depth"));
    }
    if let Some(p) = &q.project_id
        && (p.is_empty() || p.len() > 64 || ids::part(p) != *p)
    {
        return Err(QueryError::Invalid("projectId"));
    }
    if let Some(l) = q.limit
        && !(MIN_LIMIT..=MAX_LIMIT).contains(&l)
    {
        return Err(QueryError::Invalid("limit"));
    }
    Ok(())
}

/// Breadth-first neighbourhood that does not walk *through* hub nodes (computer, volume, department, …).
fn neighbourhood(
    g: &Graph,
    adj: &HashMap<&str, Vec<usize>>,
    start: &str,
    depth: u8,
) -> HashSet<String> {
    let mut seen: HashSet<String> = HashSet::from([start.to_owned()]);
    let mut q = VecDeque::from([(start.to_owned(), 0u8)]);
    while let Some((id, d)) = q.pop_front() {
        if d >= depth {
            continue;
        }
        let is_hub = g.nodes.get(&id).is_some_and(|n| n.kind.hub());
        if is_hub && id != start {
            continue;
        }
        for &i in adj.get(id.as_str()).map(Vec::as_slice).unwrap_or(&[]) {
            let e = &g.edges[i];
            let other = if e.from == id { &e.to } else { &e.from };
            if seen.insert(other.clone()) {
                q.push_back((other.clone(), d + 1));
            }
        }
    }
    seen
}

fn priority(n: &Node, pinned: &HashSet<String>, degree: usize) -> (bool, NodeState, usize, i64) {
    (
        pinned.contains(&n.id),
        n.state,
        degree,
        n.observed_at.map(|t| t as i64).unwrap_or(0),
    )
}

pub fn view(g: &Graph, q: &Query) -> Result<View, QueryError> {
    validate(q)?;
    let t0 = std::time::Instant::now();
    let adj = g.adjacency();
    let limit = q.limit.unwrap_or(DEFAULT_LIMIT) as usize;
    let include_idle = q.include_idle.unwrap_or(true);
    let layers: HashSet<Layer> = if q.layers.is_empty() {
        Layer::ALL.into_iter().collect()
    } else {
        q.layers.iter().copied().collect()
    };
    let mut pinned: HashSet<String> = HashSet::new();

    // 1. scope: project mission view or the whole graph
    let mut scope: HashSet<String> = match &q.project_id {
        Some(p) => {
            let pid = ids::project(p);
            if !g.nodes.contains_key(&pid) {
                return Err(QueryError::NotFound);
            }
            pinned.insert(pid.clone());
            // a project's mission: everything one or two hops from it (not through hubs)
            neighbourhood(g, &adj, &pid, 2)
        }
        None => g.nodes.keys().cloned().collect(),
    };
    // 2. layers + idle filter (the computer stays as the anchor)
    scope.retain(|id| {
        let n = &g.nodes[id];
        id == ids::PC
            || pinned.contains(id)
            || (layers.contains(&n.layer)
                && (include_idle || matches!(n.state, NodeState::Live | NodeState::Stale)))
    });
    // 3. focus neighbourhood
    if let Some(f) = &q.focus {
        if !g.nodes.contains_key(f) {
            return Err(QueryError::NotFound);
        }
        // exploring a node: its neighbourhood replaces the overview (all layers — the relations define it)
        let around = neighbourhood(g, &adj, f, q.depth.unwrap_or(1));
        pinned.extend(around.iter().cloned());
        scope = around;
    }
    // 4. search: matches + their direct neighbours
    if let Some(s) = q.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let s = fold(s);
        let hits: Vec<String> = scope
            .iter()
            .filter(|id| {
                let n = &g.nodes[*id];
                fold(&n.name).contains(&s) || n.id.contains(&s)
            })
            .cloned()
            .collect();
        let mut keep: HashSet<String> = hits.iter().cloned().collect();
        for h in &hits {
            for &i in adj.get(h.as_str()).map(Vec::as_slice).unwrap_or(&[]) {
                let e = &g.edges[i];
                keep.insert(if &e.from == h {
                    e.to.clone()
                } else {
                    e.from.clone()
                });
            }
        }
        pinned.extend(hits);
        scope.retain(|id| keep.contains(id));
    }
    if g.nodes.contains_key(ids::PC)
        && q.project_id.is_none()
        && q.search.as_deref().is_none_or(|s| s.trim().is_empty())
    {
        scope.insert(ids::PC.to_owned());
    }

    // 5. bound: keep the most relevant nodes, collapse the rest per kind
    let degree = |id: &str| adj.get(id).map(Vec::len).unwrap_or(0);
    let matched = scope.len();
    let mut kept: Vec<&Node> = scope.iter().map(|id| &g.nodes[id]).collect();
    let mut hidden: BTreeMap<NodeKind, u32> = BTreeMap::new();
    if kept.len() > limit {
        // per bulky kind: a fair share, the rest becomes a group node
        let bulky_cap = (limit / 6).max(8);
        let mut by_kind: BTreeMap<NodeKind, Vec<&Node>> = BTreeMap::new();
        for n in kept.drain(..) {
            by_kind.entry(n.kind).or_default().push(n);
        }
        for (k, mut v) in by_kind {
            v.sort_by(|a, b| {
                priority(b, &pinned, degree(&b.id))
                    .cmp(&priority(a, &pinned, degree(&a.id)))
                    .then(a.id.cmp(&b.id))
            });
            if k.bulky() && v.len() > bulky_cap {
                let cut = v.split_off(bulky_cap);
                // pinned nodes are never collapsed
                let (keep_pinned, rest): (Vec<_>, Vec<_>) =
                    cut.into_iter().partition(|n| pinned.contains(&n.id));
                v.extend(keep_pinned);
                if !rest.is_empty() {
                    *hidden.entry(k).or_default() += rest.len() as u32;
                }
            }
            kept.extend(v);
        }
        if kept.len() + hidden.len() > limit {
            kept.sort_by(|a, b| {
                priority(b, &pinned, degree(&b.id))
                    .cmp(&priority(a, &pinned, degree(&a.id)))
                    .then(a.id.cmp(&b.id))
            });
            // group nodes count towards the limit too: move the least relevant nodes into their kind's group
            // until nodes + groups fit (each new kind adds a group node, so recheck every step)
            while kept.len() + hidden.len() > limit && kept.len() > 1 {
                if let Some(n) = kept.pop() {
                    *hidden.entry(n.kind).or_default() += 1;
                }
            }
        }
    }
    let keep_ids: HashSet<&str> = kept.iter().map(|n| n.id.as_str()).collect();
    let mut nodes: Vec<Node> = kept.iter().map(|n| (*n).clone()).collect();
    let mut edges: Vec<Edge> = g
        .edges
        .iter()
        .filter(|e| keep_ids.contains(e.from.as_str()) && keep_ids.contains(e.to.as_str()))
        .cloned()
        .collect();
    let anchor = q
        .project_id
        .as_deref()
        .map(ids::project)
        .filter(|p| keep_ids.contains(p.as_str()))
        .or_else(|| keep_ids.contains(ids::PC).then(|| ids::PC.to_owned()));
    let scope_key = q.project_id.clone().unwrap_or_else(|| "all".into());
    for (k, n) in &hidden {
        let gid = ids::group(k.as_str(), &scope_key);
        nodes.push(Node {
            id: gid.clone(),
            kind: NodeKind::Group,
            layer: k.layer(),
            name: k.as_str().to_owned(),
            module: Module::System,
            state: NodeState::Idle,
            observed_at: None,
            project_id: q.project_id.clone(),
            confidence: Confidence::Certain,
            href: None,
            facts: vec![Fact {
                k: "atl.f.kind".into(),
                v: k.as_str().into(),
            }],
            count: Some(*n),
        });
        if let Some(a) = &anchor {
            edges.push(Edge {
                id: format!("group|{a}|{gid}"),
                rel: Rel::Has,
                from: a.clone(),
                to: gid,
                evidence: Evidence::Declared,
                confidence: Confidence::Certain,
                module: Module::System,
                basis: "atl.b.group".into(),
                observed_at: None,
                stale: false,
            });
        }
    }
    nodes.sort_by(|a, b| {
        a.layer
            .cmp(&b.layer)
            .then(a.kind.cmp(&b.kind))
            .then(a.name.cmp(&b.name))
            .then(a.id.cmp(&b.id))
    });
    edges.sort_by(|a, b| a.id.cmp(&b.id));
    let shown = nodes.iter().filter(|n| n.kind != NodeKind::Group).count();
    Ok(View {
        hidden: matched.saturating_sub(shown) as u32,
        truncated: !hidden.is_empty(),
        nodes,
        edges,
        layers: g.layers.clone(),
        total_nodes: g.nodes.len() as u32,
        total_edges: g.edges.len() as u32,
        built_at: g.built_at,
        build_ms: g.build_ms,
        query_ms: t0.elapsed().as_secs_f64() * 1000.0,
    })
}

pub fn detail(g: &Graph, id: &str) -> Result<NodeDetail, QueryError> {
    if !ids::valid(id) {
        return Err(QueryError::Invalid("id"));
    }
    let node = g.nodes.get(id).ok_or(QueryError::NotFound)?.clone();
    let all: Vec<&Edge> = g
        .edges
        .iter()
        .filter(|e| e.from == id || e.to == id)
        .collect();
    let truncated = all.len() > MAX_DETAIL_EDGES;
    let edges: Vec<Edge> = all.into_iter().take(MAX_DETAIL_EDGES).cloned().collect();
    let mut seen = HashSet::new();
    let neighbors = edges
        .iter()
        .map(|e| if e.from == id { &e.to } else { &e.from })
        .filter(|o| seen.insert(o.as_str()))
        .filter_map(|o| g.nodes.get(o).cloned())
        .collect();
    Ok(NodeDetail {
        node,
        edges,
        neighbors,
        truncated,
    })
}
