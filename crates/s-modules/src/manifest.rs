use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ModuleRisk {
    /// reads S's own or local state
    Read,
    /// changes something reversible
    Low,
    /// needs a plan and the user's confirmation each time
    Confirm,
}

/// What a permission applies to. There is no "everything" scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ModuleScope {
    /// S's own records
    OwnData,
    /// folders / files the user granted in the native dialog
    GrantedPaths,
    /// registered projects
    Projects,
    /// local Windows state
    Windows,
    Microphone,
    /// network endpoints the user configured
    Network,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ModuleConsent {
    None,
    /// the user turns it on once
    OptIn,
    /// asked every time
    EachTime,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModulePermission {
    /// capability identity, `<module>.<name>` (must be in the host's catalog)
    pub capability: String,
    pub risk: ModuleRisk,
    pub scope: ModuleScope,
    pub consent: ModuleConsent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModuleDependency {
    pub id: String,
    pub min_version: String,
    /// works without it (a missing / disabled optional dependency only removes a feature)
    pub optional: bool,
}

/// Typed events a module can subscribe to. Closed list: no free-form event names, no payload beyond the kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ModuleEvent {
    ModuleStateChanged,
    ActiveProjectChanged,
    FocusChanged,
    BackupFinished,
    PreferencesChanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ModulePlatform {
    Windows,
}

/// Declared limits (docs/PERFORMANCE_BUDGET.md). Metadata: measured by QA, not enforced by the OS.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModuleBudget {
    /// extra memory while the module is in use, MB
    pub active_mb: u32,
    /// extra memory while it is not in use, MB
    pub idle_mb: u32,
    /// helper processes it may start, only after a user action
    pub processes: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ModulePolicy {
    /// part of S; has no off switch
    Core,
    /// the user can turn it off
    Optional,
    /// held off by the host until verified; nobody can turn it on from the UI
    Locked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModuleManifest {
    pub id: String,
    /// i18n key
    pub name: String,
    pub version: String,
    pub requires_s: String,
    pub dependencies: Vec<ModuleDependency>,
    pub provides: Vec<String>,
    pub permissions: Vec<ModulePermission>,
    /// navigation contribution: in-app routes (`#/…`)
    pub routes: Vec<String>,
    pub settings: Vec<String>,
    pub events: Vec<ModuleEvent>,
    /// optional helpers / models, by name only (never a path)
    pub resources: Vec<String>,
    pub policy: ModulePolicy,
    pub budget: ModuleBudget,
    pub platforms: Vec<ModulePlatform>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManifestError {
    Id,
    Name,
    Version,
    Dependency,
    Capability,
    /// a capability the host does not know
    UnknownCapability,
    /// lower risk or weaker consent than the host's
    Understated,
    Route,
    Setting,
    Resource,
    Platform,
    TooMany,
    Duplicate,
    /// made for a newer S
    NeedsNewerS,
}

const MAX_LIST: usize = 32;

fn ident(s: &str) -> bool {
    (2..=32).contains(&s.len())
        && s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}
fn dotted(s: &str) -> bool {
    s.len() <= 64
        && s.split('.')
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
}

/// `major.minor.patch[-pre]`. A pre-release is older than its release; pre-releases compare like SemVer §11.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ver([u32; 3], Vec<String>);
impl Ver {
    pub fn parse(s: &str) -> Option<Ver> {
        if s.len() > 40 {
            return None;
        }
        let (core, pre): (&str, Vec<String>) = match s.split_once('-') {
            Some((c, p)) => (c, p.split('.').map(str::to_owned).collect()),
            None => (s, vec![]),
        };
        if pre
            .iter()
            .any(|p| p.is_empty() || !p.chars().all(|c| c.is_ascii_alphanumeric()))
        {
            return None;
        }
        let n: Vec<u32> = core
            .split('.')
            .map(|x| x.parse().ok().filter(|_| !x.starts_with('+')))
            .collect::<Option<_>>()?;
        Some(Ver(n.try_into().ok()?, pre))
    }
}
impl PartialOrd for Ver {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Ver {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        use std::cmp::Ordering as O;
        let pre = || {
            for (a, b) in self.1.iter().zip(&o.1) {
                let c = match (a.parse::<u64>(), b.parse::<u64>()) {
                    (Ok(x), Ok(y)) => x.cmp(&y),
                    (Ok(_), Err(_)) => O::Less,
                    (Err(_), Ok(_)) => O::Greater,
                    _ => a.cmp(b),
                };
                if c != O::Equal {
                    return c;
                }
            }
            self.1.len().cmp(&o.1.len())
        };
        self.0
            .cmp(&o.0)
            .then_with(|| match (self.1.is_empty(), o.1.is_empty()) {
                (true, false) => O::Greater,
                (false, true) => O::Less,
                _ => pre(),
            })
    }
}

/// The host's list of capabilities that exist, with the least risk and consent each one has.
pub type Catalog = &'static [(&'static str, ModuleRisk, ModuleConsent)];

fn unique<'a>(v: impl Iterator<Item = &'a str>) -> Result<(), ManifestError> {
    let mut v: Vec<&str> = v.collect();
    let n = v.len();
    v.sort_unstable();
    v.dedup();
    (v.len() == n).then_some(()).ok_or(ManifestError::Duplicate)
}

impl ModuleManifest {
    pub fn check(&self, catalog: Catalog, s_version: &str) -> Result<(), ManifestError> {
        use ManifestError as E;
        if !ident(&self.id) {
            return Err(E::Id);
        }
        if !dotted(&self.name) {
            return Err(E::Name);
        }
        let need = Ver::parse(&self.requires_s).ok_or(E::Version)?;
        Ver::parse(&self.version).ok_or(E::Version)?;
        if Ver::parse(s_version).ok_or(E::Version)? < need {
            return Err(E::NeedsNewerS);
        }
        let lists = [
            self.dependencies.len(),
            self.provides.len(),
            self.permissions.len(),
            self.routes.len(),
            self.settings.len(),
            self.events.len(),
            self.resources.len(),
        ];
        if lists.iter().any(|n| *n > MAX_LIST) {
            return Err(E::TooMany);
        }
        for d in &self.dependencies {
            if !ident(&d.id) || d.id == self.id || Ver::parse(&d.min_version).is_none() {
                return Err(E::Dependency);
            }
        }
        unique(self.dependencies.iter().map(|d| d.id.as_str()))?;
        // a module can only provide capabilities under its own name
        for c in &self.provides {
            if !dotted(c) || c.split('.').next() != Some(&self.id) {
                return Err(E::Capability);
            }
        }
        unique(self.provides.iter().map(String::as_str))?;
        for p in &self.permissions {
            let Some((_, risk, consent)) = catalog.iter().find(|c| c.0 == p.capability) else {
                return Err(E::UnknownCapability);
            };
            if p.risk < *risk || p.consent < *consent {
                return Err(E::Understated);
            }
        }
        unique(self.permissions.iter().map(|p| p.capability.as_str()))?;
        // in-app routes only: no scheme, host, query or encoded characters
        for r in &self.routes {
            let ok = r
                .strip_prefix("#/")
                .is_some_and(|x| x.len() <= 64 && x.split('/').all(ident));
            if !ok {
                return Err(E::Route);
            }
        }
        unique(self.routes.iter().map(String::as_str))?;
        if !self.settings.iter().all(|s| ident(s)) {
            return Err(E::Setting);
        }
        // names, never paths or URLs
        if !self.resources.iter().all(|s| ident(s)) {
            return Err(E::Resource);
        }
        if self.platforms.is_empty() {
            return Err(E::Platform);
        }
        Ok(())
    }
}
