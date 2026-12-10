//! Netscape bookmark HTML (the format every browser exports). The file is untrusted text: it is scanned for `<H3>`
//! folders and `<A HREF>` links only, nothing is rendered or executed, only http(s) addresses are kept, and size,
//! count and depth are bounded. S Browser never opens another browser's own database.
use serde::Serialize;

pub const MAX_BYTES: usize = 10 * 1024 * 1024;
pub const MAX_ITEMS: usize = 20_000;
pub const MAX_DEPTH: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// folder path from the import root (names), outermost first
    pub path: Vec<String>,
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Parsed {
    pub items: Vec<Item>,
    /// links dropped because the address was not http(s) (javascript:, data:, file:, place: …)
    pub skipped: u32,
    pub truncated: bool,
}

fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest[..rest.len().min(12)].find(';');
        let Some(end) = end else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let ent = &rest[1..end];
        let ch = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" | "#39" => Some('\''),
            "nbsp" => Some(' '),
            e if e.starts_with("#x") || e.starts_with("#X") => u32::from_str_radix(&e[2..], 16)
                .ok()
                .and_then(char::from_u32),
            e if e.starts_with('#') => e[1..].parse::<u32>().ok().and_then(char::from_u32),
            _ => None,
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in s.chars() {
        match c {
            '<' => inside = true,
            '>' => inside = false,
            c if !inside => out.push(c),
            _ => {}
        }
    }
    crate::clean_text(&decode_entities(&out), 300)
}

/// Value of attribute `name` in a tag's text (`HREF="…"`, case-insensitive, quoted or bare).
fn attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = lower[from..].find(name) {
        let at = from + i;
        from = at + name.len();
        // whole attribute name only
        if at > 0 && lower.as_bytes()[at - 1].is_ascii_alphanumeric() {
            continue;
        }
        let rest = tag[at + name.len()..].trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        let rest = rest.trim_start();
        let v = if let Some(r) = rest.strip_prefix('"') {
            r.split('"').next()
        } else if let Some(r) = rest.strip_prefix('\'') {
            r.split('\'').next()
        } else {
            rest.split(|c: char| c.is_whitespace() || c == '>').next()
        };
        return v.map(decode_entities);
    }
    None
}

/// Parses an exported bookmark file. Never fails: unknown markup is ignored.
pub fn parse(html: &str) -> Parsed {
    let mut p = Parsed::default();
    let src = if html.len() > MAX_BYTES {
        p.truncated = true;
        let mut end = MAX_BYTES;
        while !html.is_char_boundary(end) {
            end -= 1;
        }
        &html[..end]
    } else {
        html
    };
    let lower = src.to_ascii_lowercase();
    let mut path: Vec<String> = vec![];
    let mut pending_folder: Option<String> = None;
    let mut i = 0;
    while let Some(off) = lower[i..].find('<') {
        let at = i + off;
        let Some(close) = lower[at..].find('>') else {
            break;
        };
        let tag_end = at + close + 1;
        let tag = &lower[at..tag_end];
        if tag.starts_with("<h3") {
            let end = lower[tag_end..]
                .find("</h3")
                .map_or(lower.len(), |e| tag_end + e);
            pending_folder = Some(strip_tags(&src[tag_end..end]));
            i = end;
            continue;
        } else if tag.starts_with("<dl") {
            if path.len() < MAX_DEPTH {
                path.push(pending_folder.take().unwrap_or_default());
            } else {
                p.truncated = true;
            }
        } else if tag.starts_with("</dl") {
            path.pop();
        } else if tag.starts_with("<a ") || tag.starts_with("<a\t") {
            let end = lower[tag_end..]
                .find("</a")
                .map_or(lower.len(), |e| tag_end + e);
            let href = attr(&src[at..tag_end], "href").unwrap_or_default();
            let title = strip_tags(&src[tag_end..end]);
            let ok = href.len() <= crate::addr::MAX_URL
                && url::Url::parse(href.trim()).is_ok_and(|u| {
                    matches!(u.scheme(), "http" | "https") && u.host_str().is_some()
                });
            if ok {
                if p.items.len() >= MAX_ITEMS {
                    p.truncated = true;
                    break;
                }
                p.items.push(Item {
                    // the outermost <DL> is the file's root, not a folder
                    path: path
                        .iter()
                        .skip(1)
                        .filter(|s| !s.is_empty())
                        .cloned()
                        .collect(),
                    title: if title.is_empty() {
                        href.trim().to_string()
                    } else {
                        title
                    },
                    url: href.trim().to_string(),
                });
            } else {
                p.skipped += 1;
            }
            i = end;
            continue;
        }
        i = tag_end;
    }
    p
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// A folder tree node for export.
pub enum Node {
    Folder {
        title: String,
        children: Vec<Node>,
    },
    Link {
        title: String,
        url: String,
        added_s: i64,
    },
}

/// Netscape bookmark HTML; every value is escaped.
pub fn export(nodes: &[Node]) -> String {
    fn walk(out: &mut String, nodes: &[Node], depth: usize) {
        let pad = "    ".repeat(depth);
        for n in nodes {
            match n {
                Node::Folder { title, children } => {
                    out.push_str(&format!("{pad}<DT><H3>{}</H3>\n{pad}<DL><p>\n", esc(title)));
                    walk(out, children, depth + 1);
                    out.push_str(&format!("{pad}</DL><p>\n"));
                }
                Node::Link {
                    title,
                    url,
                    added_s,
                } => out.push_str(&format!(
                    "{pad}<DT><A HREF=\"{}\" ADD_DATE=\"{added_s}\">{}</A>\n",
                    esc(url),
                    esc(title)
                )),
            }
        }
    }
    let mut out = String::from(
        "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n",
    );
    walk(&mut out, nodes, 1);
    out.push_str("</DL><p>\n");
    out
}
