//! Graph builder: validates ids, cleans display text, merges duplicate reports of one entity, drops relations to
//! nodes that are not in the graph (revoked permission, removed project, vanished process) and marks stale
//! runtime observations.
use std::collections::{BTreeMap, HashMap};

use crate::ids;
use crate::model::*;

const MAX_NAME: usize = 120;
const MAX_FACTS: usize = 10;
const MAX_FACT: usize = 120;
pub const MAX_NODES: usize = 20_000;
pub const MAX_EDGES: usize = 60_000;

/// Display text: no control characters, bounded, and never a filesystem path (only its last component).
pub fn clean(s: &str, max: usize) -> String {
    let s = s.trim();
    let s = if looks_like_path(s) {
        last_component(s)
    } else {
        s
    };
    let out: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if out.chars().count() > max {
        let mut t: String = out.chars().take(max.saturating_sub(1)).collect();
        t.push('…');
        t
    } else {
        out
    }
}

pub fn looks_like_path(s: &str) -> bool {
    let b = s.as_bytes();
    (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/'))
        || s.starts_with("\\\\")
        || s.starts_with('/')
        || s.contains(":\\")
}

fn last_component(s: &str) -> &str {
    s.trim_end_matches(['\\', '/'])
        .rsplit(['\\', '/'])
        .next()
        .filter(|x| !x.is_empty())
        .unwrap_or("…")
}

/// Route hashes the UI may follow. Anything else is dropped.
pub fn valid_href(h: &str) -> bool {
    h.starts_with("#/")
        && h.len() <= 160
        && h[2..]
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_' | '.' | '%' | ':'))
}

#[derive(Debug, Clone)]
pub struct NodeIn {
    pub id: String,
    pub kind: NodeKind,
    pub name: String,
    pub module: Module,
    pub state: NodeState,
    pub observed_at: Option<f64>,
    pub project_id: Option<String>,
    pub confidence: Confidence,
    pub href: Option<String>,
    pub facts: Vec<(String, String)>,
}

impl NodeIn {
    pub fn new(id: impl Into<String>, kind: NodeKind, name: &str, module: Module) -> Self {
        NodeIn {
            id: id.into(),
            kind,
            name: name.to_owned(),
            module,
            state: NodeState::Live,
            observed_at: None,
            project_id: None,
            confidence: Confidence::Certain,
            href: None,
            facts: vec![],
        }
    }
    pub fn state(mut self, s: NodeState) -> Self {
        self.state = s;
        self
    }
    pub fn at(mut self, t: Option<f64>) -> Self {
        self.observed_at = t.filter(|x| x.is_finite() && *x > 0.0);
        self
    }
    pub fn project(mut self, p: Option<&str>) -> Self {
        self.project_id = p.map(str::to_owned);
        self
    }
    pub fn href(mut self, h: impl Into<String>) -> Self {
        self.href = Some(h.into());
        self
    }
    pub fn confidence(mut self, c: Confidence) -> Self {
        self.confidence = c;
        self
    }
    pub fn fact(mut self, k: &str, v: impl Into<String>) -> Self {
        let v: String = v.into();
        if !v.trim().is_empty() {
            self.facts.push((k.to_owned(), v));
        }
        self
    }
}

#[derive(Debug, Clone)]
pub struct EdgeIn {
    pub rel: Rel,
    pub from: String,
    pub to: String,
    pub evidence: Evidence,
    pub confidence: Confidence,
    pub module: Module,
    pub basis: &'static str,
    pub observed_at: Option<f64>,
}

impl EdgeIn {
    pub fn new(
        rel: Rel,
        from: impl Into<String>,
        to: impl Into<String>,
        evidence: Evidence,
        module: Module,
        basis: &'static str,
    ) -> Self {
        let confidence = match evidence {
            Evidence::Observed | Evidence::Declared => Confidence::Certain,
            Evidence::Inferred => Confidence::Probable,
        };
        EdgeIn {
            rel,
            from: from.into(),
            to: to.into(),
            evidence,
            confidence,
            module,
            basis,
            observed_at: None,
        }
    }
    pub fn confidence(mut self, c: Confidence) -> Self {
        self.confidence = c;
        self
    }
    pub fn at(mut self, t: Option<f64>) -> Self {
        self.observed_at = t.filter(|x| x.is_finite() && *x > 0.0);
        self
    }
}

/// Collects one snapshot of the graph. Duplicate node reports are merged; duplicate edges keep the strongest
/// evidence; edges to unknown nodes are dropped at `finish`.
pub struct Builder {
    nodes: BTreeMap<String, Node>,
    edges: BTreeMap<String, Edge>,
    pending: Vec<EdgeIn>,
    layers: HashMap<Layer, (LayerState, Option<f64>, Option<String>)>,
    pub rejected: u32,
    pub merged: u32,
}

impl Default for Builder {
    fn default() -> Self {
        Self::new()
    }
}

impl Builder {
    pub fn new() -> Self {
        Builder {
            nodes: BTreeMap::new(),
            edges: BTreeMap::new(),
            pending: vec![],
            layers: HashMap::new(),
            rejected: 0,
            merged: 0,
        }
    }

    pub fn has(&self, id: &str) -> bool {
        self.nodes.contains_key(id)
    }

    /// Record a layer's source state (the best one wins if a layer has several sources).
    pub fn layer(&mut self, l: Layer, s: LayerState, at: Option<f64>, reason: Option<&str>) {
        let rank = |s: LayerState| match s {
            LayerState::Live => 3,
            LayerState::Empty => 2,
            LayerState::NotSampled => 1,
            LayerState::Unavailable => 0,
        };
        let e = self
            .layers
            .entry(l)
            .or_insert((s, at, reason.map(str::to_owned)));
        if rank(s) > rank(e.0) {
            *e = (s, at.or(e.1), reason.map(str::to_owned));
        }
    }

    pub fn node(&mut self, n: NodeIn) -> bool {
        if !ids::valid(&n.id) || self.nodes.len() >= MAX_NODES {
            self.rejected += 1;
            return false;
        }
        let name = {
            let c = clean(&n.name, MAX_NAME);
            if c.is_empty() {
                n.kind.as_str().to_owned()
            } else {
                c
            }
        };
        let facts: Vec<Fact> = n
            .facts
            .into_iter()
            .filter(|(k, _)| {
                k.len() <= 48 && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.')
            })
            .map(|(k, v)| Fact {
                k,
                v: clean(&v, MAX_FACT),
            })
            .filter(|f| !f.v.is_empty())
            .take(MAX_FACTS)
            .collect();
        let href = n.href.filter(|h| valid_href(h));
        let project_id = n.project_id.map(|p| ids::part(&p));
        match self.nodes.get_mut(&n.id) {
            Some(cur) => {
                // one entity reported twice (e.g. a process by the System Engine and the projects engine):
                // keep one node, the freshest state, all distinct facts
                self.merged += 1;
                if n.state > cur.state {
                    cur.state = n.state;
                }
                cur.observed_at = match (cur.observed_at, n.observed_at) {
                    (Some(a), Some(b)) => Some(a.max(b)),
                    (a, b) => a.or(b),
                };
                if cur.project_id.is_none() {
                    cur.project_id = project_id;
                }
                if cur.href.is_none() {
                    cur.href = href;
                }
                cur.confidence = cur.confidence.max(n.confidence);
                for f in facts {
                    if cur.facts.len() < MAX_FACTS && !cur.facts.iter().any(|x| x.k == f.k) {
                        cur.facts.push(f);
                    }
                }
            }
            None => {
                self.nodes.insert(
                    n.id.clone(),
                    Node {
                        id: n.id,
                        kind: n.kind,
                        layer: n.kind.layer(),
                        name,
                        module: n.module,
                        state: n.state,
                        observed_at: n.observed_at,
                        project_id,
                        confidence: n.confidence,
                        href,
                        facts,
                        count: None,
                    },
                );
            }
        }
        true
    }

    pub fn edge(&mut self, e: EdgeIn) {
        if self.pending.len() < MAX_EDGES {
            self.pending.push(e);
        } else {
            self.rejected += 1;
        }
    }

    /// Resolve edges (drop dangling / self loops / invalid ids, keep the strongest duplicate), mark stale runtime
    /// observations, and hand back the graph.
    pub fn finish(mut self, now: f64, fresh_ms: f64) -> Graph {
        for e in std::mem::take(&mut self.pending) {
            if e.from == e.to
                || !self.nodes.contains_key(&e.from)
                || !self.nodes.contains_key(&e.to)
            {
                self.rejected += 1;
                continue;
            }
            let id = format!("{}|{}|{}", e.rel.as_str(), e.from, e.to);
            let stale = e.evidence == Evidence::Observed
                && e.observed_at.is_some_and(|t| now - t > fresh_ms);
            let edge = Edge {
                id: id.clone(),
                rel: e.rel,
                from: e.from,
                to: e.to,
                evidence: e.evidence,
                confidence: if stale {
                    e.confidence.min(Confidence::Probable)
                } else {
                    e.confidence
                },
                module: e.module,
                basis: e.basis.to_owned(),
                observed_at: e.observed_at,
                stale,
            };
            match self.edges.get(&id) {
                Some(cur) if (cur.evidence, cur.confidence) >= (edge.evidence, edge.confidence) => {
                    self.merged += 1
                }
                _ => {
                    if self.edges.insert(id, edge).is_some() {
                        self.merged += 1;
                    }
                }
            }
        }
        for n in self.nodes.values_mut() {
            if n.state == NodeState::Live
                && n.layer == Layer::Runtime
                && n.observed_at.is_some_and(|t| now - t > fresh_ms)
            {
                n.state = NodeState::Stale;
            }
        }
        let mut layers: Vec<LayerInfo> = Layer::ALL
            .iter()
            .map(|l| {
                let count = self.nodes.values().filter(|n| n.layer == *l).count() as u32;
                let (state, at, reason) = self.layers.get(l).cloned().unwrap_or((
                    if count > 0 {
                        LayerState::Live
                    } else {
                        LayerState::Empty
                    },
                    None,
                    None,
                ));
                let state = if state == LayerState::Live && count == 0 {
                    LayerState::Empty
                } else {
                    state
                };
                LayerInfo {
                    layer: *l,
                    state,
                    nodes: count,
                    observed_at: at,
                    reason,
                }
            })
            .collect();
        layers.sort_by_key(|l| l.layer);
        Graph {
            nodes: self.nodes,
            edges: self.edges.into_values().collect(),
            layers,
            built_at: now,
            build_ms: 0.0,
            rejected: self.rejected,
            merged: self.merged,
        }
    }
}

/// One immutable snapshot of the full graph.
#[derive(Debug, Clone)]
pub struct Graph {
    pub nodes: BTreeMap<String, Node>,
    pub edges: Vec<Edge>,
    pub layers: Vec<LayerInfo>,
    pub built_at: f64,
    pub build_ms: f64,
    pub rejected: u32,
    pub merged: u32,
}

impl Graph {
    /// Adjacency: node id → indices into `edges`.
    pub fn adjacency(&self) -> HashMap<&str, Vec<usize>> {
        let mut m: HashMap<&str, Vec<usize>> = HashMap::new();
        for (i, e) in self.edges.iter().enumerate() {
            m.entry(e.from.as_str()).or_default().push(i);
            m.entry(e.to.as_str()).or_default().push(i);
        }
        m
    }
}
