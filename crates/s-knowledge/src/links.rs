//! Relationships that are **stated**, never guessed: relative Markdown links between documents of the same source
//! (resolved and then verified against the index) and `[[Note title]]` links between notes. Similar words never
//! create a relationship.

/// Raw link targets of a Markdown text: inline `[x](target)` / `![x](target)` and reference definitions
/// `[id]: target`. Bounded (at most `max`).
pub fn md_targets(text: &str, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    let b = text.as_bytes();
    let mut i = 0;
    while i + 1 < b.len() && out.len() < max {
        if b[i] == b']' && b[i + 1] == b'(' {
            let start = i + 2;
            if let Some(len) = text[start..].find(')')
                && len <= 512
            {
                out.push(text[start..start + len].to_string());
                i = start + len;
                continue;
            }
        }
        i += 1;
    }
    for line in text.lines() {
        if out.len() >= max {
            break;
        }
        let t = line.trim_start();
        if t.starts_with('[')
            && let Some(p) = t.find("]:")
            && p > 1
        {
            out.push(t[p + 2..].trim().to_string());
        }
    }
    out
}

fn pct_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut v = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let h = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).ok()?, 16).ok()?;
            v.push(h);
            i += 3;
        } else {
            v.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(v).ok()
}

/// Resolve a raw target against the document `base_rel` (`docs/a.md`). Only plain relative file references are
/// accepted: no scheme, no drive, no absolute or UNC path, no escaping above the source root.
pub fn resolve(base_rel: &str, raw: &str) -> Option<String> {
    let t = raw.trim();
    let t = t.strip_prefix('<').unwrap_or(t);
    let t = t.split([' ', '>', '"']).next()?; // drop an optional "title"
    let t = t.split(['#', '?']).next()?;
    if t.is_empty() || t.contains(':') || t.starts_with('/') || t.starts_with('\\') {
        return None;
    }
    let t = pct_decode(t)?;
    if t.chars().any(char::is_control) {
        return None;
    }
    let mut parts: Vec<&str> = base_rel.split('/').collect();
    parts.pop(); // the document's own name
    for seg in t.split(['/', '\\']) {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            s => parts.push(s),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// `[[Note title]]` / `[[Note title|shown text]]` occurrences in a note body (the title, trimmed, ≤ 200 chars each, at
/// most `max`). Code blocks and inline code are text, not links.
pub fn wiki_titles(body: &str, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut fence: Option<&str> = None;
    for line in body.lines() {
        let t = line.trim_start();
        if let Some(f) = fence {
            if t.starts_with(f) {
                fence = None;
            }
            continue;
        }
        fence = ["```", "~~~"].into_iter().find(|f| t.starts_with(f));
        if fence.is_some() || !line.contains("[[") {
            continue;
        }
        // an unpaired backtick is an ordinary character
        let parts: Vec<&str> = line.split('`').collect();
        for (i, p) in parts.iter().enumerate() {
            if i % 2 == 0 || i + 1 == parts.len() {
                wiki_in(p, max, &mut out);
            }
        }
        if out.len() >= max {
            break;
        }
    }
    out
}

fn wiki_in(text: &str, max: usize, out: &mut Vec<String>) {
    let mut rest = text;
    while let Some(a) = rest.find("[[") {
        let after = &rest[a + 2..];
        let Some(b) = after.find("]]") else { break };
        let t = after[..b].split('|').next().unwrap_or("").trim();
        if !t.is_empty() && t.chars().count() <= 200 && !t.contains('\n') {
            out.push(t.to_string());
            if out.len() >= max {
                break;
            }
        }
        rest = &after[b + 2..];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_targets_resolve_inside_the_source_only() {
        let md = "See [ADR](adr/0001-x.md#karar) and ![img](../assets/a.png \"t\").\n[ref]: ../README.md\n[web](https://example.com) [abs](C:/Windows/win.ini) [up](../../../x.md) [mail](mailto:a@b)";
        let raw = md_targets(md, 50);
        let res: Vec<Option<String>> = raw.iter().map(|r| resolve("docs/index.md", r)).collect();
        assert_eq!(res[0].as_deref(), Some("docs/adr/0001-x.md"));
        assert_eq!(res[1].as_deref(), Some("assets/a.png"));
        assert!(res.contains(&Some("README.md".to_string())));
        assert_eq!(resolve("docs/index.md", "https://example.com"), None);
        assert_eq!(resolve("docs/index.md", "C:/Windows/win.ini"), None);
        assert_eq!(
            resolve("docs/index.md", "../../../x.md"),
            None,
            "cannot climb above the source"
        );
        assert_eq!(resolve("docs/index.md", "/etc/passwd"), None);
        assert_eq!(resolve("docs/index.md", "\\\\server\\share\\x.md"), None);
        assert_eq!(
            resolve("a.md", "Mimari%20Notlar.md").as_deref(),
            Some("Mimari Notlar.md")
        );
        assert_eq!(md_targets(&"[a](b) ".repeat(100), 10).len(), 10);
    }

    #[test]
    fn wiki_links() {
        assert_eq!(
            wiki_titles("bkz. [[Toplantı 1]] ve [[ Karar ]] [[]] [[açık", 10),
            vec!["Toplantı 1", "Karar"]
        );
        assert_eq!(
            wiki_titles(
                "[[Uzun Başlık|kısa]]\n`[[kod]]` [[A]]\n```\n[[blok]]\n```\n[[B]]",
                10
            ),
            vec!["Uzun Başlık", "A", "B"]
        );
    }
}
