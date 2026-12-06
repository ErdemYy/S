//! Smart Profiles: the user's own named sets of *supported* settings (volume, per-app volume, brightness, power
//! plan, media pause, a Focus session, Island quiet mode, a linked workspace). Applying one is a single approved plan
//! that lists every step with its real support on this computer; each step then runs through the engine and reports
//! its own result. There is no rollback guarantee (S says so); a linked workspace is only offered, never activated
//! here — activation keeps its own confirmation (Phase 05). Nothing in a profile can kill processes, overclock,
//! edit the registry or change security settings: the fields do not exist.
use crate::action::{Action, Origin};
use crate::engine::{Engine, Line};
use crate::error::CtlError;
use crate::model::*;
use s_security::confirm::Confirmations;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::time::Duration;

pub const MAX_PROFILES: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlProfileKind")]
pub enum ProfileKind {
    Development,
    Gaming,
    Study,
    Creative,
    Night,
    Meeting,
    BatterySaver,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "CtlAppVolume")]
pub struct AppVolume {
    /// executable file name, e.g. `spotify.exe`
    pub app: String,
    pub percent: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "CtlProfile")]
pub struct Profile {
    /// `pf` + 12 hex (assigned by S on first save)
    pub id: String,
    pub name: String,
    pub kind: ProfileKind,
    pub volume: Option<u8>,
    #[serde(default)]
    pub app_volumes: Vec<AppVolume>,
    /// applied to every display whose brightness S can control
    pub brightness: Option<u8>,
    /// power scheme GUID
    pub power_plan: Option<String>,
    #[serde(default)]
    pub pause_media: bool,
    /// start a Focus session of this many minutes (5–180)
    pub focus_minutes: Option<u32>,
    /// Island notification quiet mode on / off
    pub island_quiet: Option<bool>,
    /// linked Phase 05 workspace (offered after applying; never activated here)
    pub workspace_id: Option<String>,
}

pub fn exe_ok(s: &str) -> bool {
    let l = s.to_ascii_lowercase();
    l.ends_with(".exe")
        && l.len() <= 64
        && !l.contains(['\\', '/', ':', '"', '*', '?', '<', '>', '|'])
        && l.chars().all(|c| !c.is_control())
}

impl Profile {
    pub fn validate(&self) -> Result<(), CtlError> {
        let bad = |f: &str| Err(CtlError::Invalid(f.into()));
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > 40 || name.chars().any(|c| c.is_control()) {
            return bad("name");
        }
        if !self.id.is_empty()
            && !(self.id.len() == 14
                && self.id.starts_with("pf")
                && self.id[2..].bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return bad("id");
        }
        if self.volume.is_some_and(|v| v > 100) || self.brightness.is_some_and(|v| v > 100) {
            return bad("percent");
        }
        if self.app_volumes.len() > 12
            || self
                .app_volumes
                .iter()
                .any(|a| a.percent > 100 || !exe_ok(&a.app))
        {
            return bad("appVolumes");
        }
        if self
            .power_plan
            .as_ref()
            .is_some_and(|p| Action::SetPowerPlan { plan: p.clone() }.validate().is_err())
        {
            return bad("powerPlan");
        }
        if self.focus_minutes.is_some_and(|m| !(5..=180).contains(&m)) {
            return bad("focusMinutes");
        }
        if self.workspace_id.as_ref().is_some_and(|w| {
            w.is_empty()
                || w.len() > 64
                || !w
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        }) {
            return bad("workspaceId");
        }
        if self.volume.is_none()
            && self.app_volumes.is_empty()
            && self.brightness.is_none()
            && self.power_plan.is_none()
            && !self.pause_media
            && self.focus_minutes.is_none()
            && self.island_quiet.is_none()
            && self.workspace_id.is_none()
        {
            return bad("empty");
        }
        Ok(())
    }
}

/// What a profile step does here, with its real support.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlProfileStep")]
pub struct Step {
    /// i18n key
    pub k: String,
    pub v: String,
    pub supported: bool,
    /// i18n key when not supported
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlProfilePlan")]
pub struct ProfilePlan {
    pub token: String,
    pub profile_id: String,
    pub name: String,
    pub steps: Vec<Step>,
    pub warnings: Vec<String>,
    pub expires_at: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlStepResult")]
pub struct StepResult {
    pub k: String,
    pub v: String,
    /// i18n key of the real result or refusal
    pub result: String,
    pub ok: bool,
}

/// Effects outside this crate (Phase 10 Focus, Phase 13 media / Island), supplied by the shell.
pub trait Extras: Send + Sync {
    fn pause_media(&self) -> Result<(), CtlError>;
    fn start_focus(&self, minutes: u32) -> Result<(), CtlError>;
    fn island_quiet(&self, on: bool) -> Result<(), CtlError>;
    fn workspace_name(&self, id: &str) -> Option<String>;
    fn sessions(&self) -> Vec<(String, String)>;
}

struct Stored {
    profile: Profile,
}

pub struct Profiles {
    plans: Confirmations<Stored>,
}

impl Default for Profiles {
    fn default() -> Self {
        Profiles {
            plans: Confirmations::new(Duration::from_secs(120)),
        }
    }
}

fn steps(e: &Engine, x: &dyn Extras, p: &Profile) -> Vec<Step> {
    let mut v = Vec::new();
    let s = |k: &str, val: String, ok: bool, r: Option<&str>| Step {
        k: k.into(),
        v: val,
        supported: ok,
        reason: r.map(Into::into),
    };
    if let Some(vol) = p.volume {
        v.push(s("ctl.pf.volume", format!("{vol}%"), true, None));
    }
    let sessions = x.sessions();
    for a in &p.app_volumes {
        let found = sessions
            .iter()
            .any(|(_, app)| app.eq_ignore_ascii_case(&a.app));
        v.push(s(
            "ctl.pf.appVolume",
            format!("{} {}%", a.app, a.percent),
            found,
            (!found).then_some("ctl.r.appNotPlaying"),
        ));
    }
    if let Some(b) = p.brightness {
        let ok = e
            .displays()
            .list
            .iter()
            .any(|d| d.brightness.avail == Avail::Available);
        v.push(s(
            "ctl.pf.brightness",
            format!("{b}%"),
            ok,
            (!ok).then_some("ctl.r.noBrightness"),
        ));
    }
    if let Some(plan) = &p.power_plan {
        let pw = e.power();
        let name = pw
            .plans
            .iter()
            .find(|x| x.id.eq_ignore_ascii_case(plan))
            .map(|x| x.name.clone());
        let ok = name.is_some();
        v.push(s(
            "ctl.pf.powerPlan",
            name.unwrap_or_else(|| plan.clone()),
            ok,
            (!ok).then_some("ctl.r.planMissing"),
        ));
    }
    if p.pause_media {
        v.push(s("ctl.pf.pauseMedia", String::new(), true, None));
    }
    if let Some(m) = p.focus_minutes {
        v.push(s("ctl.pf.focus", format!("{m}"), true, None));
    }
    if let Some(q) = p.island_quiet {
        v.push(s(
            "ctl.pf.islandQuiet",
            if q { "on".into() } else { "off".into() },
            true,
            None,
        ));
    }
    if let Some(w) = &p.workspace_id {
        let name = x.workspace_name(w);
        let ok = name.is_some();
        v.push(s(
            "ctl.pf.workspace",
            name.unwrap_or_default(),
            ok,
            Some(if ok {
                "ctl.r.workspaceOffered"
            } else {
                "ctl.r.workspaceMissing"
            }),
        ));
    }
    v
}

impl Profiles {
    pub fn plan(&self, e: &Engine, x: &dyn Extras, p: Profile) -> Result<ProfilePlan, CtlError> {
        p.validate()?;
        let st = steps(e, x, &p);
        let token = self.plans.issue(Stored { profile: p.clone() });
        Ok(ProfilePlan {
            token,
            profile_id: p.id.clone(),
            name: p.name.clone(),
            steps: st,
            warnings: vec!["ctl.w.noRollback".into()],
            expires_at: now_ms() + 120_000.0,
        })
    }

    pub fn reject(&self, token: &str) {
        let _ = self.plans.take(token);
    }

    /// Apply once; every step reports its own real result (a failed step does not stop the others).
    pub fn apply(
        &self,
        e: &Engine,
        x: &dyn Extras,
        token: &str,
    ) -> Result<Vec<StepResult>, CtlError> {
        let st = self.plans.take(token).map_err(|_| CtlError::Token)?;
        let p = st.profile;
        let mut out = Vec::new();
        let mut push = |k: &str, v: String, r: Result<String, CtlError>| {
            let (ok, result) = match r {
                Ok(k) => (true, k),
                Err(e) => (false, e.key()),
            };
            out.push(StepResult {
                k: k.into(),
                v,
                result,
                ok,
            });
        };
        let run = |a: Action| e.direct(a, Origin::User).map(|o| o.result);
        if let Some(v) = p.volume {
            push(
                "ctl.pf.volume",
                format!("{v}%"),
                run(Action::SetMasterVolume { percent: v }),
            );
        }
        let sessions = x.sessions();
        for a in &p.app_volumes {
            let ids: Vec<&String> = sessions
                .iter()
                .filter(|(_, app)| app.eq_ignore_ascii_case(&a.app))
                .map(|(id, _)| id)
                .collect();
            let r = if ids.is_empty() {
                Err(CtlError::Unsupported("ctl.r.appNotPlaying".into()))
            } else {
                ids.iter()
                    .map(|id| {
                        run(Action::SetAppVolume {
                            session: (*id).clone(),
                            percent: a.percent,
                        })
                    })
                    .find(|r| r.is_err())
                    .unwrap_or(Ok("ctl.r.volumeSet".into()))
            };
            push("ctl.pf.appVolume", format!("{} {}%", a.app, a.percent), r);
        }
        if let Some(b) = p.brightness {
            let ds: Vec<String> = e
                .displays()
                .list
                .into_iter()
                .filter(|d| d.brightness.avail == Avail::Available)
                .map(|d| d.key)
                .collect();
            let r = if ds.is_empty() {
                Err(CtlError::Unsupported("ctl.r.noBrightness".into()))
            } else {
                ds.into_iter()
                    .map(|d| {
                        run(Action::SetBrightness {
                            display: d,
                            percent: b,
                        })
                    })
                    .find(|r| r.is_err())
                    .unwrap_or(Ok("ctl.r.brightnessSet".into()))
            };
            push("ctl.pf.brightness", format!("{b}%"), r);
        }
        if let Some(plan) = &p.power_plan {
            // covered by this profile's approval; still validated and re-checked against Windows' plan list
            let a = Action::SetPowerPlan { plan: plan.clone() };
            let r = e
                .plan(a, Origin::User)
                .and_then(|pl| e.execute(&pl.token))
                .map(|o| o.result);
            push("ctl.pf.powerPlan", String::new(), r);
        }
        if p.pause_media {
            push(
                "ctl.pf.pauseMedia",
                String::new(),
                x.pause_media().map(|_| "ctl.r.mediaPaused".into()),
            );
        }
        if let Some(m) = p.focus_minutes {
            push(
                "ctl.pf.focus",
                format!("{m}"),
                x.start_focus(m).map(|_| "ctl.r.focusStarted".into()),
            );
        }
        if let Some(q) = p.island_quiet {
            push(
                "ctl.pf.islandQuiet",
                String::new(),
                x.island_quiet(q).map(|_| "ctl.r.islandQuietSet".into()),
            );
        }
        if let Some(w) = &p.workspace_id {
            let ok = x.workspace_name(w).is_some();
            push(
                "ctl.pf.workspace",
                String::new(),
                if ok {
                    Ok("ctl.r.workspaceOffered".into())
                } else {
                    Err(CtlError::NotFound)
                },
            );
        }
        Ok(out)
    }
}

/// Lines for the Assistant's approval card.
pub fn lines(p: &ProfilePlan) -> Vec<Line> {
    p.steps
        .iter()
        .map(|s| Line {
            k: s.k.clone(),
            v: s.v.clone(),
        })
        .collect()
}
