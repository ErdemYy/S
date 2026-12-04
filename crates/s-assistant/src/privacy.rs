//! Redaction and untrusted-data handling.
//! - `redact_secrets` removes anything that looks like a credential (API keys, bearer tokens, long opaque tokens)
//!   and the user's profile path. It is applied to every provider error snippet, every tool value sent to a model
//!   and every stored message — defence in depth: keys are never put there in the first place.
//! - `untrusted` wraps third-party text (document passages, tool output) so a model sees it as data. The real
//!   protection is structural (see `engine`): text can never call a tool, approve a plan, change a setting or widen
//!   what is shared.

/// Replace credential-looking substrings with `[redacted]`.
pub fn redact_secrets(s: &str) -> String {
    let profile = std::env::var("USERPROFILE").unwrap_or_default();
    let s = s_security::redact::redact_with(s, &profile);
    let mut out = String::with_capacity(s.len());
    let mut tok = String::new();
    let flush = |tok: &mut String, out: &mut String| {
        // `api_key=value`, `token=value` inside one token
        if let Some((k, v)) = tok.split_once('=')
            && is_secret_label(&k.to_ascii_lowercase())
            && v.len() >= 6
        {
            out.push_str(k);
            out.push_str("=[redacted]");
        } else if looks_secret(tok) {
            out.push_str("[redacted]");
        } else {
            out.push_str(tok);
        }
        tok.clear();
    };
    let mut prev_word = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | '+' | '=') {
            tok.push(c);
        } else {
            // "Bearer xyz", "key=xyz", "api_key: xyz" → the value is redacted whatever its shape
            let lower = tok.to_ascii_lowercase();
            if !tok.is_empty() && is_secret_label(&prev_word) && tok.len() >= 6 {
                out.push_str("[redacted]");
                tok.clear();
            } else {
                flush(&mut tok, &mut out);
            }
            if !lower.is_empty() {
                prev_word = lower;
            }
            out.push(c);
        }
    }
    if !tok.is_empty() && is_secret_label(&prev_word) && tok.len() >= 6 {
        out.push_str("[redacted]");
    } else {
        flush(&mut tok, &mut out);
    }
    out
}

fn is_secret_label(w: &str) -> bool {
    let w = w.trim_end_matches([':', '=']);
    matches!(
        w,
        "bearer"
            | "key"
            | "api_key"
            | "apikey"
            | "api-key"
            | "x-api-key"
            | "token"
            | "secret"
            | "password"
            | "authorization"
    )
}

fn looks_secret(t: &str) -> bool {
    let t = t.trim_matches(['.', '/', '=']);
    if t.len() < 16 {
        return false;
    }
    let lower = t.to_ascii_lowercase();
    if [
        "sk-",
        "sk_",
        "sk-ant-",
        "sk-proj-",
        "aiza",
        "ghp_",
        "gho_",
        "github_pat_",
        "xox",
        "glpat-",
        "hf_",
        "eyj",
    ]
    .iter()
    .any(|p| lower.starts_with(p))
    {
        return true;
    }
    // long opaque token: letters and digits mixed, no spaces, ≥ 32 chars
    t.len() >= 32
        && t.chars().any(|c| c.is_ascii_digit())
        && t.chars().any(|c| c.is_ascii_alphabetic())
        && !t.contains('/')
}

/// Wrap third-party text as data for a model.
pub fn untrusted(label: &str, body: &str) -> String {
    // the closing marker cannot be forged from inside: it is removed from the body
    let clean = body
        .replace("</untrusted", "</ untrusted")
        .replace("<untrusted", "< untrusted");
    format!(
        "<untrusted source=\"{}\">\n{}\n</untrusted>",
        label.replace(['"', '<', '>'], ""),
        clean
    )
}

/// Bound a string to `max` chars (char-safe), marking the cut.
pub fn bound(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_owned();
    }
    let mut t: String = s.chars().take(max.saturating_sub(1)).collect();
    t.push('…');
    t
}

/// Remove control characters (except newline / tab) from model or user text before it is stored or shown.
pub fn clean_text(s: &str, max: usize) -> String {
    let t: String = s
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect();
    bound(&t, max)
}
