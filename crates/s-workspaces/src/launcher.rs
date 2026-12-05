//! Phase 13: start ONE registered application, optionally bound to a registered project — the shared, typed launch
//! path for the S Assistant ("Claude'u aç", "S projesinde Codex'i başlat"), the desktop Dock and the Island. It reuses
//! the Phase 05 application registry (known apps resolved by `s-security::apps`, user-confirmed executables with a
//! fingerprint) and the Phase 04 project tool launcher (scoped project folder, fixed arguments). Nothing here
//! accepts a path, an executable, arguments or a command line from a caller: only an app key and a project id.
//! Resolving has no effect; `spawn` re-validates everything (custom fingerprint, project scope) right before start.
use crate::model::{AppRef, AppStatus};
use crate::registry::Registry;
use s_projects::engine::Engine as Projects;
use s_security::apps::{self, CustomExe, KnownApp};
use s_security::launch::ToolId;
use serde::Serialize;
use specta::Type;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Refusal {
    /// not a registered application key
    UnknownApp,
    NotInstalled,
    /// a user-selected executable changed or moved since the user confirmed it
    Changed,
    /// the application cannot open a project folder
    NoProjectTool,
    /// the project is not registered (or outside its granted root)
    ProjectMissing,
    /// Windows refused to start the program
    Failed,
}

impl Refusal {
    pub fn key(self) -> &'static str {
        match self {
            Refusal::UnknownApp => "launch.r.unknownApp",
            Refusal::NotInstalled => "launch.r.notInstalled",
            Refusal::Changed => "launch.r.changed",
            Refusal::NoProjectTool => "launch.r.noProjectTool",
            Refusal::ProjectMissing => "launch.r.projectMissing",
            Refusal::Failed => "launch.r.failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    App {
        key: String,
        label: String,
        exe: PathBuf,
        console: bool,
        custom: Option<CustomExe>,
    },
    Project {
        key: String,
        label: String,
        project_id: String,
        project: String,
        tool: ToolId,
    },
}

impl Target {
    pub fn label(&self) -> &str {
        match self {
            Target::App { label, .. } | Target::Project { label, .. } => label,
        }
    }
    pub fn key(&self) -> &str {
        match self {
            Target::App { key, .. } | Target::Project { key, .. } => key,
        }
    }
    pub fn project(&self) -> Option<(&str, &str)> {
        match self {
            Target::Project {
                project_id,
                project,
                ..
            } => Some((project_id, project)),
            Target::App { .. } => None,
        }
    }
    /// AI command-line tools (Claude Code, Codex): an AI tool is started; S sends it no prompt.
    pub fn ai(&self) -> bool {
        matches!(self.key(), "k:claudeCli" | "k:codexCli")
    }
}

/// `k:<known>` or a custom id (`c` + 16 hex).
pub fn parse_key(key: &str) -> Option<AppRef> {
    if let Some(k) = key.strip_prefix("k:") {
        return KnownApp::parse(k).map(AppRef::Known);
    }
    crate::model::valid_custom_id(key).then(|| AppRef::Custom(key.to_owned()))
}

/// Resolve against the live registry and project records. No effect.
pub fn resolve(
    reg: &Registry,
    projects: &Projects,
    app_key: &str,
    project_id: Option<&str>,
) -> Result<Target, Refusal> {
    let r = parse_key(app_key).ok_or(Refusal::UnknownApp)?;
    let a = reg.get(&r).ok_or(Refusal::UnknownApp)?;
    match a.status {
        AppStatus::Available => {}
        AppStatus::NotInstalled => return Err(Refusal::NotInstalled),
        AppStatus::Changed => return Err(Refusal::Changed),
    }
    if let Some(pid) = project_id {
        let tool = match &a.app {
            AppRef::Known(k) => k.project_tool().ok_or(Refusal::NoProjectTool)?,
            AppRef::Custom(_) => return Err(Refusal::NoProjectTool),
        };
        let d = projects.get(pid).map_err(|_| Refusal::ProjectMissing)?;
        // the project launcher re-checks the granted root and resolves the tool now (fixed arguments only)
        projects
            .launch_plan(pid, tool)
            .map_err(|_| Refusal::ProjectMissing)?;
        return Ok(Target::Project {
            key: app_key.to_owned(),
            label: a.label.clone(),
            project_id: pid.to_owned(),
            project: d.summary.name,
            tool,
        });
    }
    let res = a.res.as_ref().ok_or(Refusal::NotInstalled)?;
    Ok(Target::App {
        key: app_key.to_owned(),
        label: a.label.clone(),
        exe: res.exe.clone(),
        console: a.console(),
        custom: a.custom.clone(),
    })
}

/// Start the program now. Re-validates the custom fingerprint / project scope first. Returns the process id.
pub fn spawn(t: &Target, projects: &Projects) -> Result<u32, Refusal> {
    match t {
        Target::App {
            exe,
            console,
            custom,
            ..
        } => {
            if let Some(c) = custom {
                let now = apps::recheck(c).map_err(|_| Refusal::Changed)?;
                if &now.path != exe {
                    return Err(Refusal::Changed);
                }
            }
            apps::spawn_app(exe, *console).map_err(|_| Refusal::Failed)
        }
        Target::Project {
            project_id, tool, ..
        } => {
            let plan = projects
                .launch_plan(project_id, *tool)
                .map_err(|_| Refusal::ProjectMissing)?;
            let pid = plan.spawn().map_err(|_| Refusal::Failed)?;
            let _ = projects.touch(project_id);
            Ok(pid)
        }
    }
}

/// Registered, available applications as (key, label) — for entity matching and the Dock picker.
pub fn launchable(reg: &Registry) -> Vec<(String, String, bool)> {
    reg.apps
        .iter()
        .filter(|a| a.status == AppStatus::Available)
        .map(|a| {
            (
                a.app.key(),
                a.label.clone(),
                matches!(&a.app, AppRef::Known(k) if k.project_tool().is_some()),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_strict() {
        assert_eq!(parse_key("k:vsCode"), Some(AppRef::Known(KnownApp::VsCode)));
        assert_eq!(parse_key("k:vscode"), None);
        assert_eq!(parse_key("k:nope"), None);
        assert_eq!(parse_key(r"C:\Windows\System32\cmd.exe"), None);
        assert_eq!(parse_key("cmd /c calc"), None);
        assert_eq!(parse_key(""), None);
        assert_eq!(parse_key("k:"), None);
    }

    fn app(k: KnownApp, status: AppStatus) -> crate::registry::ResolvedApp {
        crate::registry::ResolvedApp {
            app: AppRef::Known(k),
            label: format!("{k:?}"),
            status,
            res: (status == AppStatus::Available).then(|| apps::Resolved {
                exe: PathBuf::from("Z:/s-test/app.exe"),
                label: format!("{k:?}"),
                match_dir: None,
                source: apps::AppSource::InstallDir,
            }),
            custom: None,
        }
    }

    #[test]
    fn refusals_without_effect() {
        let p = Projects::new(None);
        let reg = Registry {
            apps: vec![
                app(KnownApp::Discord, AppStatus::Available),
                app(KnownApp::Steam, AppStatus::NotInstalled),
                app(KnownApp::ClaudeCli, AppStatus::Available),
            ],
        };
        assert_eq!(
            resolve(&reg, &p, "k:vsCode", None),
            Err(Refusal::UnknownApp),
            "not in the registry"
        );
        assert_eq!(resolve(&reg, &p, "../x", None), Err(Refusal::UnknownApp));
        assert_eq!(
            resolve(&reg, &p, "k:steam", None),
            Err(Refusal::NotInstalled)
        );
        assert_eq!(
            resolve(&reg, &p, "k:discord", Some("p1")),
            Err(Refusal::NoProjectTool)
        );
        assert_eq!(
            resolve(&reg, &p, "k:claudeCli", Some("p1")),
            Err(Refusal::ProjectMissing)
        );
        let t = resolve(&reg, &p, "k:discord", None).unwrap();
        assert_eq!(
            (t.label(), t.key(), t.ai()),
            ("Discord", "k:discord", false)
        );
        assert_eq!(launchable(&reg).len(), 2);
    }
}
