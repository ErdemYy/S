//! Addresses: what the research fetcher may contact, how an address is written down canonically, and DOIs.
//!
//! The fetcher is not a general proxy. An address is accepted only when it is `http` or `https`, on a web port, with
//! a public DNS name or a public IP literal, without user info. Names that only exist inside a network (`localhost`,
//! single labels, `.local`, `.internal`, …) and every non-public IP (loopback, private, link-local incl. the cloud
//! metadata address 169.254.169.254, CGNAT, unique-local, NAT64 …) are refused here; names are checked again after
//! resolution in [`crate::net`], at the moment of connecting.
use std::net::{IpAddr, Ipv4Addr};
use url::{Host, Url};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UrlError {
    Invalid,
    /// `file:`, `javascript:`, `data:`, `ftp:`, internal schemes …
    Scheme,
    /// `user:pass@host`
    Credentials,
    Port,
    /// a name or address of the local network / this computer
    Private,
    TooLong,
}

impl UrlError {
    pub fn key(self) -> &'static str {
        match self {
            UrlError::Invalid => "res.err.url",
            UrlError::Scheme => "res.err.scheme",
            UrlError::Credentials => "res.err.credentials",
            UrlError::Port => "res.err.port",
            UrlError::Private => "res.err.private",
            UrlError::TooLong => "res.err.urlLong",
        }
    }
}

/// Ports a research download may use. Public hosts on other ports are refused too: the fetcher must not become a
/// port scanner for the internet either.
pub const PORTS: [u16; 4] = [80, 443, 8080, 8443];

/// Reserved suffix of the QA fixture names (RFC 2606 `.invalid` never resolves on a real network).
pub const FIXTURE_SUFFIX: &str = ".s-test.invalid";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub url: Url,
    pub https: bool,
    /// lower-case name (punycode) or IP literal without brackets
    pub host: String,
    pub ip: Option<IpAddr>,
    pub port: u16,
    /// path + query, at least `/`
    pub path: String,
}

impl Target {
    pub fn host_header(&self) -> String {
        let h = match self.ip {
            Some(IpAddr::V6(_)) => format!("[{}]", self.host),
            _ => self.host.clone(),
        };
        if (self.https && self.port == 443) || (!self.https && self.port == 80) {
            h
        } else {
            format!("{h}:{}", self.port)
        }
    }
    pub fn origin(&self) -> String {
        format!(
            "{}://{}",
            if self.https { "https" } else { "http" },
            self.host_header()
        )
    }
}

/// Validate an address for the research fetcher. `fixtures`: QA test mode only — names under
/// [`FIXTURE_SUFFIX`] are accepted (they resolve to the local fixture server through the test resolver only).
pub fn target(raw: &str, fixtures: bool) -> Result<Target, UrlError> {
    let raw = raw.trim();
    if raw.len() > crate::limits::URL {
        return Err(UrlError::TooLong);
    }
    if raw.chars().any(|c| c.is_control()) {
        return Err(UrlError::Invalid);
    }
    let url = Url::parse(raw).map_err(|_| UrlError::Invalid)?;
    from_url(url, fixtures)
}

pub fn from_url(mut url: Url, fixtures: bool) -> Result<Target, UrlError> {
    let https = match url.scheme() {
        "https" => true,
        "http" => false,
        _ => return Err(UrlError::Scheme),
    };
    if !url.username().is_empty() || url.password().is_some() {
        return Err(UrlError::Credentials);
    }
    url.set_fragment(None);
    let port = url.port_or_known_default().ok_or(UrlError::Port)?;
    let (host, ip) = match url.host() {
        None => return Err(UrlError::Invalid),
        // the WHATWG parser already turned 2130706433, 0x7f.1, 127.1 … into dotted IPv4
        Some(Host::Ipv4(a)) => (a.to_string(), Some(IpAddr::V4(a))),
        Some(Host::Ipv6(a)) => (a.to_string(), Some(IpAddr::V6(a))),
        Some(Host::Domain(d)) => (d.to_ascii_lowercase(), None),
    };
    let fixture = fixtures && ip.is_none() && host.ends_with(FIXTURE_SUFFIX);
    if !fixture && !PORTS.contains(&port) {
        return Err(UrlError::Port);
    }
    match ip {
        Some(a) if !is_public(a) => return Err(UrlError::Private),
        Some(_) => {}
        None if fixture => {}
        None => {
            if !public_name(&host) {
                return Err(UrlError::Private);
            }
        }
    }
    let mut path = url.path().to_owned();
    if path.is_empty() {
        path.push('/');
    }
    if let Some(q) = url.query() {
        path.push('?');
        path.push_str(q);
    }
    Ok(Target {
        url,
        https,
        host,
        ip,
        port,
        path,
    })
}

/// A DNS name that can be public: at least two labels, a real top-level label, none of the local-only suffixes.
pub fn public_name(h: &str) -> bool {
    const LOCAL: [&str; 11] = [
        ".localhost",
        ".local",
        ".internal",
        ".lan",
        ".home.arpa",
        ".intranet",
        ".corp",
        ".home",
        ".localdomain",
        ".invalid",
        ".test",
    ];
    !(h.is_empty()
        || h.len() > 253
        || !h.contains('.')
        || h == "localhost"
        || h.starts_with(['-', '.'])
        || h.ends_with(['-', '.'])
        || h.contains("..")
        || !h
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
        || LOCAL.iter().any(|s| h.ends_with(s))
        // the top-level label must be letters (or IDN): refuses numeric forms some resolvers map to private IPs
        || !h.rsplit('.').next().is_some_and(|tld| {
            tld.len() >= 2 && (tld.bytes().all(|b| b.is_ascii_alphabetic()) || tld.starts_with("xn--"))
        }))
}

/// Globally routable unicast only (same rule as the Assistant's custom endpoint check, plus a few more ranges).
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => public_v4(a),
        IpAddr::V6(a) => {
            if let Some(v4) = a.to_ipv4_mapped() {
                return public_v4(v4);
            }
            let s = a.segments();
            // IPv4-compatible (deprecated ::a.b.c.d)
            if s[..6].iter().all(|x| *x == 0) {
                return false;
            }
            !(a.is_loopback()
                || a.is_unspecified()
                || a.is_multicast()
                || (s[0] & 0xfe00) == 0xfc00 // unique local
                || (s[0] & 0xffc0) == 0xfe80 // link local
                || (s[0] & 0xffc0) == 0xfec0 // site local (deprecated)
                || (s[0] == 0x2001 && s[1] == 0x0db8) // documentation
                || (s[0] == 0x2001 && s[1] < 0x0200) // IETF protocol assignments incl. Teredo
                || (s[0] == 0x0064 && s[1] == 0xff9b) // NAT64 (could reach IPv4 private space)
                || s[0] == 0x0100 // discard-only
                || s[0] == 0x2002) // 6to4
        }
    }
}

fn public_v4(a: Ipv4Addr) -> bool {
    let o = a.octets();
    !(a.is_private()
        || a.is_loopback()
        || a.is_link_local()
        || a.is_broadcast()
        || a.is_documentation()
        || a.is_unspecified()
        || a.is_multicast()
        || o[0] == 0
        || (o[0] == 100 && (64..=127).contains(&o[1])) // CGNAT
        || (o[0] == 192 && o[1] == 0 && o[2] == 0) // IETF protocol assignments
        || (o[0] == 192 && o[1] == 88 && o[2] == 99) // 6to4 relay anycast
        || (o[0] == 198 && (18..=19).contains(&o[1])) // benchmarking
        || o[0] >= 240)
}

/// Query parameters that only track the visitor; removed from the canonical form (never from what is fetched).
const TRACKING: [&str; 12] = [
    "fbclid", "gclid", "dclid", "msclkid", "mc_cid", "mc_eid", "igshid", "yclid", "_hsenc",
    "_hsmi", "ref_src", "spm",
];

/// The written-down form of an address: scheme and host lower case, default port and fragment dropped, tracking
/// parameters removed, an empty path written as `/`. Two addresses with the same canonical form are the same source.
pub fn canonical(raw: &str) -> Option<String> {
    let mut u = Url::parse(raw.trim()).ok()?;
    if !matches!(u.scheme(), "http" | "https") {
        return None;
    }
    u.set_fragment(None);
    if u.port() == u.port_or_known_default() || u.port().is_none() {
        let _ = u.set_port(None);
    }
    let kept: Vec<(String, String)> = u
        .query_pairs()
        .filter(|(k, _)| {
            let k = k.to_ascii_lowercase();
            !k.starts_with("utm_") && !TRACKING.contains(&k.as_str())
        })
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    if kept.is_empty() {
        u.set_query(None);
    } else {
        u.query_pairs_mut().clear().extend_pairs(kept);
    }
    let mut s = u.to_string();
    // "https://a.org/x/" and "https://a.org/x" are kept apart (servers differ), only the root is normalised
    if s.ends_with('?') {
        s.pop();
    }
    Some(s)
}

/// Host of an address for display and logs (never the path or query, which can hold private data).
pub fn host_of(raw: &str) -> String {
    Url::parse(raw)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .unwrap_or_default()
}

/// A DOI in its normal form (`10.xxxx/…`, lower case), from a bare DOI, `doi:` or a doi.org address.
pub fn doi(raw: &str) -> Option<String> {
    let s = raw.trim();
    let lower = s.to_ascii_lowercase();
    let body = [
        "https://doi.org/",
        "http://doi.org/",
        "https://dx.doi.org/",
        "http://dx.doi.org/",
        "doi:",
    ]
    .iter()
    .find_map(|p| lower.strip_prefix(p).map(|_| &s[p.len()..]))
    .unwrap_or(s)
    .trim();
    let body = percent_decode(body)?;
    valid_doi(&body).then(|| body.to_ascii_lowercase())
}

/// Crossref's recommended pattern: `10.` + 4–9 digit registrant + `/` + suffix of `-._;()/:A-Z0-9`.
pub fn valid_doi(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("10.") else {
        return false;
    };
    let Some((reg, suffix)) = rest.split_once('/') else {
        return false;
    };
    let reg_ok = (4..=9).contains(&reg.len()) && reg.bytes().all(|b| b.is_ascii_digit())
        || reg
            .split('.')
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
            && reg.len() <= 20
            && reg
                .split('.')
                .next()
                .is_some_and(|p| (4..=9).contains(&p.len()));
    reg_ok
        && !suffix.is_empty()
        && suffix.len() <= 300
        && suffix.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || matches!(
                    b,
                    b'-' | b'.'
                        | b'_'
                        | b';'
                        | b'('
                        | b')'
                        | b'/'
                        | b':'
                        | b'<'
                        | b'>'
                        | b'+'
                        | b'['
                        | b']'
                )
        })
}

/// First DOI written in a text (`doi.org/…` links or `doi:` / `DOI ` prefixes).
pub fn find_doi(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    for marker in ["doi.org/", "doi:", "doi "] {
        let mut from = 0;
        while let Some(i) = lower[from..].find(marker) {
            let start = from + i + marker.len();
            let cand: String = text[start..]
                .trim_start()
                .chars()
                .take_while(|c| !c.is_whitespace() && !matches!(c, '"' | '\'' | ',' | '<' | '>'))
                .collect();
            let cand = cand.trim_end_matches(['.', ')', ']', ';']);
            if let Some(d) = doi(cand) {
                return Some(d);
            }
            from = start;
        }
    }
    None
}

fn percent_decode(s: &str) -> Option<String> {
    let bytes: Vec<u8> =
        url::form_urlencoded::parse(format!("x={}", s.replace('+', "%2B")).as_bytes())
            .next()
            .map(|(_, v)| v.into_owned().into_bytes())?;
    String::from_utf8(bytes).ok()
}

/// Percent-encode a query value.
pub fn enc(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}
