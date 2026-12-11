//! Canonical node ids. One entity = one id, whichever module reports it. Runtime ids include what makes them
//! unique over time (a process is `pid + start time`, because Windows reuses PIDs). Free text (service names,
//! adapter ids, monitor device keys, application keys) is reduced to a safe token or a short hash.

const MAX_PART: usize = 64;

/// FNV-1a 64-bit — a stable, dependency-free hash for id parts that are not safe tokens.
pub fn hash(s: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("h{h:016x}")
}

fn safe_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')
}

/// A safe id part: kept as is when it is a short token of `[A-Za-z0-9._-]`, otherwise hashed.
pub fn part(s: &str) -> String {
    if !s.is_empty() && s.len() <= MAX_PART && s.chars().all(safe_char) {
        s.to_owned()
    } else {
        hash(s)
    }
}

/// Is this a well-formed canonical id (`prefix:rest`)? The UI only ever sends ids back that S produced; anything
/// else is rejected before a lookup.
pub fn valid(id: &str) -> bool {
    let Some((p, rest)) = id.split_once(':') else {
        return id == "pc" || id == "asst";
    };
    (1..=6).contains(&p.len())
        && p.bytes().all(|b| b.is_ascii_lowercase())
        && !rest.is_empty()
        && rest.len() <= 140
        && rest.chars().all(|c| safe_char(c) || c == ':' || c == '+')
}

pub const PC: &str = "pc";
pub const ASSISTANT: &str = "asst";
pub fn cpu() -> String {
    "hw:cpu".into()
}
pub fn memory() -> String {
    "hw:mem".into()
}
pub fn gpu(index: usize, id: &str) -> String {
    format!("hw:gpu-{index}-{}", part(id))
}
pub fn disk(index: u32) -> String {
    format!("hw:disk-{index}")
}
/// `C:` / `D:\` → `vol:C`
pub fn volume(root: &str) -> Option<String> {
    let c = root.chars().next()?;
    (c.is_ascii_alphabetic() && root[1..].starts_with(':'))
        .then(|| format!("vol:{}", c.to_ascii_uppercase()))
}
pub fn adapter(id: &str) -> String {
    format!("net:{}", part(id))
}
pub fn process(pid: u32, start_ms: f64) -> String {
    format!("proc:{pid}-{}", start_ms.max(0.0).round() as u64)
}
pub fn service(name: &str) -> String {
    format!("svc:{}", part(&name.to_ascii_lowercase()))
}
pub fn port(proto: &str, port: u16) -> String {
    format!("port:{}-{port}", part(&proto.to_ascii_lowercase()))
}
pub fn container(id: &str) -> String {
    format!("ctr:{}", part(&id.chars().take(12).collect::<String>()))
}
pub fn wsl(name: &str) -> String {
    format!("wsl:{}", part(name))
}
pub fn project(id: &str) -> String {
    format!("proj:{}", part(id))
}
pub fn workspace(id: &str) -> String {
    format!("ws:{}", part(id))
}
pub fn application(key: &str) -> String {
    format!("app:{}", part(key))
}
pub fn monitor(key: &str) -> String {
    format!("mon:{}", hash(key))
}
pub fn ai_provider(p: &str) -> String {
    format!("aip:{}", part(p))
}
pub fn ai_session(id: &str) -> String {
    format!("ais:{}", part(id))
}
pub fn ai_task(id: &str) -> String {
    format!("ait:{}", part(id))
}
pub fn visual(id: &str) -> String {
    format!("vis:{}", part(id))
}
pub fn research_collection(id: &str) -> String {
    format!("rc:{}", part(id))
}
pub fn research_session(id: &str) -> String {
    format!("rs:{}", part(id))
}
pub fn research_source(session: &str, source: &str) -> String {
    format!("rsrc:{}:{}", part(session), part(source))
}
pub fn work_session(id: &str) -> String {
    format!("ses:{}", part(id))
}
pub fn department(d: &str) -> String {
    format!("dept:{}", part(d))
}
pub fn document(id: i64) -> String {
    format!("doc:{id}")
}
pub fn note(id: i64) -> String {
    format!("note:{id}")
}
pub fn workflow(id: &str) -> String {
    format!("wf:{}", part(id))
}
pub fn trigger(wf: &str, node: &str) -> String {
    format!("trg:{}+{}", part(wf), part(node))
}
pub fn action(wf: &str, node: &str) -> String {
    format!("act:{}+{}", part(wf), part(node))
}
pub fn execution(id: &str) -> String {
    format!("run:{}", part(id))
}
pub fn focus(id: &str) -> String {
    format!("fs:{}", part(id))
}
pub fn storage_summary(project: &str) -> String {
    format!("sto:{}", part(project))
}
pub fn group(kind: &str, scope: &str) -> String {
    format!("grp:{}+{}", part(kind), part(scope))
}
/// Phase 19 personal layer: one profile node; memories / goals by their Personal Intelligence ids.
pub const PROFILE: &str = "me:profile";
pub fn personal_memory(id: &str) -> String {
    format!("mem:{}", part(id))
}
pub fn goal(id: &str) -> String {
    format!("goal:{}", part(id))
}
pub fn milestone(goal: &str, index: usize) -> String {
    format!("ms:{}+{index}", part(goal))
}
