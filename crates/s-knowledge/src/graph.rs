//! Bounded knowledge graph from **stated** relationships only: membership (source/project → document, project →
//! note), verified Markdown references, user links, `[[wiki links]]` and tags. No similarity edges are produced.
//! When the graph is larger than `max_nodes`, structural hubs (projects, sources, tags), notes and decision records
//! are kept first, then the best-connected and most recent documents; the result says it was truncated.
use crate::engine::{Engine, EngineError};
use crate::model::*;
use s_persistence::knowledge::KFilter;
use std::collections::{HashMap, HashSet};

pub const MAX_NODES: usize = 600;

pub fn build(
    e: &Engine,
    project: Option<&str>,
    max_nodes: usize,
) -> Result<KnowledgeGraph, EngineError> {
    let max_nodes = max_nodes.clamp(20, MAX_NODES);
    let db = e.graph_db()?;
    let sources = db.k_sources()?;
    let src_project: HashMap<i64, Option<String>> = sources
        .iter()
        .map(|s| (s.id, s.project_id.clone()))
        .collect();
    let (docs, _) = db.kx_docs(&KFilter::default(), "mtime", 0, 20_000)?;
    let notes = db.k_notes(None, None, None, 100_000)?;
    let links = db.k_links()?;
    let (note_tags, doc_tags) = db.k_tag_edges()?;
    let doc_key: HashMap<(i64, String), i64> = docs
        .iter()
        .map(|d| ((d.source_id, d.rel_path.to_lowercase()), d.id))
        .collect();

    let mut nodes: HashMap<String, GraphNode> = HashMap::new();
    let mut edges: Vec<GraphEdge> = Vec::new();
    let mut recency: HashMap<String, i64> = HashMap::new();
    let add_edge = |edges: &mut Vec<GraphEdge>, a: String, b: String, rel, origin| {
        edges.push(GraphEdge { a, b, rel, origin });
    };

    let in_project = |p: &Option<String>| project.is_none() || p.as_deref() == project;
    for s in &sources {
        let sid = format!("s:{}", s.id);
        nodes.insert(
            sid.clone(),
            GraphNode {
                id: sid.clone(),
                kind: GraphNodeKind::Source,
                label: std::path::Path::new(&s.path)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                ref_id: Some(s.id as u32),
                project_id: s.project_id.clone(),
                degree: 0,
                state: None,
            },
        );
        if let Some(p) = &s.project_id {
            let pid = format!("p:{p}");
            nodes.entry(pid.clone()).or_insert_with(|| GraphNode {
                id: pid.clone(),
                kind: GraphNodeKind::Project,
                label: e.graph_project_name(p).unwrap_or_else(|| p.clone()),
                ref_id: None,
                project_id: Some(p.clone()),
                degree: 0,
                state: None,
            });
        }
    }
    for d in &docs {
        let did = format!("d:{}", d.id);
        let cat = DocCategory::parse(&d.category);
        let proj = src_project.get(&d.source_id).cloned().flatten();
        nodes.insert(
            did.clone(),
            GraphNode {
                id: did.clone(),
                kind: if cat == DocCategory::Adr {
                    GraphNodeKind::Adr
                } else {
                    GraphNodeKind::Document
                },
                label: d.title.clone().unwrap_or_else(|| d.name.clone()),
                ref_id: Some(d.id as u32),
                project_id: proj.clone(),
                degree: 0,
                state: Some(DocState::parse(&d.state)),
            },
        );
        recency.insert(did.clone(), d.mtime);
        add_edge(
            &mut edges,
            format!("s:{}", d.source_id),
            did.clone(),
            GraphRel::Contains,
            LinkOrigin::Structure,
        );
        if let Some(p) = proj {
            add_edge(
                &mut edges,
                format!("p:{p}"),
                did,
                GraphRel::Contains,
                LinkOrigin::Structure,
            );
        }
    }
    for n in &notes {
        let nid = format!("n:{}", n.id);
        nodes.insert(
            nid.clone(),
            GraphNode {
                id: nid.clone(),
                kind: GraphNodeKind::Note,
                label: n.title.clone(),
                ref_id: Some(n.id as u32),
                project_id: n.project_id.clone(),
                degree: 0,
                state: None,
            },
        );
        recency.insert(nid.clone(), n.updated_at);
        if let Some(p) = &n.project_id {
            let pid = format!("p:{p}");
            nodes.entry(pid.clone()).or_insert_with(|| GraphNode {
                id: pid.clone(),
                kind: GraphNodeKind::Project,
                label: e.graph_project_name(p).unwrap_or_else(|| p.clone()),
                ref_id: None,
                project_id: Some(p.clone()),
                degree: 0,
                state: None,
            });
            add_edge(
                &mut edges,
                pid,
                nid,
                GraphRel::Contains,
                LinkOrigin::Structure,
            );
        }
    }
    for (a, b) in db.kx_refs()? {
        add_edge(
            &mut edges,
            format!("d:{a}"),
            format!("d:{b}"),
            GraphRel::References,
            LinkOrigin::Markdown,
        );
    }
    for l in &links {
        let a = format!("n:{}", l.note_id);
        if let Some(t) = l.target_note {
            add_edge(
                &mut edges,
                a,
                format!("n:{t}"),
                GraphRel::Links,
                LinkOrigin::User,
            );
        } else if let (Some(s), Some(p)) = (l.target_source, &l.target_path)
            && let Some(d) = doc_key.get(&(s, p.to_lowercase()))
        {
            add_edge(
                &mut edges,
                a,
                format!("d:{d}"),
                GraphRel::Links,
                LinkOrigin::User,
            );
        }
    }
    for (a, b) in e.graph_wiki_targets() {
        add_edge(
            &mut edges,
            format!("n:{a}"),
            format!("n:{b}"),
            GraphRel::Links,
            LinkOrigin::Wiki,
        );
    }
    let tag_node = |nodes: &mut HashMap<String, GraphNode>, t: &str| -> String {
        let id = format!("t:{}", t.to_lowercase());
        nodes.entry(id.clone()).or_insert_with(|| GraphNode {
            id: id.clone(),
            kind: GraphNodeKind::Tag,
            label: t.to_string(),
            ref_id: None,
            project_id: None,
            degree: 0,
            state: None,
        });
        id
    };
    for (t, n) in &note_tags {
        let tid = tag_node(&mut nodes, t);
        add_edge(
            &mut edges,
            format!("n:{n}"),
            tid,
            GraphRel::Tagged,
            LinkOrigin::User,
        );
    }
    for (t, s, p) in &doc_tags {
        if let Some(d) = doc_key.get(&(*s, p.to_lowercase())) {
            let tid = tag_node(&mut nodes, t);
            add_edge(
                &mut edges,
                format!("d:{d}"),
                tid,
                GraphRel::Tagged,
                LinkOrigin::User,
            );
        }
    }
    edges.retain(|x| nodes.contains_key(&x.a) && nodes.contains_key(&x.b) && x.a != x.b);
    let mut seen = HashSet::new();
    edges.retain(|x| seen.insert((x.a.clone(), x.b.clone(), x.rel as u8)));

    // project sub-graph: the project's own nodes plus one hop of stated relationships
    if project.is_some() {
        let own: HashSet<String> = nodes
            .values()
            .filter(|n| in_project(&n.project_id))
            .map(|n| n.id.clone())
            .collect();
        let mut keep = own.clone();
        for x in &edges {
            if own.contains(&x.a) {
                keep.insert(x.b.clone());
            }
            if own.contains(&x.b) {
                keep.insert(x.a.clone());
            }
        }
        nodes.retain(|k, _| keep.contains(k));
        edges.retain(|x| nodes.contains_key(&x.a) && nodes.contains_key(&x.b));
    }
    for x in &edges {
        if let Some(n) = nodes.get_mut(&x.a) {
            n.degree += 1;
        }
        if let Some(n) = nodes.get_mut(&x.b) {
            n.degree += 1;
        }
    }
    let total = nodes.len();
    let mut list: Vec<GraphNode> = nodes.into_values().collect();
    let rank = |n: &GraphNode| match n.kind {
        GraphNodeKind::Project => 0,
        GraphNodeKind::Source => 1,
        GraphNodeKind::Tag => 2,
        GraphNodeKind::Adr => 3,
        GraphNodeKind::Note => 4,
        GraphNodeKind::Document => 5,
    };
    list.sort_by(|a, b| {
        rank(a)
            .cmp(&rank(b))
            .then(b.degree.cmp(&a.degree))
            .then(recency.get(&b.id).cmp(&recency.get(&a.id)))
            .then(a.id.cmp(&b.id))
    });
    list.truncate(max_nodes);
    let keep: HashSet<&str> = list.iter().map(|n| n.id.as_str()).collect();
    edges.retain(|x| keep.contains(x.a.as_str()) && keep.contains(x.b.as_str()));
    Ok(KnowledgeGraph {
        truncated: total > list.len(),
        total_nodes: total as u32,
        nodes: list,
        edges,
    })
}
