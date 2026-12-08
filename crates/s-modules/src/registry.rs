use crate::manifest::*;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ModuleState {
    /// known, dependencies not resolved yet
    Registered,
    /// can run, not started (nothing allocated)
    Available,
    /// turned off by the user, held by the host, or a required dependency is off
    Disabled,
    Initializing,
    /// started, not in use
    Ready,
    Active,
    Suspended,
    Failed,
    /// final
    Disposed,
}

impl ModuleState {
    /// Every allowed change; anything else is a programming error and refused.
    pub fn can(self, to: ModuleState) -> bool {
        use ModuleState::*;
        matches!(
            (self, to),
            (Registered, Available | Disabled | Failed)
                | (Available, Initializing | Disabled)
                | (Disabled, Available)
                | (Initializing, Ready | Failed | Disabled)
                | (Ready, Active | Suspended | Failed | Disabled)
                | (Active, Ready | Suspended | Failed | Disabled)
                | (Suspended, Ready | Active | Failed | Disabled)
                | (Failed, Available | Disabled)
        ) || (to == Disposed && self != Disposed)
    }
    pub fn usable(self) -> bool {
        use ModuleState::*;
        matches!(self, Available | Initializing | Ready | Active | Suspended)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ModuleWhy {
    User,
    Locked,
    Dependency,
    Version,
    Platform,
    Cycle,
    Error,
}

/// Host-side facts of a built-in module. Not part of the manifest: a manifest cannot claim commands.
#[derive(Debug, Clone, Copy)]
pub struct Binding {
    /// IPC commands with these prefixes (`storage_`) belong to the module
    pub commands: &'static [&'static str],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegError {
    Manifest(ManifestError),
    Duplicate,
    /// two modules claim one route, setting or command prefix
    Conflict,
    NotFound,
    /// core or locked: there is no switch
    NoSwitch,
    /// a module that needs this one is on
    NeededBy,
    /// something this module needs is off
    Needs,
    Transition,
}

struct Slot {
    m: ModuleManifest,
    b: Binding,
    state: ModuleState,
    why: Option<ModuleWhy>,
    off: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModuleInfo {
    pub manifest: ModuleManifest,
    pub state: ModuleState,
    pub why: Option<ModuleWhy>,
    /// the user can switch it (its policy allows it and no enabled module needs it)
    pub can_toggle: bool,
    pub needed_by: Vec<String>,
}

pub struct Registry {
    slots: BTreeMap<String, Slot>,
    catalog: Catalog,
    s_version: String,
}

impl Registry {
    pub fn new(catalog: Catalog, s_version: &str) -> Self {
        Self {
            slots: BTreeMap::new(),
            catalog,
            s_version: s_version.to_owned(),
        }
    }

    pub fn register(&mut self, m: ModuleManifest, b: Binding) -> Result<(), RegError> {
        m.check(self.catalog, &self.s_version)
            .map_err(RegError::Manifest)?;
        if self.slots.contains_key(&m.id) {
            return Err(RegError::Duplicate);
        }
        let overlap = |a: &str, c: &str| a.starts_with(c) || c.starts_with(a);
        let clash = self.slots.values().any(|s| {
            s.m.routes.iter().any(|r| m.routes.contains(r))
                || s.m.settings.iter().any(|r| m.settings.contains(r))
                || s.b
                    .commands
                    .iter()
                    .any(|a| b.commands.iter().any(|c| overlap(a, c)))
        });
        if clash {
            return Err(RegError::Conflict);
        }
        let slot = Slot {
            b,
            state: ModuleState::Registered,
            why: None,
            off: false,
            m,
        };
        self.slots.insert(slot.m.id.clone(), slot);
        Ok(())
    }

    /// Resolve everything registered: `off` = ids the user turned off (unknown and core ids are ignored).
    pub fn resolve(&mut self, off: &[String]) {
        for s in self.slots.values_mut() {
            s.off = s.m.policy == ModulePolicy::Optional && off.contains(&s.m.id);
        }
        self.settle();
    }

    /// `None` = undecided (waits for a dependency), `Some(Ok)` = can run, `Some(Err)` = why not.
    fn decide(
        &self,
        s: &Slot,
        done: &BTreeMap<String, Option<ModuleWhy>>,
    ) -> Option<Option<ModuleWhy>> {
        if s.m.policy == ModulePolicy::Locked {
            return Some(Some(ModuleWhy::Locked));
        }
        if !s.m.platforms.contains(&ModulePlatform::Windows) {
            return Some(Some(ModuleWhy::Platform));
        }
        if s.off {
            return Some(Some(ModuleWhy::User));
        }
        let mut wait = false;
        for d in s.m.dependencies.iter().filter(|d| !d.optional) {
            let Some(x) = self.slots.get(&d.id) else {
                return Some(Some(ModuleWhy::Dependency));
            };
            if Ver::parse(&x.m.version) < Ver::parse(&d.min_version) {
                return Some(Some(ModuleWhy::Version));
            }
            match done.get(&d.id) {
                Some(Some(_)) => return Some(Some(ModuleWhy::Dependency)),
                Some(None) => {}
                None => wait = true,
            }
        }
        (!wait).then_some(None)
    }

    /// Work out which modules can run. A required dependency that is missing, too old, off or part of a cycle turns a
    /// module off too — never on.
    fn settle(&mut self) {
        let mut done: BTreeMap<String, Option<ModuleWhy>> = BTreeMap::new();
        loop {
            let new: Vec<_> = self
                .slots
                .iter()
                .filter(|(id, _)| !done.contains_key(*id))
                .filter_map(|(id, s)| self.decide(s, &done).map(|d| (id.clone(), d)))
                .collect();
            if new.is_empty() {
                break;
            }
            done.extend(new);
        }
        for (id, s) in &mut self.slots {
            // still undecided = waits for itself through a cycle
            match done.get(id).copied().unwrap_or(Some(ModuleWhy::Cycle)) {
                Some(w) => {
                    s.why = Some(w);
                    if s.state.can(ModuleState::Disabled) {
                        s.state = ModuleState::Disabled;
                    }
                }
                // a failed module stays failed until it is switched off and on again
                None => {
                    if matches!(s.state, ModuleState::Registered | ModuleState::Disabled) {
                        s.state = ModuleState::Available;
                        s.why = None;
                    }
                }
            }
        }
    }

    fn needed_by(&self, id: &str) -> Vec<String> {
        self.slots
            .values()
            .filter(|s| {
                s.state.usable() && s.m.dependencies.iter().any(|d| !d.optional && d.id == id)
            })
            .map(|s| s.m.id.clone())
            .collect()
    }

    /// Turn an optional module on or off. Returns the ids the user has turned off (to be stored).
    pub fn set_enabled(&mut self, id: &str, on: bool) -> Result<Vec<String>, RegError> {
        let s = self.slots.get(id).ok_or(RegError::NotFound)?;
        if s.m.policy != ModulePolicy::Optional {
            return Err(RegError::NoSwitch);
        }
        if !on && !self.needed_by(id).is_empty() {
            return Err(RegError::NeededBy);
        }
        let missing =
            s.m.dependencies
                .iter()
                .any(|d| !d.optional && !self.usable(&d.id));
        if on && missing {
            return Err(RegError::Needs);
        }
        if let Some(s) = self.slots.get_mut(id) {
            s.off = !on;
        }
        self.settle();
        Ok(self.off())
    }

    pub fn off(&self) -> Vec<String> {
        self.slots
            .values()
            .filter(|s| s.off)
            .map(|s| s.m.id.clone())
            .collect()
    }

    /// Lifecycle change reported by the host. Off and on again go through `set_enabled` only.
    pub fn set_state(&mut self, id: &str, to: ModuleState) -> Result<(), RegError> {
        let s = self.slots.get_mut(id).ok_or(RegError::NotFound)?;
        let switch = to == ModuleState::Disabled
            || (s.state == ModuleState::Disabled && to != ModuleState::Disposed);
        if switch || !s.state.can(to) {
            return Err(RegError::Transition);
        }
        s.state = to;
        s.why = (to == ModuleState::Failed).then_some(ModuleWhy::Error);
        Ok(())
    }

    pub fn usable(&self, id: &str) -> bool {
        self.slots.get(id).is_some_and(|s| s.state.usable())
    }

    /// The module that owns an IPC command, if any.
    pub fn owner(&self, command: &str) -> Option<&str> {
        self.slots
            .values()
            .find(|s| s.b.commands.iter().any(|p| command.starts_with(p)))
            .map(|s| s.m.id.as_str())
    }

    /// Is this command's module off? Commands of no module are S's own and never blocked here.
    pub fn blocked(&self, command: &str) -> bool {
        self.owner(command)
            .and_then(|id| self.slots.get(id))
            .is_some_and(|s| matches!(s.state, ModuleState::Disabled | ModuleState::Disposed))
    }

    /// Does `module` itself hold `capability` for `scope`? Nothing is inherited from a dependency.
    pub fn may(&self, module: &str, capability: &str, scope: ModuleScope) -> bool {
        self.slots.get(module).is_some_and(|s| {
            s.state.usable()
                && s.m
                    .permissions
                    .iter()
                    .any(|p| p.capability == capability && p.scope == scope)
        })
    }

    pub fn list(&self) -> Vec<ModuleInfo> {
        self.slots
            .values()
            .map(|s| {
                let needed_by = self.needed_by(&s.m.id);
                ModuleInfo {
                    manifest: s.m.clone(),
                    state: s.state,
                    why: s.why,
                    can_toggle: s.m.policy == ModulePolicy::Optional
                        && (s.off || needed_by.is_empty()),
                    needed_by,
                }
            })
            .collect()
    }
}
