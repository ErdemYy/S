//! Dry-run / simulation. Receives only a `&dyn Probe` (read-only by type): it validates the graph, evaluates the
//! trigger's threshold and every condition with **current** cached data, checks whether each target can be used,
//! lists approvals and risks in execution order — and performs nothing. The result is a simulation, not a promise
//! (`simulated` is always true).
use crate::cond;
use crate::host::Probe;
use crate::model::*;
use crate::sched::{self, Zone};
use crate::validate::{
    blocking, index_edges, max_risk, topo_of, trigger_of, valid_date, valid_hhmm, validate,
};

fn num(f: &cond::Facts, field: Field) -> Option<f64> {
    match f.get(field, &None) {
        Some(cond::Fact {
            value: Some(cond::FactVal::Num(x)),
            state: cond::FactState::Available,
            ..
        }) => Some(*x),
        _ => None,
    }
}

fn tri(b: Option<bool>) -> Tri {
    match b {
        Some(true) => Tri::True,
        Some(false) => Tri::False,
        None => Tri::Unknown,
    }
}

/// Next fire of a time trigger from scratch (no stored trigger state).
pub fn next_fire(z: &dyn Zone, spec: &Spec, now: f64) -> Option<f64> {
    match spec {
        Spec::Schedule { at, days, date } => sched::next_schedule(
            z,
            valid_hhmm(at)?,
            *days,
            date.as_deref().and_then(valid_date),
            now,
        ),
        Spec::Interval {
            minutes,
            max_per_day,
        } => sched::next_interval(z, *minutes, *max_per_day, None, 0, now),
        _ => None,
    }
}

/// Does a threshold trigger's condition hold right now (instantaneous; "sustained" needs the scheduler)?
pub fn trigger_now(p: &dyn Probe, spec: &Spec) -> Tri {
    let facts = |k: Field| p.facts(&[(k, None)]);
    match spec {
        Spec::CpuHigh { pct, .. } => {
            tri(num(&facts(Field::CpuPct), Field::CpuPct).map(|x| x > *pct as f64))
        }
        Spec::MemoryHigh { pct, .. } => {
            tri(num(&facts(Field::MemoryUsedPct), Field::MemoryUsedPct).map(|x| x > *pct as f64))
        }
        Spec::DiskLow { free_pct } => {
            tri(num(&facts(Field::DiskFreePct), Field::DiskFreePct).map(|x| x < *free_pct as f64))
        }
        Spec::SystemAlert { rule } => tri(p
            .alerts()
            .map(|a| a.iter().any(|(_, r)| alert_matches(*rule, r)))),
        _ => Tri::Unknown,
    }
}

/// Phase 03 health rule ids (`cpu.high`, `mem.high`, `disk.low`, `gpu.temp`).
pub fn alert_matches(rule: AlertRule, id: &str) -> bool {
    match rule {
        AlertRule::Any => true,
        AlertRule::SustainedCpu => id == "cpu.high",
        AlertRule::Memory => id == "mem.high",
        AlertRule::LowDisk => id == "disk.low",
        AlertRule::GpuTemp => id == "gpu.temp",
    }
}

pub fn dry_run(p: &dyn Probe, z: &dyn Zone, g: &Graph, pol: &Policy, now: f64) -> DryRunReport {
    let issues = validate(g, pol);
    let valid = !blocking(&issues);
    let trig = trigger_of(g);
    let mut report = DryRunReport {
        valid,
        trigger: trig.map(|t| t.spec.type_id().into()),
        trigger_now: trig
            .map(|t| trigger_now(p, &t.spec))
            .unwrap_or(Tri::Unknown),
        next_fire: trig.and_then(|t| next_fire(z, &t.spec, now)),
        steps: vec![],
        max_risk: max_risk(g),
        approvals: 0,
        simulated: true,
        issues,
    };
    let edges = index_edges(g);
    let order = match topo_of(g.nodes.len(), &edges) {
        Some(o) if valid => o,
        // invalid graphs are listed but not walked
        _ => (0..g.nodes.len()).collect(),
    };
    let mut active = vec![false; g.nodes.len()];
    if valid && let Some(t) = trig.and_then(|t| g.nodes.iter().position(|n| n.id == t.id)) {
        active[t] = true;
    }
    for i in order {
        let node = &g.nodes[i];
        let s = &node.spec;
        let reached = active[i];
        let mut step = DryStep {
            node_id: node.id.clone(),
            spec: s.type_id().into(),
            kind: s.kind(),
            risk: s.risk(),
            approval: s.needs_approval(),
            readiness: Readiness::Ready,
            note: None,
            target: None,
            decision: None,
            reached,
        };
        let mut port: Option<Port> = None;
        match s.kind() {
            NodeKind::Trigger => port = Some(Port::Next),
            NodeKind::Condition => {
                if let Spec::Condition {
                    expr, on_unknown, ..
                } = s
                {
                    let mut keys = vec![];
                    cond::needed(expr, &mut keys);
                    let d = cond::eval(expr, &p.facts(&keys));
                    step.decision = Some(d);
                    port = match d {
                        Tri::True => Some(Port::True),
                        Tri::False => Some(Port::False),
                        Tri::Unknown => {
                            step.note = Some("au.dry.unknown".into());
                            (*on_unknown == OnUnknown::Fail).then_some(Port::Error)
                        }
                    };
                }
            }
            NodeKind::Action | NodeKind::Approval => {
                let (r, target, note) = p.check(s);
                step.readiness = r;
                step.target = target;
                step.note = note.map(Into::into);
                if step.approval && reached {
                    report.approvals += 1;
                    step.note
                        .get_or_insert_with(|| "au.dry.assumeApproved".into());
                }
                // the simulation assumes the approval is given and the action succeeds
                port = Some(Port::Next);
            }
            NodeKind::Delay => port = Some(Port::Next),
            _ => {}
        }
        if reached && let Some(pt) = port {
            for &(a, b, ep) in &edges {
                if a == i && ep == pt {
                    active[b] = true;
                }
            }
        }
        report.steps.push(step);
    }
    report
}
