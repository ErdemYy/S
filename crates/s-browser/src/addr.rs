//! What the user typed, where a page may go, and how an address is shown (docs/BROWSER_SECURITY_MODEL.md §3).
//!
//! - Typed text becomes a web address, a search on the engine the user chose, or an S Browser page. Nothing is sent
//!   anywhere while typing: suggestions come only from local history and bookmarks.
//! - A page may navigate a tab only to `http`, `https` or `about:blank`. `file:`, `javascript:`, `data:` and the
//!   engine's own privileged schemes are refused; other schemes are external programs and need a confirmation.
//! - The address bar shows the real top-level address from the engine, never the page title. A host whose Unicode
//!   form mixes scripts or imitates Latin letters is shown as punycode and flagged.
use serde::{Deserialize, Serialize};
use url::Url;

/// Internal S Browser pages are drawn by the trusted browser interface; a web page cannot navigate to them.
pub const INTERNAL_SCHEME: &str = "s-browser";
/// Host of the trusted browser interface (RFC 6761 reserved name, served only from SBrowser.exe's own files).
pub const CHROME_HOST: &str = "sbrowser.invalid";
const INTERNAL_PAGES: [&str; 10] = [
    "newtab",
    "settings",
    "history",
    "bookmarks",
    "downloads",
    "tasks",
    "permissions",
    "spaces",
    "privacy",
    "about",
];
pub const MAX_URL: usize = 8 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Engine {
    DuckDuckGo,
    Google,
    Bing,
    Brave,
    Startpage,
    Ecosia,
}
impl Engine {
    pub const ALL: [Engine; 6] = [
        Engine::DuckDuckGo,
        Engine::Google,
        Engine::Bing,
        Engine::Brave,
        Engine::Startpage,
        Engine::Ecosia,
    ];
    pub fn host(self) -> &'static str {
        match self {
            Engine::DuckDuckGo => "duckduckgo.com",
            Engine::Google => "www.google.com",
            Engine::Bing => "www.bing.com",
            Engine::Brave => "search.brave.com",
            Engine::Startpage => "www.startpage.com",
            Engine::Ecosia => "www.ecosia.org",
        }
    }
    fn path(self) -> &'static str {
        match self {
            Engine::DuckDuckGo => "/",
            Engine::Google | Engine::Bing | Engine::Ecosia => "/search",
            Engine::Brave => "/search",
            Engine::Startpage => "/do/search",
        }
    }
    /// The search address for `q`; the query is form-encoded, nothing else is added (no client id, no suggestion).
    pub fn search_url(self, q: &str) -> String {
        let mut u = Url::parse(&format!("https://{}{}", self.host(), self.path()))
            .expect("static search url");
        u.query_pairs_mut().append_pair("q", q);
        u.to_string()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind", content = "value")]
pub enum Typed {
    /// a normalised web address
    Go(String),
    /// a search address on the chosen engine
    Search(String),
    /// an S Browser page (`newtab`, `settings`, …)
    Internal(String),
    /// i18n key of the reason
    Refused(String),
}

fn local_host(h: &str) -> bool {
    let h = h.trim_start_matches('[').trim_end_matches(']');
    h.eq_ignore_ascii_case("localhost")
        || h.ends_with(".localhost")
        || h == "::1"
        || h.parse::<std::net::Ipv4Addr>()
            .is_ok_and(|ip| ip.is_loopback() || ip.is_private() || ip.is_link_local())
}

/// `host[:port][/rest]` without a scheme: a dotted name with a letter-only last label, `localhost` or an IP.
fn bare_host(s: &str) -> bool {
    let end = s.find(['/', '?', '#']).unwrap_or(s.len());
    let hp = &s[..end];
    let (host, port) = match hp.rsplit_once(':') {
        Some((h, p)) if !h.contains(':') || h.ends_with(']') => (h, Some(p)),
        _ => (hp, None),
    };
    if port.is_some_and(|p| p.is_empty() || p.len() > 5 || !p.bytes().all(|b| b.is_ascii_digit())) {
        return false;
    }
    if host.is_empty() || host.len() > 253 {
        return false;
    }
    if local_host(host) || host.parse::<std::net::Ipv4Addr>().is_ok() {
        return true;
    }
    let labels: Vec<&str> = host.split('.').collect();
    labels.len() >= 2
        && labels.iter().all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.chars().all(|c| c.is_alphanumeric() || c == '-')
        })
        && labels
            .last()
            .is_some_and(|t| t.chars().count() >= 2 && t.chars().all(char::is_alphabetic))
}

/// Address bar input → what to open. Never throws; refused input carries a reason key.
pub fn resolve(input: &str, engine: Engine) -> Typed {
    match resolve_typed(input, engine) {
        // the address bar never produces an address the tab would refuse (e.g. the interface's own origin), so the
        // tab's address can never show something other than the page
        Typed::Go(u) if nav_policy(&u) != Nav::Allow => Typed::Refused("brw.err.scheme".into()),
        t => t,
    }
}

fn resolve_typed(input: &str, engine: Engine) -> Typed {
    let s = input.trim();
    if s.is_empty() {
        return Typed::Refused("brw.err.empty".into());
    }
    if s.len() > MAX_URL {
        return Typed::Refused("brw.err.tooLong".into());
    }
    if let Some(page) = internal_page(s) {
        return Typed::Internal(page);
    }
    let has_space = s.chars().any(char::is_whitespace);
    if !has_space && bare_host(s) && !s.contains("://") {
        let host_end = s.find([':', '/', '?', '#']).unwrap_or(s.len());
        let scheme = if local_host(&s[..host_end]) {
            "http"
        } else {
            "https"
        };
        return match Url::parse(&format!("{scheme}://{s}")) {
            Ok(u) => Typed::Go(u.to_string()),
            Err(_) => Typed::Search(engine.search_url(s)),
        };
    }
    if !has_space && let Ok(u) = Url::parse(s) {
        return match u.scheme() {
            "http" | "https" if u.host_str().is_some() => Typed::Go(u.to_string()),
            "about" if u.as_str() == "about:blank" => Typed::Go(u.to_string()),
            // looks like `word:word` but is not a scheme we open from the address bar
            sc if !KNOWN_SCHEMES.contains(&sc) && !s.contains("//") => {
                Typed::Search(engine.search_url(s))
            }
            _ => Typed::Refused("brw.err.scheme".into()),
        };
    }
    Typed::Search(engine.search_url(s))
}

/// Schemes that are certainly not a search word.
const KNOWN_SCHEMES: [&str; 18] = [
    "http",
    "https",
    "about",
    "file",
    "javascript",
    "data",
    "vbscript",
    "blob",
    "filesystem",
    "view-source",
    "chrome",
    "edge",
    "devtools",
    "chrome-extension",
    "extension",
    "ftp",
    "mailto",
    "ms-settings",
];

/// `s-browser://settings` → `settings`.
pub fn internal_page(s: &str) -> Option<String> {
    let rest = s
        .strip_prefix(INTERNAL_SCHEME)?
        .strip_prefix("://")?
        .trim_end_matches('/');
    INTERNAL_PAGES.contains(&rest).then(|| rest.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Nav {
    Allow,
    /// another program would handle it (mailto:, tel:, an app's own scheme): only after a confirmation
    External,
    Block,
}

/// Policy for every navigation of a web tab (top level and frames), whoever started it.
pub fn nav_policy(url: &str) -> Nav {
    if url.len() > 2 * 1024 * 1024 {
        return Nav::Block;
    }
    let Ok(u) = Url::parse(url) else {
        return Nav::Block;
    };
    match u.scheme() {
        // the browser interface's reserved origin is never loaded by a web tab
        "http" | "https"
            if u.host_str()
                .is_some_and(|h| h.eq_ignore_ascii_case(CHROME_HOST)) =>
        {
            Nav::Block
        }
        "http" | "https" => Nav::Allow,
        "about" => {
            if matches!(u.as_str(), "about:blank" | "about:srcdoc") {
                Nav::Allow
            } else {
                Nav::Block
            }
        }
        // created by the page itself for its own content; the engine scopes them to the creating origin
        "blob" => Nav::Allow,
        "file" | "javascript" | "data" | "vbscript" | "filesystem" | "view-source" | "chrome"
        | "edge" | "devtools" | "chrome-extension" | "extension" | "edge-extension"
        | "chrome-untrusted" | "chrome-search" | "intent" | "ms-appx" | "ms-appx-web"
        | "ms-appdata" | "res" => Nav::Block,
        s if s == INTERNAL_SCHEME => Nav::Block,
        s if s.len() <= 32
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.')) =>
        {
            Nav::External
        }
        _ => Nav::Block,
    }
}

/// External schemes that are refused even with a confirmation: they reach system settings, scripting or
/// installers rather than an ordinary application.
pub fn external_refused(scheme: &str) -> bool {
    let s = scheme.to_ascii_lowercase();
    s.starts_with("ms-")
        || matches!(
            s.as_str(),
            "search-ms"
                | "shell"
                | "hcp"
                | "its"
                | "mk"
                | "res"
                | "vbscript"
                | "jscript"
                | "wscript"
                | "cscript"
                | "powershell"
                | "cmd"
                | "msdt"
                | "appinstaller"
                | "ldap"
                | "ldaps"
                | "smb"
                | "file"
        )
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    pub scheme: String,
    /// host as displayed (Unicode when safe, punycode otherwise)
    pub host: String,
    /// host as the engine uses it
    pub ascii_host: String,
    /// path + query + fragment, without user name or password
    pub rest: String,
    /// https; says nothing about who runs the site
    pub https: bool,
    /// a confusable international name or credentials embedded in the address
    pub warning: Option<String>,
}

/// How the address bar shows `url`.
pub fn show(url: &str) -> Option<Shown> {
    if let Some(p) = internal_page(url) {
        return Some(Shown {
            scheme: INTERNAL_SCHEME.into(),
            host: p.clone(),
            ascii_host: p,
            rest: String::new(),
            https: false,
            warning: None,
        });
    }
    let u = Url::parse(url).ok()?;
    let ascii = u.host_str().unwrap_or_default().to_string();
    let mut warning = None;
    let host = if ascii.split('.').any(|l| l.starts_with("xn--")) {
        let (uni, ok) = idna::domain_to_unicode(&ascii);
        if ok.is_ok() && uni.split('.').all(label_safe) {
            uni
        } else {
            warning = Some("brw.warn.idn".into());
            ascii.clone()
        }
    } else {
        ascii.clone()
    };
    if !u.username().is_empty() || u.password().is_some() {
        warning = Some("brw.warn.credentials".into());
    }
    let mut rest = u.path().to_string();
    if let Some(q) = u.query() {
        rest.push('?');
        rest.push_str(q);
    }
    if let Some(f) = u.fragment() {
        rest.push('#');
        rest.push_str(f);
    }
    Some(Shown {
        scheme: u.scheme().to_string(),
        host,
        ascii_host: ascii,
        rest,
        https: u.scheme() == "https",
        warning,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Script {
    Ascii,
    Latin,
    Cyrillic,
    Greek,
    Other(u32),
}
fn script(c: char) -> Script {
    let u = c as u32;
    match u {
        0..=0x7f => Script::Ascii,
        0xc0..=0x24f | 0x1e00..=0x1eff => Script::Latin,
        0x370..=0x3ff | 0x1f00..=0x1fff => Script::Greek,
        0x400..=0x52f => Script::Cyrillic,
        _ => Script::Other(u >> 8),
    }
}
/// Cyrillic and Greek letters that look like Latin ones.
const LOOKALIKE: &str = "аеорсухіјѕԁԛԝһӏɡαοτνικρυϲ";

/// A Unicode label may be shown as Unicode if it uses one script (ASCII may accompany Latin only) and is not made
/// up solely of letters imitating Latin.
fn label_safe(l: &str) -> bool {
    let mut seen: Option<Script> = None;
    let mut ascii_letters = false;
    for c in l.chars() {
        match script(c) {
            Script::Ascii => ascii_letters |= c.is_ascii_alphabetic(),
            s => match seen {
                None => seen = Some(s),
                Some(p) if p == s => {}
                Some(_) => return false,
            },
        }
    }
    match seen {
        None | Some(Script::Latin) => true,
        Some(_) if ascii_letters => false,
        Some(Script::Cyrillic | Script::Greek) => !l
            .chars()
            .all(|c| !c.is_alphabetic() || LOOKALIKE.contains(c)),
        Some(_) => true,
    }
}

/// `https://host:port` of an http(s) address; `None` for anything else (permissions are per origin).
pub fn origin(url: &str) -> Option<String> {
    let u = Url::parse(url).ok()?;
    if !matches!(u.scheme(), "http" | "https") {
        return None;
    }
    let o = u.origin().ascii_serialization();
    (o != "null").then_some(o)
}

/// Query parameters that commonly carry secrets; removed before an address is stored in history or shown on a
/// shared surface. The tab itself keeps the full address.
const SECRET_PARAMS: [&str; 22] = [
    "token",
    "access_token",
    "id_token",
    "refresh_token",
    "code",
    "state",
    "session",
    "sessionid",
    "sid",
    "password",
    "pass",
    "pwd",
    "key",
    "api_key",
    "apikey",
    "auth",
    "authorization",
    "signature",
    "sig",
    "secret",
    "client_secret",
    "otp",
];

/// The address without credentials and without secret-looking query parameters (history, session, S hand-over).
pub fn redact(url: &str) -> String {
    let Ok(mut u) = Url::parse(url) else {
        return String::new();
    };
    let _ = u.set_username("");
    let _ = u.set_password(None);
    if u.query().is_some() {
        let kept: Vec<(String, String)> = u
            .query_pairs()
            .filter(|(k, _)| {
                let k = k.to_ascii_lowercase();
                !SECRET_PARAMS.contains(&k.as_str()) && !k.starts_with("x-amz-")
            })
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
        if kept.is_empty() {
            u.set_query(None);
        } else {
            u.query_pairs_mut().clear().extend_pairs(kept);
        }
    }
    u.to_string()
}
