//! Remote state: device registry, sessions, pairing, approvals, idempotency, rate windows, in-app notifications and
//! the remote audit. Pure Rust (no sockets) so every security rule is unit-testable; `server` only moves bytes.
use crate::crypto::{self, ct_eq, sha256_bytes, sha256_hex};
use crate::gateway::{ActionKind, Caller, DesktopNotice, Gateway, Planned};
use crate::model::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const API_VERSION: u32 = 1;
pub const PAIRING_TTL: Duration = Duration::from_secs(120);
pub const PAIRING_MAX_FAILURES: u8 = 5;
pub const CLAIM_PER_MIN: u32 = 20;
pub const ANON_PER_MIN: u32 = 240;
pub const DEVICE_PER_MIN: u32 = 180;
pub const SESSION_IDLE: Duration = Duration::from_secs(3600);
pub const SESSION_MAX: Duration = Duration::from_secs(8 * 3600);
pub const CREDENTIAL_DAYS: f64 = 30.0;
pub const APPROVAL_TTL: Duration = Duration::from_secs(120);
/// After a credential rotation, requests that were already on their way with the old cookie (a waking phone opens the
/// stream and the screen at once) are told to retry: no access, no new credential, no theft alarm. Later use ⇒ revoke.
pub const ROTATION_GRACE: Duration = Duration::from_secs(10);
pub const IDEM_TTL: Duration = Duration::from_secs(600);
pub const IDEM_MAX: usize = 512;
pub const MAX_APPROVALS: usize = 64;
pub const MAX_DEVICES: usize = 16;
pub const MAX_NOTES: usize = 50;
pub const NOTES_PER_MIN: u32 = 20;
pub const AUDIT_MAX: usize = 1000;
pub const STREAMS_PER_DEVICE: u32 = 2;
pub const STREAMS_TOTAL: u32 = 8;
pub const EVENT_BUFFER: usize = 256;

pub const COOKIE_SID: &str = "__Host-s_sid";
pub const COOKIE_DEV: &str = "__Host-s_dev";
pub const COOKIE_CLAIM: &str = "__Host-s_claim";

const KEY_SETTINGS: &str = "remote.settings";
const KEY_STATE: &str = "remote.state";
const KEY_AUDIT: &str = "remote.audit";

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Device {
    pub id: String,
    pub name: String,
    pub client: String,
    pub created_at: f64,
    pub last_seen_at: Option<f64>,
    pub scopes: BTreeSet<Scope>,
    /// SHA-256 of the current device credential
    pub cred: String,
    /// digests of rotated-out credentials (reuse ⇒ theft ⇒ revoke)
    pub prev: Vec<String>,
    pub cred_expires_at: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stored {
    devices: Vec<Device>,
    /// digests of credentials of devices the user removed (so the phone can show "access removed")
    revoked: Vec<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct Session {
    pub id: String,
    pub device_id: String,
    pub created: Instant,
    pub last: Instant,
}

#[derive(Debug, Clone)]
enum PairState {
    Open,
    Claimed {
        claim: [u8; 32],
        code: String,
        name: String,
        client: String,
    },
    /// tokens are held here (memory only) until the phone collects them once
    Approved {
        device_id: String,
        claim: [u8; 32],
        dev_token: String,
        sid_token: String,
    },
    Denied {
        claim: [u8; 32],
    },
}

#[derive(Debug, Clone)]
struct Pairing {
    id: String,
    secret: [u8; 32],
    created: Instant,
    failures: u8,
    state: PairState,
}

#[derive(Debug, Clone)]
pub(crate) struct Approval {
    pub id: String,
    pub device_id: String,
    pub session_id: String,
    pub planned: Planned,
    pub binding: [u8; 32],
    pub created: Instant,
    pub ttl: Duration,
    /// a stable reference (e.g. Assistant plan id) so re-reading a conversation does not mint a second approval
    pub ref_key: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) enum Idem {
    InFlight,
    Done { status: u16, body: Vec<u8> },
}

pub(crate) struct Rotation {
    pub at: Instant,
    /// session minted together with the new credential
    pub session: String,
    /// the phone came back with the new cookies, so it really received them
    pub seen: bool,
}

/// Why `idem_begin` did not reserve the key.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum IdemHit {
    /// already done: replay the stored result
    Done(u16, Vec<u8>),
    InFlight,
    /// the same key came back with a different request
    Mismatch,
}

struct Window {
    start: Instant,
    count: u32,
}

impl Window {
    fn new() -> Self {
        Self {
            start: Instant::now(),
            count: 0,
        }
    }
    fn hit(&mut self, limit: u32) -> bool {
        if self.start.elapsed() >= Duration::from_secs(60) {
            self.start = Instant::now();
            self.count = 0;
        }
        self.count += 1;
        self.count <= limit
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub seq: u64,
    pub at: f64,
    pub kind: String,
    #[serde(skip)]
    pub scope: Scope,
    /// i18n key on the phone
    pub key: String,
    /// short, already redacted (task title, workflow name…); never prompts, paths or tokens
    pub detail: String,
    pub quiet: bool,
}

#[derive(Debug, Clone)]
pub struct Event {
    pub seq: u64,
    pub kind: &'static str,
    /// scope a device needs to receive it (None = every authenticated device, e.g. "revoked" for itself)
    pub scope: Option<Scope>,
    /// only this device (revocation / approvals) — None = all
    pub device: Option<String>,
    pub data: Value,
}

pub(crate) struct Core {
    pub settings: Settings,
    pub devices: BTreeMap<String, Device>,
    revoked: VecDeque<String>,
    pub sessions: HashMap<String, Session>,
    pairing: Option<Pairing>,
    pairing_last: Option<PairingView>,
    pub approvals: HashMap<String, Approval>,
    /// (device, key) → (time, request digest, result)
    pub idem: HashMap<(String, String), (Instant, [u8; 32], Idem)>,
    /// device → its last credential rotation (memory only)
    pub rotated: HashMap<String, Rotation>,
    rate_dev: HashMap<String, Window>,
    rate_claim: Window,
    rate_anon: Window,
    rate_notes: Window,
    pub notes: VecDeque<Note>,
    seq: u64,
    pub audit: Vec<AuditRow>,
    pub server: ServerState,
    pub reason: Option<String>,
    pub private_seen: Option<f64>,
    pub streams: HashMap<String, u32>,
    pub live_streams: u32,
    auth_fail_logged: Option<Instant>,
}

pub struct Remote {
    pub(crate) gw: Arc<dyn Gateway>,
    pub(crate) core: Mutex<Core>,
    pub(crate) events: tokio::sync::broadcast::Sender<Event>,
    pub(crate) srv: Mutex<Option<crate::server::Handle>>,
    /// Phase 17 verification is deferred (Phase 33): the listener is LOCKED (fail-closed) until the shell unlocks it,
    /// which it does only in an isolated test-mode run for the remote QA suite. Never unlocked in a normal run.
    pub(crate) locked: std::sync::atomic::AtomicBool,
}

/// Why an authenticated request was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthFail {
    Required,
    Expired,
    Revoked,
    /// the credential was rotated a moment ago by a parallel request: try again with the new cookies
    Retry,
}

pub(crate) struct Authed {
    pub caller: Caller,
    pub set_cookies: Vec<String>,
}

pub fn cookie(name: &str, value: &str, max_age_s: u64) -> String {
    format!("{name}={value}; Max-Age={max_age_s}; Path=/; Secure; HttpOnly; SameSite=Strict")
}
pub fn clear_cookie(name: &str) -> String {
    format!("{name}=; Max-Age=0; Path=/; Secure; HttpOnly; SameSite=Strict")
}

/// Coarse client family from a User-Agent; the raw string is never stored.
pub fn client_family(ua: &str) -> String {
    let os = if ua.contains("iPhone") {
        "iPhone"
    } else if ua.contains("iPad") {
        "iPad"
    } else if ua.contains("Android") {
        "Android"
    } else if ua.contains("Windows") {
        "Windows"
    } else if ua.contains("Mac OS X") {
        "Mac"
    } else {
        "?"
    };
    let br = if ua.contains("Edg/") {
        "Edge"
    } else if ua.contains("CriOS") || ua.contains("Chrome/") {
        "Chrome"
    } else if ua.contains("FxiOS") || ua.contains("Firefox/") {
        "Firefox"
    } else if ua.contains("Safari/") {
        "Safari"
    } else {
        "?"
    };
    format!("{os} · {br}")
}

impl Remote {
    pub fn new(gw: Arc<dyn Gateway>) -> Arc<Self> {
        let settings = gw
            .load(KEY_SETTINGS)
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .and_then(|s| s.validate().ok())
            .unwrap_or_default();
        let stored: Stored = gw
            .load(KEY_STATE)
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let audit: Vec<AuditRow> = gw
            .load(KEY_AUDIT)
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let devices = stored
            .devices
            .into_iter()
            .filter(|d| crypto::is_hex(&d.cred, 64))
            .map(|mut d| {
                d.scopes.retain(|s| s.grantable());
                (d.id.clone(), d)
            })
            .collect();
        let (tx, _) = tokio::sync::broadcast::channel(EVENT_BUFFER);
        Arc::new(Self {
            gw,
            events: tx,
            srv: Mutex::new(None),
            locked: std::sync::atomic::AtomicBool::new(true),
            core: Mutex::new(Core {
                settings,
                devices,
                revoked: stored.revoked.into_iter().take(32).collect(),
                sessions: HashMap::new(),
                pairing: None,
                pairing_last: None,
                approvals: HashMap::new(),
                idem: HashMap::new(),
                rotated: HashMap::new(),
                rate_dev: HashMap::new(),
                rate_claim: Window::new(),
                rate_anon: Window::new(),
                rate_notes: Window::new(),
                notes: VecDeque::new(),
                seq: 0,
                audit,
                server: ServerState::Off,
                reason: None,
                private_seen: None,
                streams: HashMap::new(),
                live_streams: 0,
                auth_fail_logged: None,
            }),
        })
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, Core> {
        lock(&self.core)
    }

    pub fn now(&self) -> f64 {
        self.gw.now_ms()
    }

    // ── persistence ──

    fn persist(&self, c: &Core) {
        let st = Stored {
            devices: c.devices.values().cloned().collect(),
            revoked: c.revoked.iter().cloned().collect(),
        };
        if let Ok(s) = serde_json::to_string(&st) {
            self.gw.save(KEY_STATE, &s);
        }
    }

    pub fn settings(&self) -> Settings {
        self.lock().settings.clone()
    }

    pub(crate) fn store_settings(&self, s: &Settings) {
        if let Ok(j) = serde_json::to_string(s) {
            self.gw.save(KEY_SETTINGS, &j);
        }
    }

    // ── audit ──

    pub(crate) fn audit_in(
        &self,
        c: &mut Core,
        device: &str,
        category: &str,
        approval: Option<&str>,
        result: &str,
    ) {
        let now = self.now();
        let keep_ms = c.settings.audit_days as f64 * 86_400_000.0;
        c.audit.retain(|r| now - r.at <= keep_ms);
        c.audit.push(AuditRow {
            at: now,
            device: if device.is_empty() {
                "-".into()
            } else {
                device.chars().take(8).collect()
            },
            category: category.into(),
            approval: approval.map(str::to_owned),
            result: result.into(),
        });
        let n = c.audit.len();
        if n > AUDIT_MAX {
            c.audit.drain(..n - AUDIT_MAX);
        }
        if let Ok(s) = serde_json::to_string(&c.audit) {
            self.gw.save(KEY_AUDIT, &s);
        }
    }

    pub fn audit(&self, device: &str, category: &str, approval: Option<&str>, result: &str) {
        let mut c = self.lock();
        self.audit_in(&mut c, device, category, approval, result);
    }

    pub fn audit_rows(&self) -> Vec<AuditRow> {
        let mut c = self.lock();
        let now = self.now();
        let keep_ms = c.settings.audit_days as f64 * 86_400_000.0;
        c.audit.retain(|r| now - r.at <= keep_ms);
        let mut v = c.audit.clone();
        v.reverse();
        v
    }

    pub fn clear_audit(&self) -> u32 {
        let mut c = self.lock();
        let n = c.audit.len() as u32;
        c.audit.clear();
        self.gw.save(KEY_AUDIT, "[]");
        n
    }

    // ── events / notifications ──

    pub(crate) fn emit(
        &self,
        kind: &'static str,
        scope: Option<Scope>,
        device: Option<String>,
        data: Value,
    ) {
        let seq = {
            let mut c = self.lock();
            c.seq += 1;
            c.seq
        };
        let _ = self.events.send(Event {
            seq,
            kind,
            scope,
            device,
            data,
        });
    }

    /// Live system frame from the shell's sampler subscription (already reduced to safe numbers).
    pub fn publish_system(&self, data: Value) {
        self.emit("system", Some(Scope::SystemRead), None, data);
    }

    /// A state change the phone should re-read (task / focus / automation / approvals); no payload beyond ids.
    pub fn publish_changed(&self, topic: &'static str, scope: Scope) {
        self.emit("changed", Some(scope), None, json!({ "topic": topic }));
    }

    fn quiet(&self, c: &Core) -> bool {
        match (c.settings.notify.quiet_start, c.settings.notify.quiet_end) {
            (Some(a), Some(b)) => {
                let m = self.gw.local_minutes();
                if a < b {
                    m >= a && m < b
                } else {
                    m >= a || m < b
                }
            }
            _ => false,
        }
    }

    /// In-app notification for connected phones. Deduplicated (same kind + detail within 60 s), rate limited, quiet
    /// hours mark it quiet. Returns false when suppressed.
    pub fn notify(&self, kind: &str, scope: Scope, key: &str, detail: &str) -> bool {
        let detail: String = detail
            .chars()
            .filter(|c| !c.is_control())
            .take(80)
            .collect();
        let note = {
            let mut c = self.lock();
            // nothing is kept for phones while remote access is off
            if c.server != ServerState::Running {
                return false;
            }
            let n = &c.settings.notify;
            let on = match kind {
                "aiDone" | "aiFailed" | "aiWaiting" => n.ai,
                "approval" => n.approvals,
                "automationDone" | "automationFailed" => n.automation,
                "focusDone" => n.focus,
                "systemAlert" => n.system,
                "devicePaired" | "deviceRevoked" => n.devices,
                _ => true,
            };
            if !on {
                return false;
            }
            let now = self.now();
            if c.notes
                .iter()
                .any(|x| x.kind == kind && x.detail == detail && now - x.at < 60_000.0)
            {
                return false;
            }
            if !c.rate_notes.hit(NOTES_PER_MIN) {
                return false;
            }
            c.seq += 1;
            let note = Note {
                seq: c.seq,
                at: now,
                kind: kind.into(),
                scope,
                key: key.into(),
                detail,
                quiet: self.quiet(&c),
            };
            c.notes.push_back(note.clone());
            while c.notes.len() > MAX_NOTES {
                c.notes.pop_front();
            }
            note
        };
        let data = serde_json::to_value(&note).unwrap_or(Value::Null);
        let _ = self.events.send(Event {
            seq: note.seq,
            kind: "notification",
            scope: Some(scope),
            device: None,
            data,
        });
        true
    }

    pub(crate) fn notes_for(&self, who: &Caller) -> Vec<Note> {
        let c = self.lock();
        c.notes
            .iter()
            .rev()
            .filter(|n| who.has(n.scope))
            .cloned()
            .collect()
    }

    fn desktop(&self, n: DesktopNotice) {
        self.gw.notify(n);
    }

    // ── rate limits ──

    pub(crate) fn rate_anon(&self) -> bool {
        self.lock().rate_anon.hit(ANON_PER_MIN)
    }
    pub(crate) fn rate_device(&self, id: &str) -> bool {
        let mut c = self.lock();
        c.rate_dev
            .entry(id.to_owned())
            .or_insert_with(Window::new)
            .hit(DEVICE_PER_MIN)
    }

    // ── pairing ──

    /// Start a pairing (desktop user). Replaces any open pairing. `base` is the URL the phone will open.
    pub fn start_pairing(&self, base: &str) -> Result<PairingStart, &'static str> {
        let mut c = self.lock();
        if c.server != ServerState::Running {
            return Err("rmt.err.off");
        }
        if c.devices.len() >= MAX_DEVICES {
            return Err("rmt.err.tooManyDevices");
        }
        let id = crypto::ident();
        let secret = crypto::secret();
        c.pairing = Some(Pairing {
            id: id.clone(),
            secret: sha256_bytes(&[secret.as_bytes()]),
            created: Instant::now(),
            failures: 0,
            state: PairState::Open,
        });
        c.pairing_last = None;
        self.audit_in(&mut c, "", "pairing.start", None, "ok");
        drop(c);
        let url = format!("{base}#pair={id}.{secret}");
        let qr_svg = crate::qr::svg(&url).ok_or("rmt.err.qr")?;
        Ok(PairingStart {
            id,
            url,
            qr_svg,
            expires_at: self.now() + PAIRING_TTL.as_millis() as f64,
        })
    }

    pub fn cancel_pairing(&self) {
        let mut c = self.lock();
        if c.pairing.take().is_some() {
            self.audit_in(&mut c, "", "pairing.cancel", None, "ok");
        }
        c.pairing_last = None;
    }

    pub fn pairing_view(&self) -> PairingView {
        let mut c = self.lock();
        let now = self.now();
        let expired = c.pairing.as_ref().is_some_and(|p| {
            p.created.elapsed() >= PAIRING_TTL && !matches!(p.state, PairState::Approved { .. })
        });
        if expired {
            c.pairing = None;
            c.pairing_last = Some(PairingView::Expired);
        }
        match &c.pairing {
            None => c.pairing_last.clone().unwrap_or(PairingView::None),
            Some(p) => {
                let left = PAIRING_TTL.saturating_sub(p.created.elapsed()).as_millis() as f64;
                match &p.state {
                    PairState::Open => PairingView::Open {
                        id: p.id.clone(),
                        expires_at: now + left,
                    },
                    PairState::Claimed {
                        code, name, client, ..
                    } => PairingView::Claimed {
                        id: p.id.clone(),
                        expires_at: now + left,
                        name: name.clone(),
                        client: client.clone(),
                        code: code.clone(),
                    },
                    PairState::Approved { device_id, .. } => PairingView::Approved {
                        id: p.id.clone(),
                        device_id: device_id.clone(),
                    },
                    PairState::Denied { .. } => PairingView::Denied,
                }
            }
        }
    }

    /// Phone: present the one-time pairing id + secret. Returns (claim cookie token, comparison code).
    pub(crate) fn claim(
        &self,
        id: &str,
        secret: &str,
        name: &str,
        ua: &str,
    ) -> Result<(String, String), &'static str> {
        let mut c = self.lock();
        if !c.rate_claim.hit(CLAIM_PER_MIN) {
            self.audit_in(&mut c, "", "pairing.claim", None, "rateLimited");
            return Err("rateLimited");
        }
        let Some(p) = c.pairing.as_mut() else {
            drop(c);
            self.audit("", "pairing.claim", None, "noPairing");
            return Err("pairingInvalid");
        };
        if p.created.elapsed() >= PAIRING_TTL {
            c.pairing = None;
            c.pairing_last = Some(PairingView::Expired);
            self.audit_in(&mut c, "", "pairing.claim", None, "expired");
            return Err("pairingExpired");
        }
        let given = sha256_bytes(&[secret.as_bytes()]);
        let id_ok = ct_eq(p.id.as_bytes(), id.as_bytes());
        if !id_ok || !ct_eq(&given, &p.secret) {
            p.failures += 1;
            let burnt = p.failures >= PAIRING_MAX_FAILURES;
            if burnt {
                c.pairing = None;
                c.pairing_last = Some(PairingView::Expired);
            }
            self.audit_in(
                &mut c,
                "",
                "pairing.claim",
                None,
                if burnt { "burnt" } else { "badSecret" },
            );
            return Err("pairingInvalid");
        }
        if !matches!(p.state, PairState::Open) {
            // single claim: a second phone (or a replayed QR) never takes over
            self.audit_in(&mut c, "", "pairing.claim", None, "alreadyClaimed");
            return Err("pairingUsed");
        }
        let name = clean_name(name).unwrap_or_else(|| "Phone".into());
        let client = client_family(ua);
        let token = crypto::secret();
        let code = crypto::comparison_code();
        p.state = PairState::Claimed {
            claim: sha256_bytes(&[token.as_bytes()]),
            code: code.clone(),
            name: name.clone(),
            client,
        };
        self.audit_in(&mut c, "", "pairing.claim", None, "claimed");
        drop(c);
        self.desktop(DesktopNotice::PairingRequest { name });
        Ok((token, code))
    }

    /// Desktop: approve the claimed pairing with the scopes the user picked (Power is dropped).
    pub fn approve_pairing(
        &self,
        id: &str,
        scopes: &[Scope],
        name: Option<&str>,
    ) -> Result<String, &'static str> {
        let mut c = self.lock();
        let p = c.pairing.as_mut().ok_or("rmt.err.pairingGone")?;
        if p.id != id || p.created.elapsed() >= PAIRING_TTL {
            return Err("rmt.err.pairingGone");
        }
        let PairState::Claimed {
            claim,
            name: pname,
            client,
            ..
        } = p.state.clone()
        else {
            return Err("rmt.err.pairingNotClaimed");
        };
        let device_id = format!("d{}", &crypto::ident()[..16]);
        let dev_token = crypto::secret();
        let sid_token = crypto::secret();
        p.state = PairState::Approved {
            device_id: device_id.clone(),
            claim,
            dev_token: dev_token.clone(),
            sid_token: sid_token.clone(),
        };
        let now = self.now();
        let name = name.and_then(clean_name).unwrap_or(pname);
        let scopes: BTreeSet<Scope> = scopes.iter().copied().filter(|s| s.grantable()).collect();
        c.devices.insert(
            device_id.clone(),
            Device {
                id: device_id.clone(),
                name: name.clone(),
                client,
                created_at: now,
                last_seen_at: None,
                scopes,
                cred: sha256_hex(&dev_token),
                prev: vec![],
                cred_expires_at: now + CREDENTIAL_DAYS * 86_400_000.0,
            },
        );
        c.sessions.insert(
            sha256_hex(&sid_token),
            Session {
                id: crypto::ident()[..16].to_owned(),
                device_id: device_id.clone(),
                created: Instant::now(),
                last: Instant::now(),
            },
        );
        self.persist(&c);
        self.audit_in(
            &mut c,
            &device_id,
            "pairing.approve",
            Some("approved"),
            "ok",
        );
        drop(c);
        self.notify(
            "devicePaired",
            Scope::NotificationsRead,
            "rmt.n.devicePaired",
            &name,
        );
        self.desktop(DesktopNotice::Changed);
        Ok(device_id)
    }

    pub fn deny_pairing(&self, id: &str) {
        let mut c = self.lock();
        if let Some(p) = c.pairing.as_mut()
            && p.id == id
            && let PairState::Claimed { claim, .. } = p.state.clone()
        {
            p.state = PairState::Denied { claim };
            self.audit_in(&mut c, "", "pairing.deny", Some("denied"), "ok");
        }
    }

    /// Phone polls with its claim cookie. On approval the device + session cookies are returned exactly once.
    // lint-only (Phase 18 workspace clippy): behaviour unchanged; Phase 17 review is deferred to Phase 20
    #[allow(clippy::type_complexity)]
    pub(crate) fn pairing_status(
        &self,
        claim_token: &str,
    ) -> Result<(String, Option<(String, String)>), &'static str> {
        let mut c = self.lock();
        let given = sha256_bytes(&[claim_token.as_bytes()]);
        let Some(p) = c.pairing.as_ref() else {
            return Err("pairingExpired");
        };
        if p.created.elapsed() >= PAIRING_TTL && !matches!(p.state, PairState::Approved { .. }) {
            c.pairing = None;
            c.pairing_last = Some(PairingView::Expired);
            return Err("pairingExpired");
        }
        match &p.state {
            PairState::Claimed { claim, .. } if ct_eq(claim, &given) => {
                Ok(("waiting".into(), None))
            }
            PairState::Denied { claim } if ct_eq(claim, &given) => {
                c.pairing = None;
                c.pairing_last = Some(PairingView::Denied);
                Ok(("denied".into(), None))
            }
            PairState::Approved {
                claim,
                dev_token,
                sid_token,
                device_id,
            } if ct_eq(claim, &given) => {
                let out = (dev_token.clone(), sid_token.clone());
                let did = device_id.clone();
                let pid = p.id.clone();
                c.pairing = None;
                c.pairing_last = Some(PairingView::Approved {
                    id: pid,
                    device_id: did.clone(),
                });
                if let Some(d) = c.devices.get_mut(&did) {
                    d.last_seen_at = Some(self.now());
                }
                Ok(("approved".into(), Some(out)))
            }
            _ => Err("pairingInvalid"),
        }
    }

    // ── authentication ──

    /// Session cookie first; else the device credential mints a new session and is rotated.
    pub(crate) fn authenticate(
        &self,
        sid: Option<&str>,
        dev: Option<&str>,
    ) -> Result<Authed, AuthFail> {
        let mut c = self.lock();
        if let Some(sid) = sid.filter(|s| crypto::is_hex(s, 64)) {
            let h = sha256_hex(sid);
            let found = c.sessions.get(&h).cloned();
            if let Some(s) = found {
                let alive = s.last.elapsed() < SESSION_IDLE && s.created.elapsed() < SESSION_MAX;
                if alive && c.devices.contains_key(&s.device_id) {
                    if let Some(x) = c.sessions.get_mut(&h) {
                        x.last = Instant::now();
                    }
                    if let Some(r) = c.rotated.get_mut(&s.device_id)
                        && r.session == s.id
                    {
                        r.seen = true;
                    }
                    let d = c
                        .devices
                        .get(&s.device_id)
                        .cloned()
                        .ok_or(AuthFail::Revoked)?;
                    return Ok(Authed {
                        caller: Caller {
                            device_id: d.id,
                            device_name: d.name,
                            session_id: s.id,
                            scopes: d.scopes,
                        },
                        set_cookies: vec![],
                    });
                }
                c.sessions.remove(&h);
            }
        }
        let Some(dev) = dev.filter(|s| crypto::is_hex(s, 64)) else {
            return Err(if sid.is_some() {
                AuthFail::Expired
            } else {
                AuthFail::Required
            });
        };
        let h = sha256_hex(dev);
        if c.revoked.contains(&h) {
            return Err(AuthFail::Revoked);
        }
        let now = self.now();
        let current = c
            .devices
            .values()
            .find(|d| ct_eq(d.cred.as_bytes(), h.as_bytes()))
            .map(|d| d.id.clone());
        // The answer that carried the new cookies never reached the phone (mobile networks drop): nobody has used the
        // new credential yet, so the one it replaced may rotate again. The lost one becomes a theft marker.
        let lost = c
            .devices
            .values()
            .find(|d| {
                d.prev
                    .last()
                    .is_some_and(|p| ct_eq(p.as_bytes(), h.as_bytes()))
                    && c.rotated
                        .get(&d.id)
                        .is_some_and(|r| !r.seen && r.at.elapsed() >= ROTATION_GRACE)
            })
            .map(|d| d.id.clone());
        if let Some(id) = current.or(lost.clone()) {
            let expired = c.devices.get(&id).is_some_and(|d| d.cred_expires_at <= now);
            if expired {
                drop(c);
                self.revoke_device(&id, "credentialExpired");
                return Err(AuthFail::Expired);
            }
            let new_dev = crypto::secret();
            let new_sid = crypto::secret();
            if lost.is_some()
                && let Some(r) = c.rotated.remove(&id)
            {
                c.sessions.retain(|_, s| s.id != r.session);
            }
            let d = c.devices.get_mut(&id).ok_or(AuthFail::Revoked)?;
            let old = std::mem::replace(&mut d.cred, sha256_hex(&new_dev));
            // the credential the phone really holds stays last
            let at = d.prev.len() - usize::from(lost.is_some());
            d.prev.insert(at, old);
            if d.prev.len() > 4 {
                d.prev.remove(0);
            }
            d.cred_expires_at = now + CREDENTIAL_DAYS * 86_400_000.0;
            d.last_seen_at = Some(now);
            let d = d.clone();
            let sess = Session {
                id: crypto::ident()[..16].to_owned(),
                device_id: id.clone(),
                created: Instant::now(),
                last: Instant::now(),
            };
            c.sessions.insert(sha256_hex(&new_sid), sess.clone());
            c.rotated.insert(
                id.clone(),
                Rotation {
                    at: Instant::now(),
                    session: sess.id.clone(),
                    seen: false,
                },
            );
            self.persist(&c);
            self.audit_in(&mut c, &id, "session.start", None, "rotated");
            drop(c);
            self.desktop(DesktopNotice::DeviceConnected {
                name: d.name.clone(),
            });
            return Ok(Authed {
                caller: Caller {
                    device_id: d.id,
                    device_name: d.name,
                    session_id: sess.id,
                    scopes: d.scopes,
                },
                set_cookies: vec![
                    cookie(COOKIE_DEV, &new_dev, (CREDENTIAL_DAYS * 86_400.0) as u64),
                    cookie(COOKIE_SID, &new_sid, SESSION_MAX.as_secs()),
                ],
            });
        }
        // a rotated-out credential came back: someone kept a copy ⇒ revoke the device
        let thief = c
            .devices
            .values()
            .find(|d| d.prev.iter().any(|p| ct_eq(p.as_bytes(), h.as_bytes())))
            .map(|d| d.id.clone());
        // only the credential replaced last, and only for a few seconds
        let in_flight = thief.as_ref().is_some_and(|id| {
            c.rotated
                .get(id)
                .is_some_and(|r| r.at.elapsed() < ROTATION_GRACE)
                && c.devices
                    .get(id)
                    .and_then(|d| d.prev.last())
                    .is_some_and(|p| ct_eq(p.as_bytes(), h.as_bytes()))
        });
        drop(c);
        if in_flight {
            return Err(AuthFail::Retry);
        }
        if let Some(id) = thief {
            self.revoke_device(&id, "credentialReuse");
            return Err(AuthFail::Revoked);
        }
        let mut c = self.lock();
        let log = c
            .auth_fail_logged
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(60));
        if log {
            c.auth_fail_logged = Some(Instant::now());
            self.audit_in(&mut c, "", "auth", None, "unknownCredential");
        }
        Err(AuthFail::Required)
    }

    pub(crate) fn logout(&self, who: &Caller) {
        let mut c = self.lock();
        c.sessions.retain(|_, s| s.id != who.session_id);
        let gone = drop_approvals(&mut c, |a| a.session_id == who.session_id);
        self.audit_in(&mut c, &who.device_id, "session.end", None, "ok");
        drop(c);
        self.discard_all(gone);
    }

    // ── device management (desktop) ──

    pub fn devices(&self) -> Vec<DeviceView> {
        let c = self.lock();
        c.devices
            .values()
            .map(|d| DeviceView {
                id: d.id.clone(),
                name: d.name.clone(),
                client: d.client.clone(),
                created_at: d.created_at,
                last_seen_at: d.last_seen_at,
                scopes: d.scopes.iter().copied().collect(),
                sessions: c.sessions.values().filter(|s| s.device_id == d.id).count() as u32,
                streams: c.streams.get(&d.id).copied().unwrap_or(0),
                credential_expires_at: d.cred_expires_at,
            })
            .collect()
    }

    pub fn rename_device(&self, id: &str, name: &str) -> Result<(), &'static str> {
        let name = clean_name(name).ok_or("rmt.err.name")?;
        let mut c = self.lock();
        let d = c.devices.get_mut(id).ok_or("rmt.err.noDevice")?;
        d.name = name;
        self.persist(&c);
        self.audit_in(&mut c, id, "device.rename", None, "ok");
        Ok(())
    }

    /// Replace a device's scopes (desktop only). Removing a scope also drops that device's approvals needing it.
    pub fn set_scopes(&self, id: &str, scopes: &[Scope]) -> Result<(), &'static str> {
        let mut c = self.lock();
        let set: BTreeSet<Scope> = scopes.iter().copied().filter(|s| s.grantable()).collect();
        let d = c.devices.get_mut(id).ok_or("rmt.err.noDevice")?;
        d.scopes = set.clone();
        self.persist(&c);
        let gone = drop_approvals(&mut c, |a| {
            a.device_id == id && !set.contains(&a.planned.scope)
        });
        self.audit_in(&mut c, id, "device.scopes", None, "ok");
        drop(c);
        self.discard_all(gone);
        // open streams re-check scopes on every event; tell this phone to re-read its session
        self.emit(
            "session",
            None,
            Some(id.to_owned()),
            json!({ "scopes": set }),
        );
        Ok(())
    }

    pub fn end_sessions(&self, id: Option<&str>) -> u32 {
        let mut c = self.lock();
        let before = c.sessions.len();
        c.sessions
            .retain(|_, s| id.is_some_and(|i| s.device_id != i));
        let n = (before - c.sessions.len()) as u32;
        let gone = drop_approvals(&mut c, |a| id.is_none_or(|i| a.device_id == i));
        self.audit_in(&mut c, id.unwrap_or(""), "session.endAll", None, "ok");
        drop(c);
        self.discard_all(gone);
        self.emit("sessionEnded", None, id.map(str::to_owned), json!({}));
        n
    }

    /// Remove a device: record, sessions, streams and pending approvals go at once.
    pub fn revoke_device(&self, id: &str, why: &str) -> bool {
        let mut c = self.lock();
        let Some(d) = c.devices.remove(id) else {
            return false;
        };
        c.revoked.push_front(d.cred.clone());
        for p in &d.prev {
            c.revoked.push_front(p.clone());
        }
        c.revoked.truncate(32);
        c.sessions.retain(|_, s| s.device_id != id);
        let dropped = drop_approvals(&mut c, |a| a.device_id == id);
        c.idem.retain(|(dev, _), _| dev != id);
        c.rotated.remove(id);
        self.persist(&c);
        self.audit_in(&mut c, id, "device.revoke", None, why);
        drop(c);
        self.discard_all(dropped);
        self.emit("revoked", None, Some(id.to_owned()), json!({}));
        self.notify(
            "deviceRevoked",
            Scope::NotificationsRead,
            "rmt.n.deviceRevoked",
            &d.name,
        );
        self.desktop(DesktopNotice::DeviceRevoked { name: d.name });
        true
    }

    pub fn device_alive(&self, id: &str) -> bool {
        self.lock().devices.contains_key(id)
    }
    pub(crate) fn device_scopes(&self, id: &str) -> Option<BTreeSet<Scope>> {
        self.lock().devices.get(id).map(|d| d.scopes.clone())
    }
    pub(crate) fn session_alive(&self, session_id: &str) -> bool {
        // an open stream must not outlive its session: the same limits as `authenticate`
        self.lock().sessions.values().any(|s| {
            s.id == session_id
                && s.last.elapsed() < SESSION_IDLE
                && s.created.elapsed() < SESSION_MAX
        })
    }

    /// Give native tokens back to their engines. Never called with the state lock held: an engine may notify S, and
    /// S forwards notices to phones through this same state.
    fn discard_all(&self, gone: Vec<Approval>) {
        for a in gone {
            self.gw.discard(&a.planned);
        }
    }

    // ── approvals ──

    pub(crate) fn add_approval(
        &self,
        who: &Caller,
        planned: Planned,
        ref_key: Option<String>,
    ) -> Result<Value, &'static str> {
        let mut c = self.lock();
        let gone = expire_approvals(&mut c);
        if let Some(k) = &ref_key {
            let known = c
                .approvals
                .values()
                .find(|a| a.device_id == who.device_id && a.ref_key.as_deref() == Some(k))
                .cloned();
            match known {
                Some(a) if a.session_id == who.session_id => {
                    drop(c);
                    self.discard_all(gone);
                    return Ok(approval_json(&a, self.now()));
                }
                // same plan re-read in a new session: the old record dies, the new one is bound to this session
                Some(a) => {
                    c.approvals.remove(&a.id);
                }
                None => {}
            }
        }
        if c.approvals.len() >= MAX_APPROVALS {
            drop(c);
            self.discard_all(gone);
            self.gw.discard(&planned);
            return Err("tooManyApprovals");
        }
        let ttl = APPROVAL_TTL.min(Duration::from_secs(planned.ttl_s.max(1)));
        let a = Approval {
            id: crypto::ident(),
            device_id: who.device_id.clone(),
            session_id: who.session_id.clone(),
            binding: binding(planned.kind, &planned.target),
            planned,
            created: Instant::now(),
            ttl,
            ref_key,
        };
        let out = approval_json(&a, self.now());
        let kind = format!("approval.{}", kind_key(a.planned.kind));
        self.audit_in(&mut c, &who.device_id, &kind, Some("requested"), "ok");
        c.approvals.insert(a.id.clone(), a);
        drop(c);
        self.discard_all(gone);
        self.desktop(DesktopNotice::ApprovalRequested {
            name: who.device_name.clone(),
        });
        Ok(out)
    }

    pub(crate) fn approvals_for(&self, who: &Caller) -> Vec<Value> {
        let mut c = self.lock();
        let gone = expire_approvals(&mut c);
        let now = self.now();
        let v = c
            .approvals
            .values()
            .filter(|a| a.device_id == who.device_id && a.session_id == who.session_id)
            .map(|a| approval_json(a, now))
            .collect();
        drop(c);
        self.discard_all(gone);
        v
    }

    /// Take an approval for a decision. Every mismatch burns the approval (and returns the native token).
    pub(crate) fn take_approval(
        &self,
        who: &Caller,
        id: &str,
        target: &str,
        kind: Option<&str>,
    ) -> Result<Approval, (u16, &'static str)> {
        let mut c = self.lock();
        let mut gone = drop_approvals(&mut c, |a| a.id != id && a.created.elapsed() >= a.ttl);
        let res = match c.approvals.get(id) {
            // another device's approval id is indistinguishable from an unknown one
            None => Err((404, "approvalUnknown")),
            Some(a) if a.device_id != who.device_id => Err((404, "approvalUnknown")),
            Some(a) => {
                let a = a.clone();
                c.approvals.remove(id);
                let bad = if a.session_id != who.session_id {
                    Some((403, "approvalSession"))
                } else if a.created.elapsed() >= a.ttl {
                    Some((410, "approvalExpired"))
                } else if kind.is_some_and(|k| k != kind_key(a.planned.kind))
                    || !ct_eq(&binding(a.planned.kind, target), &a.binding)
                {
                    Some((409, "approvalMismatch"))
                } else if !who.has(a.planned.scope) {
                    Some((403, "scope"))
                } else {
                    None
                };
                match bad {
                    // burn: hand the native token back so it can never run
                    Some(e) => {
                        gone.push(a);
                        Err(e)
                    }
                    None => Ok(a),
                }
            }
        };
        let cat = match &res {
            Ok(a) => format!("approval.{}", kind_key(a.planned.kind)),
            Err(_) => "approval".into(),
        };
        let result = match &res {
            Ok(_) => "taken",
            Err((_, k)) => k,
        };
        self.audit_in(&mut c, &who.device_id, &cat, None, result);
        drop(c);
        self.discard_all(gone);
        res
    }

    // ── idempotency ──

    /// Reserve a key for one exact request (`req` = digest of method, path and body).
    pub(crate) fn idem_begin(&self, device: &str, key: &str, req: [u8; 32]) -> Result<(), IdemHit> {
        let mut c = self.lock();
        c.idem.retain(|_, (t, _, _)| t.elapsed() < IDEM_TTL);
        let k = (device.to_owned(), key.to_owned());
        match c.idem.get(&k) {
            Some((_, r, _)) if *r != req => Err(IdemHit::Mismatch),
            Some((_, _, Idem::Done { status, body })) => Err(IdemHit::Done(*status, body.clone())),
            Some((_, _, Idem::InFlight)) => Err(IdemHit::InFlight),
            None => {
                if c.idem.len() >= IDEM_MAX
                    && let Some(old) = c
                        .idem
                        .iter()
                        .min_by_key(|(_, (t, _, _))| *t)
                        .map(|(k, _)| k.clone())
                {
                    c.idem.remove(&old);
                }
                c.idem.insert(k, (Instant::now(), req, Idem::InFlight));
                Ok(())
            }
        }
    }
    pub(crate) fn idem_end(&self, device: &str, key: &str, status: u16, body: &[u8]) {
        let mut c = self.lock();
        let k = (device.to_owned(), key.to_owned());
        if let Some(x) = c.idem.get_mut(&k) {
            x.0 = Instant::now();
            x.2 = Idem::Done {
                status,
                body: body.to_vec(),
            };
        }
    }

    // ── streams ──

    pub(crate) fn stream_open(&self, device: &str, live: bool) -> bool {
        let mut c = self.lock();
        let total: u32 = c.streams.values().sum();
        let mine = c.streams.get(device).copied().unwrap_or(0);
        if total >= STREAMS_TOTAL || mine >= STREAMS_PER_DEVICE {
            return false;
        }
        *c.streams.entry(device.to_owned()).or_default() += 1;
        let start = live && {
            c.live_streams += 1;
            c.live_streams == 1
        };
        drop(c);
        if start {
            self.gw.live(true);
        }
        true
    }
    pub(crate) fn stream_close(&self, device: &str, live: bool) {
        let mut c = self.lock();
        if let Some(n) = c.streams.get_mut(device) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                c.streams.remove(device);
            }
        }
        let stop = live && {
            c.live_streams = c.live_streams.saturating_sub(1);
            c.live_streams == 0
        };
        drop(c);
        if stop {
            self.gw.live(false);
        }
    }

    pub fn status(&self) -> Status {
        let mut c = self.lock();
        let gone = expire_approvals(&mut c);
        c.sessions
            .retain(|_, s| s.last.elapsed() < SESSION_IDLE && s.created.elapsed() < SESSION_MAX);
        let port = c.settings.port;
        let running = c.server == ServerState::Running;
        let st = Status {
            settings: c.settings.clone(),
            server: c.server,
            reason: c.reason.clone(),
            local_url: running.then(|| format!("http://localhost:{port}/")),
            private_url: c
                .settings
                .private_host
                .as_ref()
                .map(|h| format!("https://{h}/")),
            private_seen_at: c.private_seen,
            sessions: c.sessions.len() as u32,
            streams: c.streams.values().sum(),
            devices: c.devices.len() as u32,
            pending_approvals: c.approvals.len() as u32,
            api_version: API_VERSION,
            locked: self.is_locked(),
        };
        drop(c);
        self.discard_all(gone);
        st
    }

    /// True while remote access is held off (the state until the shell lifts the lock: fail-closed).
    pub fn is_locked(&self) -> bool {
        self.locked.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Lift the verification lock. The shell calls this only in an isolated test-data run that asks for it (Phase 21);
    /// the listener still starts only when remote access is turned on.
    pub fn unlock_for_verification(&self) {
        self.locked
            .store(false, std::sync::atomic::Ordering::SeqCst);
    }

    /// Everything that only lives while the server runs: sessions, pairing, approvals, idempotency, streams.
    pub(crate) fn clear_runtime(&self) {
        let mut c = self.lock();
        c.sessions.clear();
        c.pairing = None;
        c.pairing_last = None;
        let gone: Vec<Approval> = c.approvals.drain().map(|(_, a)| a).collect();
        c.idem.clear();
        c.rotated.clear();
        c.streams.clear();
        let live = c.live_streams > 0;
        c.live_streams = 0;
        drop(c);
        self.discard_all(gone);
        if live {
            self.gw.live(false);
        }
    }

    pub(crate) fn seen_private(&self) {
        let now = self.now();
        let first = {
            let mut c = self.lock();
            let first = c.private_seen.is_none();
            c.private_seen = Some(now);
            first
        };
        if first {
            self.desktop(DesktopNotice::Changed);
        }
    }

    pub(crate) fn command_done(&self, who: &Caller) {
        self.desktop(DesktopNotice::CommandDone {
            name: who.device_name.clone(),
        });
    }
}

#[cfg(test)]
impl Core {
    pub(crate) fn pairing_age_for_test(&mut self) -> &mut Instant {
        &mut self.pairing.as_mut().expect("pairing").created
    }
}

pub(crate) fn kind_key(k: ActionKind) -> &'static str {
    match k {
        ActionKind::AiRun => "aiRun",
        ActionKind::AppLaunch => "appLaunch",
        ActionKind::Workspace => "workspace",
        ActionKind::AutomationRun => "automationRun",
        ActionKind::AssistantPlan => "assistantPlan",
        ActionKind::AssistantSend => "assistantSend",
    }
}

fn binding(kind: ActionKind, target: &str) -> [u8; 32] {
    sha256_bytes(&[kind_key(kind).as_bytes(), target.as_bytes()])
}

fn approval_json(a: &Approval, now: f64) -> Value {
    let left = a.ttl.saturating_sub(a.created.elapsed()).as_millis() as f64;
    json!({
        "id": a.id,
        "kind": a.planned.kind,
        "target": a.planned.target,
        "summary": a.planned.summary,
        "scope": a.planned.scope,
        "expiresAt": now + left,
        "ref": a.ref_key,
    })
}

fn expire_approvals(c: &mut Core) -> Vec<Approval> {
    drop_approvals(c, |a| a.created.elapsed() >= a.ttl)
}

fn drop_approvals(c: &mut Core, f: impl Fn(&Approval) -> bool) -> Vec<Approval> {
    let ids: Vec<String> = c
        .approvals
        .values()
        .filter(|a| f(a))
        .map(|a| a.id.clone())
        .collect();
    ids.into_iter()
        .filter_map(|i| c.approvals.remove(&i))
        .collect()
}
