use std::sync::{Arc, Mutex};

use crate::graph::{Builder, EdgeIn, NodeIn, clean};
use crate::ids;
use crate::model::*;
use crate::query::{self, QueryError};
use crate::{Atlas, AtlasSource};

const NOW: f64 = 1_800_000_000_000.0;

fn q() -> Query {
    Query {
        layers: vec![],
        search: None,
        focus: None,
        depth: None,
        project_id: None,
        include_idle: None,
        limit: None,
    }
}

/// A small realistic snapshot: computer, one project with a process + port, a workspace, an AI session in a
/// department, a knowledge document and a workflow.
fn sample(b: &mut Builder) {
    use Module::*;
    b.node(NodeIn::new(ids::PC, NodeKind::Computer, "PC", System));
    b.node(NodeIn::new(ids::cpu(), NodeKind::Hardware, "Ryzen", System));
    b.edge(EdgeIn::new(
        Rel::Has,
        ids::PC,
        ids::cpu(),
        Evidence::Observed,
        System,
        "atl.b.inventory",
    ));
    let p = ids::project("p1");
    b.node(NodeIn::new(&p, NodeKind::Project, "AFET360", Projects).href("#/projects/p1"));
    let proc_id = ids::process(4321, NOW - 5_000.0);
    b.node(NodeIn::new(&proc_id, NodeKind::Process, "node.exe", System).at(Some(NOW - 1_000.0)));
    b.node(
        NodeIn::new(ids::port("tcp", 5173), NodeKind::Port, ":5173", System)
            .at(Some(NOW - 1_000.0)),
    );
    b.edge(
        EdgeIn::new(
            Rel::Listens,
            &proc_id,
            ids::port("tcp", 5173),
            Evidence::Observed,
            System,
            "atl.b.ownerPid",
        )
        .at(Some(NOW - 1_000.0)),
    );
    b.edge(
        EdgeIn::new(
            Rel::Runs,
            &p,
            &proc_id,
            Evidence::Observed,
            Projects,
            "atl.b.exeInProject",
        )
        .at(Some(NOW - 1_000.0)),
    );
    b.node(NodeIn::new(
        ids::workspace("w1"),
        NodeKind::Workspace,
        "AFET Dev",
        Workspaces,
    ));
    b.edge(EdgeIn::new(
        Rel::Workspace,
        &p,
        ids::workspace("w1"),
        Evidence::Declared,
        Workspaces,
        "atl.b.wsRecord",
    ));
    b.node(NodeIn::new(
        ids::ai_session("s1"),
        NodeKind::AiSession,
        "Claude Code",
        Ai,
    ));
    b.node(NodeIn::new(
        ids::department("backend"),
        NodeKind::Department,
        "backend",
        Ai,
    ));
    b.edge(EdgeIn::new(
        Rel::WorksOn,
        ids::ai_session("s1"),
        &p,
        Evidence::Observed,
        Ai,
        "atl.b.hookCwd",
    ));
    b.edge(EdgeIn::new(
        Rel::Assigned,
        ids::ai_session("s1"),
        ids::department("backend"),
        Evidence::Declared,
        Ai,
        "atl.b.userDept",
    ));
    b.node(
        NodeIn::new(
            ids::document(7),
            NodeKind::Document,
            "ARCHITECTURE.md",
            Knowledge,
        )
        .project(Some("p1")),
    );
    b.edge(EdgeIn::new(
        Rel::Documents,
        &p,
        ids::document(7),
        Evidence::Declared,
        Knowledge,
        "atl.b.sourceGrant",
    ));
    // a second project that shares only the computer / department hubs
    b.node(NodeIn::new(
        ids::project("p2"),
        NodeKind::Project,
        "Cloud Comber",
        Projects,
    ));
    b.node(NodeIn::new(
        ids::ai_session("s2"),
        NodeKind::AiSession,
        "Codex",
        Ai,
    ));
    b.edge(EdgeIn::new(
        Rel::WorksOn,
        ids::ai_session("s2"),
        ids::project("p2"),
        Evidence::Observed,
        Ai,
        "atl.b.hookCwd",
    ));
    b.edge(EdgeIn::new(
        Rel::Assigned,
        ids::ai_session("s2"),
        ids::department("backend"),
        Evidence::Declared,
        Ai,
        "atl.b.userDept",
    ));
}

fn graph() -> crate::Graph {
    let mut b = Builder::new();
    sample(&mut b);
    b.finish(NOW, 30_000.0)
}

#[test]
fn canonical_ids_are_stable_safe_and_process_identity_survives_pid_reuse() {
    assert_eq!(ids::project("p1"), "proj:p1");
    assert_eq!(ids::volume("c:\\"), Some("vol:C".into()));
    assert_eq!(ids::volume("D:"), Some("vol:D".into()));
    assert_eq!(ids::volume("\\\\server\\share"), None);
    // free text is hashed, never copied into the id
    let s = ids::service("Windows Update Service <x>");
    assert!(s.starts_with("svc:h") && ids::valid(&s), "{s}");
    assert_eq!(
        ids::monitor("\\\\?\\DISPLAY#GSM5B7F#5&1a2b"),
        ids::monitor("\\\\?\\DISPLAY#GSM5B7F#5&1a2b")
    );
    assert!(!ids::monitor("\\\\?\\DISPLAY#X").contains("DISPLAY"));
    // the same PID with another start time is another process
    assert_ne!(ids::process(100, 1.0e12), ids::process(100, 1.0e12 + 5.0));
    assert_eq!(ids::process(100, 1.0e12), ids::process(100, 1.0e12));
    for bad in [
        "",
        "x",
        "Proj:p1",
        "proj:",
        "proj:a b",
        "proj:../x",
        "toolong:p",
        "proj:<img>",
        "pc:",
        &format!("proj:{}", "a".repeat(141)),
    ] {
        assert!(!ids::valid(bad), "{bad}");
    }
    for ok in [
        "pc",
        "asst",
        "proj:p1",
        "trg:wf1+n2",
        "proc:12-1800000000000",
        "port:tcp-5173",
    ] {
        assert!(ids::valid(ok), "{ok}");
    }
}

#[test]
fn duplicate_reports_merge_into_one_node_and_edges_keep_the_strongest_evidence() {
    let mut b = Builder::new();
    let id = ids::process(10, 1.0e12);
    b.node(
        NodeIn::new(&id, NodeKind::Process, "code.exe", Module::System)
            .state(NodeState::Stale)
            .at(Some(1.0e12))
            .fact("atl.f.pid", "10"),
    );
    b.node(
        NodeIn::new(&id, NodeKind::Process, "code.exe", Module::Projects)
            .at(Some(1.2e12))
            .project(Some("p1"))
            .fact("atl.f.pid", "10")
            .fact("atl.f.evidence", "exe"),
    );
    b.node(NodeIn::new(
        ids::project("p1"),
        NodeKind::Project,
        "P",
        Module::Projects,
    ));
    b.edge(EdgeIn::new(
        Rel::Runs,
        ids::project("p1"),
        &id,
        Evidence::Inferred,
        Module::Projects,
        "atl.b.x",
    ));
    b.edge(EdgeIn::new(
        Rel::Runs,
        ids::project("p1"),
        &id,
        Evidence::Observed,
        Module::Projects,
        "atl.b.exeInProject",
    ));
    b.edge(EdgeIn::new(
        Rel::Runs,
        ids::project("p1"),
        &id,
        Evidence::Inferred,
        Module::Projects,
        "atl.b.x",
    ));
    let g = b.finish(1.2e12, 30_000.0);
    assert_eq!(g.nodes.len(), 2);
    let n = &g.nodes[&id];
    assert_eq!(
        (n.state, n.observed_at, n.project_id.as_deref()),
        (NodeState::Live, Some(1.2e12), Some("p1"))
    );
    assert_eq!(n.facts.len(), 2, "facts are not duplicated");
    assert_eq!(g.edges.len(), 1);
    assert_eq!(
        (g.edges[0].evidence, g.edges[0].basis.as_str()),
        (Evidence::Observed, "atl.b.exeInProject")
    );
    assert!(g.merged >= 3);
}

#[test]
fn revoked_or_removed_sources_leave_no_relations_behind() {
    // knowledge source revoked → its documents are not reported → the project's document relation disappears
    let mut b = Builder::new();
    sample(&mut b);
    let full = b.finish(NOW, 30_000.0);
    assert!(full.edges.iter().any(|e| e.rel == Rel::Documents));
    let mut b = Builder::new();
    b.node(NodeIn::new(
        ids::project("p1"),
        NodeKind::Project,
        "AFET360",
        Module::Projects,
    ));
    // the edge is still reported (e.g. by a stale cache) but the document node is not → dropped
    b.edge(EdgeIn::new(
        Rel::Documents,
        ids::project("p1"),
        ids::document(7),
        Evidence::Declared,
        Module::Knowledge,
        "atl.b.sourceGrant",
    ));
    // a hidden / removed project: nothing reported, relations to it vanish too
    b.node(NodeIn::new(
        ids::ai_session("s1"),
        NodeKind::AiSession,
        "Claude",
        Module::Ai,
    ));
    b.edge(EdgeIn::new(
        Rel::WorksOn,
        ids::ai_session("s1"),
        ids::project("gone"),
        Evidence::Observed,
        Module::Ai,
        "atl.b.hookCwd",
    ));
    let g = b.finish(NOW, 30_000.0);
    assert!(g.edges.is_empty());
    assert_eq!(g.rejected, 2);
    assert!(matches!(
        query::detail(&g, &ids::document(7)),
        Err(QueryError::NotFound)
    ));
}

#[test]
fn stale_runtime_observations_are_marked_and_downgraded() {
    let mut b = Builder::new();
    let p = ids::process(1, 1.0);
    b.node(NodeIn::new(&p, NodeKind::Process, "old.exe", Module::System).at(Some(NOW - 120_000.0)));
    b.node(
        NodeIn::new(ids::port("tcp", 80), NodeKind::Port, ":80", Module::System)
            .at(Some(NOW - 120_000.0)),
    );
    b.edge(
        EdgeIn::new(
            Rel::Listens,
            &p,
            ids::port("tcp", 80),
            Evidence::Observed,
            Module::System,
            "atl.b.ownerPid",
        )
        .at(Some(NOW - 120_000.0)),
    );
    // declared relations never go stale (they are records, not observations)
    b.node(
        NodeIn::new(ids::project("p"), NodeKind::Project, "P", Module::Projects)
            .at(Some(NOW - 9e9)),
    );
    let g = b.finish(NOW, 30_000.0);
    assert_eq!(g.nodes[&p].state, NodeState::Stale);
    assert_eq!(g.nodes[&ids::project("p")].state, NodeState::Live);
    let e = &g.edges[0];
    assert!(e.stale && e.confidence == Confidence::Probable);
}

#[test]
fn layer_filters_focus_neighbourhoods_and_hubs() {
    let g = graph();
    // runtime layer only (+ the computer anchor)
    let v = query::view(
        &g,
        &Query {
            layers: vec![Layer::Runtime],
            ..q()
        },
    )
    .unwrap();
    assert!(
        v.nodes
            .iter()
            .all(|n| n.layer == Layer::Runtime || n.id == ids::PC),
        "{:?}",
        v.nodes.iter().map(|n| &n.id).collect::<Vec<_>>()
    );
    assert_eq!(
        v.nodes
            .iter()
            .filter(|n| n.kind == NodeKind::Process)
            .count(),
        1
    );
    // focus on project p1 at depth 1: its direct relations only
    let v = query::view(
        &g,
        &Query {
            focus: Some(ids::project("p1")),
            layers: vec![Layer::Projects],
            ..q()
        },
    )
    .unwrap();
    let ids_: Vec<&str> = v.nodes.iter().map(|n| n.id.as_str()).collect();
    for want in ["proj:p1", "ws:w1", "ais:s1", "doc:7"] {
        assert!(ids_.contains(&want), "{want} in {ids_:?}");
    }
    // a hub (the backend department) is shown as a neighbour of s1 but not walked through to p2
    let v = query::view(
        &g,
        &Query {
            focus: Some(ids::ai_session("s1")),
            depth: Some(3),
            layers: vec![Layer::Ai],
            ..q()
        },
    )
    .unwrap();
    let ids_: Vec<&str> = v.nodes.iter().map(|n| n.id.as_str()).collect();
    assert!(ids_.contains(&"dept:backend"));
    assert!(
        !ids_.contains(&"proj:p2") && !ids_.contains(&"ais:s2"),
        "{ids_:?}"
    );
    // edges only between drawn nodes
    let set: std::collections::HashSet<&str> = v.nodes.iter().map(|n| n.id.as_str()).collect();
    assert!(
        v.edges
            .iter()
            .all(|e| set.contains(e.from.as_str()) && set.contains(e.to.as_str()))
    );
}

#[test]
fn project_mission_view_contains_only_verified_links_of_that_project() {
    let g = graph();
    let v = query::view(
        &g,
        &Query {
            project_id: Some("p1".into()),
            ..q()
        },
    )
    .unwrap();
    let ids_: Vec<&str> = v.nodes.iter().map(|n| n.id.as_str()).collect();
    for want in [
        "proj:p1",
        "proc:4321-1799999995000",
        "port:tcp-5173",
        "ws:w1",
        "ais:s1",
        "doc:7",
    ] {
        assert!(ids_.contains(&want), "{want} in {ids_:?}");
    }
    for not in ["proj:p2", "ais:s2", "pc"] {
        assert!(
            !ids_.contains(&not),
            "{not} must not be in the mission view"
        );
    }
    assert_eq!(
        query::view(
            &g,
            &Query {
                project_id: Some("nope".into()),
                ..q()
            }
        ),
        Err(QueryError::NotFound)
    );
}

#[test]
fn search_matches_names_case_and_turkish_insensitively_with_neighbours() {
    let g = graph();
    let v = query::view(
        &g,
        &Query {
            search: Some("afet".into()),
            ..q()
        },
    )
    .unwrap();
    let ids_: Vec<&str> = v.nodes.iter().map(|n| n.id.as_str()).collect();
    assert!(
        ids_.contains(&"proj:p1") && ids_.contains(&"ws:w1"),
        "{ids_:?}"
    );
    assert!(!ids_.contains(&"proj:p2"));
    assert_eq!(query::fold("İSTANBUL ŞĞÜÖÇı"), "istanbul sguoci");
    assert!(query::fold("ÇALIŞMA").contains("calisma"));
}

#[test]
fn invalid_queries_and_ids_are_rejected() {
    let g = graph();
    for bad in [
        Query {
            search: Some("a".repeat(81)),
            ..q()
        },
        Query {
            search: Some("x\u{1b}[31m".into()),
            ..q()
        },
        Query {
            focus: Some("../etc".into()),
            ..q()
        },
        Query {
            depth: Some(9),
            ..q()
        },
        Query {
            limit: Some(5000),
            ..q()
        },
        Query {
            limit: Some(1),
            ..q()
        },
        Query {
            project_id: Some("a b".into()),
            ..q()
        },
    ] {
        assert!(
            matches!(query::view(&g, &bad), Err(QueryError::Invalid(_))),
            "{bad:?}"
        );
    }
    assert!(matches!(
        query::detail(&g, "proj:<x>"),
        Err(QueryError::Invalid(_))
    ));
    assert!(matches!(
        query::view(
            &g,
            &Query {
                focus: Some("proj:zzz".into()),
                ..q()
            }
        ),
        Err(QueryError::NotFound)
    ));
}

#[test]
fn display_text_never_carries_paths_control_characters_or_unbounded_length() {
    assert_eq!(
        clean("C:\\Users\\someone\\Projects\\AFET360", 120),
        "AFET360"
    );
    assert_eq!(clean("\\\\server\\share\\doc.md", 120), "doc.md");
    assert_eq!(clean("a\u{0}b\nc", 120), "a b c");
    assert_eq!(clean(&"x".repeat(300), 120).chars().count(), 120);
    let mut b = Builder::new();
    b.node(
        NodeIn::new(
            ids::document(1),
            NodeKind::Document,
            "C:\\Users\\someone\\secret\\plan.md",
            Module::Knowledge,
        )
        .fact("atl.f.path", "D:\\private\\x.txt")
        .href("javascript:alert(1)"),
    );
    b.node(NodeIn::new(
        "not an id",
        NodeKind::Document,
        "x",
        Module::Knowledge,
    ));
    let g = b.finish(NOW, 30_000.0);
    let n = &g.nodes[&ids::document(1)];
    assert_eq!(n.name, "plan.md");
    assert_eq!(n.facts[0].v, "x.txt");
    assert_eq!(n.href, None, "non-route links are dropped");
    assert_eq!((g.nodes.len(), g.rejected), (1, 1));
}

/// A large synthetic graph (10 000 processes, 3 000 ports, 2 000 documents, 200 projects) stays bounded:
/// at most `limit` nodes in total (group nodes included), and pinned nodes are never collapsed.
#[test]
fn large_graphs_are_bounded_with_group_nodes_and_measured() {
    let t0 = std::time::Instant::now();
    let mut b = Builder::new();
    b.node(NodeIn::new(
        ids::PC,
        NodeKind::Computer,
        "PC",
        Module::System,
    ));
    for p in 0..200 {
        b.node(NodeIn::new(
            ids::project(&format!("p{p}")),
            NodeKind::Project,
            &format!("Project {p}"),
            Module::Projects,
        ));
    }
    for i in 0..10_000u32 {
        let id = ids::process(i + 10, 1.7e12 + i as f64);
        b.node(
            NodeIn::new(
                &id,
                NodeKind::Process,
                &format!("proc{i}.exe"),
                Module::System,
            )
            .at(Some(NOW)),
        );
        b.edge(
            EdgeIn::new(
                Rel::Runs,
                ids::project(&format!("p{}", i % 200)),
                &id,
                Evidence::Observed,
                Module::Projects,
                "atl.b.exeInProject",
            )
            .at(Some(NOW)),
        );
        if i < 3_000 {
            b.node(
                NodeIn::new(
                    ids::port("tcp", (i + 1000) as u16),
                    NodeKind::Port,
                    "p",
                    Module::System,
                )
                .at(Some(NOW)),
            );
            b.edge(
                EdgeIn::new(
                    Rel::Listens,
                    &id,
                    ids::port("tcp", (i + 1000) as u16),
                    Evidence::Observed,
                    Module::System,
                    "atl.b.ownerPid",
                )
                .at(Some(NOW)),
            );
        }
    }
    for d in 0..2_000 {
        b.node(NodeIn::new(
            ids::document(d),
            NodeKind::Document,
            "doc",
            Module::Knowledge,
        ));
        b.edge(EdgeIn::new(
            Rel::Documents,
            ids::project(&format!("p{}", d % 200)),
            ids::document(d),
            Evidence::Declared,
            Module::Knowledge,
            "atl.b.sourceGrant",
        ));
    }
    let g = b.finish(NOW, 30_000.0);
    let build = t0.elapsed();
    assert_eq!(g.nodes.len(), 1 + 200 + 10_000 + 3_000 + 2_000);
    let t1 = std::time::Instant::now();
    let v = query::view(&g, &q()).unwrap();
    let qt = t1.elapsed();
    let real = v.nodes.iter().filter(|n| n.kind != NodeKind::Group).count();
    let groups: Vec<&Node> = v
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Group)
        .collect();
    assert!(real + groups.len() <= 400, "{} + {}", real, groups.len());
    assert!(v.truncated && v.hidden > 14_000);
    assert!(
        groups.iter().any(|n| n.count.unwrap_or(0) > 9_000),
        "processes collapsed into a counted group"
    );
    assert_eq!(
        groups.iter().map(|n| n.count.unwrap()).sum::<u32>() as usize + real,
        g.nodes.len(),
        "nothing silently dropped"
    );
    // focus on one project: its processes are pinned and drawn even though processes are bulky
    let t2 = std::time::Instant::now();
    let v = query::view(
        &g,
        &Query {
            focus: Some(ids::project("p7")),
            limit: Some(600),
            ..q()
        },
    )
    .unwrap();
    let ft = t2.elapsed();
    let drawn = v
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Process && n.id != ids::PC)
        .count();
    assert!(drawn >= 50, "the 50 processes of p7 stay visible ({drawn})");
    assert!(v.nodes.len() <= 600);
    // the smallest limit holds too: groups count towards it, nothing is dropped silently
    let v = query::view(
        &g,
        &Query {
            limit: Some(20),
            ..q()
        },
    )
    .unwrap();
    assert!(v.nodes.len() <= 20, "{} nodes", v.nodes.len());
    let shown = v.nodes.iter().filter(|n| n.kind != NodeKind::Group).count();
    let grouped: u32 = v.nodes.iter().filter_map(|n| n.count).sum();
    assert_eq!(shown + grouped as usize, g.nodes.len());
    println!(
        "PERF atlas build 15201 nodes {:?} · overview query {:?} · focus query {:?}",
        build, qt, ft
    );
    assert!(build.as_millis() < 2_000 && qt.as_millis() < 1_000 && ft.as_millis() < 1_000);
}

struct Counting(Mutex<u32>);
impl AtlasSource for Counting {
    fn collect(&self, b: &mut Builder) {
        *self.0.lock().unwrap() += 1;
        sample(b);
    }
}

#[test]
fn engine_caches_one_snapshot_and_invalidates_on_demand() {
    let src = Arc::new(Counting(Mutex::new(0)));
    let a = Atlas::with_clock(src.clone(), || NOW);
    let v = a.view(&q()).unwrap();
    assert!(v.total_nodes > 5 && v.build_ms >= 0.0);
    a.node(&ids::project("p1")).unwrap();
    assert_eq!(
        *src.0.lock().unwrap(),
        1,
        "one build answers several queries"
    );
    a.invalidate();
    a.view(&q()).unwrap();
    assert_eq!(*src.0.lock().unwrap(), 2);
    // invalid input never reaches the source
    assert!(
        a.view(&Query {
            depth: Some(0),
            ..q()
        })
        .is_err()
    );
    assert!(a.node("x y").is_err());
    assert_eq!(*src.0.lock().unwrap(), 2);
    let d = a.node(&ids::project("p1")).unwrap();
    assert_eq!(d.node.name, "AFET360");
    assert!(
        d.edges
            .iter()
            .all(|e| e.from == "proj:p1" || e.to == "proj:p1")
    );
    assert_eq!(d.neighbors.len(), d.edges.len());
}

#[test]
fn layer_states_report_unsampled_and_empty_sources_honestly() {
    let mut b = Builder::new();
    b.layer(
        Layer::Runtime,
        LayerState::NotSampled,
        None,
        Some("atl.r.notSampled"),
    );
    b.layer(Layer::Knowledge, LayerState::Live, Some(NOW), None);
    b.node(NodeIn::new(
        ids::PC,
        NodeKind::Computer,
        "PC",
        Module::System,
    ));
    let g = b.finish(NOW, 30_000.0);
    let st = |l: Layer| g.layers.iter().find(|x| x.layer == l).unwrap().clone();
    assert_eq!(st(Layer::Runtime).state, LayerState::NotSampled);
    assert_eq!(
        st(Layer::Knowledge).state,
        LayerState::Empty,
        "live source with nothing in it is Empty, not 0 of Live"
    );
    assert_eq!(st(Layer::Hardware).state, LayerState::Live);
    assert_eq!(st(Layer::Ai).state, LayerState::Empty);
}

/// Phase 19: the personal layer — its own layer, category labels, a withdrawn evidence target leaves no edge,
/// and a layer filter can hide it.
#[test]
fn personal_layer_is_separate_hideable_and_keeps_no_dangling_evidence() {
    use Module::*;
    let mut b = Builder::new();
    sample(&mut b);
    let p = ids::project("p1");
    b.node(NodeIn::new(
        ids::PROFILE,
        NodeKind::Profile,
        "",
        Intelligence,
    ));
    let m1 = ids::personal_memory("mm1");
    let m2 = ids::personal_memory("mm2");
    b.node(NodeIn::new(&m1, NodeKind::Decision, "", Intelligence).project(Some("p1")));
    b.node(NodeIn::new(&m2, NodeKind::Preference, "", Intelligence));
    b.edge(EdgeIn::new(
        Rel::Remembers,
        &p,
        &m1,
        Evidence::Declared,
        Intelligence,
        "x",
    ));
    b.edge(EdgeIn::new(
        Rel::Prefers,
        ids::PROFILE,
        &m2,
        Evidence::Declared,
        Intelligence,
        "x",
    ));
    // evidence pointing at a document that is no longer in the graph (source withdrawn)
    b.edge(EdgeIn::new(
        Rel::EvidencedBy,
        &m1,
        ids::document(999),
        Evidence::Declared,
        Intelligence,
        "x",
    ));
    let g = ids::goal("g1");
    b.node(NodeIn::new(&g, NodeKind::Goal, "", Intelligence));
    b.node(NodeIn::new(
        ids::milestone("g1", 0),
        NodeKind::Milestone,
        "1",
        Intelligence,
    ));
    b.edge(EdgeIn::new(
        Rel::Pursues,
        &p,
        &g,
        Evidence::Declared,
        Intelligence,
        "x",
    ));
    b.edge(EdgeIn::new(
        Rel::Step,
        &g,
        ids::milestone("g1", 0),
        Evidence::Declared,
        Intelligence,
        "x",
    ));
    for id in [
        ids::PROFILE.to_owned(),
        m1.clone(),
        g.clone(),
        ids::milestone("g1", 0),
    ] {
        assert!(ids::valid(&id), "{id}");
    }
    let graph = b.finish(NOW, 30_000.0);
    assert!(
        graph
            .nodes
            .values()
            .filter(|n| n.module == Intelligence)
            .all(|n| n.layer == Layer::Personal)
    );
    assert!(
        !graph.edges.iter().any(|e| e.rel == Rel::EvidencedBy),
        "dangling evidence dropped"
    );
    assert!(
        graph
            .edges
            .iter()
            .any(|e| e.rel == Rel::Remembers && e.from == p)
    );
    let layers: Vec<Layer> = Layer::ALL
        .into_iter()
        .filter(|l| *l != Layer::Personal)
        .collect();
    let v = query::view(&graph, &Query { layers, ..q() }).unwrap();
    assert!(
        v.nodes.iter().all(|n| n.layer != Layer::Personal),
        "the user can hide the layer"
    );
    let v = query::view(
        &graph,
        &Query {
            layers: vec![Layer::Personal],
            ..q()
        },
    )
    .unwrap();
    assert!(v.nodes.iter().any(|n| n.kind == NodeKind::Goal));
    assert!(
        v.layers
            .iter()
            .any(|l| l.layer == Layer::Personal && l.nodes >= 5)
    );
}
