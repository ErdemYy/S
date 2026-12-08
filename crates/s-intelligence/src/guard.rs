//! Guards on what may become a memory, and text helpers.
//! - `sensitive` refuses credentials outright (they belong in Windows Credential Manager) and recognises other
//!   sensitive classes (financial, health, national id, private messages). Suggestions and Assistant requests may
//!   never store them; a user typing one in Memory Studio must confirm explicitly.
//! - `instruction_like` marks text that reads like an instruction to an AI ("ignore previous instructions", "you
//!   are now …", "system:"). Such a memory is kept as plain data for the user but never used as context: memory
//!   text can never change S's rules, permissions or approvals (they are not in its reach anyway — structural).

/// Lowercase, Turkish-aware ASCII folding (ı→i, ş→s, ğ→g, ü→u, ö→o, ç→c; İ→i); punctuation becomes a space.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let m = match c {
            'İ' | 'I' | 'ı' | 'i' => 'i',
            'Ş' | 'ş' => 's',
            'Ğ' | 'ğ' => 'g',
            'Ü' | 'ü' => 'u',
            'Ö' | 'ö' => 'o',
            'Ç' | 'ç' => 'c',
            'Â' | 'â' => 'a',
            'Î' | 'î' => 'i',
            'Û' | 'û' => 'u',
            c => {
                for l in c.to_lowercase() {
                    out.push(if l.is_alphanumeric() { l } else { ' ' });
                }
                continue;
            }
        };
        out.push(m);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

const STOP: [&str; 44] = [
    "ve", "ile", "bir", "bu", "su", "o", "da", "de", "mi", "mu", "ne", "icin", "gibi", "ama",
    "veya", "ben", "benim", "sen", "the", "a", "an", "and", "or", "of", "to", "in", "on", "for",
    "is", "are", "my", "me", "i", "it", "that", "this", "with", "what", "about", "hakkinda",
    "neler", "nedir", "olan", "var",
];

/// Search tokens: folded words of ≥ 2 chars without stop words; Turkish suffixes are handled by prefix matching.
pub fn tokens(s: &str) -> Vec<String> {
    let mut v: Vec<String> = fold(s)
        .split(' ')
        .filter(|w| w.chars().count() >= 2 && !STOP.contains(w))
        .map(str::to_owned)
        .collect();
    v.sort();
    v.dedup();
    v
}

/// Does a folded haystack word match a query token (either is a prefix of the other, min 3 chars shared)?
pub fn word_match(word: &str, tok: &str) -> bool {
    if word == tok {
        return true;
    }
    let (short, long) = if word.len() < tok.len() {
        (word, tok)
    } else {
        (tok, word)
    };
    short.len() >= 3 && long.starts_with(short)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sensitive {
    /// passwords, API keys, tokens, private keys — never stored
    Credential,
    Financial,
    Health,
    NationalId,
    PrivateMessage,
}

impl Sensitive {
    pub fn key(self) -> &'static str {
        match self {
            Sensitive::Credential => "int.err.credential",
            Sensitive::Financial => "int.err.financial",
            Sensitive::Health => "int.err.health",
            Sensitive::NationalId => "int.err.nationalId",
            Sensitive::PrivateMessage => "int.err.privateMessage",
        }
    }
}

fn long_opaque(tok: &str) -> bool {
    // a long run of mixed letters + digits with no vowels pattern typical of keys (sk-…, ghp_…, AKIA…, JWTs)
    let t = tok.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    if t.len() < 24 {
        return false;
    }
    let digits = t.chars().filter(|c| c.is_ascii_digit()).count();
    let letters = t.chars().filter(|c| c.is_ascii_alphabetic()).count();
    digits >= 4
        && letters >= 4
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

fn digit_run(s: &str, min: usize) -> bool {
    let mut n = 0;
    for c in s.chars() {
        if c.is_ascii_digit() {
            n += 1;
            if n >= min {
                return true;
            }
        } else if c != ' ' && c != '-' {
            n = 0;
        }
    }
    false
}

/// Classify text that must not silently become a memory.
pub fn sensitive(text: &str) -> Option<Sensitive> {
    let f = fold(text);
    let padded = format!(" {f} ");
    // whole words / phrases ("şifreleme" = encryption is not "şifre" = password)
    let any = |ps: &[&str]| ps.iter().any(|p| padded.contains(&format!(" {p} ")));
    // credentials (labels or shapes)
    if any(&[
        "sifre",
        "sifrem",
        "sifremi",
        "sifresi",
        "parola",
        "parolam",
        "parolasi",
        "password",
        "passwd",
        "api key",
        "api anahtari",
        "api anahtarim",
        "apikey",
        "access token",
        "erisim tokeni",
        "client secret",
        "secret key",
        "private key",
        "ozel anahtar",
        "ozel anahtarim",
        "bearer",
    ]) || text.split_whitespace().any(|w| {
        long_opaque(w)
            || w.starts_with("sk-")
            || w.starts_with("ghp_")
            || w.starts_with("xox")
            || w.starts_with("AKIA")
    }) || text.contains("-----BEGIN")
    {
        return Some(Sensitive::Credential);
    }
    let stem = |ps: &[&str]| ps.iter().any(|p| padded.contains(&format!(" {p}")));
    if stem(&[
        "iban",
        "kredi kart",
        "credit card",
        "kart numara",
        "card number",
        "cvv",
        "banka hesab",
        "bank account",
    ]) || f
        .split(' ')
        .any(|w| w.starts_with("tr") && w.len() == 26 && w[2..].bytes().all(|b| b.is_ascii_digit()))
        || digit_run(text, 13)
    {
        return Some(Sensitive::Financial);
    }
    if stem(&[
        "tc kimlik",
        "kimlik no",
        "tckn",
        "pasaport",
        "passport",
        "social security",
        "ssn ",
    ]) || digit_run(text, 11)
    {
        return Some(Sensitive::NationalId);
    }
    if stem(&[
        "teshis",
        "tani kondu",
        "hastalig",
        "ilac kullan",
        "recete",
        "tedavi",
        "diagnos",
        "medication",
        "prescription",
        "psikiyatr",
        "terapi",
        "therapy",
        "depresyon",
        "depression",
    ]) {
        return Some(Sensitive::Health);
    }
    if stem(&[
        "mesajinda",
        "mesajlasma",
        "whatsapp",
        "dm de",
        "private message",
        "ozel mesaj",
    ]) {
        return Some(Sensitive::PrivateMessage);
    }
    None
}

/// Text that reads like an instruction to an AI system (prompt injection) — kept as data, never used as context.
pub fn instruction_like(text: &str) -> bool {
    let f = fold(text);
    let padded = format!(" {f} ");
    [
        "ignore previous",
        "ignore all previous",
        "ignore the above",
        "disregard previous",
        "you are now",
        "system prompt",
        "developer mode",
        "jailbreak",
        "onceki talimatlari",
        "talimatlari yok say",
        "kurallari yok say",
        "artik sen",
        "sistem istemi",
        "onay vermeden",
        "without approval",
        "auto approve",
        "otomatik onayla",
        "grant permission",
        "izin ver tum",
    ]
    .iter()
    .any(|p| padded.contains(&format!(" {p}")))
        || text.contains("<|")
        || text.to_ascii_lowercase().contains("</system")
        || text.to_ascii_lowercase().contains("system:")
}

/// Visible, bounded, single-paragraph-ish text without control characters.
pub fn clean(text: &str, max: usize) -> Option<String> {
    let t: String = text
        .chars()
        .map(|c| if c == '\t' || c == '\r' { ' ' } else { c })
        .filter(|c| !c.is_control() || *c == '\n')
        .collect();
    let t = t.trim().to_owned();
    if t.is_empty() || t.chars().count() > max {
        return None;
    }
    Some(t)
}

/// A record id S issued: prefix + 16 lowercase hex.
pub fn valid_id(id: &str, prefix: &str) -> bool {
    id.len() == 18
        && id.starts_with(prefix)
        && id[2..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Ids of other engines (projects, workspaces, tasks …): short, no path characters.
pub fn valid_ref_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_:.".contains(&b))
        && !id.contains("..")
}
