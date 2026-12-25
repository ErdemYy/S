//! Markdown → a flat list of safe events (CommonMark + GitHub tables, task lists, strikethrough, footnotes, callouts and
//! `[[wiki]]` links; `pulldown-cmark`). The reading view builds DOM nodes from it with `textContent` only, and the HTML
//! export escapes every string. There is no event that carries HTML: raw HTML in a note is shown as the text it is.
//! Math and Mermaid are not rendered; they stay readable source. Nothing is fetched while parsing or showing.
use pulldown_cmark::{
    BlockQuoteKind, CodeBlockKind, Event, HeadingLevel, LinkType, Options, Parser, Tag,
    TextMergeWithOffset,
};
use serde::Serialize;
use specta::Type;

/// Containers deeper than this are flattened (a note of 100 000 `>` must not build 100 000 nested elements).
pub const MAX_NEST: usize = 40;
pub const MAX_EVENTS: usize = 80_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtMdKind")]
pub enum K {
    // containers (closed by `End`)
    P,
    H,
    Quote,
    Pre,
    Ul,
    Ol,
    Li,
    Table,
    Thead,
    Tr,
    Td,
    Em,
    Strong,
    Del,
    /// `a` = http/https/mailto address
    Link,
    /// `a` = title of the note
    Wiki,
    /// text whose link target is not allowed or does not exist in S; `a` = the target, shown as text
    Dead,
    /// `a` = footnote name
    Foot,
    End,
    // leaves
    Text,
    Code,
    /// raw HTML, as text
    Html,
    Break,
    Rule,
    /// `n` = 1 checked; `at` = byte offset of the marker's `[`
    Task,
    FootRef,
    /// picture inside S; `a` = attachment id, `v` = description
    Img,
    /// picture somewhere else; `a` = address. Never loaded.
    ImgExt,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtMd")]
pub struct Ev {
    pub k: K,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub v: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub a: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub n: Option<u32>,
}
fn ev(k: K) -> Ev {
    Ev {
        k,
        v: None,
        a: None,
        n: None,
    }
}
fn leaf(k: K, v: &str) -> Ev {
    Ev {
        v: Some(v.into()),
        ..ev(k)
    }
}
fn with(k: K, a: &str) -> Ev {
    Ev {
        a: Some(a.into()),
        ..ev(k)
    }
}

pub fn options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_GFM
        | Options::ENABLE_WIKILINKS
}

/// An address the reading view and the export may turn into a link.
pub fn safe_url(u: &str) -> bool {
    let l = u.trim_start().to_ascii_lowercase();
    (l.starts_with("https://") || l.starts_with("http://") || l.starts_with("mailto:"))
        && u.len() <= 2000
        && !u.chars().any(char::is_control)
}
/// `s-file:na0123…` → the attachment id.
pub fn file_id(u: &str) -> Option<&str> {
    u.strip_prefix("s-file:")
        .filter(|i| crate::model::valid_id(i, "na"))
}

pub fn events(body: &str) -> (Vec<Ev>, bool) {
    let mut out: Vec<Ev> = Vec::new();
    // one entry per open tag: did it produce an element?
    let mut open: Vec<bool> = Vec::new();
    let mut shown = 0usize;
    // a picture's description is its text, not its children
    let mut img: Option<(Ev, String, usize)> = None;
    let it = TextMergeWithOffset::new(Parser::new_ext(body, options()).into_offset_iter());
    for (e, at) in it {
        if out.len() >= MAX_EVENTS {
            for _ in 0..shown {
                out.push(ev(K::End));
            }
            return (out, true);
        }
        if let Some((_, alt, depth)) = &mut img {
            match e {
                Event::Start(_) => *depth += 1,
                Event::End(_) if *depth > 0 => *depth -= 1,
                Event::End(_) => {
                    if let Some((mut x, alt, _)) = img.take() {
                        x.v = Some(alt);
                        out.push(x);
                    }
                }
                Event::Text(t) | Event::Code(t) => alt.push_str(&t),
                _ => {}
            }
            continue;
        }
        match e {
            Event::Start(Tag::Image { dest_url, .. }) => {
                let x = match file_id(&dest_url) {
                    Some(id) => with(K::Img, id),
                    None => with(K::ImgExt, &dest_url),
                };
                img = Some((x, String::new(), 0));
            }
            Event::Start(t) => {
                let x = start(&t);
                let ok = x.is_some() && shown < MAX_NEST;
                if let Some(x) = x.filter(|_| ok) {
                    out.push(x);
                    shown += 1;
                }
                open.push(ok);
            }
            Event::End(_) => {
                if open.pop() == Some(true) {
                    shown -= 1;
                    out.push(ev(K::End));
                }
            }
            Event::Text(t) => out.push(leaf(K::Text, &t)),
            Event::Code(t) => out.push(leaf(K::Code, &t)),
            Event::Html(t) | Event::InlineHtml(t) => out.push(leaf(K::Html, &t)),
            Event::SoftBreak => out.push(leaf(K::Text, "\n")),
            Event::HardBreak => out.push(ev(K::Break)),
            Event::Rule => out.push(ev(K::Rule)),
            Event::TaskListMarker(on) => out.push(Ev {
                n: Some(on as u32),
                a: Some(at.start.to_string()),
                ..ev(K::Task)
            }),
            Event::FootnoteReference(n) => out.push(leaf(K::FootRef, &n)),
            Event::InlineMath(t) | Event::DisplayMath(t) => out.push(leaf(K::Code, &t)),
        }
    }
    (out, false)
}

fn start(t: &Tag<'_>) -> Option<Ev> {
    Some(match t {
        Tag::Paragraph => ev(K::P),
        Tag::Heading { level, .. } => Ev {
            n: Some(match level {
                HeadingLevel::H1 => 1,
                HeadingLevel::H2 => 2,
                HeadingLevel::H3 => 3,
                HeadingLevel::H4 => 4,
                HeadingLevel::H5 => 5,
                HeadingLevel::H6 => 6,
            }),
            ..ev(K::H)
        },
        Tag::BlockQuote(k) => Ev {
            a: k.as_ref().map(|k| {
                match k {
                    BlockQuoteKind::Note => "note",
                    BlockQuoteKind::Tip => "tip",
                    BlockQuoteKind::Important => "important",
                    BlockQuoteKind::Warning => "warning",
                    BlockQuoteKind::Caution => "caution",
                }
                .into()
            }),
            ..ev(K::Quote)
        },
        Tag::CodeBlock(k) => match k {
            CodeBlockKind::Fenced(l) => with(
                K::Pre,
                &l.split(|c: char| c.is_whitespace() || c == ',')
                    .next()
                    .unwrap_or("")
                    .chars()
                    .take(24)
                    .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '#' | '_'))
                    .collect::<String>(),
            ),
            CodeBlockKind::Indented => ev(K::Pre),
        },
        Tag::List(None) => ev(K::Ul),
        Tag::List(Some(n)) => Ev {
            n: Some((*n).min(u32::MAX as u64) as u32),
            ..ev(K::Ol)
        },
        Tag::Item => ev(K::Li),
        Tag::FootnoteDefinition(n) => with(K::Foot, n),
        Tag::Table(_) => ev(K::Table),
        Tag::TableHead => ev(K::Thead),
        Tag::TableRow => ev(K::Tr),
        Tag::TableCell => ev(K::Td),
        Tag::Emphasis => ev(K::Em),
        Tag::Strong => ev(K::Strong),
        Tag::Strikethrough => ev(K::Del),
        Tag::Link {
            link_type: LinkType::WikiLink { .. },
            dest_url,
            ..
        } => with(K::Wiki, dest_url),
        Tag::Link {
            link_type,
            dest_url,
            ..
        } => {
            let url = if matches!(link_type, LinkType::Email) && !dest_url.starts_with("mailto:") {
                format!("mailto:{dest_url}")
            } else {
                dest_url.to_string()
            };
            if safe_url(&url) {
                with(K::Link, &url)
            } else {
                with(K::Dead, &url)
            }
        }
        _ => return None,
    })
}

pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            _ => o.push(c),
        }
    }
    o
}

/// Where a link or picture of an exported note points; `None` = only its text stays.
pub struct Targets<'a> {
    pub wiki: &'a dyn Fn(&str) -> Option<String>,
    pub image: &'a dyn Fn(&str) -> Option<String>,
}

/// A complete HTML document: no script, no style from the note, and a policy that forbids loading anything but the
/// exported pictures next to it.
pub fn html(title: &str, body: &str, lang: &str, t: &Targets<'_>) -> String {
    let lang = if lang == "en" { "en" } else { "tr" };
    format!(
        "<!doctype html>\n<html lang=\"{lang}\"><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src 'self' file:; style-src 'unsafe-inline'\"><title>{0}</title><style>body{{max-width:76ch;margin:40px auto;padding:0 20px;font:16px/1.65 system-ui,sans-serif}}pre{{overflow:auto;padding:12px;background:#f3f3f1}}table{{border-collapse:collapse}}td,th{{border:1px solid #ccc;padding:4px 10px;text-align:left}}blockquote{{margin:0;padding-left:16px;border-left:3px solid #ccc}}img{{max-width:100%}}</style></head><body>\n<h1>{0}</h1>\n{1}</body></html>\n",
        esc(title),
        fragment(body, t)
    )
}

fn fragment(body: &str, t: &Targets<'_>) -> String {
    let (evs, _) = events(body);
    let mut o = String::with_capacity(body.len() * 2);
    let mut close: Vec<String> = Vec::new();
    // cells of the first row are headers
    let mut head = false;
    for e in &evs {
        let a = e.a.as_deref().unwrap_or("");
        let v = e.v.as_deref().unwrap_or("");
        let mut tag = |o: &mut String, open: String, end: &str| {
            o.push_str(&open);
            close.push(end.to_owned());
        };
        match e.k {
            K::P => tag(&mut o, "<p>".into(), "</p>\n"),
            K::H => {
                let n = e.n.unwrap_or(1).clamp(1, 6);
                tag(&mut o, format!("<h{n}>"), &format!("</h{n}>\n"));
            }
            K::Quote => tag(&mut o, "<blockquote>".into(), "</blockquote>\n"),
            K::Pre => tag(&mut o, "<pre><code>".into(), "</code></pre>\n"),
            K::Ul => tag(&mut o, "<ul>\n".into(), "</ul>\n"),
            K::Ol => tag(
                &mut o,
                format!("<ol start=\"{}\">\n", e.n.unwrap_or(1)),
                "</ol>\n",
            ),
            K::Li => tag(&mut o, "<li>".into(), "</li>\n"),
            K::Table => tag(&mut o, "<table>\n".into(), "</table>\n"),
            K::Thead => {
                head = true;
                tag(&mut o, "<tr>".into(), "</tr>\n");
            }
            K::Tr => {
                head = false;
                tag(&mut o, "<tr>".into(), "</tr>\n");
            }
            K::Td if head => tag(&mut o, "<th>".into(), "</th>"),
            K::Td => tag(&mut o, "<td>".into(), "</td>"),
            K::Em => tag(&mut o, "<em>".into(), "</em>"),
            K::Strong => tag(&mut o, "<strong>".into(), "</strong>"),
            K::Del => tag(&mut o, "<del>".into(), "</del>"),
            K::Link => tag(
                &mut o,
                format!("<a rel=\"noreferrer noopener\" href=\"{}\">", esc(a)),
                "</a>",
            ),
            K::Wiki => match (t.wiki)(a) {
                Some(h) => tag(&mut o, format!("<a href=\"{}\">", esc(&h)), "</a>"),
                None => tag(&mut o, "<span>".into(), "</span>"),
            },
            K::Dead => tag(&mut o, "<span>".into(), "</span>"),
            K::Foot => tag(
                &mut o,
                format!("<div><sup>{}</sup> ", esc(a)),
                "</div>\n",
            ),
            K::End => o.push_str(&close.pop().unwrap_or_default()),
            K::Text | K::Html => o.push_str(&esc(v)),
            K::Code => o.push_str(&format!("<code>{}</code>", esc(v))),
            K::Break => o.push_str("<br>\n"),
            K::Rule => o.push_str("<hr>\n"),
            K::Task => o.push_str(if e.n == Some(1) { "☑ " } else { "☐ " }),
            K::FootRef => o.push_str(&format!("<sup>{}</sup>", esc(v))),
            K::Img => match (t.image)(a) {
                Some(p) => o.push_str(&format!(
                    "<img alt=\"{}\" src=\"{}\">",
                    esc(v),
                    esc(&p)
                )),
                None => o.push_str(&esc(v)),
            },
            K::ImgExt => o.push_str(&esc(v)),
        }
    }
    while let Some(c) = close.pop() {
        o.push_str(&c);
    }
    o
}

/// Readable plain text (no Markdown marks).
pub fn plain(body: &str) -> String {
    let (evs, _) = events(body);
    let mut o = String::with_capacity(body.len());
    let mut open: Vec<K> = Vec::new();
    for e in &evs {
        let v = e.v.as_deref().unwrap_or("");
        match e.k {
            K::Text | K::Html | K::Code | K::FootRef => o.push_str(v),
            K::Break => o.push('\n'),
            K::Rule => o.push_str("----\n\n"),
            K::Task => o.push_str(if e.n == Some(1) { "[x] " } else { "[ ] " }),
            K::Img | K::ImgExt => o.push_str(v),
            K::End => match open.pop() {
                Some(K::P | K::H | K::Pre | K::Quote | K::Table) => {
                    while o.ends_with('\n') {
                        o.pop();
                    }
                    o.push_str("\n\n");
                }
                Some(K::Li | K::Tr | K::Thead) if !o.ends_with('\n') => o.push('\n'),
                Some(K::Td) => o.push('\t'),
                _ => {}
            },
            K::Li => {
                let depth = open
                    .iter()
                    .filter(|k| matches!(k, K::Ul | K::Ol))
                    .count()
                    .saturating_sub(1);
                if !o.is_empty() && !o.ends_with('\n') {
                    o.push('\n');
                }
                o.push_str(&"  ".repeat(depth));
                o.push_str("- ");
                open.push(K::Li);
            }
            k => open.push(k),
        }
    }
    o.trim().to_owned() + "\n"
}

/// Replace the targets of links and pictures (never inside code). `f(is_image, target, text)` returns the whole
/// replacement for that piece of Markdown, or `None` to leave it as it is.
pub fn rewrite(body: &str, mut f: impl FnMut(bool, &str, &str) -> Option<String>) -> String {
    let mut edits: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    let mut cur: Option<(bool, String, String, std::ops::Range<usize>, usize)> = None;
    for (e, at) in Parser::new_ext(body, options()).into_offset_iter() {
        if let Some((image, target, text, range, depth)) = &mut cur {
            match e {
                Event::Start(_) => *depth += 1,
                Event::End(_) if *depth > 0 => *depth -= 1,
                Event::End(_) => {
                    if let Some(r) = f(*image, target, text) {
                        edits.push((range.clone(), r));
                    }
                    cur = None;
                }
                Event::Text(t) | Event::Code(t) => text.push_str(&t),
                _ => {}
            }
            continue;
        }
        match e {
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                ..
            }) => {
                // only the forms whose whole text is the link itself
                if matches!(link_type, LinkType::Inline | LinkType::WikiLink { .. }) {
                    let target = if matches!(link_type, LinkType::WikiLink { .. }) {
                        format!("[[{dest_url}")
                    } else {
                        dest_url.to_string()
                    };
                    cur = Some((false, target, String::new(), at, 0));
                }
            }
            Event::Start(Tag::Image {
                link_type,
                dest_url,
                ..
            }) if matches!(link_type, LinkType::Inline | LinkType::WikiLink { .. }) => {
                cur = Some((true, dest_url.to_string(), String::new(), at, 0));
            }
            _ => {}
        }
    }
    let mut out = String::with_capacity(body.len());
    let mut pos = 0;
    for (r, s) in edits {
        if r.start < pos || r.end > body.len() {
            continue;
        }
        out.push_str(&body[pos..r.start]);
        out.push_str(&s);
        pos = r.end;
    }
    out.push_str(&body[pos..]);
    out
}

/// Characters that would end a link's text or a wiki link.
pub fn link_text(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '[' | ']' | '|' | '\n' | '\r'))
        .collect()
}
