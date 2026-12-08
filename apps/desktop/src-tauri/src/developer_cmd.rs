//! Phase 22 IPC shell for the Developer Hub (ADR-0033). Rules live in `s-developer`; this file checks the calling
//! window and the input form, runs the work off the UI thread and connects results to the Island.
//!
//! No command takes a program path or a command line. A run profile names a known tool and an argument list, and runs
//! only after the user confirmed the plan S resolved from it.
use crate::desktop_cmd::only;
use crate::lifecycle::MAIN;
use crate::state::{AppState, lock};
use s_core::SError;
use s_developer::docker::{DockerAction, DockerOverview, DockerStats};
use s_developer::engine::{
    DevPrefs, Developer, DockerPlan, GithubState, RunList, RunPlan, StopResult,
};
use s_developer::env::{Dependency, ProjectEnv};
use s_developer::gitc::{CommitDetail, GitChange, GitOverview, GitPatch, GitPlan};
use s_developer::github::{GhJob, GhOverview};
use s_developer::graph::GraphInfo;
use s_developer::ports::{LocalPort, PortCheck};
use s_developer::runs::{Profile, ProfileInput, RunInfo, RunKind, RunOutput, RunState};
use s_developer::tools::{DevTool, ToolRow};
use s_island::notify::NoticeKind;
use s_system::model::WslFrame;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

pub const EV_CHANGED: &str = "developer://changed";

pub fn build(
    app: &AppHandle,
    db: Option<Arc<s_persistence::Db>>,
    projects: Arc<s_projects::engine::Engine>,
    audit: s_security::audit::Audit,
    test: bool,
) -> Arc<Developer> {
    // a synthetic Docker engine for automated tests; a normal run cannot be pointed at another pipe
    let pipe = test
        .then(|| std::env::var("S_TEST_DOCKER_PIPE").ok())
        .flatten()
        .filter(|p| p.starts_with(r"\\.\pipe\s-test-"));
    let pipe = if test {
        Some(pipe.unwrap_or_else(|| r"\\.\pipe\s-test-none".into()))
    } else {
        None
    };
    let h = app.clone();
    let on_run = Arc::new(move |r: &RunInfo| {
        let _ = h.emit_to(MAIN, EV_CHANGED, ());
        if let Some(st) = h.try_state::<AppState>()
            && !r.state.live()
            && st.developer.prefs().notify
            && let Some(k) = notice(r)
        {
            // the profile's own name only: never output, a path or an argument
            st.desktop.control_notice(k, &r.name, "", None);
        }
    });
    Arc::new(Developer::new(db, projects, audit, pipe, on_run))
}

/// What the Island may say about an ended run. Something the user stopped is not news.
fn notice(r: &RunInfo) -> Option<NoticeKind> {
    match (r.kind, r.state) {
        (_, RunState::Cancelled | RunState::Interrupted) => None,
        (RunKind::Service, _) => Some(NoticeKind::DevStopped),
        (_, RunState::Failed | RunState::TimedOut) => Some(NoticeKind::DevFailed),
        _ => Some(NoticeKind::DevDone),
    }
}

async fn work<T: Send + 'static>(
    window: &tauri::Window,
    f: impl FnOnce(&AppState) -> Result<T, SError> + Send + 'static,
) -> Result<T, SError> {
    only(window, &[MAIN])?;
    let h = window.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || f(&h.state::<AppState>()))
        .await
        .map_err(|_| SError::internal("errors.system.worker"))?
}
fn pid(id: &str) -> Result<(), SError> {
    crate::projects_cmd::check_id(id)
}
/// Ids S itself created: `rp…` profiles, `rn…` runs.
fn own_id(id: &str, prefix: &str) -> Result<(), SError> {
    let ok = id.len() == 18
        && id
            .strip_prefix(prefix)
            .is_some_and(|r| r.bytes().all(|b| b.is_ascii_hexdigit()));
    if ok {
        Ok(())
    } else {
        Err(SError::invalid("errors.input.invalid", "id"))
    }
}
/// A source the user switched off in System stays off here too.
fn source(st: &AppState, f: impl Fn(&s_core::prefs::SystemPrefs) -> bool) -> Result<(), SError> {
    if f(&s_core::prefs::system(&lock(&st.prefs))) {
        Ok(())
    } else {
        Err(SError::unavailable("dev.err.sourceOff"))
    }
}

// ── tools and projects ──

#[tauri::command]
#[specta::specta]
pub async fn developer_list_tools(
    window: tauri::Window,
    refresh: bool,
) -> Result<Vec<ToolRow>, SError> {
    work(&window, move |st| Ok(st.developer.tools(refresh))).await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_open_site(window: tauri::Window, tool: DevTool) -> Result<(), SError> {
    work(&window, move |_| {
        s_security::launch::open_constant(s_developer::tools::site(tool))
            .map_err(|_| SError::unavailable("dev.err.browser"))
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_get_environment(
    window: tauri::Window,
    project: String,
) -> Result<ProjectEnv, SError> {
    pid(&project)?;
    work(&window, move |st| st.developer.environment(&project)).await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_list_dependencies(
    window: tauri::Window,
    project: String,
) -> Result<Vec<Dependency>, SError> {
    pid(&project)?;
    work(&window, move |st| st.developer.dependencies(&project)).await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_get_graph(
    window: tauri::Window,
    project: String,
) -> Result<GraphInfo, SError> {
    pid(&project)?;
    work(&window, move |st| st.developer.graph(&project)).await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_get_prefs(window: tauri::Window) -> Result<DevPrefs, SError> {
    work(&window, |st| Ok(st.developer.prefs())).await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_set_prefs(window: tauri::Window, prefs: DevPrefs) -> Result<(), SError> {
    work(&window, move |st| st.developer.set_prefs(prefs)).await
}

// ── Git ──

#[tauri::command]
#[specta::specta]
pub async fn developer_git_overview(
    window: tauri::Window,
    project: String,
) -> Result<GitOverview, SError> {
    pid(&project)?;
    work(&window, move |st| st.developer.git_overview(&project)).await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_git_diff(
    window: tauri::Window,
    project: String,
    staged: bool,
    path: Option<String>,
) -> Result<GitPatch, SError> {
    pid(&project)?;
    work(&window, move |st| {
        st.developer.git_diff(&project, staged, path.as_deref())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_git_commit(
    window: tauri::Window,
    project: String,
    commit: String,
) -> Result<CommitDetail, SError> {
    pid(&project)?;
    work(&window, move |st| {
        st.developer.git_commit(&project, &commit)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_plan_git(
    window: tauri::Window,
    project: String,
    change: GitChange,
) -> Result<GitPlan, SError> {
    pid(&project)?;
    work(&window, move |st| st.developer.git_plan(&project, &change)).await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_execute_git(window: tauri::Window, token: String) -> Result<(), SError> {
    work(&window, move |st| st.developer.git_execute(&token)).await
}

// ── GitHub (network only through `gh`, only after the user allowed it) ──

#[tauri::command]
#[specta::specta]
pub async fn developer_github_state(
    window: tauri::Window,
    project: Option<String>,
) -> Result<GithubState, SError> {
    project.as_deref().map(pid).transpose()?;
    work(&window, move |st| {
        Ok(st.developer.github_state(project.as_deref()))
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_github_account(window: tauri::Window) -> Result<Option<bool>, SError> {
    work(&window, |st| st.developer.github_signed_in()).await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_github_overview(
    window: tauri::Window,
    project: String,
) -> Result<GhOverview, SError> {
    pid(&project)?;
    work(&window, move |st| st.developer.github_overview(&project)).await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_github_run(
    window: tauri::Window,
    project: String,
    run: String,
) -> Result<Vec<GhJob>, SError> {
    pid(&project)?;
    work(&window, move |st| st.developer.github_run(&project, &run)).await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_open_github(window: tauri::Window, url: String) -> Result<(), SError> {
    work(&window, move |_| {
        s_security::launch::open_github_item(&url)
            .map_err(|_| SError::invalid("errors.input.invalid", "url"))
    })
    .await
}

// ── run profiles ──

#[tauri::command]
#[specta::specta]
pub async fn developer_list_runs(
    window: tauri::Window,
    project: Option<String>,
) -> Result<RunList, SError> {
    project.as_deref().map(pid).transpose()?;
    work(&window, move |st| Ok(st.developer.runs(project.as_deref()))).await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_run_output(window: tauri::Window, id: String) -> Result<RunOutput, SError> {
    own_id(&id, "rn")?;
    work(&window, move |st| Ok(st.developer.run_output(&id))).await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_save_profile(
    window: tauri::Window,
    id: Option<String>,
    project: String,
    input: ProfileInput,
) -> Result<Profile, SError> {
    pid(&project)?;
    id.as_deref().map(|i| own_id(i, "rp")).transpose()?;
    work(&window, move |st| {
        st.developer.profile_save(id.as_deref(), &project, input)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_delete_profile(window: tauri::Window, id: String) -> Result<(), SError> {
    own_id(&id, "rp")?;
    work(&window, move |st| st.developer.profile_delete(&id)).await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_plan_run(window: tauri::Window, id: String) -> Result<RunPlan, SError> {
    own_id(&id, "rp")?;
    work(&window, move |st| st.developer.run_plan(&id)).await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_execute_run(
    window: tauri::Window,
    token: String,
) -> Result<RunInfo, SError> {
    work(&window, move |st| st.developer.run_execute(&token)).await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_stop_run(window: tauri::Window, id: String) -> Result<StopResult, SError> {
    own_id(&id, "rn")?;
    work(&window, move |st| st.developer.run_stop(&id)).await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_execute_kill(window: tauri::Window, token: String) -> Result<(), SError> {
    work(&window, move |st| st.developer.run_kill(&token)).await
}

// ── local services ──

#[tauri::command]
#[specta::specta]
pub async fn developer_list_ports(window: tauri::Window) -> Result<Vec<LocalPort>, SError> {
    work(&window, |st| {
        source(st, |p| p.ports)?;
        st.developer
            .ports(st.terminal.owned())
            .ok_or_else(|| SError::unavailable("dev.err.ports"))
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_check_port(window: tauri::Window, port: u16) -> Result<PortCheck, SError> {
    work(&window, move |st| st.developer.port_check(port)).await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_open_port(window: tauri::Window, port: u16) -> Result<(), SError> {
    work(&window, move |st| st.developer.port_open(port)).await
}

// ── Docker and WSL ──

#[tauri::command]
#[specta::specta]
pub async fn developer_get_docker(window: tauri::Window) -> Result<DockerOverview, SError> {
    work(&window, |st| {
        source(st, |p| p.docker)?;
        Ok(st.developer.docker().overview())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_docker_stats(
    window: tauri::Window,
    id: String,
) -> Result<DockerStats, SError> {
    work(&window, move |st| {
        source(st, |p| p.docker)?;
        st.developer.docker().stats(&id)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_docker_logs(window: tauri::Window, id: String) -> Result<String, SError> {
    work(&window, move |st| {
        source(st, |p| p.docker)?;
        st.developer.docker().logs(&id)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_plan_docker(
    window: tauri::Window,
    id: String,
    action: DockerAction,
) -> Result<DockerPlan, SError> {
    work(&window, move |st| {
        source(st, |p| p.docker)?;
        st.developer.docker_plan(&id, action)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_execute_docker(window: tauri::Window, token: String) -> Result<(), SError> {
    work(&window, move |st| {
        source(st, |p| p.docker)?;
        st.developer.docker_execute(&token)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn developer_get_wsl(window: tauri::Window) -> Result<WslFrame, SError> {
    work(&window, |st| {
        source(st, |p| p.wsl)?;
        Ok(s_system::win::wsl::sample(
            s_persistence::now_ms() as f64,
            true,
        ))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_checked() {
        assert!(own_id("rp0123456789abcdef", "rp").is_ok());
        for bad in [
            "",
            "rp",
            "rn0123456789abcdef",
            "rp0123456789abcdeg",
            "rp0123456789abcdef0",
            "rp../../../../../.",
        ] {
            assert!(own_id(bad, "rp").is_err(), "{bad}");
        }
    }
}
