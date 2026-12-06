//! Finite task dependency graph. Validation refuses unknown tasks, self edges, cycles, chains deeper than the
//! user's limit and plans larger than `PLAN_MAX`. Readiness is decided only from real task states (and the user's
//! review / Start for gates) — never from provider text.
use crate::model::{Dep, DepKind, Gate, ReviewState, Task, TaskState};
use std::collections::{HashMap, HashSet};

pub const PLAN_MAX: usize = 12;
pub const DEPS_MAX: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DagError {
    UnknownTask(String),
    SelfDependency(String),
    Cycle(String),
    TooDeep(usize),
    TooMany(usize),
    TooManyDeps(String),
    /// a dependency outside the plan must already be approved (queued, running or finished)
    UnapprovedOutside(String),
}

impl DagError {
    pub fn key(&self) -> &'static str {
        match self {
            DagError::UnknownTask(_) => "orch.dag.unknown",
            DagError::SelfDependency(_) => "orch.dag.self",
            DagError::Cycle(_) => "orch.dag.cycle",
            DagError::TooDeep(_) => "orch.dag.depth",
            DagError::TooMany(_) => "orch.dag.size",
            DagError::TooManyDeps(_) => "orch.dag.deps",
            DagError::UnapprovedOutside(_) => "orch.dag.outside",
        }
    }
}

/// Validate the plan `ids` against every known task. Returns the plan in a dependency-respecting order.
pub fn validate(
    ids: &[String],
    all: &HashMap<String, Task>,
    max_depth: usize,
) -> Result<Vec<String>, DagError> {
    if ids.is_empty() || ids.len() > PLAN_MAX {
        return Err(DagError::TooMany(ids.len()));
    }
    let plan: HashSet<&str> = ids.iter().map(String::as_str).collect();
    for id in ids {
        let t = all
            .get(id)
            .ok_or_else(|| DagError::UnknownTask(id.clone()))?;
        if t.deps.len() > DEPS_MAX {
            return Err(DagError::TooManyDeps(id.clone()));
        }
        let mut seen = HashSet::new();
        for d in &t.deps {
            if d.task == *id {
                return Err(DagError::SelfDependency(id.clone()));
            }
            if !seen.insert(d.task.as_str()) {
                return Err(DagError::TooManyDeps(id.clone()));
            }
            let dt = all
                .get(&d.task)
                .ok_or_else(|| DagError::UnknownTask(d.task.clone()))?;
            if !plan.contains(d.task.as_str())
                && !(dt.state.pending_run() || dt.state.live() || dt.state.finished())
            {
                return Err(DagError::UnapprovedOutside(d.task.clone()));
            }
        }
    }
    // cycle + depth over the whole graph reachable from the plan
    let mut depth: HashMap<String, usize> = HashMap::new();
    let mut order = Vec::new();
    fn visit(
        id: &str,
        all: &HashMap<String, Task>,
        stack: &mut Vec<String>,
        depth: &mut HashMap<String, usize>,
        order: &mut Vec<String>,
    ) -> Result<usize, DagError> {
        if let Some(d) = depth.get(id) {
            return Ok(*d);
        }
        if stack.iter().any(|s| s == id) {
            return Err(DagError::Cycle(id.to_string()));
        }
        if stack.len() > 64 {
            return Err(DagError::TooDeep(stack.len()));
        }
        stack.push(id.to_string());
        let mut d = 1;
        if let Some(t) = all.get(id) {
            for dep in &t.deps {
                d = d.max(1 + visit(&dep.task, all, stack, depth, order)?);
            }
        }
        stack.pop();
        depth.insert(id.to_string(), d);
        order.push(id.to_string());
        Ok(d)
    }
    for id in ids {
        let d = visit(id, all, &mut Vec::new(), &mut depth, &mut order)?;
        if d > max_depth {
            return Err(DagError::TooDeep(d));
        }
    }
    Ok(order
        .into_iter()
        .filter(|i| plan.contains(i.as_str()))
        .collect())
}

/// Would adding `deps` to `id` create a cycle (checked on every draft save)?
pub fn creates_cycle(id: &str, deps: &[Dep], all: &HashMap<String, Task>) -> bool {
    let mut stack: Vec<&str> = deps.iter().map(|d| d.task.as_str()).collect();
    let mut seen = HashSet::new();
    while let Some(x) = stack.pop() {
        if x == id {
            return true;
        }
        if !seen.insert(x) || seen.len() > 512 {
            continue;
        }
        if let Some(t) = all.get(x) {
            stack.extend(t.deps.iter().map(|d| d.task.as_str()));
        }
    }
    false
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ready {
    Yes,
    /// i18n key of what is still awaited
    Wait(&'static str),
    /// a dependency ended in a way this task does not run after
    Never,
}

/// May an approved task start now (limits aside)?
pub fn readiness(t: &Task, all: &HashMap<String, Task>) -> Ready {
    let mut waiting_dep = false;
    for d in &t.deps {
        let Some(dt) = all.get(&d.task) else {
            return Ready::Never;
        };
        if !dt.state.finished() {
            waiting_dep = true;
            continue;
        }
        let ok = match d.kind {
            DepKind::AfterSuccess => dt.state == TaskState::Completed,
            DepKind::AfterFailure => dt.state == TaskState::Failed,
        };
        if !ok {
            return Ready::Never;
        }
    }
    if waiting_dep {
        return Ready::Wait("orch.w.dependency");
    }
    match t.gate {
        Gate::Auto => Ready::Yes,
        Gate::Review => {
            let all_accepted = t.deps.iter().all(|d| {
                all.get(&d.task)
                    .is_some_and(|x| x.review == Some(ReviewState::Accepted))
            });
            if all_accepted {
                Ready::Yes
            } else if t.deps.iter().any(|d| {
                all.get(&d.task)
                    .is_some_and(|x| x.review == Some(ReviewState::Rejected))
            }) {
                Ready::Never
            } else {
                Ready::Wait("orch.w.review")
            }
        }
        Gate::Manual => {
            if t.released {
                Ready::Yes
            } else {
                Ready::Wait("orch.w.manual")
            }
        }
    }
}
