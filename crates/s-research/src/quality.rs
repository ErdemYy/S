//! Explainable source observations, short verbatim evidence and de-duplication. No hidden score: what the Studio
//! shows is the list of [`Criterion`]s, each one a fact S can point to.
use crate::limits;
use crate::model::{Criterion, Evidence, Mark, Source, SourceKind};
use crate::urls;
use std::collections::HashMap;

const STOP: &[&str] = &[
    "the", "and", "for", "with", "that", "this", "from", "are", "was", "were", "what", "which",
    "how", "why", "who", "when", "where", "about", "into", "over", "than", "then", "there",
    "their", "them", "they", "you", "your", "can", "use", "using", "between", "does", "bir", "ve",
    "ile", "için", "icin", "bu", "şu", "su", "olan", "nasıl", "nasil", "neden", "nedir", "hangi",
    "gibi", "daha", "çok", "cok", "ama", "veya", "ya", "da", "de", "mi", "mı",
];

/// Lower-case words of the question and sub-topics (≥ 3 letters, no stop words), at most 24.
pub fn terms(question: &str, subtopics: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in std::iter::once(question).chain(subtopics.iter().map(String::as_str)) {
        for w in t
            .split(|c: char| !c.is_alphanumeric() && c != '+' && c != '#')
            .map(|w| w.to_lowercase())
        {
            if w.chars().count() >= 3 && !STOP.contains(&w.as_str()) && !out.contains(&w) {
                out.push(w);
            }
        }
    }
    out.truncate(24);
    out
}

pub fn matched(text: &str, terms: &[String]) -> u32 {
    let l = text.to_lowercase();
    terms.iter().filter(|t| l.contains(t.as_str())).count() as u32
}

/// Sentences with the most query words, verbatim, at most `EVIDENCE_PER_SOURCE`, each ≤ `QUOTE` characters (a
/// longer sentence is cut at a word boundary — still a verbatim part of the text).
pub fn evidence(
    source_id: &str,
    text: &str,
    headings: &[String],
    terms: &[String],
    next: &mut u32,
) -> Vec<Evidence> {
    let mut cands: Vec<(u32, usize, String)> = Vec::new();
    let mut start = 0usize;
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && cands.len() < 2000 {
        let b = bytes[i];
        let end_here = matches!(b, b'.' | b'!' | b'?')
            && bytes.get(i + 1).is_none_or(|n| n.is_ascii_whitespace())
            || b == b'\n';
        if end_here || i + 1 == bytes.len() {
            let stop = if end_here && b != b'\n' {
                i + 1
            } else {
                i + usize::from(i + 1 == bytes.len() && b != b'\n')
            };
            if let Some(s) = text.get(start..stop) {
                let s_trim = s.trim();
                let n = s_trim.chars().count();
                if (40..=2000).contains(&n) {
                    let m = matched(s_trim, terms);
                    if m > 0 {
                        let lead = s.len() - s.trim_start().len();
                        cands.push((m, start + lead, cut(s_trim, limits::QUOTE)));
                    }
                }
            }
            start = i + 1;
        }
        i += 1;
    }
    cands.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut picked: Vec<(u32, usize, String)> = Vec::new();
    for c in cands {
        if picked.len() >= limits::EVIDENCE_PER_SOURCE {
            break;
        }
        if !picked.iter().any(|p| p.2 == c.2) {
            picked.push(c);
        }
    }
    picked.sort_by_key(|p| p.1);
    picked
        .into_iter()
        .map(|(m, at, quote)| {
            *next += 1;
            Evidence {
                id: format!("E{next}"),
                source_id: source_id.to_owned(),
                heading: heading_before(text, headings, at),
                quote,
                at: text[..at].chars().count() as u32,
                matched: m,
            }
        })
        .collect()
}

fn cut(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_owned();
    }
    let head: String = s.chars().take(max).collect();
    match head.rfind(' ') {
        Some(i) if i > max / 2 => head[..i].to_owned(),
        _ => head,
    }
}

fn heading_before(text: &str, headings: &[String], at: usize) -> Option<String> {
    let mut best: Option<(usize, &String)> = None;
    for h in headings {
        if let Some(p) = text[..at].rfind(h.as_str())
            && best.is_none_or(|b| p > b.0)
        {
            best = Some((p, h));
        }
    }
    best.map(|b| b.1.clone())
}

/// Same-work key: DOI first, else the canonical address.
pub fn work_key(s: &Source) -> String {
    if let Some(d) = &s.doi {
        return format!("doi:{d}");
    }
    let u = s.canonical_url.as_deref().unwrap_or(&s.url);
    urls::canonical(u).unwrap_or_else(|| u.to_owned())
}

fn title_key(t: &str) -> String {
    t.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Facts about each source; recomputed whenever the list changes.
pub fn criteria(
    sources: &mut [Source],
    terms: &[String],
    text_of: &dyn Fn(&str) -> Option<String>,
) {
    let mut titles: HashMap<String, u32> = HashMap::new();
    let mut dois: HashMap<String, u32> = HashMap::new();
    for s in sources.iter() {
        let k = title_key(&s.title);
        if k.len() >= 12 {
            *titles.entry(k).or_default() += 1;
        }
        if let Some(d) = &s.doi {
            *dois.entry(d.clone()).or_default() += 1;
        }
    }
    for s in sources.iter_mut() {
        let mut c = Vec::new();
        if s.doi.is_some() && matches!(s.kind, SourceKind::Paper | SourceKind::Preprint) {
            c.push(Criterion::ScholarlyMetadata);
        }
        if s.mark == Some(Mark::Official) {
            c.push(Criterion::MarkedOfficial);
        }
        if s.repo.is_some() {
            c.push(Criterion::Repository);
        }
        if s.published.is_some() || s.year.is_some() {
            c.push(Criterion::PublishedDate);
        } else {
            c.push(Criterion::NoDate);
        }
        let hay = format!(
            "{} {} {} {}",
            s.title,
            s.snippet.as_deref().unwrap_or(""),
            s.abstract_text.as_deref().unwrap_or(""),
            if s.access.read() {
                text_of(&s.id).unwrap_or_default()
            } else {
                String::new()
            }
        );
        c.push(Criterion::Relevance {
            matched: matched(&hay, terms),
            total: terms.len() as u32,
        });
        let same = s
            .doi
            .as_ref()
            .map_or(0, |d| dois.get(d).copied().unwrap_or(0).saturating_sub(1))
            + titles
                .get(&title_key(&s.title))
                .copied()
                .unwrap_or(0)
                .saturating_sub(1);
        if same > 0 {
            c.push(Criterion::SameWorkElsewhere { count: same });
        }
        if s.open_access == Some(true) {
            c.push(Criterion::OpenAccess);
        }
        if let Some(n) = s.citation_count {
            c.push(Criterion::CitedBy { count: n });
        }
        if s.repo.as_ref().is_some_and(|r| r.archived) {
            c.push(Criterion::Archived);
        }
        s.criteria = c;
    }
}
