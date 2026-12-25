//! Phase 12 — Unified System Atlas (ADR-0022). `ShellAtlasSource` feeds `s-atlas` from the engines' existing
//! readers only: the System Engine's *cached* frames (nothing is sampled for the Atlas), S's own records
//! (projects, workspaces, storage scans, knowledge index, workflows, runs, Focus sessions) and the AI engine's
//! hook-reported sessions. Names are display text (no paths); prompts, conversations, document text and window
//! titles never enter the graph. Both commands are READ_ONLY.
use std::collections::HashMap;
use std::sync::Arc;

use s_atlas::{
    Atlas, AtlasSource, Builder, Confidence, EdgeIn, Evidence, Layer, LayerState, Module, NodeIn,
    NodeKind, NodeState, QueryError, Rel, ids,
};
use s_core::SError;
use tauri::{AppHandle, Manager, State};

use crate::state::AppState;

fn map(e: QueryError) -> SError {
    match e {
        QueryError::Invalid(f) => SError::invalid("errors.atlas.invalid", f),
        QueryError::NotFound => SError::invalid("errors.atlas.notFound", "id"),
    }
}

fn now_ms() -> f64 {
    s_persistence::now_ms() as f64
}

fn gb(b: f64) -> String {
    if b >= 1_073_741_824.0 {
        format!("{:.1} GB", b / 1_073_741_824.0)
    } else {
        format!("{:.0} MB", b / 1_048_576.0)
    }
}

fn enum_str<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|x| x.as_str().map(str::to_owned))
        .unwrap_or_default()
}

pub struct ShellAtlasSource {
    app: AppHandle,
}

impl ShellAtlasSource {
    pub fn new(app: AppHandle) -> Self {
        ShellAtlasSource { app }
    }
}

/// `pid → start` from the cached process list (process identity = PID + start time).
type Starts = HashMap<u32, (f64, String)>;

impl AtlasSource for ShellAtlasSource {
    fn collect(&self, b: &mut Builder) {
        let Some(st) = self.app.try_state::<AppState>() else {
            return;
        };
        let now = now_ms();
        b.node(
            NodeIn::new(ids::PC, NodeKind::Computer, "PC", Module::System)
                .href("#/system/hardware"),
        );
        let starts = system(&st, b, now);
        let projects = projects(&st, b, &starts);
        workspaces(&st, b, &starts);
        dev_runs(&st, b, &starts);
        visuals(&st, b);
        research(&st, b);
        work_sessions(&st, b);
        storage(&st, b);
        ai(&st, b, &projects);
        ai_tasks(&st, b, &projects);
        knowledge(&st, b);
        automation(&st, b);
        focus(&st, b, now);
        assistant(&st, b);
        control(&st, b);
        personal(&st, b);
    }
}

/// Phase 19 personal layer (ADR-0029): the user's profile, approved memories, decisions and goals — only while
/// Personal Intelligence *and* its Atlas layer are on. Nodes carry a kind and an id, never the memory text or the
/// goal title (labels are categories; the record opens in Personal Intelligence). Sensitive, instruction-like,
/// suggested and disabled records never enter the graph; a change to them drops the cached snapshot at once.
fn personal(st: &AppState, b: &mut Builder) {
    use Module::Intelligence as M;
    let Some(intel) = st.intel() else {
        b.layer(
            Layer::Personal,
            LayerState::Unavailable,
            None,
            Some("atl.reason.personalNoDb"),
        );
        return;
    };
    let s = intel.settings();
    if !s.enabled || !s.atlas {
        b.layer(
            Layer::Personal,
            LayerState::NotSampled,
            None,
            Some("atl.reason.personalOff"),
        );
        return;
    }
    let g = intel.personal_graph();
    b.layer(Layer::Personal, LayerState::Live, None, None);
    b.node(
        NodeIn::new(ids::PROFILE, NodeKind::Profile, "", M)
            .state(NodeState::Idle)
            .href("#/intelligence/profile"),
    );
    for m in &g.memories {
        let id = ids::personal_memory(&m.id);
        let kind = match m.kind {
            "preference" => NodeKind::Preference,
            "decision" => NodeKind::Decision,
            _ => NodeKind::Memory,
        };
        b.node(
            NodeIn::new(&id, kind, "", M)
                .state(NodeState::Idle)
                .project(m.project_id.as_deref())
                .href(format!("#/intelligence/memory/{}", m.id)),
        );
        match (&m.project_id, kind) {
            (Some(p), _) => b.edge(EdgeIn::new(
                Rel::Remembers,
                ids::project(p),
                &id,
                Evidence::Declared,
                M,
                "atl.b.memoryProject",
            )),
            (None, NodeKind::Preference) => b.edge(EdgeIn::new(
                Rel::Prefers,
                ids::PROFILE,
                &id,
                Evidence::Declared,
                M,
                "atl.b.preference",
            )),
            _ => {}
        }
        if let Some((k, rid)) = &m.source {
            let to = match k.as_str() {
                "project" => Some(ids::project(rid)),
                "aiTask" => Some(ids::ai_task(rid)),
                "workspace" => Some(ids::workspace(rid)),
                "automation" => Some(ids::workflow(rid)),
                "knowledge" => match rid.split_once(':') {
                    Some(("doc", n)) => n.parse::<i64>().ok().map(ids::document),
                    Some(("note", n)) => n.parse::<i64>().ok().map(ids::note),
                    _ => None,
                },
                _ => None,
            };
            // dangling targets (a withdrawn source, a removed record) are dropped by the builder
            if let Some(to) = to {
                b.edge(EdgeIn::new(
                    Rel::EvidencedBy,
                    &id,
                    to,
                    Evidence::Declared,
                    M,
                    "atl.b.memoryEvidence",
                ));
            }
        }
    }
    for goal in &g.goals {
        let id = ids::goal(&goal.id);
        b.node(
            NodeIn::new(&id, NodeKind::Goal, "", M)
                .state(if goal.done {
                    NodeState::Idle
                } else {
                    NodeState::Live
                })
                .project(goal.project_id.as_deref())
                .href(format!("#/intelligence/goals/{}", goal.id))
                .fact(
                    "atl.f.milestones",
                    format!(
                        "{}/{}",
                        goal.milestones.iter().filter(|d| **d).count(),
                        goal.milestones.len()
                    ),
                ),
        );
        b.edge(EdgeIn::new(
            Rel::Pursues,
            match &goal.project_id {
                Some(p) => ids::project(p),
                None => ids::PROFILE.to_owned(),
            },
            &id,
            Evidence::Declared,
            M,
            "atl.b.goal",
        ));
        for (i, done) in goal.milestones.iter().enumerate().take(12) {
            let mid = ids::milestone(&goal.id, i);
            b.node(
                NodeIn::new(&mid, NodeKind::Milestone, &format!("{}", i + 1), M)
                    .state(if *done {
                        NodeState::Idle
                    } else {
                        NodeState::Live
                    })
                    .href(format!("#/intelligence/goals/{}", goal.id)),
            );
            b.edge(EdgeIn::new(
                Rel::Step,
                &id,
                mid,
                Evidence::Declared,
                M,
                "atl.b.milestone",
            ));
        }
    }
}

/// Phase 14: what the Windows Control Engine observes — monitors, audio outputs (only while the audio service
/// already runs; the Atlas never starts it) and paired / attached devices. Names are display text only; raw
/// device ids never enter the graph.
fn control(st: &AppState, b: &mut Builder) {
    use Module::System as M;
    for m in s_window::monitors() {
        let id = ids::monitor(&m.key);
        b.node(
            NodeIn::new(
                &id,
                NodeKind::Monitor,
                &format!("Monitor {}", m.index + 1),
                M,
            )
            .href("#/control/display")
            .fact("atl.f.resolution", format!("{}×{}", m.bounds.w, m.bounds.h)),
        );
        b.edge(EdgeIn::new(
            Rel::Has,
            ids::PC,
            &id,
            Evidence::Observed,
            M,
            "atl.b.displayConfig",
        ));
    }
    let a = st.desktop.desk.audio();
    if a.availability == s_desk::Avail::Available {
        for o in &a.outputs {
            let id = format!("aud:{}", ids::part(&o.name));
            b.node(NodeIn::new(&id, NodeKind::Hardware, &o.name, M).href("#/control/audio"));
            b.edge(EdgeIn::new(
                Rel::Has,
                ids::PC,
                &id,
                Evidence::Observed,
                M,
                "atl.b.audioEndpoint",
            ));
        }
    }
    for d in st.control.engine.os().devices().list.iter().take(24) {
        let id = format!("dev:{}", ids::part(&d.id));
        b.node(NodeIn::new(&id, NodeKind::Hardware, &d.name, M).href("#/control/devices"));
        b.edge(EdgeIn::new(
            Rel::Has,
            ids::PC,
            &id,
            Evidence::Observed,
            M,
            "atl.b.deviceNode",
        ));
    }
}

fn system(st: &AppState, b: &mut Builder, now: f64) -> Starts {
    use Module::System as M;
    let f = st.system.cached_frames();
    // hardware
    match &f.inventory {
        Some(inv) => {
            b.layer(Layer::Hardware, LayerState::Live, Some(inv.at), None);
            let pc_name = inv
                .computer
                .model
                .clone()
                .or(inv.computer.manufacturer.clone())
                .unwrap_or_else(|| "PC".into());
            b.node(NodeIn::new(ids::PC, NodeKind::Computer, &pc_name, M).at(Some(inv.at)));
            let at = Some(inv.at);
            if let Some(m) = &inv.cpu.model {
                b.node(
                    NodeIn::new(ids::cpu(), NodeKind::Hardware, m, M)
                        .at(at)
                        .href("#/system/hardware/cpu")
                        .fact(
                            "atl.f.cores",
                            inv.cpu
                                .physical_cores
                                .map(|c| c.to_string())
                                .unwrap_or_default(),
                        )
                        .fact("atl.f.threads", inv.cpu.logical.to_string()),
                );
                b.edge(
                    EdgeIn::new(
                        Rel::Has,
                        ids::PC,
                        ids::cpu(),
                        Evidence::Observed,
                        M,
                        "atl.b.inventory",
                    )
                    .at(at),
                );
            }
            let total: f64 = inv.memory.modules.iter().map(|m| m.capacity_bytes).sum();
            if total > 0.0 {
                b.node(
                    NodeIn::new(ids::memory(), NodeKind::Hardware, "RAM", M)
                        .at(at)
                        .href("#/system/hardware/ram")
                        .fact("atl.f.capacity", gb(total))
                        .fact("atl.f.modules", inv.memory.modules.len().to_string()),
                );
                b.edge(
                    EdgeIn::new(
                        Rel::Has,
                        ids::PC,
                        ids::memory(),
                        Evidence::Observed,
                        M,
                        "atl.b.inventory",
                    )
                    .at(at),
                );
            }
            for (i, g) in inv.gpus.iter().enumerate() {
                let id = ids::gpu(i, &g.id);
                b.node(
                    NodeIn::new(&id, NodeKind::Hardware, &g.name, M)
                        .at(at)
                        .href("#/system/hardware/gpu")
                        .fact(
                            "atl.f.vram",
                            if g.dedicated_bytes > 0.0 {
                                gb(g.dedicated_bytes)
                            } else {
                                String::new()
                            },
                        ),
                );
                b.edge(
                    EdgeIn::new(
                        Rel::Has,
                        ids::PC,
                        id,
                        Evidence::Observed,
                        M,
                        "atl.b.inventory",
                    )
                    .at(at),
                );
            }
            for d in &inv.disks {
                let id = ids::disk(d.index);
                b.node(
                    NodeIn::new(
                        &id,
                        NodeKind::Hardware,
                        d.model.as_deref().unwrap_or("Disk"),
                        M,
                    )
                    .at(at)
                    .href("#/system/hardware/ssd")
                    .fact("atl.f.capacity", d.size_bytes.map(gb).unwrap_or_default())
                    .fact("atl.f.bus", d.bus.clone()),
                );
                b.edge(
                    EdgeIn::new(
                        Rel::Has,
                        ids::PC,
                        &id,
                        Evidence::Observed,
                        M,
                        "atl.b.inventory",
                    )
                    .at(at),
                );
            }
        }
        None => b.layer(
            Layer::Hardware,
            LayerState::NotSampled,
            None,
            Some("atl.r.notSampled"),
        ),
    }
    if let Some(d) = &f.disk {
        for v in d.volumes.iter().filter(|v| v.kind == "fixed") {
            let Some(id) = ids::volume(&v.root) else {
                continue;
            };
            let name = match &v.label {
                Some(l) if !l.is_empty() => format!("{} {l}", v.root.trim_end_matches('\\')),
                _ => v.root.trim_end_matches('\\').to_owned(),
            };
            b.node(
                NodeIn::new(&id, NodeKind::Volume, &name, M)
                    .at(f.disk_at)
                    .href("#/storage")
                    .fact("atl.f.fs", v.fs.clone().unwrap_or_default()),
            );
            b.edge(
                EdgeIn::new(
                    Rel::Has,
                    ids::PC,
                    &id,
                    Evidence::Observed,
                    M,
                    "atl.b.volumes",
                )
                .at(f.disk_at),
            );
            if let Some(i) = v.disk_index {
                b.edge(
                    EdgeIn::new(
                        Rel::Has,
                        ids::disk(i),
                        &id,
                        Evidence::Observed,
                        M,
                        "atl.b.volumes",
                    )
                    .at(f.disk_at),
                );
            }
        }
    }
    if let Some(n) = &f.network {
        for a in &n.adapters {
            let id = ids::adapter(&a.id);
            b.node(
                NodeIn::new(&id, NodeKind::Adapter, &a.name, M)
                    .at(f.network_at)
                    .href("#/system/network")
                    .state(if a.connected {
                        NodeState::Live
                    } else {
                        NodeState::Idle
                    })
                    .fact("atl.f.kind", enum_str(&a.kind)),
            );
            b.edge(
                EdgeIn::new(
                    Rel::Has,
                    ids::PC,
                    id,
                    Evidence::Observed,
                    M,
                    "atl.b.adapters",
                )
                .at(f.network_at),
            );
        }
    }
    // runtime: only processes that take part in a verifiable relation are drawn (the full list is the System screen)
    let mut starts: Starts = HashMap::new();
    let procs_ok = f
        .processes
        .as_ref()
        .filter(|p| p.status == s_core::MetricStatus::Available);
    match procs_ok {
        Some(p) => {
            b.layer(Layer::Runtime, LayerState::Live, Some(p.at), None);
            for r in &p.procs {
                starts.insert(r.pid, (r.start, r.name.clone()));
            }
        }
        None => b.layer(
            Layer::Runtime,
            LayerState::NotSampled,
            None,
            Some("atl.r.notSampled"),
        ),
    }
    let proc_at = procs_ok.map(|p| p.at);
    let add_proc = |b: &mut Builder, pid: u32| -> Option<String> {
        let (start, name) = starts.get(&pid)?;
        let id = ids::process(pid, *start);
        b.node(
            NodeIn::new(&id, NodeKind::Process, &format!("{name} · {pid}"), M)
                .at(proc_at)
                .href(format!("#/system/processes/{pid}"))
                .fact("atl.f.pid", pid.to_string()),
        );
        Some(id)
    };
    if let Some(pf) = f
        .ports
        .as_ref()
        .filter(|p| p.status == s_core::MetricStatus::Available)
    {
        for p in pf
            .ports
            .iter()
            .filter(|p| p.proto == "tcp" && p.state == "listen")
        {
            let pid_ = ids::port("tcp", p.port);
            b.node(
                NodeIn::new(&pid_, NodeKind::Port, &format!(":{}", p.port), M)
                    .at(Some(pf.at))
                    .href(format!("#/system/ports/{}", p.port))
                    .fact("atl.f.bind", p.bind.clone()),
            );
            if let Some(proc_id) = add_proc(b, p.pid) {
                b.edge(
                    EdgeIn::new(
                        Rel::Listens,
                        proc_id,
                        pid_,
                        Evidence::Observed,
                        M,
                        "atl.b.ownerPid",
                    )
                    .at(Some(pf.at)),
                );
            }
        }
    }
    if let Some(sf) = &f.services {
        for s in sf
            .services
            .iter()
            .filter(|s| s.state == "running" && s.category == "application")
        {
            let Some(pid) = s.pid else { continue };
            let id = ids::service(&s.name);
            b.node(
                NodeIn::new(&id, NodeKind::Service, &s.display, M)
                    .at(Some(sf.at))
                    .href("#/system/services")
                    .fact("atl.f.start", s.start.clone()),
            );
            if let Some(proc_id) = add_proc(b, pid) {
                b.edge(
                    EdgeIn::new(
                        Rel::RunsAs,
                        id,
                        proc_id,
                        Evidence::Observed,
                        M,
                        "atl.b.scmPid",
                    )
                    .at(Some(sf.at)),
                );
            }
        }
    }
    if let Some(df) = f.docker.as_ref().filter(|d| d.state == "running") {
        for c in &df.containers {
            let id = ids::container(&c.id);
            b.node(
                NodeIn::new(&id, NodeKind::Container, &c.name, M)
                    .at(Some(df.at))
                    .href("#/system/docker")
                    .state(if c.state == "running" {
                        NodeState::Live
                    } else {
                        NodeState::Idle
                    })
                    .fact("atl.f.image", c.image.clone()),
            );
            for pm in c
                .ports
                .iter()
                .filter_map(|x| x.public.map(|p| (p, x.proto.clone())))
            {
                let pid_ = ids::port(&pm.1, pm.0);
                b.node(
                    NodeIn::new(&pid_, NodeKind::Port, &format!(":{}", pm.0), M)
                        .at(Some(df.at))
                        .href(format!("#/system/ports/{}", pm.0)),
                );
                b.edge(
                    EdgeIn::new(
                        Rel::Publishes,
                        &id,
                        pid_,
                        Evidence::Observed,
                        M,
                        "atl.b.dockerPorts",
                    )
                    .at(Some(df.at)),
                );
            }
        }
    }
    if let Some(w) = f.wsl.as_ref().filter(|w| w.state == "available") {
        for d in &w.distros {
            let id = ids::wsl(&d.name);
            b.node(
                NodeIn::new(&id, NodeKind::Wsl, &d.name, M)
                    .at(Some(w.at))
                    .href("#/system/wsl")
                    .state(match d.running {
                        Some(true) => NodeState::Live,
                        Some(false) => NodeState::Idle,
                        None => NodeState::Idle,
                    })
                    .fact(
                        "atl.f.version",
                        d.version.map(|v| format!("WSL {v}")).unwrap_or_default(),
                    ),
            );
            b.edge(
                EdgeIn::new(
                    Rel::Has,
                    ids::PC,
                    id,
                    Evidence::Observed,
                    M,
                    "atl.b.wslList",
                )
                .at(Some(w.at)),
            );
        }
    }
    let _ = now;
    starts
}

/// Registered, visible projects (id → name).
fn projects(st: &AppState, b: &mut Builder, starts: &Starts) -> HashMap<String, String> {
    use Module::Projects as M;
    let mut out = HashMap::new();
    let Ok(list) = st.projects.list() else {
        b.layer(
            Layer::Projects,
            LayerState::Unavailable,
            None,
            Some("atl.r.unavailable"),
        );
        return out;
    };
    b.layer(Layer::Projects, LayerState::Live, None, None);
    for p in list.iter().filter(|p| !p.hidden) {
        let id = ids::project(&p.id);
        let available = matches!(p.status, s_projects::model::ProjectStatus::Available);
        let mut n = NodeIn::new(&id, NodeKind::Project, &p.name, M)
            .state(if available {
                NodeState::Live
            } else {
                NodeState::Unavailable
            })
            .at(Some(p.last_scan))
            .project(Some(&p.id))
            .href(format!("#/projects/{}", p.id))
            .fact(
                "atl.f.languages",
                p.languages
                    .iter()
                    .take(4)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", "),
            )
            .fact(
                "atl.f.techs",
                p.techs
                    .iter()
                    .take(4)
                    .map(enum_str)
                    .collect::<Vec<_>>()
                    .join(", "),
            );
        if p.archived {
            n = n.state(NodeState::Idle);
        }
        b.node(n);
        out.insert(p.id.clone(), p.name.clone());
        // the registered folder's volume (declared by the user's root; the path itself never enters the graph)
        if let Some(v) = ids::volume(&p.path) {
            if !b.has(&v) {
                b.node(
                    NodeIn::new(&v, NodeKind::Volume, &v[4..], Module::Storage)
                        .state(NodeState::Idle)
                        .href("#/storage"),
                );
            }
            b.edge(EdgeIn::new(
                Rel::OnVolume,
                &id,
                v,
                Evidence::Declared,
                M,
                "atl.b.projectRoot",
            ));
        }
    }
    // verified runtime: the projects engine's evidence rules (program inside the folder, Compose labels)
    let snap = st.system.runtime_snapshot();
    if snap.procs.is_some()
        && let Ok(rows) = st
            .projects
            .runtime_all(&snap, &s_system::win::procs::image_path)
    {
        let ctr_ids: HashMap<String, String> = snap
            .containers
            .iter()
            .flatten()
            .map(|c| (c.name.clone(), c.id.clone()))
            .collect();
        for (pid, rt) in rows.iter().filter(|(p, _)| out.contains_key(p)) {
            let proj = ids::project(pid);
            let conf = |c: &s_projects::model::Confidence| match c {
                s_projects::model::Confidence::Verified => {
                    (Evidence::Observed, Confidence::Certain)
                }
                s_projects::model::Confidence::Probable => {
                    (Evidence::Inferred, Confidence::Probable)
                }
                s_projects::model::Confidence::Unknown => (Evidence::Inferred, Confidence::Unknown),
            };
            for p in &rt.processes {
                let Some((start, name)) = starts.get(&p.pid) else {
                    continue;
                };
                if (*start - p.start).abs() > 1.0 {
                    continue; // PID reused since the snapshot
                }
                let id = ids::process(p.pid, *start);
                b.node(
                    NodeIn::new(
                        &id,
                        NodeKind::Process,
                        &format!("{name} · {}", p.pid),
                        Module::System,
                    )
                    .at(Some(rt.at))
                    .project(Some(pid))
                    .href(format!("#/system/processes/{}", p.pid)),
                );
                let (ev, c) = conf(&p.confidence);
                b.edge(
                    EdgeIn::new(Rel::Runs, &proj, id, ev, M, "atl.b.projectRuntime")
                        .confidence(c)
                        .at(Some(rt.at)),
                );
            }
            for p in &rt.ports {
                let id = ids::port(&p.proto, p.port);
                b.node(
                    NodeIn::new(&id, NodeKind::Port, &format!(":{}", p.port), Module::System)
                        .at(Some(rt.at))
                        .project(Some(pid))
                        .href(format!("#/system/ports/{}", p.port)),
                );
                let (ev, c) = conf(&p.confidence);
                b.edge(
                    EdgeIn::new(Rel::Runs, &proj, id, ev, M, "atl.b.projectRuntime")
                        .confidence(c)
                        .at(Some(rt.at)),
                );
            }
            for c in &rt.containers {
                let Some(cid) = ctr_ids.get(&c.name) else {
                    continue;
                };
                let (ev, cf) = conf(&c.confidence);
                b.edge(
                    EdgeIn::new(
                        Rel::Runs,
                        &proj,
                        ids::container(cid),
                        ev,
                        M,
                        "atl.b.composeLabel",
                    )
                    .confidence(cf)
                    .at(Some(rt.at)),
                );
            }
        }
    }
    out
}

fn workspaces(st: &AppState, b: &mut Builder, starts: &Starts) {
    use Module::Workspaces as M;
    let Ok(list) = st.workspaces.list() else {
        b.layer(
            Layer::Workspace,
            LayerState::Unavailable,
            None,
            Some("atl.r.unavailable"),
        );
        return;
    };
    b.layer(Layer::Workspace, LayerState::Live, None, None);
    let labels: HashMap<String, String> = st
        .workspaces
        .registry()
        .infos(None)
        .into_iter()
        .map(|a| (a.app.key(), a.label))
        .collect();
    let label = |k: &str| {
        labels
            .get(k)
            .cloned()
            .unwrap_or_else(|| k.trim_start_matches("k:").to_owned())
    };
    for w in &list {
        let id = ids::workspace(&w.id);
        let live = w.current || !matches!(w.state, s_workspaces::model::WsState::Idle);
        b.node(
            NodeIn::new(&id, NodeKind::Workspace, &w.name, M)
                .state(if w.archived {
                    NodeState::Idle
                } else if live {
                    NodeState::Live
                } else {
                    NodeState::Idle
                })
                .at(w.last_activated)
                .project(w.project.as_ref().map(|p| p.id.as_str()))
                .href(format!("#/workspaces/{}/{}", w.category.as_str(), w.id))
                .fact("atl.f.room", w.category.as_str()),
        );
        if let Some(p) = &w.project {
            b.edge(EdgeIn::new(
                Rel::Workspace,
                ids::project(&p.id),
                &id,
                Evidence::Declared,
                M,
                "atl.b.wsRecord",
            ));
        }
        for a in w.spec.iter().flat_map(|s| s.apps.iter()) {
            let k = a.app.key();
            let app = ids::application(&k);
            b.node(
                NodeIn::new(&app, NodeKind::Application, &label(&k), M)
                    .state(NodeState::Idle)
                    .href("#/workspaces"),
            );
            b.edge(EdgeIn::new(
                Rel::Opens,
                &id,
                &app,
                Evidence::Declared,
                M,
                "atl.b.wsDefinition",
            ));
            if let Some(slot) = &a.slot {
                let mon = ids::monitor(&slot.monitor.key);
                b.node(
                    NodeIn::new(
                        &mon,
                        NodeKind::Monitor,
                        &format!("Monitor {}", slot.monitor.index + 1),
                        M,
                    )
                    .state(NodeState::Idle)
                    .fact("atl.f.primary", if slot.monitor.primary { "✓" } else { "" }),
                );
                b.edge(EdgeIn::new(
                    Rel::Places,
                    &id,
                    mon,
                    Evidence::Declared,
                    M,
                    "atl.b.wsSlot",
                ));
            }
        }
    }
    // application → process only from a window S verified right now (no titles are read into the graph)
    let at = Some(now_ms());
    for w in st.workspaces.windows() {
        let (Some(app), Some((start, name))) = (w.app.as_ref(), starts.get(&w.pid)) else {
            continue;
        };
        let aid = ids::application(&app.key());
        if !b.has(&aid) {
            b.node(
                NodeIn::new(
                    &aid,
                    NodeKind::Application,
                    w.app_label.as_deref().unwrap_or(&label(&app.key())),
                    M,
                )
                .href("#/workspaces"),
            );
        } else {
            b.node(NodeIn::new(&aid, NodeKind::Application, "", M).state(NodeState::Live));
        }
        let pid = ids::process(w.pid, *start);
        b.node(
            NodeIn::new(
                &pid,
                NodeKind::Process,
                &format!("{name} · {}", w.pid),
                Module::System,
            )
            .at(at)
            .href(format!("#/system/processes/{}", w.pid)),
        );
        b.edge(
            EdgeIn::new(
                Rel::Window,
                aid,
                pid,
                Evidence::Observed,
                M,
                "atl.b.openWindow",
            )
            .at(at),
        );
    }
}

/// Phase 23: analyses the user kept (history is off by default) and what the user linked them to. Nodes carry the kind of
/// analysis, never its picture, text or answer.
fn visuals(st: &AppState, b: &mut Builder) {
    use Module::Vision as M;
    if !st.modules.usable("vision") {
        return;
    }
    for r in st.vision.engine.records().into_iter().take(60) {
        let project = r.project_id.filter(|p| st.projects.get(p).is_ok());
        let note = r
            .note_id
            .and_then(|n| n.parse::<i64>().ok())
            .filter(|n| st.knowledge.note(*n).is_ok());
        let task = r.task_id.filter(|t| st.orch.task(t).is_some());
        if project.is_none() && note.is_none() && task.is_none() {
            continue;
        }
        let id = ids::visual(&r.id);
        let kind = r.analysis.map_or_else(|| "text".into(), |a| enum_str(&a));
        b.node(
            NodeIn::new(&id, NodeKind::Visual, &kind, M)
                .at(Some(r.at))
                .project(project.as_deref())
                .href("#/vision/history"),
        );
        let mut edge = |rel, from: String, to: String| {
            b.edge(
                EdgeIn::new(rel, from, to, Evidence::Declared, M, "atl.b.visual").at(Some(r.at)),
            );
        };
        if let Some(p) = &project {
            edge(Rel::Analysed, ids::project(p), id.clone());
        }
        if let Some(n) = note {
            edge(Rel::SavedAs, id.clone(), ids::note(n));
        }
        if let Some(t) = &task {
            edge(Rel::Drafted, id.clone(), ids::ai_task(t));
        }
    }
}

/// Phase 25: research collections, the research the user kept and the sources each one READ (opened or provided).
/// Only what S's research records hold; titles and hosts, never a question's answer, a page text or a query string.
/// Bounded: 40 collections, 60 research summaries, sources of the 10 most recent only.
fn research(st: &AppState, b: &mut Builder) {
    use Module::Research as M;
    if !st.modules.usable("research") {
        return;
    }
    let e = &st.research.engine;
    for c in e.collections().into_iter().take(40) {
        let id = ids::research_collection(&c.id);
        let project = c.project_id.filter(|p| st.projects.get(p).is_ok());
        b.node(
            NodeIn::new(&id, NodeKind::ResearchCollection, &c.title, M)
                .at(Some(c.updated_at))
                .project(project.as_deref())
                .href("#/research/collections"),
        );
        if let Some(p) = project {
            b.edge(
                EdgeIn::new(
                    Rel::Researches,
                    ids::project(&p),
                    id,
                    Evidence::Declared,
                    M,
                    "atl.b.research",
                )
                .at(Some(c.updated_at)),
            );
        }
    }
    let page = e.list(Default::default(), 0, 60);
    for (i, s) in page.items.iter().enumerate() {
        let id = ids::research_session(&s.id);
        let project = s.project_id.clone().filter(|p| st.projects.get(p).is_ok());
        b.node(
            NodeIn::new(&id, NodeKind::ResearchSession, &s.title, M)
                .at(Some(s.updated_at))
                .project(project.as_deref())
                .href(format!("#/research/session/{}", s.id))
                .fact("atl.f.sources", format!("{} / {}", s.read, s.sources)),
        );
        if let Some(p) = &project {
            b.edge(
                EdgeIn::new(
                    Rel::Researches,
                    ids::project(p),
                    id.clone(),
                    Evidence::Declared,
                    M,
                    "atl.b.research",
                )
                .at(Some(s.updated_at)),
            );
        }
        if let Some(c) = &s.collection_id {
            b.edge(
                EdgeIn::new(
                    Rel::Collects,
                    ids::research_collection(c),
                    id.clone(),
                    Evidence::Declared,
                    M,
                    "atl.b.research",
                )
                .at(Some(s.updated_at)),
            );
        }
        if i >= 10 {
            continue;
        }
        let Ok(full) = e.session(&s.id) else { continue };
        if let Some(n) = full
            .note_id
            .as_deref()
            .and_then(|n| n.parse::<i64>().ok())
            .filter(|n| st.knowledge.note(*n).is_ok())
        {
            b.edge(
                EdgeIn::new(
                    Rel::SavedAs,
                    id.clone(),
                    ids::note(n),
                    Evidence::Declared,
                    M,
                    "atl.b.research",
                )
                .at(Some(s.updated_at)),
            );
        }
        for src in full.sources.iter().filter(|x| x.access.read()).take(8) {
            let sid = ids::research_source(&s.id, &src.id);
            let label = if src.title.is_empty() {
                s_research::urls::host_of(&src.url)
            } else {
                src.title.clone()
            };
            let mut n = NodeIn::new(&sid, NodeKind::ResearchSource, &label, M)
                .at(src.retrieved_at)
                .href(format!("#/research/sources/{}", s.id))
                .fact("atl.f.host", s_research::urls::host_of(&src.url));
            if let Some(v) = src.venue.as_ref().or(src.publisher.as_ref()) {
                n = n.fact("atl.f.publication", v.clone());
            }
            b.node(n);
            b.edge(
                EdgeIn::new(
                    Rel::Cites,
                    id.clone(),
                    sid,
                    Evidence::Declared,
                    M,
                    "atl.b.research",
                )
                .at(src.retrieved_at),
            );
        }
    }
}

/// Phase 26: saved work sessions, their project and the S records they refer to. Name and counts only; never an
/// address, a note or a window place. Bounded: 40 sessions.
fn work_sessions(st: &AppState, b: &mut Builder) {
    use Module::Sessions as M;
    if !st.modules.usable("sessions") || !st.session.engine.settings().atlas {
        return;
    }
    let e = &st.session.engine;
    let edge = |b: &mut Builder, from: String, to: String, at: f64| {
        b.edge(
            EdgeIn::new(
                Rel::Resumes,
                from,
                to,
                Evidence::Declared,
                M,
                "atl.b.session",
            )
            .at(Some(at)),
        );
    };
    for s in e
        .list()
        .unwrap_or_default()
        .into_iter()
        .filter(|s| !s.archived && !s.template && !s.damaged)
        .take(40)
    {
        let id = ids::work_session(&s.id);
        let project = s.project_id.clone().filter(|p| st.projects.get(p).is_ok());
        b.node(
            NodeIn::new(&id, NodeKind::WorkSession, &s.name, M)
                .at(Some(s.updated_at))
                .project(project.as_deref())
                .href(format!("#/sessions/session/{}", s.id))
                .fact("atl.f.sesItems", s.resources.to_string()),
        );
        if let Some(p) = &project {
            edge(b, ids::project(p), id.clone(), s.updated_at);
        }
        let Ok(s_session::model::Full { doc: Some(d), .. }) = e.get(&s.id) else {
            continue;
        };
        if let Some(w) = d.workspace_id.filter(|w| st.workspaces.get(w).is_ok()) {
            edge(b, id.clone(), ids::workspace(&w), s.updated_at);
        }
        for a in d.ai.iter().filter(|a| st.orch.task(&a.id).is_some()) {
            edge(b, id.clone(), ids::ai_task(&a.id), s.updated_at);
        }
        for k in &d.knowledge {
            if k.kind == s_session::model::KnowKind::Note && st.knowledge.note(k.id as i64).is_ok()
            {
                edge(b, id.clone(), ids::note(k.id as i64), s.updated_at);
            }
        }
        if st.modules.usable("research") {
            let cols = st.research.engine.collections();
            for r in &d.research {
                use s_session::model::ResKind;
                match r.kind {
                    ResKind::Session if st.research.engine.session(&r.id).is_ok() => {
                        edge(b, id.clone(), ids::research_session(&r.id), s.updated_at)
                    }
                    ResKind::Collection if cols.iter().any(|c| c.id == r.id) => {
                        edge(b, id.clone(), ids::research_collection(&r.id), s.updated_at)
                    }
                    _ => {}
                }
            }
        }
    }
}

/// Phase 22: processes of a run profile S itself started belong to that profile's project (S owns the process tree).
/// Only processes the system snapshot already knows; nothing new is collected.
fn dev_runs(st: &AppState, b: &mut Builder, starts: &Starts) {
    if !st.modules.usable("developer") {
        return;
    }
    for o in st.developer.owned() {
        let Some(project) = o.project_id.filter(|p| st.projects.get(p).is_ok()) else {
            continue;
        };
        for pid in o.pids.into_iter().take(20) {
            let Some((start, name)) = starts.get(&pid) else {
                continue;
            };
            let id = ids::process(pid, *start);
            b.node(
                NodeIn::new(
                    &id,
                    NodeKind::Process,
                    &format!("{name} · {pid}"),
                    Module::System,
                )
                .project(Some(&project))
                .href("#/developer/runs"),
            );
            b.edge(
                EdgeIn::new(
                    Rel::Runs,
                    ids::project(&project),
                    id,
                    Evidence::Observed,
                    Module::Projects,
                    "atl.b.devRun",
                )
                .confidence(Confidence::Certain),
            );
        }
    }
}

fn storage(st: &AppState, b: &mut Builder) {
    use Module::Storage as M;
    let Some(Ok(rows)) = st.storage().map(|s| s.project_storage()) else {
        return;
    };
    for r in rows {
        let id = ids::storage_summary(&r.project.id);
        let size = r.total.allocated.unwrap_or(r.total.logical);
        b.node(
            NodeIn::new(&id, NodeKind::StorageSummary, &gb(size), M)
                .at(Some(r.measured_at))
                .state(NodeState::Idle)
                .project(Some(&r.project.id))
                .href("#/storage")
                .fact("atl.f.measured", gb(size)),
        );
        b.edge(
            EdgeIn::new(
                Rel::Measured,
                ids::project(&r.project.id),
                id,
                Evidence::Declared,
                M,
                "atl.b.storageScan",
            )
            .at(Some(r.measured_at)),
        );
    }
}

fn ai(st: &AppState, b: &mut Builder, projects: &HashMap<String, String>) {
    use Module::Ai as M;
    let procs = st.system.runtime_snapshot().procs.map(|v| {
        v.into_iter()
            .map(|p| s_ai::detect::ProcSample {
                pid: p.pid,
                name: p.name,
                cpu: p.cpu,
                memory: p.private_ws,
            })
            .collect::<Vec<_>>()
    });
    let Ok(o) = st.ai.overview(procs.as_deref()) else {
        b.layer(
            Layer::Ai,
            LayerState::Unavailable,
            None,
            Some("atl.r.unavailable"),
        );
        return;
    };
    b.layer(Layer::Ai, LayerState::Live, Some(o.at), None);
    use s_ai::model::{AiConnection, AiInstallState, AiSessionState as S};
    for p in &o.providers {
        let id = ids::ai_provider(&enum_str(&p.id));
        let state = match (&p.install, &p.connection) {
            (AiInstallState::NotInstalled, _) => NodeState::Unavailable,
            (_, AiConnection::Connected) => NodeState::Live,
            _ => NodeState::Idle,
        };
        b.node(
            NodeIn::new(&id, NodeKind::AiProvider, &p.name, M)
                .state(state)
                .at(Some(p.verified_at))
                .href("#/ai/providers")
                .fact("atl.f.install", enum_str(&p.install))
                .fact("atl.f.connection", enum_str(&p.connection))
                .fact("atl.f.version", p.version.clone().unwrap_or_default()),
        );
    }
    let week = now_ms() - 7.0 * 86_400_000.0;
    for s in o
        .sessions
        .iter()
        .filter(|s| s.ended_at.is_none() || s.last_event > week)
        .take(200)
    {
        let id = ids::ai_session(&s.id);
        let state = match s.state {
            S::Working | S::WaitingForUser | S::Testing | S::Ready | S::Detected => NodeState::Live,
            S::Completed | S::Failed => NodeState::Idle,
            S::Stale => NodeState::Stale,
            S::Disconnected | S::Unknown => NodeState::Unavailable,
        };
        let provider = enum_str(&s.provider);
        let short: String =
            s.id.chars()
                .rev()
                .take(6)
                .collect::<String>()
                .chars()
                .rev()
                .collect();
        b.node(
            NodeIn::new(
                &id,
                NodeKind::AiSession,
                &format!("{provider} · {short}"),
                M,
            )
            .state(state)
            .at(Some(s.last_event))
            .project(s.project_id.as_deref())
            .href(format!("#/ai/office/{}", s.id))
            .fact("atl.f.state", enum_str(&s.state))
            .fact("atl.f.events", s.events.to_string()),
        );
        b.edge(
            EdgeIn::new(
                Rel::Session,
                ids::ai_provider(&provider),
                &id,
                Evidence::Observed,
                M,
                "atl.b.hookEvents",
            )
            .at(Some(s.last_event)),
        );
        if let Some(p) = s
            .project_id
            .as_deref()
            .filter(|p| projects.contains_key(*p))
        {
            b.edge(
                EdgeIn::new(
                    Rel::WorksOn,
                    &id,
                    ids::project(p),
                    Evidence::Observed,
                    M,
                    "atl.b.hookCwd",
                )
                .at(Some(s.last_event)),
            );
        }
        if let Some(d) = &s.dept {
            let dn = enum_str(d);
            let did = ids::department(&dn);
            b.node(
                NodeIn::new(&did, NodeKind::Department, &dn, M)
                    .state(NodeState::Idle)
                    .href("#/ai/office"),
            );
            b.edge(EdgeIn::new(
                Rel::Assigned,
                &id,
                did,
                Evidence::Declared,
                M,
                "atl.b.userDept",
            ));
        }
    }
}

/// Phase 15: S-orchestrated AI tasks (engine state; titles only). Project → Task → Provider / Department, and
/// approved dependencies. Nothing is read from the provider or the task folders.
fn ai_tasks(st: &AppState, b: &mut Builder, projects: &HashMap<String, String>) {
    use Module::Ai as M;
    use s_orchestrator::TaskState as T;
    let week = now_ms() - 7.0 * 86_400_000.0;
    let tasks = st.orch.overview().tasks;
    let shown: Vec<_> = tasks
        .iter()
        .filter(|t| !t.state.finished() || t.updated_at > week)
        .take(200)
        .collect();
    for t in &shown {
        let id = ids::ai_task(&t.id);
        let state = match t.state {
            T::Running
            | T::Starting
            | T::PreparingWorkspace
            | T::WaitingForUser
            | T::Queued
            | T::WaitingForDependency
            | T::AwaitingApproval => NodeState::Live,
            T::Draft | T::Completed | T::Cancelled => NodeState::Idle,
            T::Failed | T::Interrupted => NodeState::Stale,
            T::Unknown => NodeState::Unavailable,
        };
        let provider = enum_str(&t.provider);
        b.node(
            NodeIn::new(&id, NodeKind::AiTask, &t.title, M)
                .state(state)
                .at(Some(t.updated_at))
                .project(t.project_id.as_deref())
                .href(format!("#/ai/tasks/{}", t.id))
                .fact("atl.f.state", t.state.as_str().to_owned())
                .fact("atl.f.provider", provider.clone()),
        );
        b.edge(
            EdgeIn::new(
                Rel::RunsOn,
                &id,
                ids::ai_provider(&provider),
                Evidence::Declared,
                M,
                "atl.b.taskProvider",
            )
            .at(Some(t.updated_at)),
        );
        if let Some(p) = t
            .project_id
            .as_deref()
            .filter(|p| projects.contains_key(*p))
        {
            b.edge(EdgeIn::new(
                Rel::WorksOn,
                &id,
                ids::project(p),
                Evidence::Declared,
                M,
                "atl.b.taskProject",
            ));
        }
        if let Some(d) = &t.dept {
            let dn = enum_str(d);
            let did = ids::department(&dn);
            b.node(
                NodeIn::new(&did, NodeKind::Department, &dn, M)
                    .state(NodeState::Idle)
                    .href("#/ai/office"),
            );
            b.edge(EdgeIn::new(
                Rel::Assigned,
                &id,
                did,
                Evidence::Declared,
                M,
                "atl.b.taskDept",
            ));
        }
        for dep in &t.deps {
            if shown.iter().any(|o| o.id == dep.task) {
                b.edge(EdgeIn::new(
                    Rel::DependsOn,
                    &id,
                    ids::ai_task(&dep.task),
                    Evidence::Declared,
                    M,
                    "atl.b.taskDep",
                ));
            }
        }
    }
}

fn knowledge(st: &AppState, b: &mut Builder) {
    use Module::Knowledge as M;
    use s_knowledge::model::{GraphNodeKind as K, GraphRel, LinkOrigin};
    // the Knowledge engine's own bounded graph (≤ 600 nodes): only granted, indexed content; labels are titles
    let Ok(g) = st.knowledge.graph(None, 600) else {
        b.layer(
            Layer::Knowledge,
            LayerState::Unavailable,
            None,
            Some("atl.r.unavailable"),
        );
        return;
    };
    b.layer(Layer::Knowledge, LayerState::Live, None, None);
    let mut idmap: HashMap<String, String> = HashMap::new();
    for n in &g.nodes {
        let (kind, id, href) = match (&n.kind, n.ref_id) {
            (K::Document | K::Adr, Some(r)) => (
                NodeKind::Document,
                ids::document(r as i64),
                format!("#/knowledge/documents/{r}"),
            ),
            (K::Note, Some(r)) => (
                NodeKind::Note,
                ids::note(r as i64),
                crate::notes_cmd::note_href(st, r),
            ),
            (K::Project, _) => {
                if let Some(p) = &n.project_id {
                    idmap.insert(n.id.clone(), ids::project(p));
                }
                continue;
            }
            _ => continue,
        };
        b.node(
            NodeIn::new(&id, kind, &n.label, M)
                .project(n.project_id.as_deref())
                .href(href)
                .state(match n.state {
                    Some(s_knowledge::model::DocState::Indexed) | None => NodeState::Live,
                    _ => NodeState::Unavailable,
                }),
        );
        idmap.insert(n.id.clone(), id);
    }
    for e in &g.edges {
        let (Some(a), Some(c)) = (idmap.get(&e.a), idmap.get(&e.b)) else {
            continue;
        };
        let (rel, ev, basis) = match (&e.rel, &e.origin) {
            (GraphRel::Contains, _) if a.starts_with("proj:") => {
                (Rel::Documents, Evidence::Declared, "atl.b.sourceGrant")
            }
            (GraphRel::References, _) => {
                (Rel::References, Evidence::Observed, "atl.b.markdownLink")
            }
            (GraphRel::Links, LinkOrigin::Wiki) => {
                (Rel::Links, Evidence::Declared, "atl.b.wikiLink")
            }
            (GraphRel::Links, _) => (Rel::Links, Evidence::Declared, "atl.b.userLink"),
            _ => continue,
        };
        b.edge(EdgeIn::new(rel, a, c, ev, M, basis));
    }
}

fn automation(st: &AppState, b: &mut Builder) {
    use Module::Automation as M;
    use s_automation::model::NodeKind as AK;
    b.layer(Layer::Automation, LayerState::Live, None, None);
    for s in st.automation.list() {
        let id = ids::workflow(&s.id);
        b.node(
            NodeIn::new(&id, NodeKind::Workflow, &s.name, M)
                .state(if s.damaged {
                    NodeState::Unavailable
                } else if s.enabled {
                    NodeState::Live
                } else {
                    NodeState::Idle
                })
                .at(Some(s.updated_at))
                .href(format!("#/automations/editor/{}", s.id))
                .fact("atl.f.risk", enum_str(&s.max_risk))
                .fact("atl.f.nodes", s.nodes.to_string()),
        );
        for p in &s.projects {
            b.edge(EdgeIn::new(
                Rel::Uses,
                &id,
                ids::project(p),
                Evidence::Declared,
                M,
                "atl.b.wfDefinition",
            ));
        }
        for w in &s.workspaces {
            b.edge(EdgeIn::new(
                Rel::Uses,
                &id,
                ids::workspace(w),
                Evidence::Declared,
                M,
                "atl.b.wfDefinition",
            ));
        }
        if let Ok(wf) = st.automation.get(&s.id) {
            for n in &wf.graph.nodes {
                let (kind, nid, rel) = match n.spec.kind() {
                    AK::Trigger => (NodeKind::Trigger, ids::trigger(&s.id, &n.id), Rel::Triggers),
                    AK::Action => (NodeKind::Action, ids::action(&s.id, &n.id), Rel::Performs),
                    _ => continue,
                };
                b.node(
                    NodeIn::new(&nid, kind, n.spec.type_id(), M)
                        .state(NodeState::Idle)
                        .href(format!("#/automations/editor/{}", s.id))
                        .fact("atl.f.type", n.spec.type_id()),
                );
                b.edge(EdgeIn::new(
                    rel,
                    &id,
                    nid,
                    Evidence::Declared,
                    M,
                    "atl.b.wfDefinition",
                ));
            }
        }
    }
    if let Ok(runs) = st.automation.runs(None, 60) {
        for r in runs {
            let id = ids::execution(&r.id);
            b.node(
                NodeIn::new(&id, NodeKind::Execution, &enum_str(&r.status), M)
                    .at(Some(r.started_at))
                    .state(if r.ended_at.is_none() {
                        NodeState::Live
                    } else {
                        NodeState::Idle
                    })
                    .href(format!("#/automations/runs/{}", r.id))
                    .fact("atl.f.status", enum_str(&r.status)),
            );
            b.edge(
                EdgeIn::new(
                    Rel::Executed,
                    ids::workflow(&r.workflow_id),
                    id,
                    Evidence::Declared,
                    M,
                    "atl.b.runRecord",
                )
                .at(Some(r.started_at)),
            );
        }
    }
}

fn focus(st: &AppState, b: &mut Builder, now: f64) {
    use Module::Activity as M;
    let q = s_activity::model::SessionQuery {
        from: now - 7.0 * 86_400_000.0,
        to: now,
        project_id: None,
        limit: 120,
    };
    let Ok(list) = st.activity.sessions(&q) else {
        b.layer(
            Layer::Focus,
            LayerState::Unavailable,
            None,
            Some("atl.r.unavailable"),
        );
        return;
    };
    b.layer(Layer::Focus, LayerState::Live, Some(now), None);
    for s in list {
        let id = ids::focus(&s.id);
        let mins = (s.active_ms / 60_000.0).round();
        b.node(
            NodeIn::new(
                &id,
                NodeKind::Focus,
                &format!("{} · {mins} min", s.mode.as_str()),
                M,
            )
            .state(if s.ended_at.is_none() {
                NodeState::Live
            } else {
                NodeState::Idle
            })
            .at(Some(s.started_at))
            .project(s.project_id.as_deref())
            .href("#/focus")
            .fact("atl.f.state", s.state.clone()),
        );
        if let Some(p) = &s.project_id {
            b.edge(EdgeIn::new(
                Rel::Focus,
                ids::project(p),
                &id,
                Evidence::Declared,
                M,
                "atl.b.focusStart",
            ));
        }
        if let Some(w) = &s.workspace_id {
            b.edge(EdgeIn::new(
                Rel::Focus,
                ids::workspace(w),
                &id,
                Evidence::Declared,
                M,
                "atl.b.focusStart",
            ));
        }
    }
}

/// The Assistant appears as one context node: provider and pending approval count only — never conversation
/// content or prompts.
fn assistant(st: &AppState, b: &mut Builder) {
    let s = st.assistant.status();
    b.node(
        NodeIn::new(
            ids::ASSISTANT,
            NodeKind::AssistantContext,
            "S Assistant",
            Module::Assistant,
        )
        .href("#/assistant")
        .state(if s.running > 0 {
            NodeState::Live
        } else {
            NodeState::Idle
        })
        .fact("atl.f.provider", enum_str(&s.provider))
        .fact("atl.f.pending", s.pending_approvals.to_string()),
    );
    b.edge(EdgeIn::new(
        Rel::Has,
        ids::PC,
        ids::ASSISTANT,
        Evidence::Declared,
        Module::Assistant,
        "atl.b.local",
    ));
}

pub fn build(app: &AppHandle) -> Arc<Atlas> {
    Arc::new(Atlas::new(Arc::new(ShellAtlasSource::new(app.clone()))))
}

fn atlas(state: &State<'_, AppState>) -> Arc<Atlas> {
    state.atlas.clone()
}

/// READ_ONLY — a bounded view of the unified graph (layers, search, neighbourhood, project mission view).
#[tauri::command]
#[specta::specta]
pub async fn atlas_get_graph(
    state: State<'_, AppState>,
    query: s_atlas::Query,
) -> Result<s_atlas::View, SError> {
    s_atlas::query::validate(&query).map_err(map)?;
    let a = atlas(&state);
    tauri::async_runtime::spawn_blocking(move || a.view(&query).map_err(map))
        .await
        .map_err(|_| SError::internal("errors.system.worker"))?
}

/// READ_ONLY — one node with all its relations and their evidence.
#[tauri::command]
#[specta::specta]
pub async fn atlas_get_node(
    state: State<'_, AppState>,
    id: String,
) -> Result<s_atlas::NodeDetail, SError> {
    if !ids::valid(&id) {
        return Err(SError::invalid("errors.atlas.invalid", "id"));
    }
    let a = atlas(&state);
    tauri::async_runtime::spawn_blocking(move || a.node(&id).map_err(map))
        .await
        .map_err(|_| SError::internal("errors.system.worker"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_map_to_safe_keys() {
        assert_eq!(
            map(QueryError::Invalid("search")).message_key,
            "errors.atlas.invalid"
        );
        assert_eq!(
            map(QueryError::NotFound).message_key,
            "errors.atlas.notFound"
        );
    }

    #[test]
    fn query_input_is_strict() {
        // unknown fields are refused by the IPC layer
        let bad = serde_json::json!({"layers": [], "search": null, "focus": null, "depth": null, "projectId": null, "includeIdle": null, "limit": null, "sql": "x"});
        assert!(serde_json::from_value::<s_atlas::Query>(bad).is_err());
        let bad_layer = serde_json::json!({"layers": ["files"]});
        assert!(serde_json::from_value::<s_atlas::Query>(bad_layer).is_err());
        let ok = serde_json::json!({"layers": ["runtime"], "search": "node", "focus": null, "depth": 2, "projectId": null, "includeIdle": true, "limit": 300});
        let q: s_atlas::Query = serde_json::from_value(ok).unwrap();
        assert!(s_atlas::query::validate(&q).is_ok());
        for bad in [
            serde_json::json!({"layers": [], "limit": 100000}),
            serde_json::json!({"layers": [], "focus": "C:\\x"}),
        ] {
            let q: s_atlas::Query = serde_json::from_value(bad).unwrap();
            assert!(s_atlas::query::validate(&q).is_err());
        }
    }
}
