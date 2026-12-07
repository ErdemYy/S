//! Spoken names → known names. Recognisers mishear product and project names ("klod" for Claude); S matches the
//! transcript against names it already knows and, when two names are close, asks instead of choosing. Nothing is
//! ever silently rewritten into a different command: the caller shows any correction for review.

/// Turkish-aware fold: lower case (İ→i, I→ı→i), diacritics removed, punctuation → space.
pub fn fold(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        let m = match c {
            'İ' | 'I' | 'ı' | 'i' => 'i',
            'Ç' | 'ç' => 'c',
            'Ğ' | 'ğ' => 'g',
            'Ö' | 'ö' => 'o',
            'Ş' | 'ş' => 's',
            'Ü' | 'ü' => 'u',
            'Â' | 'â' => 'a',
            'Î' | 'î' => 'i',
            'Û' | 'û' => 'u',
            c if c.is_alphanumeric() => {
                for l in c.to_lowercase() {
                    o.push(l);
                }
                continue;
            }
            _ => ' ',
        };
        o.push(m);
    }
    o.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn lev(a: &[char], b: &[char]) -> usize {
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            cur[j + 1] = (prev[j + 1] + 1).min(cur[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// 0 … 1 similarity of two folded strings.
pub fn similarity(a: &str, b: &str) -> f32 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let n = a.len().max(b.len());
    if n == 0 {
        return 1.0;
    }
    1.0 - lev(&a, &b) as f32 / n as f32
}

/// Spoken spellings of the fixed vocabulary (Turkish and English pronunciations).
pub const ALIASES: &[(&str, &[&str])] = &[
    ("Claude", &["claude", "klod", "klot", "clod", "cloud kod"]),
    ("Codex", &["codex", "kodeks", "kodex", "codeks"]),
    (
        "Antigravity",
        &["antigravity", "anti gravity", "antigraviti"],
    ),
    ("AFET360", &["afet360", "afet 360", "afet uc yuz altmis"]),
    ("S", &["es", "s"]),
    ("Focus", &["focus", "fokus", "odak"]),
    (
        "VS Code",
        &["vs code", "vscode", "vi es kod", "visual studio code"],
    ),
];

#[derive(Debug, Clone, PartialEq)]
pub enum Resolution {
    /// one clear match
    Match(String),
    /// two or more close candidates: ask the user
    Ambiguous(Vec<String>),
    None,
}

const MATCH: f32 = 0.80;
/// candidates within this distance of the best are "too close to choose"
const TIE: f32 = 0.08;

/// Resolve a spoken phrase (e.g. the object of "open project …") against known names.
pub fn resolve(spoken: &str, known: &[String]) -> Resolution {
    let q = fold(spoken);
    if q.is_empty() {
        return Resolution::None;
    }
    let mut scored: Vec<(f32, &String)> = Vec::new();
    for k in known {
        let f = fold(k);
        let mut best = similarity(&q, &f);
        for (canon, al) in ALIASES {
            if fold(canon) == f {
                for a in *al {
                    best = best.max(similarity(&q, a));
                }
            }
        }
        if best >= MATCH {
            scored.push((best, k));
        }
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    match scored.as_slice() {
        [] => Resolution::None,
        [(s, k), rest @ ..] => {
            let close: Vec<String> = rest
                .iter()
                .filter(|(r, _)| s - r <= TIE)
                .map(|(_, n)| (*n).clone())
                .collect();
            if close.is_empty() {
                Resolution::Match((*k).clone())
            } else {
                let mut v = vec![(*k).clone()];
                v.extend(close);
                Resolution::Ambiguous(v)
            }
        }
    }
}
