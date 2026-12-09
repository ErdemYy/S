//! Hints about text that may be sensitive. Simple patterns over recognised text: they miss things and they point at
//! harmless things. The Studio says so; nothing is hidden automatically and no image is called "clean".
use crate::model::{Hint, HintKind, Line};

pub fn find(lines: &[Line]) -> Vec<Hint> {
    let mut out: Vec<Hint> = Vec::new();
    for l in lines {
        let before = out.len();
        for w in &l.words {
            if let Some(kind) = word(&w.text) {
                out.push(Hint { kind, rect: w.rect });
            }
        }
        // numbers split into groups, and "password: value": the whole line is offered
        if let Some(kind) = line(&l.text)
            && !out[before..].iter().any(|h| h.kind == kind)
        {
            out.push(Hint { kind, rect: l.rect });
        }
    }
    out.truncate(200);
    out
}

fn word(w: &str) -> Option<HintKind> {
    let w = w.trim_matches(|c: char| ",;()<>\"'".contains(c));
    if let Some((a, b)) = w.split_once('@')
        && !a.is_empty()
        && b.len() > 3
        && b.contains('.')
    {
        return Some(HintKind::Email);
    }
    if w.split('.').count() == 4 && w.split('.').all(|x| x.parse::<u8>().is_ok()) {
        return Some(HintKind::Address);
    }
    const PRE: [&str; 11] = [
        "sk-",
        "ghp_",
        "gho_",
        "github_pat_",
        "xoxb-",
        "xoxp-",
        "AKIA",
        "AIza",
        "eyJ",
        "glpat-",
        "npm_",
    ];
    if w.len() >= 16 && PRE.iter().any(|p| w.starts_with(p)) {
        return Some(HintKind::Secret);
    }
    // a long mixed token: keys, hashes, session ids
    (w.len() >= 28
        && w.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_+=".contains(&b))
        && w.bytes().any(|b| b.is_ascii_digit())
        && w.bytes().any(|b| b.is_ascii_alphabetic()))
    .then_some(HintKind::Secret)
}

fn line(t: &str) -> Option<HintKind> {
    let low = t.to_lowercase();
    const LABEL: [&str; 9] = [
        "password", "parola", "şifre", "sifre", "api key", "api_key", "apikey", "secret", "token",
    ];
    for l in LABEL {
        if let Some(i) = low.find(l)
            && low[i + l.len()..]
                .trim_start()
                .strip_prefix([':', '='])
                .is_some_and(|v| v.trim().chars().count() >= 4)
        {
            return Some(HintKind::Secret);
        }
    }
    if low
        .split_once("bearer ")
        .is_some_and(|(_, v)| v.trim().len() >= 6)
    {
        return Some(HintKind::Secret);
    }
    let up: String = t
        .to_uppercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if up
        .match_indices("TR")
        .any(|(i, _)| up[i + 2..].chars().take_while(char::is_ascii_digit).count() == 24)
    {
        return Some(HintKind::Iban);
    }
    // runs of digits joined by spaces, dashes, dots or brackets
    let (mut run, mut plus) = (String::new(), false);
    for c in t.chars().chain(std::iter::once('|')) {
        match c {
            '0'..='9' => run.push(c),
            '+' if run.is_empty() => plus = true,
            ' ' | '-' | '.' | '(' | ')' => {}
            _ => {
                if let Some(k) = number(&run, plus) {
                    return Some(k);
                }
                run.clear();
                plus = false;
            }
        }
    }
    None
}

fn number(r: &str, plus: bool) -> Option<HintKind> {
    if (13..=19).contains(&r.len()) && luhn(r) {
        Some(HintKind::Card)
    } else if r.len() == 11 && tckn(r) {
        Some(HintKind::NationalId)
    } else if (plus && (10..=15).contains(&r.len())) || (r.len() == 11 && r.starts_with("05")) {
        Some(HintKind::Phone)
    } else {
        None
    }
}

fn luhn(s: &str) -> bool {
    let sum: u32 = s
        .bytes()
        .rev()
        .enumerate()
        .map(|(i, b)| {
            let d = (b - b'0') as u32;
            if i % 2 == 1 {
                d * 2 / 10 + d * 2 % 10
            } else {
                d
            }
        })
        .sum();
    sum.is_multiple_of(10) && s.bytes().any(|b| b != b'0')
}
/// Checksum of a Turkish national identity number.
fn tckn(s: &str) -> bool {
    let d: Vec<i32> = s.bytes().map(|b| (b - b'0') as i32).collect();
    let odd = d[0] + d[2] + d[4] + d[6] + d[8];
    let even = d[1] + d[3] + d[5] + d[7];
    d[0] != 0
        && (odd * 7 - even).rem_euclid(10) == d[9]
        && d[..10].iter().sum::<i32>() % 10 == d[10]
}
