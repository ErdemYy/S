//! Search form of text, query parsing and snippets.
//!
//! - `fold` maps **each character to exactly one character** (Turkish-aware lower case, Turkish letters and common
//!   Latin diacritics to their base letter: `İ I ı → i`, `ş → s`, `ğ → g`, `ç → c`, `ö → o`, `ü → u`, `â → a` …).
//!   Because the mapping is 1:1 in characters, a match found in the folded text sits at the same character
//!   positions in the original text — snippets and highlights are cut from the original without re-tokenising.
//! - The index stores folded text; queries are folded the same way, so `ışık`, `IŞIK`, `isik` and `Işık` all match.
//! - `parse_query` turns user input into terms and phrases made only of letters/digits; `fts_expr` quotes every
//!   token, so FTS5 syntax (`AND`, `NEAR`, `*`, `:`, `^`, quotes, parentheses) in user input is never interpreted.
//!   This is keyword search: no semantic or AI matching is implied.

/// One character's search form.
pub fn fold_char(c: char) -> char {
    match c {
        'İ' | 'I' | 'ı' | 'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' | 'Ï' => 'i',
        'Ş' | 'ş' => 's',
        'Ğ' | 'ğ' => 'g',
        'Ç' | 'ç' => 'c',
        'Ö' | 'ö' | 'ò' | 'ó' | 'ô' | 'õ' | 'Ò' | 'Ó' | 'Ô' | 'Õ' => 'o',
        'Ü' | 'ü' | 'ù' | 'ú' | 'û' | 'Ù' | 'Ú' | 'Û' => 'u',
        'Â' | 'â' | 'à' | 'á' | 'ã' | 'ä' | 'å' | 'À' | 'Á' | 'Ã' | 'Ä' | 'Å' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
        'ñ' | 'Ñ' => 'n',
        _ => {
            let mut l = c.to_lowercase();
            match (l.next(), l.next()) {
                (Some(x), None) => x,
                _ => c,
            }
        }
    }
}

/// Search form of a string (same number of characters as the input).
pub fn fold(s: &str) -> String {
    s.chars().map(fold_char).collect()
}

/// Token characters (matches the FTS5 `unicode61` tokenizer closely enough for our quoted tokens).
fn is_token_char(c: char) -> bool {
    c.is_alphanumeric()
}

pub const MAX_QUERY_CHARS: usize = 200;
pub const MAX_TOKENS: usize = 12;
pub const MAX_TOKEN_CHARS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueryError {
    Empty,
    TooLong,
    TooManyTerms,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ParsedQuery {
    /// single folded words (all must match)
    pub terms: Vec<String>,
    /// folded phrases ("exact words in this order"), each ≥ 1 word
    pub phrases: Vec<Vec<String>>,
    /// the last term is matched as a prefix (typing in progress)
    pub prefix_last: bool,
}

impl ParsedQuery {
    /// Every folded word to highlight.
    pub fn needles(&self) -> Vec<String> {
        let mut v: Vec<String> = self.terms.clone();
        for p in &self.phrases {
            v.extend(p.iter().cloned());
        }
        v.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
        v.dedup();
        v
    }
}

fn words(s: &str) -> Vec<String> {
    fold(s)
        .split(|c: char| !is_token_char(c))
        .filter(|w| !w.is_empty())
        .map(|w| w.chars().take(MAX_TOKEN_CHARS).collect())
        .collect()
}

/// Parse user input: `"exact phrase"` in double quotes, other words are terms. Control characters are refused by
/// the IPC layer; here only letters/digits survive.
pub fn parse_query(q: &str) -> Result<ParsedQuery, QueryError> {
    if q.chars().count() > MAX_QUERY_CHARS {
        return Err(QueryError::TooLong);
    }
    let mut out = ParsedQuery::default();
    let mut in_quote = false;
    let mut buf = String::new();
    let flush = |buf: &mut String, quoted: bool, out: &mut ParsedQuery| {
        let w = words(buf);
        if quoted {
            if !w.is_empty() {
                out.phrases.push(w);
            }
        } else {
            out.terms.extend(w);
        }
        buf.clear();
    };
    for c in q.chars() {
        if c == '"' {
            flush(&mut buf, in_quote, &mut out);
            in_quote = !in_quote;
        } else {
            buf.push(c);
        }
    }
    let trailing_space = q.ends_with(|c: char| c.is_whitespace());
    let last_unquoted = !in_quote && !buf.is_empty();
    flush(&mut buf, in_quote, &mut out);
    let n = out.terms.len() + out.phrases.iter().map(Vec::len).sum::<usize>();
    if n == 0 {
        return Err(QueryError::Empty);
    }
    if n > MAX_TOKENS {
        return Err(QueryError::TooManyTerms);
    }
    out.prefix_last = last_unquoted
        && !trailing_space
        && out.terms.last().is_some_and(|t| t.chars().count() >= 2);
    Ok(out)
}

/// FTS5 expression: every token double-quoted (tokens hold letters/digits only), joined with AND.
pub fn fts_expr(p: &ParsedQuery) -> String {
    let mut parts: Vec<String> = Vec::new();
    for (i, t) in p.terms.iter().enumerate() {
        let star = if p.prefix_last && i + 1 == p.terms.len() {
            "*"
        } else {
            ""
        };
        parts.push(format!("\"{t}\"{star}"));
    }
    for ph in &p.phrases {
        parts.push(format!("\"{}\"", ph.join(" ")));
    }
    parts.join(" AND ")
}

/// A piece of a snippet; `hit` pieces are highlighted by the UI (rendered as text, never as HTML).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Seg {
    pub text: String,
    pub hit: bool,
}

/// A window of `text` around the first match of any needle, with every needle occurrence marked. Matches are found
/// in the folded text at word starts and mapped back 1:1 to the original characters. Without a match the start of
/// the text is returned. `width` is the window size in characters.
pub fn snippet(text: &str, needles: &[String], width: usize) -> Vec<Seg> {
    let orig: Vec<char> = text.chars().collect();
    let folded: Vec<char> = orig.iter().map(|&c| fold_char(c)).collect();
    let needles: Vec<Vec<char>> = needles
        .iter()
        .filter(|n| !n.is_empty())
        .map(|n| n.chars().collect())
        .collect();
    let at_word_start = |i: usize| i == 0 || !is_token_char(folded[i - 1]);
    let matches_at = |i: usize| -> Option<usize> {
        if !at_word_start(i) {
            return None;
        }
        needles
            .iter()
            .find(|n| folded.len() >= i + n.len() && folded[i..i + n.len()] == n[..])
            .map(|n| n.len())
    };
    let first = (0..folded.len()).find(|&i| matches_at(i).is_some());
    let (start, end) = match first {
        Some(i) => {
            let s = i.saturating_sub(width / 3);
            // start at a word boundary when one is near
            let s = (s..i)
                .find(|&k| k == 0 || folded[k - 1].is_whitespace())
                .unwrap_or(s);
            (s, (s + width).min(orig.len()))
        }
        None => (0, width.min(orig.len())),
    };
    let mut out: Vec<Seg> = Vec::new();
    let push = |out: &mut Vec<Seg>, s: String, hit: bool| {
        if s.is_empty() {
            return;
        }
        match out.last_mut() {
            Some(l) if l.hit == hit => l.text.push_str(&s),
            _ => out.push(Seg { text: s, hit }),
        }
    };
    if start > 0 {
        push(&mut out, "…".into(), false);
    }
    let mut i = start;
    while i < end {
        if let Some(n) = matches_at(i) {
            let e = (i + n).min(end);
            push(&mut out, orig[i..e].iter().collect(), true);
            i = e;
        } else {
            let c = orig[i];
            push(
                &mut out,
                if c.is_control() { ' ' } else { c }.to_string(),
                false,
            );
            i += 1;
        }
    }
    if end < orig.len() {
        push(&mut out, "…".into(), false);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turkish_folding_is_one_to_one() {
        for s in ["IŞIK ışık İstanbul Çağrı Öğün Ülkü", "naïve café — ß x"] {
            assert_eq!(fold(s).chars().count(), s.chars().count(), "{s}");
        }
        assert_eq!(fold("IŞIK"), "isik");
        assert_eq!(fold("ışık"), "isik");
        assert_eq!(fold("İstanbul"), "istanbul");
        assert_eq!(fold("Çağrı Öğün Ülkü"), "cagri ogun ulku");
        assert_eq!(fold("Café"), "cafe");
    }

    #[test]
    fn queries_quote_every_token() {
        let p = parse_query("Işık ağı").unwrap();
        assert_eq!(p.terms, vec!["isik", "agi"]);
        assert!(p.prefix_last);
        assert_eq!(fts_expr(&p), "\"isik\" AND \"agi\"*");
        let p = parse_query("\"mimari karar\" adr ").unwrap();
        assert_eq!(p.phrases, vec![vec!["mimari", "karar"]]);
        assert!(!p.prefix_last);
        assert_eq!(fts_expr(&p), "\"adr\" AND \"mimari karar\"");
        // FTS5 operators and syntax in input are plain words or dropped
        let p = parse_query("a* OR b NEAR(c) col:d ^e \"f").unwrap();
        let e = fts_expr(&p);
        assert!(!e.contains('(') && !e.contains(':') && !e.contains('^'));
        assert!(e.contains("\"or\"") && e.contains("\"near\""));
        assert_eq!(parse_query("  \"\" ** ::"), Err(QueryError::Empty));
        assert_eq!(parse_query(&"a ".repeat(13)), Err(QueryError::TooManyTerms));
        assert_eq!(parse_query(&"x".repeat(201)), Err(QueryError::TooLong));
    }

    #[test]
    fn snippet_maps_folded_hits_to_original_text() {
        let t = "Giriş. Bu belgede IŞIK sensörü ve ışık ölçümü anlatılır.";
        let s = snippet(t, &["isik".into()], 200);
        let hits: Vec<&str> = s
            .iter()
            .filter(|x| x.hit)
            .map(|x| x.text.as_str())
            .collect();
        assert_eq!(hits, vec!["IŞIK", "ışık"]);
        let joined: String = s.iter().map(|x| x.text.as_str()).collect();
        assert_eq!(joined, t);
        // word starts only: "isik" does not hit inside "kisikl"
        let s = snippet("kısıklık", &["isik".into()], 50);
        assert!(s.iter().all(|x| !x.hit));
        // a long text is cut around the first hit
        let long = format!("{} hedef {}", "a ".repeat(500), "b ".repeat(500));
        let s = snippet(&long, &["hedef".into()], 60);
        assert!(s.first().unwrap().text.starts_with('…'));
        assert!(s.iter().any(|x| x.hit && x.text == "hedef"));
    }
}
