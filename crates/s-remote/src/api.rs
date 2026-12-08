//! Request validation and routing. Order for every request: Host allow-list → rate window → static shell or API →
//! CSRF header / Origin / fetch-site → authentication → route scope → idempotency → typed input → Gateway.
//! The route table below is the single place that says which scope an endpoint needs; the client never says.
use crate::core::{
    AuthFail, COOKIE_CLAIM, COOKIE_DEV, COOKIE_SID, IdemHit, Remote, clear_cookie, cookie,
};
use crate::gateway::*;
use crate::model::Scope;
use serde::Deserialize;
use serde_json::{Value, json};

pub const MAX_BODY: usize = 32 * 1024;
const MAX_TEXT: usize = 4000;
const MAX_PROMPT: usize = 8000;
const MAX_QUERY: usize = 200;

#[derive(Debug, Clone, Default)]
pub struct Req {
    pub method: String,
    pub path: String,
    pub query: String,
    pub host: Option<String>,
    pub forwarded_host: Option<String>,
    pub origin: Option<String>,
    pub cookie: Option<String>,
    pub content_type: Option<String>,
    pub csrf: bool,
    pub idem_key: Option<String>,
    pub fetch_site: Option<String>,
    pub user_agent: String,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct StreamSpec {
    pub caller: Caller,
    pub live: bool,
    pub set_cookies: Vec<String>,
}

#[derive(Debug)]
pub enum Body {
    Bytes(Vec<u8>),
    Stream(StreamSpec),
}

#[derive(Debug)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: Body,
    /// the response came through the private host name (adds HSTS)
    pub private: bool,
}

impl Reply {
    pub fn json(status: u16, v: &Value) -> Self {
        Self {
            status,
            headers: vec![
                ("content-type", "application/json; charset=utf-8".into()),
                ("cache-control", "no-store".into()),
            ],
            body: Body::Bytes(serde_json::to_vec(v).unwrap_or_default()),
            private: false,
        }
    }
    pub fn err(status: u16, key: &str) -> Self {
        Self::json(status, &json!({ "error": key }))
    }
    fn cookies(mut self, c: Vec<String>) -> Self {
        for x in c {
            self.headers.push(("set-cookie", x));
        }
        self
    }
    pub fn bytes(&self) -> &[u8] {
        match &self.body {
            Body::Bytes(b) => b,
            Body::Stream(_) => &[],
        }
    }
}

fn gw_err(e: GwError) -> Reply {
    match e {
        GwError::NotFound => Reply::err(404, "notFound"),
        GwError::Invalid(f) => Reply::json(400, &json!({ "error": "invalid", "field": f })),
        GwError::Forbidden => Reply::err(403, "scope"),
        GwError::Unavailable(k) => Reply::json(503, &json!({ "error": "unavailable", "key": k })),
        GwError::Refused(k) => Reply::json(409, &json!({ "error": "refused", "key": k })),
    }
}

pub fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':'))
        && !s.contains("..")
}

fn valid_idem(s: &str) -> bool {
    (16..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn cookie_value<'a>(header: Option<&'a str>, name: &str) -> Option<&'a str> {
    header?.split(';').find_map(|kv| {
        let (k, v) = kv.trim().split_once('=')?;
        (k == name).then_some(v)
    })
}

fn query_value(q: &str, name: &str) -> Option<String> {
    q.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        (k == name).then(|| percent_decode(v))
    })
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                let h = std::str::from_utf8(&b[i + 1..i + 3])
                    .ok()
                    .and_then(|h| u8::from_str_radix(h, 16).ok());
                match h {
                    Some(v) => {
                        out.push(v);
                        i += 2;
                    }
                    None => out.push(b'%'),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Static files of the mobile client: the served path → the embedded asset path. Anything else is 404.
pub fn static_asset(path: &str) -> Option<(String, &'static str, &'static str)> {
    let html = "text/html; charset=utf-8";
    let (asset, mime, cache): (String, &'static str, &'static str) = match path {
        "/" | "/index.html" => ("remote.html".into(), html, "no-cache"),
        "/sw.js" => (
            "remote-sw.js".into(),
            "text/javascript; charset=utf-8",
            "no-cache",
        ),
        "/manifest.webmanifest" => (
            "remote.webmanifest".into(),
            "application/manifest+json",
            "no-cache",
        ),
        "/icon-192.png" | "/icon-512.png" | "/apple-touch-icon.png" => (
            format!("remote-{}", &path[1..]),
            "image/png",
            "public, max-age=86400",
        ),
        p => {
            let f = p.strip_prefix("/assets/")?;
            if f.is_empty()
                || f.len() > 100
                || !f
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
                || f.contains("..")
            {
                return None;
            }
            let mime = match f.rsplit_once('.')?.1 {
                "js" => "text/javascript; charset=utf-8",
                "css" => "text/css; charset=utf-8",
                "woff2" => "font/woff2",
                "ttf" => "font/ttf",
                "svg" => "image/svg+xml",
                "png" => "image/png",
                _ => return None,
            };
            (
                format!("assets/{f}"),
                mime,
                "public, max-age=31536000, immutable",
            )
        }
    };
    Some((asset, mime, cache))
}

struct Hosts {
    port: u16,
    private: Option<String>,
}

impl Hosts {
    /// Returns (effective host, came through the private name). None = not allowed (DNS rebinding guard).
    fn check(&self, host: &str, fwd: Option<&str>) -> Option<(String, bool)> {
        let h = host.to_ascii_lowercase();
        let local = [
            format!("127.0.0.1:{}", self.port),
            format!("localhost:{}", self.port),
        ];
        if let Some(p) = &self.private {
            if h == *p || h == format!("{p}:443") {
                return Some((p.clone(), true));
            }
            // a proxy that rewrites Host to the loopback target keeps the original in X-Forwarded-Host
            if local.contains(&h)
                && fwd
                    .map(|f| f.to_ascii_lowercase())
                    .is_some_and(|f| f == *p || f == format!("{p}:443"))
            {
                return Some((p.clone(), true));
            }
        }
        local.contains(&h).then_some((h, false))
    }
    fn origin_ok(&self, origin: &str, eff_host: &str, private: bool) -> bool {
        if private {
            self.private
                .as_ref()
                .is_some_and(|p| origin == format!("https://{p}") && eff_host == p)
        } else {
            origin == format!("http://{eff_host}")
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum H {
    Session,
    Logout,
    Forget,
    Home,
    System,
    Projects,
    Project,
    AiTasks,
    AiTask,
    AiDraft,
    AiPlan,
    AiCancel,
    Approvals,
    Approve,
    AssistantSend,
    AssistantConv,
    Focus,
    FocusAct,
    FocusStart,
    Media,
    Volume,
    Apps,
    AppPlan,
    Workspaces,
    WorkspacePlan,
    Automations,
    AutomationDryRun,
    AutomationPlan,
    Knowledge,
    Notifications,
    Events,
    LocalOnly,
}

/// (handler, scope needed (None = any paired device), path argument)
fn route(method: &str, segs: &[&str]) -> Option<(H, Option<Scope>, Option<String>)> {
    use H::*;
    use Scope as S;
    // `:` (known-app ids are `k:<name>`) is the only id character browsers escape; nothing else is decoded
    let arg = |i: usize| {
        segs.get(i)
            .map(|s| s.replace("%3A", ":").replace("%3a", ":"))
    };
    let r = match (method, segs) {
        ("GET", ["session"]) => (Session, None, None),
        ("POST", ["session", "logout"]) => (Logout, None, None),
        ("POST", ["session", "forget"]) => (Forget, None, None),
        ("GET", ["home"]) => (Home, None, None),
        ("GET", ["system"]) => (System, Some(S::SystemRead), None),
        ("GET", ["projects"]) => (Projects, Some(S::ProjectRead), None),
        ("GET", ["projects", _]) => (Project, Some(S::ProjectRead), arg(1)),
        ("GET", ["ai", "tasks"]) => (AiTasks, Some(S::AiRead), None),
        ("GET", ["ai", "tasks", _]) => (AiTask, Some(S::AiRead), arg(2)),
        ("POST", ["ai", "drafts"]) => (AiDraft, Some(S::AiPlan), None),
        ("POST", ["ai", "tasks", _, "plan"]) => (AiPlan, Some(S::AiExecute), arg(2)),
        ("POST", ["ai", "tasks", _, "cancel"]) => (AiCancel, Some(S::AiExecute), arg(2)),
        ("GET", ["approvals"]) => (Approvals, None, None),
        ("POST", ["approvals", _]) => (Approve, None, arg(1)),
        ("POST", ["assistant", "send"]) => (AssistantSend, Some(S::Assistant), None),
        ("GET", ["assistant", "conversations", _]) => (AssistantConv, Some(S::Assistant), arg(2)),
        ("GET", ["focus"]) => (Focus, Some(S::FocusRead), None),
        ("POST", ["focus", "start"]) => (FocusStart, Some(S::FocusControl), None),
        ("POST", ["focus", a]) if matches!(*a, "pause" | "resume" | "complete") => {
            (FocusAct, Some(S::FocusControl), arg(1))
        }
        ("POST", ["media", a]) if matches!(*a, "playPause" | "next" | "previous") => {
            (Media, Some(S::Media), arg(1))
        }
        ("POST", ["volume"]) => (Volume, Some(S::Media), None),
        ("GET", ["apps"]) => (Apps, Some(S::AppLaunch), None),
        ("POST", ["apps", _, "plan"]) => (AppPlan, Some(S::AppLaunch), arg(1)),
        ("GET", ["workspaces"]) => (Workspaces, Some(S::Workspace), None),
        ("POST", ["workspaces", _, "plan"]) => (WorkspacePlan, Some(S::Workspace), arg(1)),
        ("GET", ["automations"]) => (Automations, Some(S::Automation), None),
        ("POST", ["automations", _, "dry-run"]) => (AutomationDryRun, Some(S::Automation), arg(1)),
        ("POST", ["automations", _, "plan"]) => (AutomationPlan, Some(S::Automation), arg(1)),
        ("GET", ["knowledge", "search"]) => (Knowledge, Some(S::Knowledge), None),
        ("GET", ["notifications"]) => (Notifications, Some(S::NotificationsRead), None),
        ("GET", ["events"]) => (Events, None, None),
        // high-risk classes exist only to say so: they always need the desktop
        ("POST", ["power", ..])
        | ("POST", ["control", ..])
        | ("POST", ["permissions", ..])
        | ("POST", ["knowledge", "sources", ..]) => (LocalOnly, None, None),
        _ => return None,
    };
    if let Some(a) = &r.2
        && !valid_id(a)
    {
        return None;
    }
    Some(r)
}

// lint-only (Phase 18 workspace clippy, newer toolchain): behaviour unchanged; Phase 17 review is deferred to Phase 20
#[allow(clippy::result_large_err)]
fn parse<T: for<'de> Deserialize<'de>>(body: &[u8]) -> Result<T, Reply> {
    serde_json::from_slice(body).map_err(|_| Reply::err(400, "invalid"))
}

fn clean_text(s: &str, max: usize) -> Option<String> {
    let t = s.trim();
    (!t.is_empty()
        && t.chars().count() <= max
        && !t.chars().any(|c| c.is_control() && c != '\n' && c != '\t'))
    .then(|| t.to_owned())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ClaimIn {
    pairing: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DecisionIn {
    decision: String,
    target: String,
    kind: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}

impl Remote {
    /// Handle one request. Runs on a blocking worker (Gateway calls may block).
    pub fn handle(&self, req: Req) -> Reply {
        let mut r = self.handle_inner(&req);
        if r.status == 0 {
            r.status = 500;
        }
        r
    }

    fn hosts(&self) -> Hosts {
        let s = self.settings();
        Hosts {
            port: s.port,
            private: s.private_host,
        }
    }

    fn handle_inner(&self, req: &Req) -> Reply {
        let hosts = self.hosts();
        let Some((eff_host, private)) = req
            .host
            .as_deref()
            .and_then(|h| hosts.check(h, req.forwarded_host.as_deref()))
        else {
            return Reply::err(421, "host");
        };
        if private {
            self.seen_private();
        }
        let mut reply = self.dispatch(req, &hosts, &eff_host, private);
        reply.private = private;
        reply
    }

    fn dispatch(&self, req: &Req, hosts: &Hosts, eff_host: &str, private: bool) -> Reply {
        if req.fetch_site.as_deref() == Some("cross-site") {
            return Reply::err(403, "crossSite");
        }
        let Some(api) = req.path.strip_prefix("/api/v1/") else {
            if req.method != "GET" && req.method != "HEAD" {
                return Reply::err(405, "method");
            }
            if !self.rate_anon() {
                return Reply::err(429, "rateLimited");
            }
            let Some((asset, mime, cache)) = static_asset(&req.path) else {
                return Reply::err(404, "notFound");
            };
            return match self.gw.asset(&asset) {
                Some(b) => Reply {
                    status: 200,
                    headers: vec![
                        ("content-type", mime.into()),
                        ("cache-control", cache.into()),
                    ],
                    body: Body::Bytes(b),
                    private: false,
                },
                None => Reply::err(404, "notFound"),
            };
        };
        if req.method != "GET" && req.method != "POST" {
            return Reply::err(405, "method");
        }
        // CSRF: a custom header can only come from our own scripts (no CORS is ever granted)
        if !req.csrf {
            return Reply::err(403, "csrf");
        }
        if let Some(o) = &req.origin
            && !hosts.origin_ok(o, eff_host, private)
        {
            return Reply::err(403, "origin");
        }
        if req.method == "POST" {
            if req.origin.is_none() {
                return Reply::err(403, "origin");
            }
            if !req
                .content_type
                .as_deref()
                .is_some_and(|c| c.starts_with("application/json"))
            {
                return Reply::err(415, "contentType");
            }
        }
        let segs: Vec<&str> = api.split('/').filter(|s| !s.is_empty()).collect();
        match (req.method.as_str(), segs.as_slice()) {
            ("GET", ["hello"]) => {
                return if self.rate_anon() {
                    Reply::json(200, &json!({ "apiVersion": crate::core::API_VERSION }))
                } else {
                    Reply::err(429, "rateLimited")
                };
            }
            ("POST", ["pair", "claim"]) => return self.claim_route(req),
            ("GET", ["pair", "status"]) => {
                if !self.rate_anon() {
                    return Reply::err(429, "rateLimited");
                }
                let Some(tok) = cookie_value(req.cookie.as_deref(), COOKIE_CLAIM)
                    .filter(|t| crate::crypto::is_hex(t, 64))
                else {
                    return Reply::err(401, "pairingInvalid");
                };
                return match self.pairing_status(tok) {
                    Ok((state, Some((dev, sid)))) => Reply::json(200, &json!({ "state": state }))
                        .cookies(vec![
                            cookie(
                                COOKIE_DEV,
                                &dev,
                                (crate::core::CREDENTIAL_DAYS * 86_400.0) as u64,
                            ),
                            cookie(COOKIE_SID, &sid, crate::core::SESSION_MAX.as_secs()),
                            clear_cookie(COOKIE_CLAIM),
                        ]),
                    Ok((state, None)) => Reply::json(200, &json!({ "state": state })),
                    Err(k) => Reply::err(410, k).cookies(vec![clear_cookie(COOKIE_CLAIM)]),
                };
            }
            _ => {}
        }
        let Some((h, scope, arg)) = route(&req.method, &segs) else {
            return Reply::err(404, "notFound");
        };
        let sid = cookie_value(req.cookie.as_deref(), COOKIE_SID);
        let dev = cookie_value(req.cookie.as_deref(), COOKIE_DEV);
        let authed = match self.authenticate(sid, dev) {
            Ok(a) => a,
            Err(f) => {
                if !self.rate_anon() {
                    return Reply::err(429, "rateLimited");
                }
                if f == AuthFail::Retry {
                    return Reply::err(409, "sessionRefresh");
                }
                let k = match f {
                    AuthFail::Retry | AuthFail::Required => "required",
                    AuthFail::Expired => "expired",
                    AuthFail::Revoked => "revoked",
                };
                let mut r = Reply::json(401, &json!({ "error": "auth", "auth": k }));
                if f == AuthFail::Revoked {
                    r = r.cookies(vec![clear_cookie(COOKIE_SID), clear_cookie(COOKIE_DEV)]);
                }
                return r;
            }
        };
        let who = authed.caller;
        if !self.rate_device(&who.device_id) {
            return Reply::err(429, "rateLimited").cookies(authed.set_cookies);
        }
        if h == H::LocalOnly {
            self.audit(&who.device_id, "localOnly", None, "refused");
            return Reply::err(403, "localRequired").cookies(authed.set_cookies);
        }
        if let Some(s) = scope
            && !who.has(s)
        {
            return Reply::json(403, &json!({ "error": "scope", "scope": s }))
                .cookies(authed.set_cookies);
        }
        if h == H::Events {
            let topics = query_value(&req.query, "topics").unwrap_or_default();
            let live = who.has(Scope::SystemRead) && topics.split(',').any(|t| t == "system");
            return Reply {
                status: 200,
                headers: vec![],
                body: Body::Stream(StreamSpec {
                    caller: who,
                    live,
                    set_cookies: authed.set_cookies,
                }),
                private: false,
            };
        }
        // every side effect carries an idempotency key; a repeat returns the first result, never runs twice
        let idem = if req.method == "POST" {
            let Some(k) = req.idem_key.as_deref().filter(|k| valid_idem(k)) else {
                return Reply::err(400, "idempotencyKey").cookies(authed.set_cookies);
            };
            let digest = crate::crypto::sha256_bytes(&[req.path.as_bytes(), &req.body]);
            match self.idem_begin(&who.device_id, k, digest) {
                Ok(()) => Some(k.to_owned()),
                Err(IdemHit::Done(status, body)) => {
                    let mut r = Reply::json(
                        status,
                        &serde_json::from_slice(&body).unwrap_or(Value::Null),
                    );
                    r.headers.push(("idempotent-replay", "true".into()));
                    return r.cookies(authed.set_cookies);
                }
                Err(IdemHit::InFlight) => {
                    return Reply::err(409, "inProgress").cookies(authed.set_cookies);
                }
                Err(IdemHit::Mismatch) => {
                    return Reply::err(422, "idempotencyMismatch").cookies(authed.set_cookies);
                }
            }
        } else {
            None
        };
        let r = self.api(h, arg, req, &who);
        if let Some(k) = idem {
            self.idem_end(&who.device_id, &k, r.status, r.bytes());
        }
        r.cookies(authed.set_cookies)
    }

    fn claim_route(&self, req: &Req) -> Reply {
        let Ok(c) = parse::<ClaimIn>(&req.body) else {
            return Reply::err(400, "invalid");
        };
        let Some((id, secret)) = c.pairing.split_once('.') else {
            return Reply::err(400, "pairingInvalid");
        };
        if !crate::crypto::is_hex(id, 32) || !crate::crypto::is_hex(secret, 64) {
            return Reply::err(400, "pairingInvalid");
        }
        match self.claim(id, secret, &c.name, &req.user_agent) {
            Ok((tok, code)) => Reply::json(200, &json!({ "code": code })).cookies(vec![cookie(
                COOKIE_CLAIM,
                &tok,
                180,
            )]),
            Err("rateLimited") => Reply::err(429, "rateLimited"),
            Err("pairingExpired") => Reply::err(410, "pairingExpired"),
            Err("pairingUsed") => Reply::err(409, "pairingUsed"),
            Err(k) => Reply::err(403, k),
        }
    }

    fn run(&self, op: Op, who: &Caller) -> Reply {
        match self.gw.run(op, who) {
            Ok(out) => {
                let mut approvals = vec![];
                for p in out.plans {
                    let key = format!("{:?}:{}", p.kind, p.target);
                    if who.has(p.scope)
                        && let Ok(a) = self.add_approval(who, p, Some(key))
                    {
                        approvals.push(a);
                    }
                }
                if approvals.is_empty() {
                    Reply::json(200, &out.data)
                } else {
                    Reply::json(200, &json!({ "data": out.data, "approvals": approvals }))
                }
            }
            Err(e) => gw_err(e),
        }
    }

    fn act(&self, op: Op, who: &Caller, category: &str) -> Reply {
        let r = self.run(op, who);
        self.audit(
            &who.device_id,
            category,
            None,
            if r.status < 300 { "ok" } else { "failed" },
        );
        if r.status < 300 {
            self.command_done(who);
        }
        r
    }

    fn plan(&self, op: PlanOp, who: &Caller) -> Reply {
        match self.gw.plan(op, who) {
            Ok(p) => {
                if !who.has(p.scope) {
                    self.gw.discard(&p);
                    return Reply::err(403, "scope");
                }
                match self.add_approval(who, p, None) {
                    Ok(a) => Reply::json(200, &json!({ "approval": a })),
                    Err(k) => Reply::err(429, k),
                }
            }
            Err(e) => gw_err(e),
        }
    }

    fn api(&self, h: H, arg: Option<String>, req: &Req, who: &Caller) -> Reply {
        use H::*;
        let a = arg.unwrap_or_default();
        match h {
            Session => Reply::json(
                200,
                &json!({
                    "device": { "id": who.device_id, "name": who.device_name },
                    "scopes": who.scopes,
                    "apiVersion": crate::core::API_VERSION,
                    "serverTime": self.now(),
                }),
            ),
            Logout => {
                self.logout(who);
                Reply::json(200, &json!({ "ok": true })).cookies(vec![clear_cookie(COOKIE_SID)])
            }
            Forget => {
                self.revoke_device(&who.device_id, "forgotByDevice");
                Reply::json(200, &json!({ "ok": true }))
                    .cookies(vec![clear_cookie(COOKIE_SID), clear_cookie(COOKIE_DEV)])
            }
            Home => {
                let r = self.run(Op::Home, who);
                if r.status != 200 {
                    return r;
                }
                let data: Value = serde_json::from_slice(r.bytes()).unwrap_or(Value::Null);
                let notes: Vec<_> = self.notes_for(who).into_iter().take(5).collect();
                Reply::json(
                    200,
                    &json!({
                        "data": data,
                        "approvals": self.approvals_for(who).len(),
                        "notifications": notes,
                        "serverTime": self.now(),
                    }),
                )
            }
            System => self.run(Op::System, who),
            Projects => self.run(Op::Projects, who),
            Project => self.run(Op::Project(a), who),
            AiTasks => self.run(Op::AiTasks, who),
            AiTask => self.run(Op::AiTask(a), who),
            AiDraft => {
                let Ok(d) = parse::<AiDraftIn>(&req.body) else {
                    return Reply::err(400, "invalid");
                };
                let (Some(title), Some(prompt)) =
                    (clean_text(&d.title, 120), clean_text(&d.prompt, MAX_PROMPT))
                else {
                    return Reply::err(400, "invalid");
                };
                if !matches!(d.provider.as_str(), "claude" | "codex")
                    || !valid_id(&d.project_id)
                    || !valid_id(&d.task_type)
                {
                    return Reply::err(400, "invalid");
                }
                self.act(
                    Op::AiDraft(AiDraftIn { title, prompt, ..d }),
                    who,
                    "ai.draft",
                )
            }
            AiPlan => self.plan(PlanOp::AiRun(a), who),
            AiCancel => self.act(Op::AiCancel(a), who, "ai.cancel"),
            Approvals => Reply::json(200, &json!({ "approvals": self.approvals_for(who) })),
            Approve => {
                let Ok(d) = parse::<DecisionIn>(&req.body) else {
                    return Reply::err(400, "invalid");
                };
                if d.target.len() > 200 || !matches!(d.decision.as_str(), "approve" | "reject") {
                    return Reply::err(400, "invalid");
                }
                let ap = match self.take_approval(who, &a, &d.target, d.kind.as_deref()) {
                    Ok(x) => x,
                    Err((s, k)) => return Reply::err(s, k),
                };
                let cat = format!("approval.{}", crate::core::kind_key(ap.planned.kind));
                if d.decision == "reject" {
                    self.gw.discard(&ap.planned);
                    self.audit(&who.device_id, &cat, Some("rejected"), "ok");
                    return Reply::json(200, &json!({ "state": "rejected" }));
                }
                // the session must still be the one the approval was made for (end-all / revoke in between)
                if !self.session_alive(&who.session_id) || !self.device_alive(&who.device_id) {
                    self.gw.discard(&ap.planned);
                    return Reply::err(401, "auth");
                }
                match self.gw.execute(&ap.planned, who) {
                    Ok(v) => {
                        self.audit(&who.device_id, &cat, Some("approved"), "ok");
                        self.command_done(who);
                        Reply::json(200, &json!({ "state": "executed", "result": v }))
                    }
                    Err(e) => {
                        self.audit(&who.device_id, &cat, Some("approved"), "failed");
                        gw_err(e)
                    }
                }
            }
            AssistantSend => {
                let Ok(d) = parse::<AssistantIn>(&req.body) else {
                    return Reply::err(400, "invalid");
                };
                let Some(text) = clean_text(&d.text, MAX_TEXT) else {
                    return Reply::err(400, "invalid");
                };
                if !matches!(d.lang.as_str(), "tr" | "en")
                    || d.conversation_id.as_deref().is_some_and(|c| !valid_id(c))
                {
                    return Reply::err(400, "invalid");
                }
                self.act(
                    Op::AssistantSend(AssistantIn { text, ..d }),
                    who,
                    "assistant.send",
                )
            }
            AssistantConv => self.run(Op::AssistantConversation(a), who),
            Focus => self.run(Op::Focus, who),
            FocusAct => {
                let Ok(Empty {}) = parse::<Empty>(&req.body) else {
                    return Reply::err(400, "invalid");
                };
                let act = match a.as_str() {
                    "pause" => gateway::FocusAct::Pause,
                    "resume" => gateway::FocusAct::Resume,
                    _ => gateway::FocusAct::Complete,
                };
                self.act(Op::FocusAct(act), who, "focus.action")
            }
            FocusStart => {
                let Ok(d) = parse::<FocusStartIn>(&req.body) else {
                    return Reply::err(400, "invalid");
                };
                if !(5..=180).contains(&d.minutes) {
                    return Reply::err(400, "invalid");
                }
                self.act(Op::FocusStart(d), who, "focus.start")
            }
            Media => {
                let Ok(Empty {}) = parse::<Empty>(&req.body) else {
                    return Reply::err(400, "invalid");
                };
                let m = match a.as_str() {
                    "playPause" => MediaAct::PlayPause,
                    "next" => MediaAct::Next,
                    _ => MediaAct::Previous,
                };
                self.act(Op::Media(m), who, "media")
            }
            Volume => {
                let Ok(d) = parse::<VolumeIn>(&req.body) else {
                    return Reply::err(400, "invalid");
                };
                if d.percent.is_none() == d.muted.is_none() || d.percent.is_some_and(|p| p > 100) {
                    return Reply::err(400, "invalid");
                }
                self.act(Op::Volume(d), who, "volume")
            }
            Apps => self.run(Op::Apps, who),
            AppPlan => self.plan(PlanOp::AppLaunch(a), who),
            Workspaces => self.run(Op::Workspaces, who),
            WorkspacePlan => self.plan(PlanOp::Workspace(a), who),
            Automations => self.run(Op::Automations, who),
            AutomationDryRun => self.run(Op::AutomationDryRun(a), who),
            AutomationPlan => self.plan(PlanOp::AutomationRun(a), who),
            Knowledge => {
                let sources = self.settings().knowledge_sources;
                if sources.is_empty() {
                    return Reply::err(403, "knowledgeOff");
                }
                let Some(q) = query_value(&req.query, "q").and_then(|q| clean_text(&q, MAX_QUERY))
                else {
                    return Reply::err(400, "invalid");
                };
                self.run(Op::KnowledgeSearch { query: q, sources }, who)
            }
            Notifications => Reply::json(200, &json!({ "notifications": self.notes_for(who) })),
            Events | LocalOnly => Reply::err(404, "notFound"),
        }
    }
}

use crate::gateway;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn route_table_scopes() {
        assert_eq!(
            route("GET", &["system"]).unwrap().1,
            Some(Scope::SystemRead)
        );
        assert_eq!(
            route("POST", &["ai", "tasks", "t1", "plan"]).unwrap().1,
            Some(Scope::AiExecute)
        );
        assert!(route("POST", &["ai", "tasks", "..", "plan"]).is_none());
        assert!(route("DELETE", &["system"]).is_none());
        assert!(route("POST", &["media", "shutdown"]).is_none());
        assert!(matches!(
            route("POST", &["power", "sleep"]).unwrap().0,
            H::LocalOnly
        ));
    }
    #[test]
    fn static_allow_list() {
        assert!(static_asset("/").is_some());
        assert!(static_asset("/assets/remote-abc.js").is_some());
        assert!(static_asset("/assets/../index.html").is_none());
        assert!(static_asset("/assets/x.exe").is_none());
        assert!(static_asset("/index.html/../../s.db").is_none());
        assert!(static_asset("/island.html").is_none());
    }
    #[test]
    fn helpers() {
        assert_eq!(
            cookie_value(Some("a=1; __Host-s_sid=abc"), "__Host-s_sid"),
            Some("abc")
        );
        assert_eq!(
            query_value("q=hello%20w+x&z=1", "q").as_deref(),
            Some("hello w x")
        );
        assert_eq!(percent_decode("%"), "%");
        assert_eq!(percent_decode("a%2"), "a%2");
    }
}
