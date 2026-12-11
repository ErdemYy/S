//! Research planning: the user's input becomes a plan with fixed limits, the exact queries each provider will
//! receive, the hosts the user's own addresses point to, and a hash the approval is bound to. Deterministic: no
//! model, no network. A model may *suggest* sub-topics and queries (`crate::prompt`), the user edits them here.
use crate::limits;
use crate::model::{Mode, PageSource, Plan, PlanInput, ProviderId, ProviderKind, Sharing};
use crate::urls;
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanError {
    Field(&'static str),
    /// none of the chosen providers can be used and there is nothing else to read
    NoProvider,
    /// a private-window page is never researched
    Private,
}

impl PlanError {
    pub fn key(self) -> &'static str {
        match self {
            PlanError::Field(_) => "res.err.plan",
            PlanError::NoProvider => "res.err.noProvider",
            PlanError::Private => "res.err.privatePage",
        }
    }
}

pub fn clean_line(s: &str, max: usize) -> String {
    let mut out = String::new();
    let mut sp = true;
    for c in s.chars() {
        if c.is_whitespace() || c.is_control() {
            if !sp {
                out.push(' ');
                sp = true;
            }
        } else {
            out.push(c);
            sp = false;
        }
    }
    out.trim().chars().take(max).collect()
}

fn dedup(v: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    v.into_iter()
        .filter(|x| !x.is_empty() && seen.insert(x.to_lowercase()))
        .collect()
}

/// Providers a mode uses when the user picked none (only those that are usable now).
pub fn defaults(mode: Mode, usable: &[ProviderId]) -> Vec<ProviderId> {
    let want: &[ProviderId] = match mode {
        Mode::Quick | Mode::Standard => &[ProviderId::Brave, ProviderId::Tavily],
        Mode::Deep => &[ProviderId::Brave, ProviderId::Tavily, ProviderId::Openalex],
        Mode::Developer => &[ProviderId::Github, ProviderId::Brave, ProviderId::Tavily],
        Mode::Academic => &[
            ProviderId::Openalex,
            ProviderId::Crossref,
            ProviderId::Arxiv,
        ],
        Mode::Page => &[],
    };
    let mut out: Vec<ProviderId> = want
        .iter()
        .copied()
        .filter(|p| usable.contains(p))
        .collect();
    // one web search provider is enough for a run: the first usable one
    if let Some(i) = out.iter().position(|p| p.kind() == ProviderKind::Web) {
        let first = out[i];
        out.retain(|p| p.kind() != ProviderKind::Web || *p == first);
    }
    out
}

/// Queries from the question and the sub-topics when the user wrote none.
pub fn queries_for(question: &str, subtopics: &[String], max: u32) -> Vec<String> {
    let mut q = vec![clean_line(question, limits::QUERY)];
    for s in subtopics {
        q.push(clean_line(s, limits::QUERY));
    }
    let mut q = dedup(q);
    q.truncate(max as usize);
    q
}

pub fn build(
    input: &PlanInput,
    usable: &[ProviderId],
    with_key: &dyn Fn(ProviderId) -> bool,
    fixtures: bool,
    draft: bool,
) -> Result<Plan, PlanError> {
    let question = clean_line(&input.question, limits::QUESTION);
    if question.chars().count() < 2 {
        return Err(PlanError::Field("question"));
    }
    if !matches!(input.lang.as_str(), "tr" | "en") {
        return Err(PlanError::Field("lang"));
    }
    if input.subtopics.len() > limits::SUBTOPICS || input.urls.len() > limits::URLS {
        return Err(PlanError::Field("lists"));
    }
    let budget = if input.mode == Mode::Deep {
        limits::narrowed(input.mode, input.max_sources, input.max_minutes)
    } else {
        limits::budget(input.mode)
    };
    let subtopics = dedup(
        input
            .subtopics
            .iter()
            .map(|s| clean_line(s, limits::SUBTOPIC))
            .collect(),
    );
    let mut queries = if input.queries.is_empty() {
        queries_for(&question, &subtopics, budget.queries)
    } else {
        dedup(
            input
                .queries
                .iter()
                .map(|s| clean_line(s, limits::QUERY))
                .collect(),
        )
    };
    if queries.len() > budget.queries as usize {
        return Err(PlanError::Field("queries"));
    }
    let mut urls_ok = Vec::new();
    for u in &input.urls {
        let t = urls::target(u, fixtures).map_err(|_| PlanError::Field("urls"))?;
        urls_ok.push(t.url.to_string());
    }
    let urls_ok = dedup(urls_ok);
    let page = match &input.page {
        None if input.mode == Mode::Page => return Err(PlanError::Field("page")),
        None => None,
        Some(p) if p.private => return Err(PlanError::Private),
        Some(p) => {
            if p.text.trim().is_empty() || p.text.chars().count() > limits::PAGE_TEXT {
                return Err(PlanError::Field("page"));
            }
            // the page is never fetched again (its text came from the user): its address is kept as a label only, so
            // any http(s) address the user had open is fine — also a local development page. The fetch policy is
            // untouched: nothing ever connects to this address.
            let canon = urls::canonical(&p.url)
                .filter(|_| p.url.len() <= limits::URL)
                .ok_or(PlanError::Field("page"))?;
            Some(PageSource {
                url: canon,
                title: clean_line(&p.title, limits::TITLE),
                chars: p.text.chars().count() as u32,
                sha256: hex(&Sha256::digest(p.text.as_bytes())),
            })
        }
    };
    let mut providers: Vec<ProviderId> = if input.providers.is_empty() {
        defaults(input.mode, usable)
    } else {
        let mut v = input.providers.clone();
        v.sort();
        v.dedup();
        if v.iter().any(|p| !usable.contains(p)) {
            return Err(PlanError::NoProvider);
        }
        v
    };
    if input.mode == Mode::Quick {
        providers.retain(|p| p.kind() == ProviderKind::Web);
    }
    if providers.is_empty() {
        // a draft may wait for the user to set up a provider; a plan to approve must have something to do
        if urls_ok.is_empty() && page.is_none() && !draft {
            return Err(PlanError::NoProvider);
        }
        if !draft {
            queries.clear();
        }
    }
    let per = queries.len() as u32;
    let sharing: Vec<Sharing> = providers
        .iter()
        .map(|p| Sharing {
            provider: *p,
            host: p.host().to_owned(),
            queries: queries.clone(),
            // queries plus, for GitHub, one release lookup per kept repository (at most 3)
            max_requests: per + if *p == ProviderId::Github { 3 } else { 0 },
            pricing: p.pricing(),
            with_key: with_key(*p),
        })
        .collect();
    let mut direct_hosts: Vec<String> = urls_ok.iter().map(|u| urls::host_of(u)).collect();
    direct_hosts.sort();
    direct_hosts.dedup();
    let project_id = input
        .project_id
        .as_deref()
        .map(|p| clean_line(p, 24))
        .filter(|p| !p.is_empty());
    let collection_id = input.collection_id.clone().filter(|c| valid_id(c, "rc"));
    if input.collection_id.is_some() && collection_id.is_none() {
        return Err(PlanError::Field("collection"));
    }
    let mut plan = Plan {
        question,
        purpose: clean_line(&input.purpose, limits::PURPOSE),
        mode: input.mode,
        subtopics,
        queries,
        providers,
        urls: urls_ok,
        project_id,
        collection_id,
        lang: input.lang.clone(),
        budget,
        sharing,
        direct_hosts,
        page,
        hash: String::new(),
    };
    plan.hash = hash(&plan);
    Ok(plan)
}

/// Everything that decides what leaves the computer and how much may be spent.
pub fn hash(p: &Plan) -> String {
    let mut c = p.clone();
    c.hash = String::new();
    let s = serde_json::to_string(&c).unwrap_or_default();
    hex(&Sha256::digest(s.as_bytes()))
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// `rs` / `rc` + 16 lower-case hex digits.
pub fn valid_id(s: &str, prefix: &str) -> bool {
    s.len() == 18
        && s.starts_with(prefix)
        && s[2..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// A widened plan needs a new approval: more queries, sources, time, requests, providers or addresses.
pub fn widens(old: &Plan, new: &Plan) -> bool {
    let (a, b) = (&old.budget, &new.budget);
    b.queries > a.queries
        || b.sources > a.sources
        || b.fetches > a.fetches
        || b.seconds > a.seconds
        || b.requests > a.requests
        || b.ai_requests > a.ai_requests
        || new.providers.iter().any(|p| !old.providers.contains(p))
        || new.queries.iter().any(|q| !old.queries.contains(q))
        || new.urls.iter().any(|u| !old.urls.contains(u))
}
