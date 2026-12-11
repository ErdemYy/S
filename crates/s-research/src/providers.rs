//! Typed provider adapters (docs/RESEARCH_PROVIDER_MATRIX.md). Each one sends one fixed request shape to one fixed
//! host and parses a bounded JSON / Atom answer into [`Hit`]s. Nothing a provider returns is executed or followed
//! automatically: links become candidate sources that the run may open through the same fetcher policy.
use crate::limits;
use crate::model::{ProviderId, RepoInfo, SourceKind};
use crate::net::{Http, Method, NetError, Request};
use crate::urls::{self, enc};
use serde_json::{Value, json};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hit {
    pub provider: Option<ProviderId>,
    pub kind: Option<SourceKind>,
    pub url: String,
    pub title: String,
    pub snippet: Option<String>,
    pub doi: Option<String>,
    pub authors: Vec<String>,
    pub published: Option<String>,
    pub year: Option<u32>,
    pub venue: Option<String>,
    pub publisher: Option<String>,
    pub abstract_text: Option<String>,
    pub open_access: Option<bool>,
    pub oa_url: Option<String>,
    pub citation_count: Option<u32>,
    pub repo: Option<RepoInfo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProvErr {
    Net(NetError),
    NoKey,
    /// 401 / 403
    Auth,
    /// 429, with the wait the provider asked for
    RateLimited(Option<u64>),
    Status(u16),
    Parse,
}

impl ProvErr {
    pub fn key(self) -> &'static str {
        match self {
            ProvErr::Net(n) => n.key(),
            ProvErr::NoKey => "res.err.noKey",
            ProvErr::Auth => "res.err.auth",
            ProvErr::RateLimited(_) => "res.err.rate",
            ProvErr::Status(_) => "res.err.status",
            ProvErr::Parse => "res.err.parse",
        }
    }
}

/// Where providers are reached: their real hosts, or (QA test mode) the fixture server under a fixture name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    Real,
    Fixture(u16),
}

impl Base {
    fn url(self, p: ProviderId, path: &str) -> String {
        match self {
            Base::Real => format!("https://{}{path}", p.host()),
            Base::Fixture(port) => {
                format!("http://{}{}:{port}{path}", p.as_str(), urls::FIXTURE_SUFFIX)
            }
        }
    }
}

const MAX_API: usize = 2 * 1024 * 1024;

fn clean(s: &str, max: usize) -> String {
    let mut out = String::new();
    let mut sp = true;
    for c in s.chars() {
        if c.is_whitespace() || c.is_control() {
            if !sp {
                out.push(' ');
                sp = true;
            }
        } else {
            out.push(c);
            sp = false;
        }
        if out.len() >= max * 4 {
            break;
        }
    }
    out.trim().chars().take(max).collect()
}
fn opt(v: Option<&Value>, max: usize) -> Option<String> {
    v.and_then(Value::as_str)
        .map(|s| clean(&strip_tags(s), max))
        .filter(|s| !s.is_empty())
}
/// Remove markup from provider text (JATS abstracts, `<strong>` in snippets). Text only; never rendered as HTML.
pub fn strip_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut tag = false;
    for c in s.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => {
                tag = false;
                out.push(' ');
            }
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}
/// A result link must be an address the fetcher could open; others are dropped.
fn link(v: Option<&Value>) -> Option<String> {
    let s = v?.as_str()?.trim();
    (s.len() <= limits::URL && (s.starts_with("https://") || s.starts_with("http://")))
        .then(|| s.to_owned())
}

#[allow(clippy::too_many_arguments)] // one request shape, every part fixed by the adapter
fn call(
    http: &dyn Http,
    base: Base,
    p: ProviderId,
    path: &str,
    method: Method,
    headers: Vec<(&'static str, String)>,
    body: Option<Vec<u8>>,
    accept: &'static str,
    cancel: &AtomicBool,
) -> Result<Vec<u8>, ProvErr> {
    let t = urls::target(&base.url(p, path), base != Base::Real)
        .map_err(|e| ProvErr::Net(NetError::Url(e)))?;
    let r = http
        .send(
            &Request {
                method,
                target: &t,
                headers,
                body,
                accept,
                max: MAX_API,
                timeout: Duration::from_secs(25),
            },
            cancel,
        )
        .map_err(ProvErr::Net)?;
    match r.status {
        200..=299 => Ok(r.body),
        401 | 403 => Err(ProvErr::Auth),
        429 => Err(ProvErr::RateLimited(r.retry_after)),
        s => Err(ProvErr::Status(s)),
    }
}

fn json_of(b: &[u8]) -> Result<Value, ProvErr> {
    serde_json::from_slice(b).map_err(|_| ProvErr::Parse)
}

/// One query to one provider. `n` = results wanted (the provider may return fewer).
pub fn search(
    http: &dyn Http,
    base: Base,
    p: ProviderId,
    key: Option<&str>,
    query: &str,
    n: u32,
    cancel: &AtomicBool,
) -> Result<Vec<Hit>, ProvErr> {
    let n = n.clamp(1, 20);
    let q = enc(query);
    let mut hits = match p {
        ProviderId::Brave => {
            let key = key.ok_or(ProvErr::NoKey)?;
            let b = call(
                http,
                base,
                p,
                &format!("/res/v1/web/search?q={q}&count={n}"),
                Method::Get,
                vec![("X-Subscription-Token", key.to_owned())],
                None,
                "application/json",
                cancel,
            )?;
            brave(&json_of(&b)?)
        }
        ProviderId::Tavily => {
            let key = key.ok_or(ProvErr::NoKey)?;
            let body = json!({
                "query": query,
                "max_results": n,
                "search_depth": "basic",
                "topic": "general",
                "include_answer": false,
                "include_raw_content": false,
                "include_images": false,
                "include_published_date": true,
            });
            let b = call(
                http,
                base,
                p,
                "/search",
                Method::Post,
                vec![("Authorization", format!("Bearer {key}"))],
                Some(body.to_string().into_bytes()),
                "application/json",
                cancel,
            )?;
            tavily(&json_of(&b)?)
        }
        ProviderId::Openalex => {
            let mut path = format!(
                "/works?search={q}&per_page={n}&select=id,doi,display_name,publication_year,publication_date,authorships,primary_location,open_access,cited_by_count,abstract_inverted_index,type"
            );
            if let Some(k) = key {
                path.push_str(&format!("&api_key={}", enc(k)));
            }
            let b = call(
                http,
                base,
                p,
                &path,
                Method::Get,
                vec![],
                None,
                "application/json",
                cancel,
            )?;
            openalex(&json_of(&b)?)
        }
        ProviderId::Crossref => {
            let b = call(
                http,
                base,
                p,
                &format!(
                    "/works?query.bibliographic={q}&rows={n}&select=DOI,title,author,issued,container-title,URL,abstract,type,is-referenced-by-count,publisher"
                ),
                Method::Get,
                vec![],
                None,
                "application/json",
                cancel,
            )?;
            crossref(&json_of(&b)?)
        }
        ProviderId::Arxiv => {
            let b = call(
                http,
                base,
                p,
                &format!("/api/query?search_query=all:{q}&start=0&max_results={n}"),
                Method::Get,
                vec![],
                None,
                "application/atom+xml",
                cancel,
            )?;
            arxiv(&b)?
        }
        ProviderId::Github => {
            let b = call(
                http,
                base,
                p,
                &format!("/search/repositories?q={q}&per_page={n}"),
                Method::Get,
                github_headers(key),
                None,
                "application/vnd.github+json",
                cancel,
            )?;
            github(&json_of(&b)?)
        }
    };
    hits.truncate(n as usize);
    for h in &mut hits {
        h.provider = Some(p);
    }
    Ok(hits)
}

fn github_headers(key: Option<&str>) -> Vec<(&'static str, String)> {
    let mut h = vec![("X-GitHub-Api-Version", "2022-11-28".to_owned())];
    if let Some(k) = key {
        h.push(("Authorization", format!("Bearer {k}")));
    }
    h
}

pub fn brave(v: &Value) -> Vec<Hit> {
    let Some(a) = v.pointer("/web/results").and_then(Value::as_array) else {
        return Vec::new();
    };
    a.iter()
        .take(20)
        .filter_map(|r| {
            Some(Hit {
                kind: Some(SourceKind::Web),
                url: link(r.get("url"))?,
                title: opt(r.get("title"), limits::TITLE).unwrap_or_default(),
                snippet: opt(r.get("description"), limits::SNIPPET),
                published: opt(r.get("page_age"), 40),
                ..Default::default()
            })
        })
        .collect()
}

pub fn tavily(v: &Value) -> Vec<Hit> {
    let Some(a) = v.get("results").and_then(Value::as_array) else {
        return Vec::new();
    };
    a.iter()
        .take(20)
        .filter_map(|r| {
            Some(Hit {
                kind: Some(SourceKind::Web),
                url: link(r.get("url"))?,
                title: opt(r.get("title"), limits::TITLE).unwrap_or_default(),
                snippet: opt(r.get("content"), limits::SNIPPET),
                published: opt(r.get("published_date"), 40),
                ..Default::default()
            })
        })
        .collect()
}

/// OpenAlex gives abstracts as an inverted index (word → positions); rebuilt in order, bounded.
fn inverted(v: &Value) -> Option<String> {
    let o = v.as_object()?;
    let mut words: Vec<(u64, &str)> = Vec::new();
    for (w, pos) in o.iter().take(5000) {
        for p in pos.as_array()?.iter().take(200) {
            if let Some(p) = p.as_u64().filter(|p| *p < 20_000) {
                words.push((p, w.as_str()));
            }
        }
        if words.len() > 20_000 {
            break;
        }
    }
    words.sort_by_key(|w| w.0);
    let s = words.iter().map(|w| w.1).collect::<Vec<_>>().join(" ");
    let s = clean(&s, limits::ABSTRACT);
    (!s.is_empty()).then_some(s)
}

pub fn openalex(v: &Value) -> Vec<Hit> {
    let Some(a) = v.get("results").and_then(Value::as_array) else {
        return Vec::new();
    };
    a.iter()
        .take(25)
        .filter_map(|r| {
            let doi = r.get("doi").and_then(Value::as_str).and_then(urls::doi);
            let landing = link(r.pointer("/primary_location/landing_page_url"));
            let url = landing
                .clone()
                .or_else(|| doi.as_ref().map(|d| format!("https://doi.org/{d}")))
                .or_else(|| link(r.get("id")))?;
            let ty = r.get("type").and_then(Value::as_str).unwrap_or("");
            Some(Hit {
                kind: Some(if ty == "preprint" {
                    SourceKind::Preprint
                } else {
                    SourceKind::Paper
                }),
                url,
                title: opt(r.get("display_name"), limits::TITLE).unwrap_or_default(),
                doi,
                authors: r
                    .get("authorships")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| opt(x.pointer("/author/display_name"), limits::AUTHOR))
                            .take(limits::AUTHORS)
                            .collect()
                    })
                    .unwrap_or_default(),
                published: opt(r.get("publication_date"), 40),
                year: r
                    .get("publication_year")
                    .and_then(Value::as_u64)
                    .map(|y| y as u32),
                venue: opt(
                    r.pointer("/primary_location/source/display_name"),
                    limits::TITLE,
                ),
                abstract_text: r.get("abstract_inverted_index").and_then(inverted),
                open_access: r.pointer("/open_access/is_oa").and_then(Value::as_bool),
                oa_url: link(r.pointer("/open_access/oa_url")),
                citation_count: r
                    .get("cited_by_count")
                    .and_then(Value::as_u64)
                    .map(|c| c.min(u32::MAX as u64) as u32),
                ..Default::default()
            })
        })
        .collect()
}

fn crossref_item(r: &Value) -> Option<Hit> {
    let doi = r.get("DOI").and_then(Value::as_str).and_then(urls::doi)?;
    let parts = r.pointer("/issued/date-parts/0").and_then(Value::as_array);
    let year = parts
        .and_then(|p| p.first())
        .and_then(Value::as_u64)
        .map(|y| y as u32);
    let published = parts.map(|p| {
        p.iter()
            .filter_map(Value::as_u64)
            .take(3)
            .map(|x| format!("{x:02}"))
            .collect::<Vec<_>>()
            .join("-")
    });
    let ty = r.get("type").and_then(Value::as_str).unwrap_or("");
    Some(Hit {
        kind: Some(if ty == "posted-content" {
            SourceKind::Preprint
        } else {
            SourceKind::Paper
        }),
        url: link(r.get("URL")).unwrap_or_else(|| format!("https://doi.org/{doi}")),
        title: r
            .pointer("/title/0")
            .and_then(Value::as_str)
            .map(|t| clean(&strip_tags(t), limits::TITLE))
            .unwrap_or_default(),
        authors: r
            .get("author")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|x| {
                        let g = x.get("given").and_then(Value::as_str).unwrap_or("");
                        let f = x
                            .get("family")
                            .and_then(Value::as_str)
                            .or(x.get("name").and_then(Value::as_str))?;
                        Some(clean(&format!("{g} {f}"), limits::AUTHOR))
                    })
                    .take(limits::AUTHORS)
                    .collect()
            })
            .unwrap_or_default(),
        published: published.filter(|p| !p.is_empty()),
        year,
        venue: r
            .pointer("/container-title/0")
            .and_then(Value::as_str)
            .map(|t| clean(t, limits::TITLE)),
        publisher: opt(r.get("publisher"), limits::TITLE),
        abstract_text: opt(r.get("abstract"), limits::ABSTRACT),
        citation_count: r
            .get("is-referenced-by-count")
            .and_then(Value::as_u64)
            .map(|c| c.min(u32::MAX as u64) as u32),
        doi: Some(doi),
        ..Default::default()
    })
}

pub fn crossref(v: &Value) -> Vec<Hit> {
    v.pointer("/message/items")
        .and_then(Value::as_array)
        .map(|a| a.iter().take(25).filter_map(crossref_item).collect())
        .unwrap_or_default()
}

/// DOI check against Crossref's metadata (one request). `Ok(None)` = Crossref does not know the DOI.
pub fn crossref_doi(
    http: &dyn Http,
    base: Base,
    doi: &str,
    cancel: &AtomicBool,
) -> Result<Option<Hit>, ProvErr> {
    if !urls::valid_doi(doi) {
        return Ok(None);
    }
    match call(
        http,
        base,
        ProviderId::Crossref,
        &format!("/works/{}", enc(doi)),
        Method::Get,
        vec![],
        None,
        "application/json",
        cancel,
    ) {
        Ok(b) => {
            let v = json_of(&b)?;
            Ok(v.get("message").and_then(crossref_item).map(|mut h| {
                h.provider = Some(ProviderId::Crossref);
                h
            }))
        }
        Err(ProvErr::Status(404)) => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn arxiv(b: &[u8]) -> Result<Vec<Hit>, ProvErr> {
    use quick_xml::Reader;
    use quick_xml::events::Event;
    let mut r = Reader::from_reader(b);
    let mut out = Vec::new();
    let mut cur: Option<Hit> = None;
    let mut path: Vec<String> = Vec::new();
    let mut text = String::new();
    let mut buf = Vec::new();
    loop {
        let ev = r.read_event_into(&mut buf).map_err(|_| ProvErr::Parse)?;
        match ev {
            Event::Start(e) => {
                let name = e.local_name().as_ref().to_owned();
                if name == "entry" && out.len() < 25 {
                    cur = Some(Hit {
                        kind: Some(SourceKind::Preprint),
                        publisher: Some("arXiv".into()),
                        open_access: Some(true),
                        ..Default::default()
                    });
                }
                if path.len() > 16 {
                    return Err(ProvErr::Parse);
                }
                path.push(name);
                text.clear();
            }
            Event::Empty(e) => {
                if e.local_name().as_ref() == "link"
                    && let Some(h) = cur.as_mut()
                {
                    let mut href = None;
                    let mut title = None;
                    for a in e.attributes().flatten().take(10) {
                        match a.key.local_name().as_ref() {
                            "href" => href = Some(a.value.to_string()),
                            "title" => title = Some(a.value.to_string()),
                            _ => {}
                        }
                    }
                    if title.as_deref() == Some("pdf")
                        && let Some(u) =
                            href.filter(|u| u.starts_with("http") && u.len() <= limits::URL)
                    {
                        h.oa_url = Some(u.replacen("http://", "https://", 1));
                    }
                }
            }
            Event::Text(t) => {
                if text.len() < 16_000 {
                    text.push_str(&t.into_inner());
                }
            }
            Event::GeneralRef(g) => {
                let name = g.into_inner();
                let c = match name.as_ref() {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    n => n
                        .strip_prefix("#x")
                        .and_then(|h| u32::from_str_radix(h, 16).ok())
                        .or_else(|| n.strip_prefix('#').and_then(|d| d.parse().ok()))
                        .and_then(char::from_u32),
                };
                if let Some(c) = c {
                    text.push(c);
                }
            }
            Event::End(e) => {
                let name = e.local_name().as_ref().to_owned();
                let parent = path.iter().rev().nth(1).map(String::as_str).unwrap_or("");
                if let Some(h) = cur.as_mut() {
                    match name.as_str() {
                        "id" if parent == "entry" && text.trim().starts_with("http") => {
                            h.url = text.trim().replacen("http://", "https://", 1);
                        }
                        "title" if parent == "entry" => h.title = clean(&text, limits::TITLE),
                        "summary" => h.abstract_text = Some(clean(&text, limits::ABSTRACT)),
                        "published" => {
                            let d = clean(&text, 40);
                            h.year = d.get(..4).and_then(|y| y.parse().ok());
                            h.published = Some(d);
                        }
                        "name" if parent == "author" && h.authors.len() < limits::AUTHORS => {
                            h.authors.push(clean(&text, limits::AUTHOR));
                        }
                        "doi" => h.doi = urls::doi(&text),
                        "journal_ref" => h.venue = Some(clean(&text, limits::TITLE)),
                        _ => {}
                    }
                }
                path.pop();
                text.clear();
                if name == "entry"
                    && let Some(h) = cur.take()
                    && !h.url.is_empty()
                {
                    out.push(h);
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(out)
}

fn repo_of(r: &Value) -> Option<RepoInfo> {
    Some(RepoInfo {
        full_name: clean(r.get("full_name")?.as_str()?, 140),
        stars: r
            .get("stargazers_count")
            .and_then(Value::as_u64)
            .map(|s| s.min(u32::MAX as u64) as u32),
        license: opt(r.pointer("/license/spdx_id"), 60).filter(|l| l != "NOASSERTION"),
        archived: r.get("archived").and_then(Value::as_bool).unwrap_or(false),
        pushed_at: opt(r.get("pushed_at"), 40),
        latest_release: None,
        release_date: None,
    })
}

pub fn github(v: &Value) -> Vec<Hit> {
    let Some(a) = v.get("items").and_then(Value::as_array) else {
        return Vec::new();
    };
    a.iter()
        .take(20)
        .filter_map(|r| {
            let url = link(r.get("html_url")).filter(|u| u.starts_with("https://github.com/"))?;
            let repo = repo_of(r)?;
            Some(Hit {
                kind: Some(SourceKind::Repository),
                title: repo.full_name.clone(),
                url,
                snippet: opt(r.get("description"), limits::SNIPPET),
                publisher: Some("GitHub".into()),
                repo: Some(repo),
                ..Default::default()
            })
        })
        .collect()
}

/// Latest release of a repository found in this research (one request; `Ok(None)` = no release).
pub fn github_release(
    http: &dyn Http,
    base: Base,
    key: Option<&str>,
    full_name: &str,
    cancel: &AtomicBool,
) -> Result<Option<(String, Option<String>)>, ProvErr> {
    let ok = full_name.split('/').count() == 2
        && full_name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'/'))
        && !full_name.contains("..");
    if !ok {
        return Ok(None);
    }
    match call(
        http,
        base,
        ProviderId::Github,
        &format!("/repos/{full_name}/releases/latest"),
        Method::Get,
        github_headers(key),
        None,
        "application/vnd.github+json",
        cancel,
    ) {
        Ok(b) => {
            let v = json_of(&b)?;
            Ok(opt(v.get("tag_name"), 80).map(|t| (t, opt(v.get("published_at"), 40))))
        }
        Err(ProvErr::Status(404)) => Ok(None),
        Err(e) => Err(e),
    }
}
