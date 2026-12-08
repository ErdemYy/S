//! Security tests without sockets: a fake Gateway records every engine call, so "nothing ran" is provable.
use crate::api::{Reply, Req};
use crate::core::{COOKIE_CLAIM, COOKIE_DEV, COOKIE_SID, ROTATION_GRACE, Remote, SESSION_MAX};
use crate::gateway::*;
use crate::model::*;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Default)]
struct Fake {
    store: Mutex<HashMap<String, String>>,
    calls: Mutex<Vec<String>>,
    discarded: Mutex<Vec<String>>,
    notices: Mutex<Vec<DesktopNotice>>,
}

impl Gateway for Fake {
    fn run(&self, op: Op, _who: &Caller) -> Result<RunOut, GwError> {
        self.calls.lock().unwrap().push(format!("run:{op:?}"));
        Ok(match op {
            Op::AssistantConversation(id) => RunOut {
                data: json!({ "id": id }),
                plans: vec![Planned {
                    kind: ActionKind::AssistantPlan,
                    native: "native-asst".into(),
                    target: "pl1".into(),
                    summary: json!({ "title": "x" }),
                    scope: Scope::Assistant,
                    ttl_s: 300,
                }],
            },
            _ => RunOut::data(json!({ "ok": true })),
        })
    }
    fn plan(&self, op: PlanOp, _who: &Caller) -> Result<Planned, GwError> {
        self.calls.lock().unwrap().push(format!("plan:{op:?}"));
        let (kind, target, scope) = match op {
            PlanOp::AiRun(t) => (ActionKind::AiRun, t, Scope::AiExecute),
            PlanOp::AppLaunch(t) => (ActionKind::AppLaunch, t, Scope::AppLaunch),
            PlanOp::Workspace(t) => (ActionKind::Workspace, t, Scope::Workspace),
            PlanOp::AutomationRun(t) => (ActionKind::AutomationRun, t, Scope::Automation),
        };
        Ok(Planned {
            kind,
            native: format!("native-{target}"),
            target,
            summary: json!({}),
            scope,
            ttl_s: 300,
        })
    }
    fn execute(&self, p: &Planned, _who: &Caller) -> Result<Value, GwError> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("exec:{}", p.native));
        Ok(json!({ "done": true }))
    }
    fn discard(&self, p: &Planned) {
        self.discarded.lock().unwrap().push(p.native.clone());
    }
    fn asset(&self, path: &str) -> Option<Vec<u8>> {
        (path == "remote.html").then(|| b"<html></html>".to_vec())
    }
    fn live(&self, _on: bool) {}
    fn load(&self, key: &str) -> Option<String> {
        self.store.lock().unwrap().get(key).cloned()
    }
    fn save(&self, key: &str, value: &str) {
        self.store.lock().unwrap().insert(key.into(), value.into());
    }
    fn notify(&self, n: DesktopNotice) {
        self.notices.lock().unwrap().push(n);
    }
}

impl Fake {
    fn execs(&self) -> usize {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|c| c.starts_with("exec:"))
            .count()
    }
    fn ran(&self, needle: &str) -> bool {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .any(|c| c.contains(needle))
    }
}

const PORT: u16 = 47999;
const ORIGIN: &str = "http://localhost:47999";

struct T {
    r: Arc<Remote>,
    g: Arc<Fake>,
}

fn setup() -> T {
    let g = Arc::new(Fake::default());
    let r = Remote::new(g.clone());
    {
        let mut c = r.lock();
        c.settings.port = PORT;
        c.settings.private_host = Some("pc.tail1.ts.net".into());
        c.server = ServerState::Running;
    }
    T { r, g }
}

#[derive(Default, Clone)]
struct Jar(HashMap<String, String>);
impl Jar {
    fn header(&self) -> Option<String> {
        (!self.0.is_empty()).then(|| {
            self.0
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("; ")
        })
    }
    fn take(&mut self, r: &Reply) {
        for (k, v) in &r.headers {
            if *k == "set-cookie" {
                let first = v.split(';').next().unwrap();
                let (n, val) = first.split_once('=').unwrap();
                assert!(
                    v.contains("HttpOnly")
                        && v.contains("Secure")
                        && v.contains("SameSite=Strict")
                        && v.contains("Path=/")
                );
                if val.is_empty() {
                    self.0.remove(n);
                } else {
                    self.0.insert(n.into(), val.into());
                }
            }
        }
    }
}

fn req(method: &str, path: &str, jar: &Jar, body: Value) -> Req {
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    Req {
        method: method.into(),
        path: path.into(),
        query: query.into(),
        host: Some(format!("localhost:{PORT}")),
        origin: (method == "POST").then(|| ORIGIN.into()),
        cookie: jar.header(),
        content_type: (method == "POST").then(|| "application/json".into()),
        csrf: true,
        idem_key: (method == "POST").then(|| s_security::confirm::random_hex(12)),
        user_agent: "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) Safari/604.1".into(),
        body: if method == "POST" {
            serde_json::to_vec(&body).unwrap()
        } else {
            vec![]
        },
        ..Default::default()
    }
}

fn body(r: &Reply) -> Value {
    serde_json::from_slice(r.bytes()).unwrap_or(Value::Null)
}

fn pairing_parts(t: &T) -> (String, String) {
    let st = t.r.start_pairing("http://localhost:47999/").unwrap();
    let frag = st.url.split("#pair=").nth(1).unwrap().to_owned();
    assert!(!st.url.contains('?'), "secret only in the fragment");
    (st.id, frag)
}

/// Pair a phone end-to-end and return its cookie jar.
fn pair(t: &T, scopes: &[Scope]) -> Jar {
    let (id, frag) = pairing_parts(t);
    let mut jar = Jar::default();
    let r = t.r.handle(req(
        "POST",
        "/api/v1/pair/claim",
        &jar,
        json!({ "pairing": frag, "name": "Test phone" }),
    ));
    assert_eq!(r.status, 200, "{:?}", body(&r));
    jar.take(&r);
    assert!(jar.0.contains_key(COOKIE_CLAIM));
    let code = body(&r)["code"].as_str().unwrap().to_owned();
    match t.r.pairing_view() {
        PairingView::Claimed {
            code: c,
            name,
            client,
            ..
        } => {
            assert_eq!(c, code);
            assert_eq!(name, "Test phone");
            assert_eq!(client, "iPhone · Safari");
        }
        v => panic!("{v:?}"),
    }
    let r =
        t.r.handle(req("GET", "/api/v1/pair/status", &jar, Value::Null));
    assert_eq!(body(&r)["state"], "waiting");
    t.r.approve_pairing(&id, scopes, None).unwrap();
    let r =
        t.r.handle(req("GET", "/api/v1/pair/status", &jar, Value::Null));
    assert_eq!(body(&r)["state"], "approved");
    jar.take(&r);
    assert!(
        jar.0.contains_key(COOKIE_SID)
            && jar.0.contains_key(COOKIE_DEV)
            && !jar.0.contains_key(COOKIE_CLAIM)
    );
    jar
}

// ── authentication ──

#[test]
fn valid_pairing_creates_a_read_only_device_with_hashed_credentials() {
    let t = setup();
    let jar = pair(&t, &Scope::defaults().into_iter().collect::<Vec<_>>());
    let r = t.r.handle(req("GET", "/api/v1/session", &jar, Value::Null));
    assert_eq!(r.status, 200);
    let scopes = body(&r)["scopes"].clone();
    assert_eq!(
        scopes,
        json!(["systemRead", "aiRead", "focusRead", "notificationsRead"])
    );
    // storage holds digests only — no plain token anywhere
    let state = t.g.load("remote.state").unwrap();
    for v in jar.0.values() {
        assert!(!state.contains(v.as_str()), "plain token persisted");
    }
    let audit = t.g.load("remote.audit").unwrap();
    for v in jar.0.values() {
        assert!(!audit.contains(v.as_str()));
    }
}

#[test]
fn power_scope_is_never_granted() {
    let t = setup();
    let jar = pair(&t, &[Scope::Power, Scope::SystemRead]);
    let r = t.r.handle(req("GET", "/api/v1/session", &jar, Value::Null));
    assert_eq!(body(&r)["scopes"], json!(["systemRead"]));
    let id = t.r.devices()[0].id.clone();
    t.r.set_scopes(&id, &[Scope::Power]).unwrap();
    assert!(t.r.devices()[0].scopes.is_empty());
    let r =
        t.r.handle(req("POST", "/api/v1/power/sleep", &jar, json!({})));
    assert_eq!(
        (r.status, body(&r)["error"].clone()),
        (403, json!("localRequired"))
    );
}

#[test]
fn wrong_secret_is_refused_and_burns_after_five_tries() {
    let t = setup();
    let (_, frag) = pairing_parts(&t);
    let (id, _) = frag.split_once('.').unwrap();
    let jar = Jar::default();
    for i in 0..5 {
        let bad = format!("{id}.{}", "0".repeat(64));
        let r = t.r.handle(req(
            "POST",
            "/api/v1/pair/claim",
            &jar,
            json!({ "pairing": bad, "name": "x" }),
        ));
        assert_eq!(r.status, 403, "try {i}");
    }
    // even the right secret no longer works
    let r = t.r.handle(req(
        "POST",
        "/api/v1/pair/claim",
        &jar,
        json!({ "pairing": frag, "name": "x" }),
    ));
    assert_ne!(r.status, 200);
    assert!(matches!(
        t.r.pairing_view(),
        PairingView::Expired | PairingView::None
    ));
}

#[test]
fn reused_pairing_code_is_refused() {
    let t = setup();
    let (_, frag) = pairing_parts(&t);
    let jar = Jar::default();
    let r = t.r.handle(req(
        "POST",
        "/api/v1/pair/claim",
        &jar,
        json!({ "pairing": frag, "name": "a" }),
    ));
    assert_eq!(r.status, 200);
    let r = t.r.handle(req(
        "POST",
        "/api/v1/pair/claim",
        &jar,
        json!({ "pairing": frag, "name": "b" }),
    ));
    assert_eq!(r.status, 409);
    // after approval + collection it is gone completely
    let t = setup();
    let jar = pair(&t, &[]);
    let _ = jar;
    assert!(matches!(t.r.pairing_view(), PairingView::Approved { .. }));
}

#[test]
fn expired_pairing_is_refused() {
    let t = setup();
    let (_, frag) = pairing_parts(&t);
    {
        let mut c = t.r.lock();
        // age the pairing beyond its lifetime
        let p = c.pairing_age_for_test();
        *p = p
            .checked_sub(crate::core::PAIRING_TTL + std::time::Duration::from_secs(1))
            .unwrap();
    }
    let r = t.r.handle(req(
        "POST",
        "/api/v1/pair/claim",
        &Jar::default(),
        json!({ "pairing": frag, "name": "a" }),
    ));
    assert_eq!(r.status, 410);
}

#[test]
fn claim_rate_limit_applies() {
    let t = setup();
    let _ = pairing_parts(&t);
    let mut last = 0;
    for _ in 0..(crate::core::CLAIM_PER_MIN + 2) {
        let bad = format!("{}.{}", "a".repeat(32), "0".repeat(64));
        last =
            t.r.handle(req(
                "POST",
                "/api/v1/pair/claim",
                &Jar::default(),
                json!({ "pairing": bad, "name": "x" }),
            ))
            .status;
    }
    assert_eq!(last, 429);
}

#[test]
fn denied_pairing_issues_no_credentials() {
    let t = setup();
    let (id, frag) = pairing_parts(&t);
    let mut jar = Jar::default();
    let r = t.r.handle(req(
        "POST",
        "/api/v1/pair/claim",
        &jar,
        json!({ "pairing": frag, "name": "a" }),
    ));
    jar.take(&r);
    t.r.deny_pairing(&id);
    let r =
        t.r.handle(req("GET", "/api/v1/pair/status", &jar, Value::Null));
    assert_eq!(body(&r)["state"], "denied");
    jar.take(&r);
    assert!(!jar.0.contains_key(COOKIE_DEV) && !jar.0.contains_key(COOKIE_SID));
    assert!(t.r.devices().is_empty());
}

#[test]
fn session_expiry_rotates_the_device_credential_and_reuse_revokes() {
    let t = setup();
    let mut jar = pair(&t, &[Scope::SystemRead]);
    let old_dev = jar.0[COOKIE_DEV].clone();
    // session gone (expired / S restarted)
    t.r.lock().sessions.clear();
    let r = t.r.handle(req("GET", "/api/v1/system", &jar, Value::Null));
    assert_eq!(r.status, 200);
    jar.take(&r);
    assert_ne!(jar.0[COOKIE_DEV], old_dev, "credential rotated");
    // the old cookie of a request that was already on its way: no access, no cookies, but no theft alarm either
    let mut late = Jar::default();
    late.0.insert(COOKIE_DEV.into(), old_dev.clone());
    let r = t.r.handle(req("GET", "/api/v1/system", &late, Value::Null));
    assert_eq!(
        (r.status, body(&r)["error"].clone()),
        (409, json!("sessionRefresh"))
    );
    assert!(!r.headers.iter().any(|(k, _)| *k == "set-cookie"));
    assert_eq!(t.r.devices().len(), 1);
    // the phone uses its new cookies; after the grace window an attacker replays the old credential
    let r = t.r.handle(req("GET", "/api/v1/system", &jar, Value::Null));
    assert_eq!(r.status, 200);
    past_grace(&t);
    let mut thief = Jar::default();
    thief.0.insert(COOKIE_DEV.into(), old_dev);
    let r =
        t.r.handle(req("GET", "/api/v1/system", &thief, Value::Null));
    assert_eq!(
        (r.status, body(&r)["auth"].clone()),
        (401, json!("revoked"))
    );
    // and the real phone is out too (device revoked on theft)
    let r = t.r.handle(req("GET", "/api/v1/system", &jar, Value::Null));
    assert_eq!(r.status, 401);
    assert!(t.r.devices().is_empty());
}

#[test]
fn session_idle_expiry_without_device_cookie_is_expired() {
    let t = setup();
    let mut jar = pair(&t, &[Scope::SystemRead]);
    jar.0.remove(COOKIE_DEV);
    t.r.lock().sessions.clear();
    let r = t.r.handle(req("GET", "/api/v1/system", &jar, Value::Null));
    assert_eq!(
        (r.status, body(&r)["auth"].clone()),
        (401, json!("expired"))
    );
}

#[test]
fn revocation_ends_sessions_and_pending_approvals() {
    let t = setup();
    let jar = pair(&t, &[Scope::AppLaunch]);
    let r =
        t.r.handle(req("POST", "/api/v1/apps/notepad/plan", &jar, json!({})));
    assert_eq!(r.status, 200);
    let ap = body(&r)["approval"]["id"].as_str().unwrap().to_owned();
    let id = t.r.devices()[0].id.clone();
    let mut sub = t.r.events.subscribe();
    assert!(t.r.revoke_device(&id, "test"));
    assert!(
        t.g.discarded
            .lock()
            .unwrap()
            .contains(&"native-notepad".to_owned())
    );
    let r = t.r.handle(req(
        "POST",
        &format!("/api/v1/approvals/{ap}"),
        &jar,
        json!({ "decision": "approve", "target": "notepad" }),
    ));
    assert_eq!(
        (r.status, body(&r)["auth"].clone()),
        (401, json!("revoked"))
    );
    assert_eq!(t.g.execs(), 0);
    // open streams for that device receive "revoked" (the server task then closes them)
    let mut saw = false;
    while let Ok(e) = sub.try_recv() {
        saw |= e.kind == "revoked" && e.device.as_deref() == Some(id.as_str());
    }
    assert!(saw);
}

// ── authorization ──

#[test]
fn read_only_device_cannot_control() {
    let t = setup();
    let jar = pair(&t, &Scope::defaults().into_iter().collect::<Vec<_>>());
    for (m, p) in [
        ("POST", "/api/v1/media/playPause"),
        ("POST", "/api/v1/volume"),
        ("POST", "/api/v1/apps/notepad/plan"),
        ("POST", "/api/v1/ai/tasks/t1/plan"),
        ("POST", "/api/v1/ai/tasks/t1/cancel"),
        ("POST", "/api/v1/assistant/send"),
        ("POST", "/api/v1/focus/pause"),
        ("GET", "/api/v1/projects"),
        ("GET", "/api/v1/knowledge/search?q=x"),
    ] {
        let r = t.r.handle(req(m, p, &jar, json!({ "percent": 30 })));
        assert_eq!(r.status, 403, "{m} {p}");
    }
    assert!(
        t.g.calls.lock().unwrap().is_empty(),
        "no engine was reached"
    );
}

#[test]
fn knowledge_is_off_until_sources_are_opened() {
    let t = setup();
    let jar = pair(&t, &[Scope::Knowledge]);
    let r = t.r.handle(req(
        "GET",
        "/api/v1/knowledge/search?q=plan",
        &jar,
        Value::Null,
    ));
    assert_eq!(
        (r.status, body(&r)["error"].clone()),
        (403, json!("knowledgeOff"))
    );
    t.r.lock().settings.knowledge_sources = vec!["src1".into()];
    let r = t.r.handle(req(
        "GET",
        "/api/v1/knowledge/search?q=plan",
        &jar,
        Value::Null,
    ));
    assert_eq!(r.status, 200);
    assert!(t.g.ran("KnowledgeSearch { query: \"plan\", sources: [\"src1\"] }"));
}

#[test]
fn approvals_are_bound_to_device_session_target_and_single_use() {
    let t = setup();
    let a = pair(&t, &[Scope::AiExecute, Scope::AppLaunch]);
    let b = pair(&t, &[Scope::AiExecute, Scope::AppLaunch]);
    let r =
        t.r.handle(req("POST", "/api/v1/ai/tasks/task1/plan", &a, json!({})));
    let ap = body(&r)["approval"]["id"].as_str().unwrap().to_owned();
    // another device using this approval id: indistinguishable from unknown
    let r = t.r.handle(req(
        "POST",
        &format!("/api/v1/approvals/{ap}"),
        &b,
        json!({ "decision": "approve", "target": "task1" }),
    ));
    assert_eq!(r.status, 404);
    // tampered target: refused and burnt
    let r = t.r.handle(req(
        "POST",
        &format!("/api/v1/approvals/{ap}"),
        &a,
        json!({ "decision": "approve", "target": "task2" }),
    ));
    assert_eq!(r.status, 409);
    let r = t.r.handle(req(
        "POST",
        &format!("/api/v1/approvals/{ap}"),
        &a,
        json!({ "decision": "approve", "target": "task1" }),
    ));
    assert_eq!(r.status, 404, "burnt approval cannot be retried");
    assert_eq!(t.g.execs(), 0);
    assert!(
        t.g.discarded
            .lock()
            .unwrap()
            .contains(&"native-task1".to_owned())
    );
    // a clean approval runs exactly once
    let r =
        t.r.handle(req("POST", "/api/v1/ai/tasks/task1/plan", &a, json!({})));
    let ap = body(&r)["approval"]["id"].as_str().unwrap().to_owned();
    let r = t.r.handle(req(
        "POST",
        &format!("/api/v1/approvals/{ap}"),
        &a,
        json!({ "decision": "approve", "target": "task1", "kind": "aiRun" }),
    ));
    assert_eq!(
        (r.status, body(&r)["state"].clone()),
        (200, json!("executed"))
    );
    let r = t.r.handle(req(
        "POST",
        &format!("/api/v1/approvals/{ap}"),
        &a,
        json!({ "decision": "approve", "target": "task1" }),
    ));
    assert_eq!(r.status, 404);
    assert_eq!(t.g.execs(), 1);
    // the native token never reaches the phone
    assert!(!String::from_utf8_lossy(r.bytes()).contains("native-"));
}

#[test]
fn approval_from_an_old_session_is_refused() {
    let t = setup();
    let mut jar = pair(&t, &[Scope::AppLaunch]);
    let r =
        t.r.handle(req("POST", "/api/v1/apps/notepad/plan", &jar, json!({})));
    let ap = body(&r)["approval"]["id"].as_str().unwrap().to_owned();
    t.r.lock().sessions.clear();
    let r = t.r.handle(req("GET", "/api/v1/session", &jar, Value::Null));
    jar.take(&r); // new session through the device credential
    let r = t.r.handle(req(
        "POST",
        &format!("/api/v1/approvals/{ap}"),
        &jar,
        json!({ "decision": "approve", "target": "notepad" }),
    ));
    assert_eq!(r.status, 403);
    assert_eq!(t.g.execs(), 0);
}

#[test]
fn removing_a_scope_drops_its_pending_approvals() {
    let t = setup();
    let jar = pair(&t, &[Scope::AppLaunch]);
    let r =
        t.r.handle(req("POST", "/api/v1/apps/notepad/plan", &jar, json!({})));
    let ap = body(&r)["approval"]["id"].as_str().unwrap().to_owned();
    let id = t.r.devices()[0].id.clone();
    t.r.set_scopes(&id, &[]).unwrap();
    let r = t.r.handle(req(
        "POST",
        &format!("/api/v1/approvals/{ap}"),
        &jar,
        json!({ "decision": "approve", "target": "notepad" }),
    ));
    assert_eq!(r.status, 404);
    assert_eq!(t.g.execs(), 0);
}

#[test]
fn assistant_cards_become_device_bound_approvals_without_native_tokens() {
    let t = setup();
    let jar = pair(&t, &[Scope::Assistant]);
    let r = t.r.handle(req(
        "GET",
        "/api/v1/assistant/conversations/c1",
        &jar,
        Value::Null,
    ));
    assert_eq!(r.status, 200);
    let b = body(&r);
    assert_eq!(b["approvals"].as_array().unwrap().len(), 1);
    assert!(!r.bytes().windows(6).any(|w| w == b"native"));
    // reading again does not mint a second approval
    let r = t.r.handle(req(
        "GET",
        "/api/v1/assistant/conversations/c1",
        &jar,
        Value::Null,
    ));
    assert_eq!(body(&r)["approvals"][0]["id"], b["approvals"][0]["id"]);
}

// ── network rules ──

#[test]
fn host_origin_csrf_and_fetch_site_are_enforced() {
    let t = setup();
    let jar = pair(&t, &[Scope::SystemRead, Scope::Media]);
    // DNS rebinding: unknown Host
    let mut q = req("GET", "/api/v1/system", &jar, Value::Null);
    q.host = Some("evil.example:47999".into());
    assert_eq!(t.r.handle(q).status, 421);
    let mut q = req("GET", "/", &jar, Value::Null);
    q.host = Some("192.168.1.10:47999".into());
    assert_eq!(t.r.handle(q).status, 421);
    // missing CSRF header
    let mut q = req("GET", "/api/v1/system", &jar, Value::Null);
    q.csrf = false;
    assert_eq!(t.r.handle(q).status, 403);
    // foreign Origin
    let mut q = req("POST", "/api/v1/media/next", &jar, json!({}));
    q.origin = Some("https://evil.example".into());
    assert_eq!(t.r.handle(q).status, 403);
    // POST without Origin
    let mut q = req("POST", "/api/v1/media/next", &jar, json!({}));
    q.origin = None;
    assert_eq!(t.r.handle(q).status, 403);
    // Origin of the private name on a local Host (mismatch)
    let mut q = req("POST", "/api/v1/media/next", &jar, json!({}));
    q.origin = Some("https://pc.tail1.ts.net".into());
    assert_eq!(t.r.handle(q).status, 403);
    // cross-site fetch metadata
    let mut q = req("GET", "/api/v1/system", &jar, Value::Null);
    q.fetch_site = Some("cross-site".into());
    assert_eq!(t.r.handle(q).status, 403);
    // non-JSON body type (form CSRF)
    let mut q = req("POST", "/api/v1/media/next", &jar, json!({}));
    q.content_type = Some("text/plain".into());
    assert_eq!(t.r.handle(q).status, 415);
    // unknown fields / bad values
    assert_eq!(
        t.r.handle(req(
            "POST",
            "/api/v1/volume",
            &jar,
            json!({ "percent": 30, "x": 1 })
        ))
        .status,
        400
    );
    assert_eq!(
        t.r.handle(req(
            "POST",
            "/api/v1/volume",
            &jar,
            json!({ "percent": 130 })
        ))
        .status,
        400
    );
    assert_eq!(
        t.r.handle(req("POST", "/api/v1/volume", &jar, json!({})))
            .status,
        400
    );
    assert!(!t.g.ran("Volume"));
    // the private name through the proxy (Host kept or rewritten + X-Forwarded-Host)
    let mut q = req("POST", "/api/v1/media/next", &jar, json!({}));
    q.host = Some("pc.tail1.ts.net".into());
    q.origin = Some("https://pc.tail1.ts.net".into());
    let r = t.r.handle(q);
    assert_eq!(r.status, 200);
    assert!(r.private);
    let mut q = req("POST", "/api/v1/media/next", &jar, json!({}));
    q.forwarded_host = Some("pc.tail1.ts.net".into());
    q.origin = Some("https://pc.tail1.ts.net".into());
    assert_eq!(t.r.handle(q).status, 200);
    assert!(t.r.status().private_seen_at.is_some());
}

#[test]
fn unauthenticated_requests_reach_nothing() {
    let t = setup();
    let jar = Jar::default();
    for p in [
        "/api/v1/home",
        "/api/v1/system",
        "/api/v1/events",
        "/api/v1/approvals",
    ] {
        let r = t.r.handle(req("GET", p, &jar, Value::Null));
        assert_eq!(
            (r.status, body(&r)["auth"].clone()),
            (401, json!("required")),
            "{p}"
        );
    }
    let r =
        t.r.handle(req("POST", "/api/v1/media/next", &jar, json!({})));
    assert_eq!(r.status, 401);
    let mut forged = Jar::default();
    forged.0.insert(COOKIE_SID.into(), "a".repeat(64));
    forged.0.insert(COOKIE_DEV.into(), "b".repeat(64));
    assert_eq!(
        t.r.handle(req("GET", "/api/v1/system", &forged, Value::Null))
            .status,
        401
    );
    assert!(t.g.calls.lock().unwrap().is_empty());
    // the static shell is public; nothing else is served
    assert_eq!(t.r.handle(req("GET", "/", &jar, Value::Null)).status, 200);
    assert_eq!(
        t.r.handle(req("GET", "/island.html", &jar, Value::Null))
            .status,
        404
    );
    assert_eq!(
        t.r.handle(req("GET", "/assets/..%2fs.db", &jar, Value::Null))
            .status,
        404
    );
    assert_eq!(
        t.r.handle(req("DELETE", "/api/v1/system", &jar, Value::Null))
            .status,
        405
    );
}

#[test]
fn idempotency_prevents_duplicate_execution() {
    let t = setup();
    let jar = pair(&t, &[Scope::Media]);
    let mut q = req("POST", "/api/v1/media/next", &jar, json!({}));
    q.idem_key = Some("k-1234567890abcdef".into());
    let first = t.r.handle(q.clone());
    let second = t.r.handle(q.clone());
    assert_eq!(first.status, 200);
    assert_eq!(second.status, 200);
    assert!(
        second
            .headers
            .iter()
            .any(|(k, _)| *k == "idempotent-replay")
    );
    let n =
        t.g.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|c| c.contains("Media(Next)"))
            .count();
    assert_eq!(n, 1, "the action ran once");
    q.idem_key = None;
    assert_eq!(t.r.handle(q).status, 400);
}

#[test]
fn settings_validation() {
    let s = Settings {
        port: 80,
        ..Settings::default()
    };
    assert!(s.validate().is_err());
    for h in [
        "https://pc.ts.net",
        "pc",
        "10.0.0.1",
        "*.ts.net",
        "pc.ts.net/x",
        "pc..ts.net",
        "-a.ts.net",
    ] {
        let s = Settings {
            private_host: Some(h.into()),
            ..Settings::default()
        };
        assert!(s.validate().is_err(), "{h}");
    }
    let s = Settings {
        private_host: Some("PC.Tail1.TS.net".into()),
        ..Settings::default()
    }
    .validate()
    .unwrap();
    assert_eq!(s.private_host.as_deref(), Some("pc.tail1.ts.net"));
    assert!(!Settings::default().enabled, "off by default");
    let mut s = Settings::default();
    s.notify.quiet_start = Some(10);
    assert!(s.validate().is_err());
}

#[test]
fn notifications_dedupe_and_rate_limit() {
    let t = setup();
    assert!(t.r.notify("aiDone", Scope::AiRead, "k", "Task A"));
    assert!(
        !t.r.notify("aiDone", Scope::AiRead, "k", "Task A"),
        "duplicate suppressed"
    );
    let mut n = 1;
    for i in 0..40 {
        if t.r.notify("aiDone", Scope::AiRead, "k", &format!("T{i}")) {
            n += 1;
        }
    }
    assert_eq!(n, crate::core::NOTES_PER_MIN);
    let t = setup();
    t.r.lock().server = ServerState::Off;
    assert!(
        !t.r.notify("aiDone", Scope::AiRead, "k", "Task B"),
        "nothing is kept while remote is off"
    );
}

#[test]
fn listener_is_locked_until_verified() {
    // Phase 17 verification deferred: a fresh engine never listens, whatever the stored settings say
    let g = Arc::new(Fake::default());
    let port = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    g.save(
        "remote.settings",
        &serde_json::to_string(&Settings {
            enabled: true,
            port,
            ..Settings::default()
        })
        .unwrap(),
    );
    let r = Remote::new(g.clone());
    assert!(r.status().locked);
    r.boot();
    assert_eq!(r.status().server, ServerState::Off);
    assert!(!r.is_listening());
    assert!(
        std::net::TcpStream::connect(("127.0.0.1", port)).is_err(),
        "nothing listens"
    );
    assert_eq!(
        r.apply_settings(Settings {
            enabled: true,
            port,
            ..Settings::default()
        }),
        Err("verificationPending")
    );
    assert_eq!(r.status().server, ServerState::Off);
    // turning it off is always allowed
    assert!(
        r.apply_settings(Settings {
            enabled: false,
            port,
            ..Settings::default()
        })
        .is_ok()
    );
}

#[test]
fn server_binds_loopback_and_stops_cleanly() {
    let t = setup();
    t.r.unlock_for_verification();
    t.r.lock().server = ServerState::Off;
    let port = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let s = Settings {
        enabled: true,
        port,
        ..Settings::default()
    };
    t.r.apply_settings(s.clone()).unwrap();
    assert_eq!(t.r.status().server, ServerState::Running);
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_ok());
    t.r.apply_settings(Settings {
        enabled: false,
        ..s
    })
    .unwrap();
    assert_eq!(t.r.status().server, ServerState::Off);
    assert!(!t.r.is_listening());
    assert!(
        std::net::TcpStream::connect(("127.0.0.1", port)).is_err(),
        "listener closed"
    );
}

fn past_grace(t: &T) {
    for x in t.r.lock().rotated.values_mut() {
        x.at = Instant::now().checked_sub(ROTATION_GRACE).unwrap();
    }
}

#[test]
fn a_lost_rotation_answer_does_not_lock_the_phone_out() {
    let t = setup();
    let mut jar = pair(&t, &[Scope::SystemRead]);
    // two answers in a row never arrive
    let mut lost = Jar::default();
    for _ in 0..2 {
        t.r.lock().sessions.clear();
        let r = t.r.handle(req("GET", "/api/v1/system", &jar, Value::Null));
        assert_eq!(r.status, 200);
        lost.take(&r);
        past_grace(&t);
    }
    let r = t.r.handle(req("GET", "/api/v1/system", &jar, Value::Null));
    assert_eq!(r.status, 200);
    jar.take(&r);
    assert_eq!(t.r.lock().sessions.len(), 1, "the lost session is gone");
    let r = t.r.handle(req("GET", "/api/v1/system", &jar, Value::Null));
    assert_eq!(r.status, 200);
    // whoever captured a lost answer is a thief: the device is revoked
    let r = t.r.handle(req("GET", "/api/v1/system", &lost, Value::Null));
    assert_eq!(
        (r.status, body(&r)["auth"].clone()),
        (401, json!("revoked"))
    );
    assert!(t.r.devices().is_empty());
}

#[test]
fn known_app_ids_survive_browser_escaping_and_nothing_else_is_decoded() {
    let t = setup();
    let jar = pair(&t, &[Scope::AppLaunch]);
    let plan = |p: &str| t.r.handle(req("POST", p, &jar, json!({}))).status;
    assert_eq!(plan("/api/v1/apps/k%3Anotepad/plan"), 200);
    assert!(t.g.ran("k:notepad"));
    for bad in ["k%2Fnotepad", "%2e%2e", "k%253Anotepad"] {
        assert_eq!(plan(&format!("/api/v1/apps/{bad}/plan")), 404, "{bad}");
    }
}

#[test]
fn an_idempotency_key_belongs_to_one_request() {
    let t = setup();
    let jar = pair(&t, &[Scope::Media]);
    let mut q = req("POST", "/api/v1/media/next", &jar, json!({}));
    q.idem_key = Some("k-1234567890abcdef".into());
    assert_eq!(t.r.handle(q.clone()).status, 200);
    q.path = "/api/v1/volume".into();
    q.body = serde_json::to_vec(&json!({ "percent": 10 })).unwrap();
    let r = t.r.handle(q);
    assert_eq!(
        (r.status, body(&r)["error"].clone()),
        (422, json!("idempotencyMismatch"))
    );
    assert!(!t.g.ran("Volume"));
}

#[test]
fn device_ids_have_the_shape_the_desktop_commands_accept() {
    let t = setup();
    pair(&t, &[Scope::SystemRead]);
    assert!(crate::model::valid_device_id(&t.r.devices()[0].id));
}

#[test]
fn a_session_past_its_limits_is_not_alive_for_streams() {
    let t = setup();
    pair(&t, &[Scope::SystemRead]);
    let id = t.r.lock().sessions.values().next().unwrap().id.clone();
    assert!(t.r.session_alive(&id));
    for s in t.r.lock().sessions.values_mut() {
        s.created = Instant::now().checked_sub(SESSION_MAX).unwrap();
    }
    assert!(!t.r.session_alive(&id));
}

#[test]
fn dropped_approvals_always_hand_their_native_token_back() {
    for how in ["scopes", "end", "logout"] {
        let t = setup();
        let jar = pair(&t, &[Scope::AppLaunch]);
        let r =
            t.r.handle(req("POST", "/api/v1/apps/notepad/plan", &jar, json!({})));
        assert_eq!(r.status, 200);
        let id = t.r.devices()[0].id.clone();
        match how {
            "scopes" => t.r.set_scopes(&id, &[]).unwrap(),
            "end" => assert_eq!(t.r.end_sessions(Some(&id)), 1),
            _ => {
                let r =
                    t.r.handle(req("POST", "/api/v1/session/logout", &jar, json!({})));
                assert_eq!(r.status, 200);
            }
        }
        assert!(
            t.g.discarded
                .lock()
                .unwrap()
                .contains(&"native-notepad".to_owned()),
            "{how}"
        );
    }
}
