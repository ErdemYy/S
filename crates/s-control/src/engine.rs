//! The typed dispatcher. Every request goes through one path:
//! validate → origin check → risk (backend) → capability check → for `Direct`: run now;
//! for `Confirm` / `HighRisk`: plan (target fingerprint + preview) → single-use, time-limited token bound to the
//! exact action → execute: token taken once, fingerprint recomputed (stale target refused), then run.
//! The Assistant and the Automation engine can only *request* plans; a token is only redeemed by a user gesture in
//! the shell (`control_execute`) or by the Assistant's own approval card, which is itself a user gesture.
use crate::action::*;
use crate::model::*;
use crate::os::{Host, Os};
use s_security::confirm::{ConfirmError, Confirmations};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const CONFIRM_TTL: Duration = Duration::from_secs(120);
pub const HIGH_TTL: Duration = Duration::from_secs(60);
/// Display changes revert unless kept within this time (Windows' own display settings use 15 s too).
pub const DISPLAY_REVERT: Duration = Duration::from_secs(15);
/// S's own countdown before sleep / hibernate (Windows has no timer for those).
pub const SUSPEND_COUNTDOWN: Duration = Duration::from_secs(10);

pub use crate::error::CtlError;

/// A line of the plan preview (i18n key + plain value; values never contain paths or text the user did not type).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlLine")]
pub struct Line {
    pub k: String,
    pub v: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlPlan")]
pub struct Plan {
    pub token: String,
    pub action: Action,
    pub kind: String,
    pub risk: Risk,
    pub origin: Origin,
    /// i18n key of the title
    pub title: String,
    pub lines: Vec<Line>,
    /// i18n keys: what may happen (remote sessions, unsaved work, revert timer, Windows' own timer…)
    pub warnings: Vec<String>,
    pub expires_at: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlOutcome")]
pub struct Outcome {
    pub kind: String,
    /// i18n key of the real result
    pub result: String,
    /// value read back from Windows after the change (e.g. "50%"), when it could be read
    pub verified: Option<String>,
    /// a pending state the user may still cancel / keep
    pub pending: Option<String>,
}

impl Outcome {
    fn done(a: &Action, result: &str, verified: Option<String>) -> Self {
        Outcome {
            kind: a.kind().into(),
            result: result.into(),
            verified,
            pending: None,
        }
    }
}

struct Stored {
    action: Action,
    origin: Origin,
    fingerprint: String,
}

struct DisplayUndo {
    cancel: Arc<AtomicBool>,
    revert: Box<dyn FnOnce() + Send>,
    what: String,
    at: f64,
}

struct Countdown {
    cancel: Arc<AtomicBool>,
    pending: PendingPower,
}

/// Events the engine reports (Island live activities, Timeline when the user opted in, audit).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "type"
)]
#[serde(rename = "CtlEvent")]
pub enum Event {
    Done {
        kind: String,
        origin: Origin,
        result: String,
    },
    Refused {
        kind: String,
        origin: Origin,
        reason: String,
    },
    DisplayPending {
        what: String,
        revert_at: f64,
    },
    DisplayReverted,
    PowerPending {
        pending: PendingPower,
    },
    PowerCancelled,
}

pub type Sink = Arc<dyn Fn(Event) + Send + Sync>;

pub struct Engine {
    os: Arc<dyn Os>,
    host: Arc<dyn Host>,
    confirm: Confirmations<Stored>,
    high: Confirmations<Stored>,
    display_undo: Arc<Mutex<Option<DisplayUndo>>>,
    countdown: Arc<Mutex<Option<Countdown>>>,
    sink: Sink,
    display_revert: Duration,
    suspend_wait: Duration,
    pub items: crate::files::Items,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Engine {
    pub fn new(os: Arc<dyn Os>, host: Arc<dyn Host>, sink: Sink) -> Self {
        Engine {
            os,
            host,
            confirm: Confirmations::new(CONFIRM_TTL),
            high: Confirmations::new(HIGH_TTL),
            display_undo: Arc::new(Mutex::new(None)),
            countdown: Arc::new(Mutex::new(None)),
            sink,
            display_revert: DISPLAY_REVERT,
            suspend_wait: SUSPEND_COUNTDOWN,
            items: crate::files::Items::default(),
        }
    }

    /// Shorter revert / countdown windows (unit tests only use this; the shell keeps the defaults).
    pub fn with_timings(mut self, display_revert: Duration, suspend_wait: Duration) -> Self {
        self.display_revert = display_revert;
        self.suspend_wait = suspend_wait;
        self
    }

    pub fn os(&self) -> &Arc<dyn Os> {
        &self.os
    }

    // ── reads ──

    /// The capability registry, re-checked now (cheap reads only; nothing is changed).
    pub fn capabilities(&self) -> Vec<Capability> {
        crate::registry::build(self.os.as_ref(), self.host.as_ref(), now_ms())
    }

    /// One frame for S Vision (the caller checked that the user asked for it). Pixels stay in memory.
    pub fn capture_frame(&self, t: &crate::os::FrameTarget) -> Result<crate::os::Frame, CtlError> {
        self.os.capture_frame(t)
    }
    /// Windows' save dialog for a PNG the user exports; `false` = cancelled.
    pub fn save_image(&self, png: &[u8]) -> Result<bool, CtlError> {
        self.os.save_png(png)
    }
    pub fn displays(&self) -> Displays {
        let mut d = self.os.displays();
        d.pending = lock(&self.display_undo).as_ref().map(|u| PendingDisplay {
            what: u.what.clone(),
            revert_at: u.at,
        });
        d
    }

    /// Authorised roots as items (the user browses from here).
    pub fn roots(&self) -> Vec<crate::files::Item> {
        self.host
            .roots()
            .into_iter()
            .filter_map(|(_, label, path)| self.items.root(&label, &path).ok())
            .collect()
    }

    pub fn search_files(
        &self,
        query: &str,
        ext: Option<&str>,
    ) -> Result<Vec<crate::files::Item>, CtlError> {
        let roots: Vec<(String, std::path::PathBuf)> = self
            .host
            .roots()
            .into_iter()
            .map(|(_, l, p)| (l, p))
            .collect();
        if roots.is_empty() {
            return Err(CtlError::PermissionRequired("ctl.r.noRoots".into()));
        }
        self.items.search(&roots, query, ext)
    }

    pub fn power(&self) -> Power {
        let mut p = self.os.power();
        let mut g = lock(&self.countdown);
        // a Windows timer that has run out (or was cancelled in Windows itself) is not "pending" any more
        if g.as_ref().is_some_and(|c| {
            c.pending.mechanism == PowerMechanism::WindowsTimer && c.pending.at + 5000.0 < now_ms()
        }) {
            *g = None;
        }
        if let Some(c) = g.as_ref() {
            p.pending = Some(c.pending.clone());
        }
        p
    }

    // ── requests ──

    fn check(&self, a: &Action, origin: Origin) -> Result<(), CtlError> {
        a.validate().map_err(|e| CtlError::Invalid(e.0.into()))?;
        if !a.allowed_from(origin) {
            return Err(CtlError::NotAllowed);
        }
        Ok(())
    }

    /// Run a `Direct` action now. Anything riskier is refused with `NeedsApproval`.
    pub fn direct(&self, a: Action, origin: Origin) -> Result<Outcome, CtlError> {
        self.check(&a, origin)?;
        if a.risk() > Risk::Direct {
            return Err(CtlError::NeedsApproval);
        }
        let r = self.run(&a);
        self.report(&a, origin, &r);
        r
    }

    /// Prepare a plan for any action (Direct ones too, when a caller wants a preview).
    pub fn plan(&self, a: Action, origin: Origin) -> Result<Plan, CtlError> {
        self.check(&a, origin)?;
        let fingerprint = self.fingerprint(&a)?;
        let (title, lines, warnings) = self.preview(&a);
        let risk = a.risk();
        let stored = Stored {
            action: a.clone(),
            origin,
            fingerprint,
        };
        let (token, ttl) = if risk == Risk::HighRisk {
            (self.high.issue(stored), HIGH_TTL)
        } else {
            (self.confirm.issue(stored), CONFIRM_TTL)
        };
        Ok(Plan {
            token,
            kind: a.kind().into(),
            action: a,
            risk,
            origin,
            title,
            lines,
            warnings,
            expires_at: now_ms() + ttl.as_millis() as f64,
        })
    }

    /// Redeem a token once. The stored action runs only if its target is still the same.
    pub fn execute(&self, token: &str) -> Result<Outcome, CtlError> {
        let stored = match self.confirm.take(token) {
            Ok(s) => s,
            Err(ConfirmError::Unknown) => self.high.take(token).map_err(map_confirm)?,
            Err(e) => return Err(map_confirm(e)),
        };
        if self.fingerprint(&stored.action)? != stored.fingerprint {
            self.report(&stored.action, stored.origin, &Err(CtlError::Stale));
            return Err(CtlError::Stale);
        }
        let r = self.run(&stored.action);
        self.report(&stored.action, stored.origin, &r);
        r
    }

    /// S is exiting: a display change not yet kept is reverted now (its timer thread dies with the process), and
    /// S's own sleep / hibernate countdown is cancelled. A shutdown / restart already handed to Windows' own timer
    /// is left to Windows (the user scheduled it; Windows shows and owns it).
    pub fn shutdown(&self) {
        let u = lock(&self.display_undo).take();
        if let Some(u) = u {
            u.cancel.store(true, Ordering::SeqCst);
            (u.revert)();
            (self.sink)(Event::DisplayReverted);
        }
        let mut g = lock(&self.countdown);
        if g.as_ref()
            .is_some_and(|c| c.pending.mechanism == PowerMechanism::SCountdown)
            && let Some(c) = g.take()
        {
            c.cancel.store(true, Ordering::SeqCst);
        }
    }

    /// Drop a plan without running it (single use either way).
    pub fn reject(&self, token: &str) {
        let _ = self.confirm.take(token);
        let _ = self.high.take(token);
    }

    fn report(&self, a: &Action, origin: Origin, r: &Result<Outcome, CtlError>) {
        (self.sink)(match r {
            Ok(o) => Event::Done {
                kind: a.kind().into(),
                origin,
                result: o.result.clone(),
            },
            Err(e) => Event::Refused {
                kind: a.kind().into(),
                origin,
                reason: e.key(),
            },
        });
    }

    /// What must still be true when the plan runs. Empty for actions without a changing target.
    fn fingerprint(&self, a: &Action) -> Result<String, CtlError> {
        use Action::*;
        Ok(match a {
            SetAppVolume { session, .. } | SetAppMute { session, .. } => {
                self.host.session_fingerprint(session)?
            }
            SetBrightness { display, .. }
            | StepBrightness { display, .. }
            | SetOrientation { display, .. } => self.display(display).map(|d| d.key)?,
            SetDisplayMode {
                display,
                width,
                height,
                hz,
            } => {
                let d = self.display(display)?;
                let m = DisplayMode {
                    width: *width,
                    height: *height,
                    hz: *hz,
                };
                if !d.modes.contains(&m) {
                    return Err(CtlError::Unsupported("ctl.r.modeUnsupported".into()));
                }
                format!("{}|{}x{}@{}", d.key, d.mode.width, d.mode.height, d.mode.hz)
            }
            SetTopology { .. } => {
                let d = self.os.displays();
                if d.list.len() < 2 {
                    return Err(CtlError::Unsupported("ctl.r.singleDisplay".into()));
                }
                d.list
                    .iter()
                    .map(|x| x.key.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            }
            WifiConnect { ssid } => {
                let n = self.os.network();
                if n.wifi.avail != Avail::Available {
                    return Err(CtlError::PermissionRequired(
                        n.wifi
                            .reason
                            .unwrap_or_else(|| "ctl.r.wifiUnavailable".into()),
                    ));
                }
                if !n.wifi.networks.iter().any(|w| &w.ssid == ssid && w.known) {
                    return Err(CtlError::Unsupported("ctl.r.noProfile".into()));
                }
                ssid.clone()
            }
            SetRadio { radio, .. } => {
                let r = self
                    .os
                    .network()
                    .radios
                    .into_iter()
                    .find(|r| r.kind == *radio)
                    .ok_or(CtlError::NotFound)?;
                if !r.controllable {
                    return Err(CtlError::Unsupported(
                        r.reason.unwrap_or_else(|| "ctl.r.radioDenied".into()),
                    ));
                }
                format!("{radio:?}")
            }
            SetPowerPlan { plan } => {
                let p = self.os.power();
                if !p.plans.iter().any(|x| x.id.eq_ignore_ascii_case(plan)) {
                    return Err(CtlError::NotFound);
                }
                plan.to_ascii_lowercase()
            }
            Sleep => {
                if !self.os.power().can_sleep {
                    return Err(CtlError::Unsupported("ctl.r.noSleep".into()));
                }
                String::new()
            }
            Hibernate => {
                if !self.os.power().can_hibernate {
                    return Err(CtlError::Unsupported("ctl.r.noHibernate".into()));
                }
                String::new()
            }
            Window { window, .. } | CloseWindow { window } => {
                self.os.window_fingerprint(&wk(window)?)?
            }
            Screenshot {
                target: CaptureTarget::Window { window },
                ..
            } => self.os.window_fingerprint(&wk(window)?)?,
            Screenshot {
                target: CaptureTarget::Display { display },
                ..
            } => self.display(display).map(|d| d.key)?,
            LaunchApp { app } => self.host.app_fingerprint(app)?,
            OpenItem { item } | RevealItem { item } => self.items.fingerprint(item)?,
            CopyItem { item, dest } | MoveItem { item, dest } => {
                format!(
                    "{}>{}",
                    self.items.fingerprint(item)?,
                    self.items.fingerprint(dest)?
                )
            }
            RenameItem { item, .. } => self.items.fingerprint(item)?,
            NewFolder { parent, .. } => self.items.fingerprint(parent)?,
            _ => String::new(),
        })
    }

    fn display(&self, key: &str) -> Result<Display, CtlError> {
        self.os
            .displays()
            .list
            .into_iter()
            .find(|d| d.key == key)
            .ok_or(CtlError::NotFound)
    }

    fn preview(&self, a: &Action) -> (String, Vec<Line>, Vec<String>) {
        use Action::*;
        let l = |k: &str, v: String| Line { k: k.into(), v };
        let mut w: Vec<String> = Vec::new();
        let mut lines = Vec::new();
        match a {
            SetDisplayMode {
                display,
                width,
                height,
                hz,
            } => {
                lines.push(l("ctl.l.display", display.clone()));
                lines.push(l("ctl.l.mode", format!("{width}×{height} @ {hz} Hz")));
                w.push("ctl.w.revert".into());
            }
            SetOrientation {
                display,
                orientation,
            } => {
                lines.push(l("ctl.l.display", display.clone()));
                lines.push(l("ctl.l.orientation", format!("{orientation:?}")));
                w.push("ctl.w.revert".into());
            }
            SetTopology { topology } => {
                lines.push(l("ctl.l.topology", format!("{topology:?}")));
                w.push("ctl.w.revert".into());
            }
            SetRadio { radio, on } => {
                lines.push(l("ctl.l.radio", format!("{radio:?}")));
                lines.push(l(
                    "ctl.l.state",
                    if *on { "on".into() } else { "off".into() },
                ));
                if !on {
                    w.push("ctl.w.remote".into());
                }
            }
            WifiConnect { ssid } => lines.push(l("ctl.l.network", ssid.clone())),
            WifiDisconnect => w.push("ctl.w.remote".into()),
            SetPowerPlan { plan } => {
                let name = self
                    .os
                    .power()
                    .plans
                    .into_iter()
                    .find(|p| p.id.eq_ignore_ascii_case(plan))
                    .map(|p| p.name);
                lines.push(l("ctl.l.plan", name.unwrap_or_else(|| plan.clone())));
            }
            Sleep | Hibernate => {
                lines.push(l(
                    "ctl.l.countdown",
                    SUSPEND_COUNTDOWN.as_secs().to_string(),
                ));
                w.push("ctl.w.unsaved".into());
                w.push("ctl.w.sCountdown".into());
            }
            Shutdown { delay_s } | Restart { delay_s } => {
                lines.push(l("ctl.l.delay", delay_s.max(&MIN_GRACE_S).to_string()));
                w.push("ctl.w.unsaved".into());
                w.push("ctl.w.windowsTimer".into());
                w.push("ctl.w.remote".into());
            }
            Lock => w.push("ctl.w.lock".into()),
            LaunchApp { app } => lines.push(l(
                "ctl.l.app",
                self.host.app_name(app).unwrap_or_else(|| app.clone()),
            )),
            Window { op, .. } => lines.push(l("ctl.l.op", format!("{op:?}"))),
            CloseWindow { .. } => w.push("ctl.w.appAsks".into()),
            CopyItem { item, dest } | MoveItem { item, dest } => {
                lines.push(l("ctl.l.from", self.items.label(item).unwrap_or_default()));
                lines.push(l("ctl.l.to", self.items.label(dest).unwrap_or_default()));
                w.push("ctl.w.noOverwrite".into());
            }
            RenameItem { item, name } => {
                lines.push(l("ctl.l.from", self.items.label(item).unwrap_or_default()));
                lines.push(l("ctl.l.name", name.clone()));
                w.push("ctl.w.noOverwrite".into());
            }
            NewFolder { parent, name } => {
                lines.push(l("ctl.l.to", self.items.label(parent).unwrap_or_default()));
                lines.push(l("ctl.l.name", name.clone()));
            }
            SetMasterVolume { percent }
            | SetAppVolume { percent, .. }
            | SetBrightness { percent, .. } => lines.push(l("ctl.l.value", format!("{percent}%"))),
            _ => {}
        }
        (format!("ctl.plan.{}", a.kind()), lines, w)
    }

    /// Execute an already-authorised action.
    fn run(&self, a: &Action) -> Result<Outcome, CtlError> {
        use Action::*;
        match a {
            SetMasterVolume { percent } => {
                self.host.set_master_volume(*percent)?;
                Ok(Outcome::done(
                    a,
                    "ctl.r.volumeSet",
                    self.host.master_volume().map(|v| format!("{v}%")),
                ))
            }
            StepMasterVolume { delta } => {
                let cur = self
                    .host
                    .master_volume()
                    .ok_or(CtlError::Unsupported("ctl.r.noAudio".into()))?;
                let to = (cur as i32 + *delta as i32).clamp(0, 100) as u8;
                self.host.set_master_volume(to)?;
                Ok(Outcome::done(
                    a,
                    "ctl.r.volumeSet",
                    self.host.master_volume().map(|v| format!("{v}%")),
                ))
            }
            SetMasterMute { muted } => {
                self.host.set_master_mute(*muted)?;
                Ok(Outcome::done(
                    a,
                    if *muted {
                        "ctl.r.muted"
                    } else {
                        "ctl.r.unmuted"
                    },
                    None,
                ))
            }
            SetAppVolume { session, percent } => {
                let v = self.host.set_session_volume(session, *percent)?;
                Ok(Outcome::done(a, "ctl.r.volumeSet", Some(format!("{v}%"))))
            }
            SetAppMute { session, muted } => {
                self.host.set_session_mute(session, *muted)?;
                Ok(Outcome::done(
                    a,
                    if *muted {
                        "ctl.r.muted"
                    } else {
                        "ctl.r.unmuted"
                    },
                    None,
                ))
            }
            SetBrightness { display, percent } => {
                let v = self.os.set_brightness(display, *percent)?;
                Ok(Outcome::done(
                    a,
                    "ctl.r.brightnessSet",
                    v.map(|v| format!("{v}%")),
                ))
            }
            StepBrightness { display, delta } => {
                let d = self.display(display)?;
                let cur = d.brightness.percent.ok_or(CtlError::Unsupported(
                    d.brightness
                        .reason
                        .unwrap_or_else(|| "ctl.r.noBrightness".into()),
                ))?;
                let to = (cur as i32 + *delta as i32).clamp(0, 100) as u8;
                let v = self.os.set_brightness(display, to)?;
                Ok(Outcome::done(
                    a,
                    "ctl.r.brightnessSet",
                    v.map(|v| format!("{v}%")),
                ))
            }
            SetDisplayMode { .. } | SetOrientation { .. } | SetTopology { .. } => {
                self.display_change(a)
            }
            KeepDisplay => match lock(&self.display_undo).take() {
                Some(u) => {
                    u.cancel.store(true, Ordering::SeqCst);
                    Ok(Outcome::done(a, "ctl.r.displayKept", None))
                }
                None => Err(CtlError::NotFound),
            },
            RevertDisplay => match lock(&self.display_undo).take() {
                Some(u) => {
                    u.cancel.store(true, Ordering::SeqCst);
                    (u.revert)();
                    (self.sink)(Event::DisplayReverted);
                    Ok(Outcome::done(a, "ctl.r.displayReverted", None))
                }
                None => Err(CtlError::NotFound),
            },
            SetRadio { radio, on } => {
                let now = self.os.set_radio(*radio, *on)?;
                Ok(Outcome::done(
                    a,
                    if now == Some(*on) {
                        "ctl.r.radioSet"
                    } else {
                        "ctl.r.radioUnconfirmed"
                    },
                    now.map(|x| if x { "on".into() } else { "off".into() }),
                ))
            }
            WifiConnect { ssid } => {
                self.os.wifi_connect(ssid)?;
                Ok(Outcome::done(a, "ctl.r.wifiConnecting", None))
            }
            WifiDisconnect => {
                self.os.wifi_disconnect()?;
                Ok(Outcome::done(a, "ctl.r.wifiDisconnected", None))
            }
            SetPowerPlan { plan } => {
                self.os.set_power_plan(plan)?;
                let active = self
                    .os
                    .power()
                    .plans
                    .into_iter()
                    .find(|p| p.active)
                    .map(|p| p.name);
                Ok(Outcome::done(a, "ctl.r.planSet", active))
            }
            Lock => {
                self.os.lock()?;
                Ok(Outcome::done(a, "ctl.r.locked", None))
            }
            Sleep | Hibernate => self.suspend_countdown(a, matches!(a, Hibernate)),
            Shutdown { delay_s } | Restart { delay_s } => {
                if lock(&self.countdown).is_some() {
                    return Err(CtlError::Failed("ctl.r.powerPending".into()));
                }
                let grace = (*delay_s).max(MIN_GRACE_S);
                let restart = matches!(a, Restart { .. });
                self.os.shutdown(restart, grace)?;
                let pending = PendingPower {
                    kind: if restart {
                        PowerKind::Restart
                    } else {
                        PowerKind::Shutdown
                    },
                    at: now_ms() + grace as f64 * 1000.0,
                    mechanism: PowerMechanism::WindowsTimer,
                };
                *lock(&self.countdown) = Some(Countdown {
                    cancel: Arc::new(AtomicBool::new(false)),
                    pending: pending.clone(),
                });
                (self.sink)(Event::PowerPending { pending });
                Ok(Outcome {
                    kind: a.kind().into(),
                    result: "ctl.r.powerScheduled".into(),
                    verified: None,
                    pending: Some("ctl.p.windowsTimer".into()),
                })
            }
            CancelPower => {
                let had = lock(&self.countdown).take();
                match had {
                    Some(c) if c.pending.mechanism == PowerMechanism::SCountdown => {
                        c.cancel.store(true, Ordering::SeqCst);
                    }
                    Some(c) => {
                        if let Err(e) = self.os.abort_shutdown() {
                            // still pending in Windows: keep showing it
                            *lock(&self.countdown) = Some(c);
                            return Err(e);
                        }
                    }
                    // a shutdown scheduled elsewhere (e.g. by the user in Windows) can still be aborted
                    None => self.os.abort_shutdown().map_err(|_| CtlError::NotFound)?,
                }
                (self.sink)(Event::PowerCancelled);
                Ok(Outcome::done(a, "ctl.r.powerCancelled", None))
            }
            LaunchApp { app } => {
                let r = self.host.launch_app(app)?;
                Ok(Outcome::done(a, &r, None))
            }
            Window { window, op } => {
                self.os.window_op(&wk(window)?, *op)?;
                Ok(Outcome::done(a, "ctl.r.windowDone", None))
            }
            CloseWindow { window } => {
                self.os.close_window(&wk(window)?)?;
                Ok(Outcome::done(a, "ctl.r.closeRequested", None))
            }
            OpenItem { item } => {
                if self.items.open_blocked(item)? {
                    return Err(CtlError::Unsupported("ctl.r.openBlocked".into()));
                }
                self.os
                    .open_path(&self.items.path(item)?, false)
                    .map(|_| Outcome::done(a, "ctl.r.opened", None))
            }
            RevealItem { item } => self
                .os
                .open_path(&self.items.path(item)?, true)
                .map(|_| Outcome::done(a, "ctl.r.revealed", None)),
            CopyItem { item, dest } => self
                .items
                .copy(item, dest, false)
                .map(|r| Outcome::done(a, "ctl.r.copied", Some(r))),
            MoveItem { item, dest } => self
                .items
                .copy(item, dest, true)
                .map(|r| Outcome::done(a, "ctl.r.moved", Some(r))),
            RenameItem { item, name } => self
                .items
                .rename(item, name)
                .map(|_| Outcome::done(a, "ctl.r.renamed", None)),
            NewFolder { parent, name } => self
                .items
                .new_folder(parent, name)
                .map(|_| Outcome::done(a, "ctl.r.folderCreated", None)),
            ClipboardWrite { text } => {
                self.os.clipboard_write(text)?;
                Ok(Outcome::done(a, "ctl.r.copiedToClipboard", None))
            }
            Screenshot { target, to } => match to {
                CaptureTo::Clipboard => {
                    self.os.capture_to_clipboard(target)?;
                    Ok(Outcome::done(a, "ctl.r.shotClipboard", None))
                }
                CaptureTo::File => {
                    let png = self.os.capture(target)?;
                    let saved = self.os.save_png(&png)?;
                    Ok(Outcome::done(
                        a,
                        if saved {
                            "ctl.r.shotSaved"
                        } else {
                            "ctl.r.shotCancelled"
                        },
                        None,
                    ))
                }
            },
            OpenSettings { page } => {
                self.os.open_settings(*page)?;
                Ok(Outcome::done(a, "ctl.r.settingsOpened", None))
            }
        }
    }

    fn display_change(&self, a: &Action) -> Result<Outcome, CtlError> {
        if lock(&self.display_undo).is_some() {
            return Err(CtlError::Failed("ctl.r.displayPending".into()));
        }
        let revert = self.os.apply_display(a)?;
        let cancel = Arc::new(AtomicBool::new(false));
        let wait = self.display_revert;
        let at = now_ms() + wait.as_millis() as f64;
        let what = a.kind().to_string();
        *lock(&self.display_undo) = Some(DisplayUndo {
            cancel: cancel.clone(),
            revert,
            what: what.clone(),
            at,
        });
        (self.sink)(Event::DisplayPending {
            what,
            revert_at: at,
        });
        let undo = self.display_undo.clone();
        let sink = self.sink.clone();
        std::thread::Builder::new()
            .name("s-control-display-revert".into())
            .spawn(move || {
                std::thread::sleep(wait);
                // check and take under one lock, and only *this* change: a later change (after Keep) has its
                // own timer and must not be reverted early by this one
                let u = {
                    let mut g = lock(&undo);
                    let mine = g.as_ref().is_some_and(|u| Arc::ptr_eq(&u.cancel, &cancel));
                    if cancel.load(Ordering::SeqCst) || !mine {
                        return;
                    }
                    g.take()
                };
                if let Some(u) = u {
                    (u.revert)();
                    sink(Event::DisplayReverted);
                }
            })
            .map_err(|_| CtlError::Failed("ctl.r.failed".into()))?;
        Ok(Outcome {
            kind: a.kind().into(),
            result: "ctl.r.displayApplied".into(),
            verified: None,
            pending: Some("ctl.p.keepOrRevert".into()),
        })
    }

    fn suspend_countdown(&self, a: &Action, hibernate: bool) -> Result<Outcome, CtlError> {
        if lock(&self.countdown).is_some() {
            return Err(CtlError::Failed("ctl.r.powerPending".into()));
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let pending = PendingPower {
            kind: if hibernate {
                PowerKind::Hibernate
            } else {
                PowerKind::Sleep
            },
            at: now_ms() + self.suspend_wait.as_millis() as f64,
            mechanism: PowerMechanism::SCountdown,
        };
        *lock(&self.countdown) = Some(Countdown {
            cancel: cancel.clone(),
            pending: pending.clone(),
        });
        (self.sink)(Event::PowerPending { pending });
        let os = self.os.clone();
        let slot = self.countdown.clone();
        let wait = self.suspend_wait;
        std::thread::Builder::new()
            .name("s-control-suspend".into())
            .spawn(move || {
                std::thread::sleep(wait);
                // check and take under the same lock CancelPower takes: once a cancel has taken the slot this
                // countdown never suspends, and once this thread has taken it a cancel reports NotFound honestly
                {
                    let mut g = lock(&slot);
                    let mine = g.as_ref().is_some_and(|c| Arc::ptr_eq(&c.cancel, &cancel));
                    if cancel.load(Ordering::SeqCst) || !mine {
                        return;
                    }
                    g.take();
                }
                let _ = os.suspend(hibernate);
            })
            .map_err(|_| CtlError::Failed("ctl.r.failed".into()))?;
        Ok(Outcome {
            kind: a.kind().into(),
            result: "ctl.r.powerScheduled".into(),
            verified: None,
            pending: Some("ctl.p.sCountdown".into()),
        })
    }
}

fn wk(s: &str) -> Result<s_window::WindowKey, CtlError> {
    parse_win_key(s).ok_or(CtlError::Invalid("window".into()))
}

fn map_confirm(e: ConfirmError) -> CtlError {
    match e {
        ConfirmError::Expired => CtlError::Expired,
        _ => CtlError::Token,
    }
}
