//! Backend validation. Two layers:
//! - `check_draft`: hard limits enforced on **every** save (sizes, id formats, text, coordinates). A draft that
//!   fails is refused outright.
//! - `validate`: the semantic rules a workflow must pass before it may be enabled, dry-run or run (one trigger,
//!   known references, typed parameters, typed conditions, reachable nodes, valid ports, **no cycles**). A saved
//!   but invalid workflow stays a disabled draft.
//!
//! Workflows read back from SQLite go through both again (stored data is untrusted).
use crate::model::*;
use std::collections::{HashMap, HashSet, VecDeque};

pub fn valid_node_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= MAX_ID
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
pub fn valid_edge_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 2 * MAX_ID
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
fn hex_id(s: &str, prefix: &str) -> bool {
    s.len() == prefix.len() + 16
        && s.starts_with(prefix)
        && s[prefix.len()..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
pub fn valid_workflow_id(s: &str) -> bool {
    hex_id(s, "wf")
}
pub fn valid_run_id(s: &str) -> bool {
    hex_id(s, "run")
}
pub fn valid_project_id(s: &str) -> bool {
    hex_id(s, "p")
}
pub fn valid_workspace_id(s: &str) -> bool {
    hex_id(s, "w")
}
/// AI command-line tools are never started by an automation (they need the Workspaces AI approval).
pub const AI_APPS: &[&str] = &["k:claudeCli", "k:codexCli"];
pub fn valid_app_key(s: &str) -> bool {
    if let Some(k) = s.strip_prefix("k:") {
        !k.is_empty() && k.len() <= 30 && k.bytes().all(|b| b.is_ascii_alphanumeric())
    } else {
        hex_id(s, "c")
    }
}
/// User text shown inside S: no control characters, bounded.
pub fn clean_text(s: &str, max: usize) -> bool {
    s.chars().count() <= max && !s.chars().any(|c| c.is_control() || is_bidi(c))
}
fn is_bidi(c: char) -> bool {
    matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200E}' | '\u{200F}')
}
pub fn valid_hhmm(s: &str) -> Option<(u32, u32)> {
    let (h, m) = s.split_once(':')?;
    if h.len() != 2 || m.len() != 2 {
        return None;
    }
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some((h, m))
}
pub fn valid_date(s: &str) -> Option<(i32, u32, u32)> {
    let p: Vec<&str> = s.split('-').collect();
    if p.len() != 3 || p[0].len() != 4 || p[1].len() != 2 || p[2].len() != 2 {
        return None;
    }
    let (y, m, d): (i32, u32, u32) = (p[0].parse().ok()?, p[1].parse().ok()?, p[2].parse().ok()?);
    ((2000..=2100).contains(&y)
        && (1..=12).contains(&m)
        && d >= 1
        && d <= crate::sched::days_in(y, m))
    .then_some((y, m, d))
}

/// Hard limits (refuse the save).
pub fn check_draft(d: &WorkflowDraft) -> Result<(), &'static str> {
    if d.id.as_deref().is_some_and(|i| !valid_workflow_id(i)) {
        return Err("errors.automation.badId");
    }
    let name = d.name.trim();
    if name.is_empty() || !clean_text(name, MAX_NAME) {
        return Err("errors.automation.name");
    }
    if !clean_text(&d.description, MAX_DESC) {
        return Err("errors.automation.description");
    }
    if d.graph.nodes.len() > MAX_NODES || d.graph.edges.len() > MAX_EDGES {
        return Err("errors.automation.tooLarge");
    }
    for n in &d.graph.nodes {
        if !valid_node_id(&n.id)
            || !n.x.is_finite()
            || !n.y.is_finite()
            || n.x.abs() > MAX_COORD
            || n.y.abs() > MAX_COORD
        {
            return Err("errors.automation.badNode");
        }
        if !texts_ok(&n.spec) {
            return Err("errors.automation.badText");
        }
    }
    for e in &d.graph.edges {
        if !valid_edge_id(&e.id) || !valid_node_id(&e.from) || !valid_node_id(&e.to) {
            return Err("errors.automation.badEdge");
        }
    }
    Ok(())
}

fn texts_ok(s: &Spec) -> bool {
    match s {
        Spec::Notify { text } | Spec::ActivityLog { text } => clean_text(text, MAX_TEXT),
        Spec::Schedule { at, date, .. } => {
            at.len() <= 5 && date.as_ref().is_none_or(|d| d.len() <= 10)
        }
        Spec::ProjectOpened {
            project_id: Some(p),
        } => p.len() <= MAX_ID,
        Spec::WorkspaceActivated {
            workspace_id: Some(w),
            ..
        } => w.len() <= MAX_ID,
        Spec::OpenProject { project_id }
        | Spec::OpenProjectFolder { project_id }
        | Spec::OpenIde { project_id, .. } => project_id.len() <= MAX_ID,
        Spec::OpenApp { app_key } => app_key.len() <= 40,
        Spec::RunProfile { profile_id } => profile_id.len() <= 40,
        Spec::WorkspacePrepare { workspace_id } | Spec::WorkspaceApply { workspace_id } => {
            workspace_id.len() <= MAX_ID
        }
        Spec::Condition { expr, .. } => expr_texts_ok(expr, 0),
        _ => true,
    }
}
fn expr_texts_ok(e: &Expr, depth: usize) -> bool {
    if depth > MAX_EXPR_DEPTH + 1 {
        return false;
    }
    match e {
        Expr::And { items } | Expr::Or { items } => {
            items.len() <= MAX_EXPR_TESTS && items.iter().all(|x| expr_texts_ok(x, depth + 1))
        }
        Expr::Not { item } => expr_texts_ok(item, depth + 1),
        Expr::Test { cmp, subject, .. } => {
            subject.as_ref().is_none_or(|s| s.len() <= MAX_ID)
                && match cmp {
                    Cmp::Contains { text } => clean_text(text, 60),
                    Cmp::Eq {
                        value: Val::Text(t),
                    }
                    | Cmp::Ne {
                        value: Val::Text(t),
                    } => clean_text(t, 60),
                    _ => true,
                }
        }
    }
}

struct Out(Vec<Issue>);
impl Out {
    fn err(&mut self, code: &str, node: Option<&str>, edge: Option<&str>) {
        self.0.push(Issue {
            code: code.into(),
            node: node.map(Into::into),
            edge: edge.map(Into::into),
            severity: Severity::Error,
        });
    }
    fn warn(&mut self, code: &str, node: Option<&str>) {
        self.0.push(Issue {
            code: code.into(),
            node: node.map(Into::into),
            edge: None,
            severity: Severity::Warning,
        });
    }
}

pub fn blocking(issues: &[Issue]) -> bool {
    issues.iter().any(|i| i.severity == Severity::Error)
}

/// Semantic validation (empty error list = may be enabled / run).
pub fn validate(g: &Graph, p: &Policy) -> Vec<Issue> {
    let mut o = Out(vec![]);
    if g.nodes.len() > MAX_NODES || g.edges.len() > MAX_EDGES {
        o.err("tooLarge", None, None);
        return o.0;
    }
    if !(10..=3600).contains(&p.timeout_s) || p.cooldown_s > 86_400 {
        o.err("policyRange", None, None);
    }
    // ids
    let mut idx: HashMap<&str, usize> = HashMap::new();
    for (i, n) in g.nodes.iter().enumerate() {
        if !valid_node_id(&n.id) {
            o.err("badId", Some(&n.id), None);
        } else if idx.insert(&n.id, i).is_some() {
            o.err("dupId", Some(&n.id), None);
        }
    }
    let triggers: Vec<&Node> = g
        .nodes
        .iter()
        .filter(|n| n.spec.kind() == NodeKind::Trigger)
        .collect();
    match triggers.len() {
        0 => o.err("noTrigger", None, None),
        1 => {}
        _ => {
            for t in &triggers[1..] {
                o.err("manyTriggers", Some(&t.id), None);
            }
        }
    }
    // edges
    let mut seen_edge: HashSet<&str> = HashSet::new();
    let mut seen_link: HashSet<(&str, &str, Port)> = HashSet::new();
    let mut ok_edges: Vec<(usize, usize, Port)> = vec![];
    for e in &g.edges {
        if !valid_edge_id(&e.id) || !seen_edge.insert(&e.id) {
            o.err("badEdge", None, Some(&e.id));
            continue;
        }
        let (Some(&a), Some(&b)) = (idx.get(e.from.as_str()), idx.get(e.to.as_str())) else {
            o.err("badEdge", None, Some(&e.id));
            continue;
        };
        if a == b {
            o.err("selfLoop", Some(&e.from), Some(&e.id));
            continue;
        }
        let from = &g.nodes[a].spec;
        if g.nodes[b].spec.kind() == NodeKind::Trigger {
            o.err("intoTrigger", Some(&e.to), Some(&e.id));
            continue;
        }
        if from.ports().is_empty() {
            o.err("fromTerminal", Some(&e.from), Some(&e.id));
            continue;
        }
        if !from.ports().contains(&e.port) {
            o.err("badPort", Some(&e.from), Some(&e.id));
            continue;
        }
        if !seen_link.insert((&e.from, &e.to, e.port)) {
            o.err("dupEdge", Some(&e.from), Some(&e.id));
            continue;
        }
        ok_edges.push((a, b, e.port));
    }
    // cycles (Kahn): nodes left with in-degree > 0 lie on or behind a cycle
    if topo_of(g.nodes.len(), &ok_edges).is_none() {
        for n in cycle_nodes(g.nodes.len(), &ok_edges) {
            o.err("cycle", Some(&g.nodes[n].id), None);
        }
    }
    // reachability from the trigger
    if let Some(t) = triggers.first().and_then(|t| idx.get(t.id.as_str())) {
        let mut reach = vec![false; g.nodes.len()];
        let mut q = VecDeque::from([*t]);
        reach[*t] = true;
        while let Some(x) = q.pop_front() {
            for &(a, b, _) in &ok_edges {
                if a == x && !reach[b] {
                    reach[b] = true;
                    q.push_back(b);
                }
            }
        }
        for (i, n) in g.nodes.iter().enumerate() {
            if !reach[i] && n.spec.kind() != NodeKind::Trigger {
                o.err("unreachable", Some(&n.id), None);
            }
        }
        if !g
            .nodes
            .iter()
            .enumerate()
            .any(|(i, n)| reach[i] && n.spec.kind() == NodeKind::Action)
        {
            o.warn("noAction", None);
        }
    }
    // an AI event can never be what leads to a native side effect (even with an approval step)
    if triggers
        .first()
        .is_some_and(|t| matches!(t.spec, Spec::AiEvent { .. } | Spec::AiTaskEvent { .. }))
    {
        for n in &g.nodes {
            if n.spec.risk() == Risk::Confirm || matches!(n.spec, Spec::Approval) {
                o.err("aiRisky", Some(&n.id), None);
            }
        }
    }
    // per node
    for (i, n) in g.nodes.iter().enumerate() {
        params(&n.spec, &n.id, p, &mut o);
        if n.spec.kind() == NodeKind::Condition
            && !ok_edges
                .iter()
                .any(|&(a, _, port)| a == i && port == Port::True)
        {
            o.warn("conditionNoTrue", Some(&n.id));
        }
    }
    o.0
}

fn params(s: &Spec, id: &str, pol: &Policy, o: &mut Out) {
    let n = Some(id);
    let range = |o: &mut Out, ok: bool| {
        if !ok {
            o.err("badRange", n, None)
        }
    };
    match s {
        Spec::Schedule { at, days, date } => {
            if valid_hhmm(at).is_none() {
                o.err("badTime", n, None);
            }
            match (days, date) {
                (Days::Once, Some(d)) if valid_date(d).is_some() => {}
                (Days::Once, _) => o.err("badDate", n, None),
                (_, Some(_)) => o.err("badDate", n, None),
                _ => {}
            }
        }
        Spec::Interval {
            minutes,
            max_per_day,
        } => range(
            o,
            (15..=1440).contains(minutes) && (1..=24).contains(max_per_day),
        ),
        Spec::CpuHigh { pct, minutes } | Spec::MemoryHigh { pct, minutes } => {
            range(o, (50..=100).contains(pct) && (1..=60).contains(minutes))
        }
        Spec::DiskLow { free_pct } => range(o, (1..=50).contains(free_pct)),
        Spec::SetVolume { percent } | Spec::SetBrightness { percent } => range(o, *percent <= 100),
        Spec::ProjectOpened {
            project_id: Some(p),
        } if !valid_project_id(p) => o.err("badRef", n, None),
        Spec::WorkspaceActivated {
            workspace_id: Some(w),
            ..
        } if !valid_workspace_id(w) => o.err("badRef", n, None),
        Spec::Condition { expr, wait_s, .. } => {
            if *wait_s > 600 || *wait_s >= pol.timeout_s {
                o.err("waitTooLong", n, None);
            }
            let mut tests = 0;
            check_expr(expr, 1, &mut tests, id, o);
            if tests > MAX_EXPR_TESTS {
                o.err("exprSize", n, None);
            }
        }
        Spec::Delay { seconds } => {
            range(o, (1..=3600).contains(seconds));
            if *seconds >= pol.timeout_s {
                o.err("delayExceedsTimeout", n, None);
            }
        }
        Spec::Notify { text } | Spec::ActivityLog { text } => {
            if text.trim().is_empty() {
                o.err("emptyText", n, None);
            } else if !clean_text(text, MAX_TEXT) {
                o.err("badText", n, None);
            }
        }
        Spec::OpenProject { project_id }
        | Spec::OpenProjectFolder { project_id }
        | Spec::OpenIde { project_id, .. }
            if !valid_project_id(project_id) =>
        {
            o.err(
                if project_id.is_empty() {
                    "needTarget"
                } else {
                    "badRef"
                },
                n,
                None,
            )
        }
        Spec::RunProfile { profile_id } => {
            let hex = |r: &str| r.len() == 16 && r.bytes().all(|b| b.is_ascii_hexdigit());
            if profile_id.is_empty() {
                o.err("needTarget", n, None)
            } else if !profile_id.strip_prefix("rp").is_some_and(hex) {
                o.err("badRef", n, None)
            }
        }
        Spec::OpenApp { app_key } => {
            if app_key.is_empty() {
                o.err("needTarget", n, None)
            } else if !valid_app_key(app_key) {
                o.err("badRef", n, None)
            } else if AI_APPS.contains(&app_key.as_str()) {
                o.err("aiApp", n, None)
            }
        }
        Spec::WorkspacePrepare { workspace_id } | Spec::WorkspaceApply { workspace_id }
            if !valid_workspace_id(workspace_id) =>
        {
            o.err(
                if workspace_id.is_empty() {
                    "needTarget"
                } else {
                    "badRef"
                },
                n,
                None,
            )
        }
        Spec::OpenKnowledgeDoc { doc_id: 0 } | Spec::StorageScan { root_id: 0 } => {
            o.err("needTarget", n, None)
        }
        _ => {}
    }
}

fn check_expr(e: &Expr, depth: usize, tests: &mut usize, id: &str, o: &mut Out) {
    let n = Some(id);
    if depth > MAX_EXPR_DEPTH {
        o.err("exprDepth", n, None);
        return;
    }
    match e {
        Expr::And { items } | Expr::Or { items } => {
            if items.is_empty() || items.len() > MAX_EXPR_TESTS {
                o.err("badExpr", n, None);
            }
            for x in items {
                check_expr(x, depth + 1, tests, id, o);
            }
        }
        Expr::Not { item } => check_expr(item, depth + 1, tests, id, o),
        Expr::Test {
            field,
            cmp,
            subject,
        } => {
            *tests += 1;
            match (field.needs_subject(), subject) {
                (true, Some(s)) if valid_project_id(s) => {}
                (true, _) => o.err("needSubject", n, None),
                (false, Some(_)) => o.err("badExpr", n, None),
                (false, None) => {}
            }
            let ty = field.ty();
            let ok = match cmp {
                Cmp::IsAvailable | Cmp::IsUnavailable => true,
                Cmp::Gt { value } | Cmp::Lt { value } => {
                    ty == FieldType::Number && value.is_finite()
                }
                Cmp::Between { lo, hi } => {
                    ty == FieldType::Number && lo.is_finite() && hi.is_finite() && lo <= hi
                }
                Cmp::Contains { text } => ty == FieldType::Text && !text.trim().is_empty(),
                Cmp::Eq { value } | Cmp::Ne { value } => {
                    matches!(
                        (ty, value),
                        (FieldType::Number, Val::Num(x)) if x.is_finite()
                    ) || matches!((ty, value), (FieldType::Bool, Val::Bool(_)))
                        || matches!((ty, value), (FieldType::Text, Val::Text(_)))
                }
            };
            if !ok {
                o.err("exprType", n, None);
            }
        }
    }
}

/// Deterministic topological order (Kahn, ties by node index) or `None` if there is a cycle.
pub fn topo_of(n: usize, edges: &[(usize, usize, Port)]) -> Option<Vec<usize>> {
    let mut indeg = vec![0usize; n];
    for &(_, b, _) in edges {
        indeg[b] += 1;
    }
    let mut ready: std::collections::BTreeSet<usize> = (0..n).filter(|&i| indeg[i] == 0).collect();
    let mut out = Vec::with_capacity(n);
    while let Some(x) = ready.pop_first() {
        out.push(x);
        for &(a, b, _) in edges {
            if a == x {
                indeg[b] -= 1;
                if indeg[b] == 0 {
                    ready.insert(b);
                }
            }
        }
    }
    (out.len() == n).then_some(out)
}

fn cycle_nodes(n: usize, edges: &[(usize, usize, Port)]) -> Vec<usize> {
    // peel sources and sinks repeatedly; what remains is on a cycle
    let mut alive = vec![true; n];
    loop {
        let mut changed = false;
        for i in 0..n {
            if !alive[i] {
                continue;
            }
            let has_in = edges.iter().any(|&(a, b, _)| b == i && alive[a]);
            let has_out = edges.iter().any(|&(a, b, _)| a == i && alive[b]);
            if !has_in || !has_out {
                alive[i] = false;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    (0..n).filter(|&i| alive[i]).collect()
}

/// Edges of a graph that passed `validate`, as index triples.
pub fn index_edges(g: &Graph) -> Vec<(usize, usize, Port)> {
    let idx: HashMap<&str, usize> = g
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.as_str(), i))
        .collect();
    g.edges
        .iter()
        .filter_map(|e| Some((*idx.get(e.from.as_str())?, *idx.get(e.to.as_str())?, e.port)))
        .collect()
}

pub fn trigger_of(g: &Graph) -> Option<&Node> {
    g.nodes.iter().find(|n| n.spec.kind() == NodeKind::Trigger)
}

pub fn max_risk(g: &Graph) -> Risk {
    g.nodes
        .iter()
        .map(|n| n.spec.risk())
        .max()
        .unwrap_or(Risk::Read)
}
