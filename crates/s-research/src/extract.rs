//! Text and metadata out of untrusted HTML, plain text and Markdown. Streaming tokenizer, no DOM, no script, no
//! style, no rendering: the result is plain text that the Studio shows as text (React escapes it) and exports escape
//! again. Everything is bounded; metadata is taken only where the page states it (`<meta>`, `<link rel=canonical>`,
//! JSON-LD) and never guessed.
use crate::limits;
use html5ever::tokenizer::states::RawKind;
use html5ever::tokenizer::{
    BufferQueue, CharacterTokens, TagKind, TagToken, Token, TokenSink, TokenSinkResult, Tokenizer,
    TokenizerOpts,
};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Extracted {
    pub title: String,
    pub text: String,
    pub headings: Vec<String>,
    pub canonical: Option<String>,
    pub description: Option<String>,
    pub authors: Vec<String>,
    pub published: Option<String>,
    pub modified: Option<String>,
    pub doi: Option<String>,
    pub site: Option<String>,
    pub venue: Option<String>,
    /// absolute http(s) links inside the main content, first ones only
    pub links: Vec<String>,
    /// almost no text but scripts: the page is built by JavaScript
    pub dynamic: bool,
    /// the text was longer than kept
    pub cut: bool,
}

const SKIP: [&str; 14] = [
    "script", "style", "noscript", "template", "svg", "iframe", "nav", "footer", "aside", "form",
    "button", "select", "textarea", "head",
];
const BLOCK: [&str; 24] = [
    "p",
    "div",
    "section",
    "article",
    "main",
    "li",
    "ul",
    "ol",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "pre",
    "blockquote",
    "table",
    "tr",
    "td",
    "th",
    "dd",
    "dt",
    "figcaption",
    "header",
];
/// class / id words of page furniture (cookie banners, menus, share bars …)
const FURNITURE: [&str; 16] = [
    "cookie",
    "consent",
    "banner",
    "advert",
    "sidebar",
    "menu",
    "navbar",
    "breadcrumb",
    "footer",
    "share",
    "social",
    "comment",
    "related",
    "promo",
    "newsletter",
    "subscribe",
];
const LINKS: usize = 50;
const JSONLD: usize = 64 * 1024;

#[derive(Default)]
struct State {
    depth: HashMap<String, i32>,
    /// (element, depth at which it opened)
    skip: Vec<(String, i32)>,
    main: Option<(String, i32)>,
    all: String,
    main_text: String,
    title: String,
    in_title: bool,
    heading: Option<String>,
    headings: Vec<String>,
    meta: Vec<(String, String)>,
    canonical: Option<String>,
    jsonld: Vec<String>,
    in_jsonld: bool,
    links: Vec<String>,
    scripts: usize,
}

fn in_main(s: &State) -> bool {
    s.main.as_ref().is_some_and(|m| m.1 != i32::MAX)
}

struct Sink {
    st: RefCell<State>,
}

fn attr<'a>(t: &'a html5ever::tokenizer::Tag, n: &str) -> Option<&'a str> {
    t.attrs
        .iter()
        .find(|a| &*a.name.local == n)
        .map(|a| &*a.value)
}

fn push_text(buf: &mut String, s: &str) {
    if buf.len() >= limits::TEXT * 2 {
        return;
    }
    let mut last_space = buf.ends_with([' ', '\n']) || buf.is_empty();
    for c in s.chars() {
        if c.is_whitespace() {
            if !last_space {
                buf.push(' ');
                last_space = true;
            }
        } else if !c.is_control() {
            buf.push(c);
            last_space = false;
        }
    }
}
fn push_break(buf: &mut String) {
    while buf.ends_with(' ') {
        buf.pop();
    }
    if !buf.is_empty() && !buf.ends_with("\n\n") {
        if buf.ends_with('\n') {
            buf.push('\n');
        } else {
            buf.push_str("\n\n");
        }
    }
}

impl TokenSink for Sink {
    type Handle = ();
    fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<()> {
        let mut s = self.st.borrow_mut();
        match token {
            TagToken(tag) => {
                let name = tag.name.to_string();
                match tag.kind {
                    TagKind::StartTag => {
                        let void = tag.self_closing
                            || matches!(
                                name.as_str(),
                                "meta" | "link" | "br" | "img" | "input" | "hr" | "source" | "wbr"
                            );
                        let d = if void {
                            *s.depth.get(&name).unwrap_or(&0)
                        } else {
                            let e = s.depth.entry(name.clone()).or_insert(0);
                            *e += 1;
                            *e
                        };
                        match name.as_str() {
                            "meta" => {
                                let key = attr(&tag, "name")
                                    .or_else(|| attr(&tag, "property"))
                                    .map(|k| k.to_ascii_lowercase());
                                if let (Some(k), Some(v)) = (key, attr(&tag, "content"))
                                    && s.meta.len() < 200
                                {
                                    s.meta.push((k, v.to_owned()));
                                }
                            }
                            "link" => {
                                let rel = attr(&tag, "rel").unwrap_or("").to_ascii_lowercase();
                                if rel.split_whitespace().any(|r| r == "canonical")
                                    && let Some(h) = attr(&tag, "href")
                                {
                                    s.canonical.get_or_insert_with(|| h.to_owned());
                                }
                            }
                            "title" if s.skip.iter().all(|x| x.0 == "head") => s.in_title = true,
                            "br" if s.skip.is_empty() => {
                                s.all.push('\n');
                                if in_main(&s) {
                                    s.main_text.push('\n');
                                }
                            }
                            _ => {}
                        }
                        if name == "script" {
                            s.scripts += 1;
                            let ty = attr(&tag, "type").unwrap_or("").to_ascii_lowercase();
                            if ty == "application/ld+json" && s.jsonld.len() < 8 {
                                s.in_jsonld = true;
                                s.jsonld.push(String::new());
                            }
                        }
                        let furniture =
                            matches!(
                                name.as_str(),
                                "div" | "section" | "ul" | "ol" | "header" | "span" | "p"
                            ) && [attr(&tag, "class"), attr(&tag, "id"), attr(&tag, "role")]
                                .into_iter()
                                .flatten()
                                .any(|v| {
                                    let v = v.to_ascii_lowercase();
                                    FURNITURE.iter().any(|f| v.contains(f))
                                        || v == "navigation"
                                        || v == "banner"
                                        || v == "contentinfo"
                                });
                        if !void && (SKIP.contains(&name.as_str()) || furniture) {
                            s.skip.push((name.clone(), d));
                        }
                        if !void && s.main.is_none() && matches!(name.as_str(), "main" | "article")
                        {
                            s.main = Some((name.clone(), d));
                        }
                        if name == "body" {
                            // a missing </head> must not hide the whole page
                            s.skip.retain(|x| x.0 != "head");
                        }
                        if s.skip.is_empty() {
                            if BLOCK.contains(&name.as_str()) {
                                push_break(&mut s.all);
                                if in_main(&s) {
                                    push_break(&mut s.main_text);
                                }
                            }
                            if matches!(name.as_str(), "h1" | "h2" | "h3" | "h4") {
                                s.heading = Some(String::new());
                            }
                            if name == "a"
                                && in_main(&s)
                                && s.links.len() < LINKS
                                && let Some(h) = attr(&tag, "href")
                            {
                                let h = h.trim().to_owned();
                                s.links.push(h);
                            }
                        }
                        match name.as_str() {
                            "script" => return TokenSinkResult::RawData(RawKind::ScriptData),
                            "style" | "xmp" | "iframe" | "noembed" | "noframes" | "noscript" => {
                                return TokenSinkResult::RawData(RawKind::Rawtext);
                            }
                            "title" | "textarea" => {
                                return TokenSinkResult::RawData(RawKind::Rcdata);
                            }
                            "plaintext" => return TokenSinkResult::Plaintext,
                            _ => {}
                        }
                    }
                    TagKind::EndTag => {
                        let e = s.depth.entry(name.clone()).or_insert(0);
                        let now = *e;
                        *e = (now - 1).max(0);
                        if name == "title" {
                            s.in_title = false;
                        }
                        if name == "script" {
                            s.in_jsonld = false;
                        }
                        // close every skipped region of this element that opened at this depth or deeper
                        while let Some((n, d)) = s.skip.last() {
                            if *n == name && *d >= now {
                                s.skip.pop();
                            } else {
                                break;
                            }
                        }
                        if in_main(&s)
                            && s.main
                                .as_ref()
                                .is_some_and(|(n, d)| *n == name && *d >= now)
                        {
                            // only the first main region counts: later ones are usually teasers
                            s.main = Some((String::new(), i32::MAX));
                        }
                        if matches!(name.as_str(), "h1" | "h2" | "h3" | "h4")
                            && let Some(h) = s.heading.take()
                        {
                            let h = h.trim().to_owned();
                            if !h.is_empty() && s.headings.len() < limits::HEADINGS {
                                s.headings.push(h.chars().take(limits::HEADING).collect());
                            }
                        }
                        if s.skip.is_empty() && BLOCK.contains(&name.as_str()) {
                            push_break(&mut s.all);
                            if in_main(&s) {
                                push_break(&mut s.main_text);
                            }
                        }
                    }
                }
            }
            CharacterTokens(t) => {
                if s.in_title {
                    if s.title.len() < 2000 {
                        s.title.push_str(&t);
                    }
                } else if s.in_jsonld {
                    if let Some(j) = s.jsonld.last_mut()
                        && j.len() < JSONLD
                    {
                        j.push_str(&t);
                    }
                } else if s.skip.is_empty() {
                    push_text(&mut s.all, &t);
                    if in_main(&s) {
                        push_text(&mut s.main_text, &t);
                    }
                    if let Some(h) = s.heading.as_mut()
                        && h.len() < 400
                    {
                        push_text(h, &t);
                    }
                }
            }
            _ => {}
        }
        TokenSinkResult::Continue
    }
}

/// Decode bytes with the charset the server or the page states (UTF-8 by default, BOM wins).
pub fn decode(bytes: &[u8], charset: Option<&str>, html: bool) -> String {
    let mut label = charset.map(str::to_owned);
    if label.is_none() && html {
        let head = String::from_utf8_lossy(&bytes[..bytes.len().min(2048)]).to_ascii_lowercase();
        if let Some(i) = head.find("charset=") {
            let v: String = head[i + 8..]
                .trim_start_matches(['"', '\''])
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            if !v.is_empty() {
                label = Some(v);
            }
        }
    }
    let enc = label
        .as_deref()
        .and_then(|l| encoding_rs::Encoding::for_label(l.as_bytes()))
        .unwrap_or(encoding_rs::UTF_8);
    let (text, _, _) = enc.decode(bytes);
    text.into_owned()
}

pub fn html(bytes: &[u8], charset: Option<&str>, base: &str) -> Extracted {
    let src = decode(bytes, charset, true);
    let sink = Sink {
        st: RefCell::new(State::default()),
    };
    let tok = Tokenizer::new(sink, TokenizerOpts::default());
    let q = BufferQueue::default();
    q.push_back(src.as_str().into());
    let _ = tok.feed(&q);
    tok.end();
    let s = tok.sink.st.into_inner();
    finish(s, src.len(), base)
}

fn meta<'a>(m: &'a [(String, String)], keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .find_map(|k| m.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str()))
        .map(str::trim)
        .filter(|v| !v.is_empty())
}

fn clean(s: &str, max: usize) -> String {
    let mut out = String::new();
    push_text(&mut out, s);
    out.trim().chars().take(max).collect()
}

fn finish(s: State, src_len: usize, base: &str) -> Extracted {
    let base_url = url::Url::parse(base).ok();
    let abs = |h: &str| -> Option<String> {
        let u = match &base_url {
            Some(b) => b.join(h).ok()?,
            None => url::Url::parse(h).ok()?,
        };
        matches!(u.scheme(), "http" | "https").then(|| u.to_string())
    };
    let main_ok = s.main_text.trim().len() >= 400;
    let body = if main_ok { &s.main_text } else { &s.all };
    let body = body.trim();
    let cut = body.chars().count() > limits::TEXT;
    let text: String = body.chars().take(limits::TEXT).collect();
    let m = &s.meta;
    let mut e = Extracted {
        title: clean(
            meta(m, &["citation_title", "og:title", "dc.title"]).unwrap_or(&s.title),
            limits::TITLE,
        ),
        dynamic: text.len() < 200 && (s.scripts >= 3 || src_len > 50_000),
        text,
        headings: s.headings,
        canonical: s.canonical.as_deref().and_then(abs),
        description: meta(m, &["description", "og:description", "dc.description"])
            .map(|d| clean(d, limits::SNIPPET)),
        authors: m
            .iter()
            .filter(|(k, _)| k == "citation_author" || k == "dc.creator")
            .map(|(_, v)| clean(v, limits::AUTHOR))
            .filter(|v| !v.is_empty())
            .take(limits::AUTHORS)
            .collect(),
        published: meta(
            m,
            &[
                "citation_publication_date",
                "citation_date",
                "article:published_time",
                "dc.date",
                "dc.date.issued",
            ],
        )
        .map(|d| clean(d, 40)),
        modified: meta(
            m,
            &[
                "article:modified_time",
                "og:updated_time",
                "dc.date.modified",
            ],
        )
        .map(|d| clean(d, 40)),
        doi: meta(m, &["citation_doi", "dc.identifier", "prism.doi"]).and_then(crate::urls::doi),
        site: meta(m, &["og:site_name", "citation_publisher", "dc.publisher"])
            .map(|d| clean(d, limits::TITLE)),
        venue: meta(m, &["citation_journal_title", "citation_conference_title"])
            .map(|d| clean(d, limits::TITLE)),
        links: Vec::new(),
        cut,
    };
    if e.authors.is_empty()
        && let Some(a) = meta(m, &["author", "article:author"])
    {
        e.authors.push(clean(a, limits::AUTHOR));
    }
    for j in &s.jsonld {
        jsonld(j, &mut e);
    }
    let mut seen = std::collections::HashSet::new();
    e.links = s
        .links
        .iter()
        .filter_map(|h| abs(h))
        .filter(|h| seen.insert(h.clone()))
        .take(LINKS)
        .collect();
    if e.doi.is_none() {
        e.doi = crate::urls::find_doi(&e.text[..e.text.len().min(20_000)]);
    }
    e
}

/// Article metadata from JSON-LD (only fields the page states).
fn jsonld(raw: &str, e: &mut Extracted) {
    let Ok(v) = serde_json::from_str::<Value>(raw.trim()) else {
        return;
    };
    let mut items: Vec<&Value> = Vec::new();
    match &v {
        Value::Array(a) => items.extend(a.iter()),
        Value::Object(o) => {
            if let Some(Value::Array(g)) = o.get("@graph") {
                items.extend(g.iter());
            } else {
                items.push(&v);
            }
        }
        _ => {}
    }
    for it in items.into_iter().take(20) {
        let ty = match it.get("@type") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Array(a)) => a
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" "),
            _ => String::new(),
        };
        if ![
            "Article",
            "NewsArticle",
            "BlogPosting",
            "ScholarlyArticle",
            "TechArticle",
            "Report",
        ]
        .iter()
        .any(|t| ty.contains(t))
        {
            continue;
        }
        let s = |k: &str| it.get(k).and_then(Value::as_str).map(|x| clean(x, 40));
        if e.published.is_none() {
            e.published = s("datePublished");
        }
        if e.modified.is_none() {
            e.modified = s("dateModified");
        }
        if e.authors.is_empty() {
            let names: Vec<String> = match it.get("author") {
                Some(Value::Array(a)) => a
                    .iter()
                    .filter_map(|x| x.get("name").and_then(Value::as_str).or(x.as_str()))
                    .map(|n| clean(n, limits::AUTHOR))
                    .collect(),
                Some(x) => x
                    .get("name")
                    .and_then(Value::as_str)
                    .or(x.as_str())
                    .map(|n| vec![clean(n, limits::AUTHOR)])
                    .unwrap_or_default(),
                None => Vec::new(),
            };
            e.authors = names
                .into_iter()
                .filter(|n| !n.is_empty())
                .take(limits::AUTHORS)
                .collect();
        }
        if e.site.is_none() {
            e.site = it
                .get("publisher")
                .and_then(|p| p.get("name"))
                .and_then(Value::as_str)
                .map(|n| clean(n, limits::TITLE));
        }
        break;
    }
}

/// Plain text or Markdown: kept as written; the first heading (or line) is the title.
pub fn plain(bytes: &[u8], charset: Option<&str>, markdown: bool) -> Extracted {
    let src = decode(bytes, charset, false);
    let mut headings = Vec::new();
    let mut title = String::new();
    for l in src.lines().take(5000) {
        let t = l.trim();
        if markdown && t.starts_with('#') {
            let h = clean(t.trim_start_matches('#'), limits::HEADING);
            if title.is_empty() {
                title = h.clone();
            }
            if headings.len() < limits::HEADINGS && !h.is_empty() {
                headings.push(h);
            }
        } else if title.is_empty() && !t.is_empty() {
            title = clean(t, limits::TITLE);
        }
    }
    let text: String = src
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(limits::TEXT)
        .collect();
    Extracted {
        title,
        cut: src.chars().count() > limits::TEXT,
        doi: crate::urls::find_doi(&text[..text.len().min(20_000)]),
        text,
        headings,
        ..Default::default()
    }
}
