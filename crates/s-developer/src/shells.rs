//! Start specifications for interactive terminals. The user picks a *kind* of shell; S decides the program and its
//! few fixed arguments. No request carries a command, so opening a terminal can never run one.
use crate::refuse;
use crate::tools::{DevTool, Finder};
use s_core::SError;
use s_terminal::ShellKind;
use s_terminal::spawn::Spec;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Request to open a terminal.
#[derive(Debug, Clone, Deserialize, Serialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShellRequest {
    pub shell: ShellKind,
    pub project_id: Option<String>,
    /// WSL only: a distribution name exactly as registered
    pub distro: Option<String>,
    /// a virtual environment folder of the project, as listed in its environment
    pub venv: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ShellOption {
    pub shell: ShellKind,
    pub available: bool,
    /// i18n key when not available
    pub reason: Option<String>,
    pub needs_project: bool,
}

pub const ALL: [ShellKind; 8] = [
    ShellKind::PowerShell,
    ShellKind::Pwsh,
    ShellKind::Cmd,
    ShellKind::GitBash,
    ShellKind::Wsl,
    ShellKind::ClaudeCli,
    ShellKind::CodexCli,
    ShellKind::GithubLogin,
];

/// Docker Desktop's internal systems are not for interactive use.
pub fn usable_distro(name: &str) -> bool {
    !name.to_ascii_lowercase().starts_with("docker-desktop")
        && !name.starts_with('-')
        && !name.chars().any(char::is_control)
}

fn program(s: ShellKind, f: &Finder) -> Option<PathBuf> {
    match s {
        ShellKind::PowerShell => f.find(DevTool::PowerShell),
        ShellKind::Pwsh => f.find(DevTool::Pwsh),
        ShellKind::Cmd => std::env::var_os("SystemRoot")
            .map(|r| PathBuf::from(r).join(r"System32\cmd.exe"))
            .filter(|p| p.is_file()),
        // <Git>\cmd\git.exe → <Git>\bin\bash.exe
        ShellKind::GitBash => s_security::git::resolve_git()
            .and_then(|g| Some(g.parent()?.parent()?.join(r"bin\bash.exe")))
            .filter(|p| p.is_file()),
        ShellKind::Wsl => f.find(DevTool::Wsl),
        ShellKind::ClaudeCli => f.find(DevTool::Claude),
        ShellKind::CodexCli => f.find(DevTool::Codex),
        ShellKind::GithubLogin => f.find(DevTool::Gh),
    }
}

pub fn label(s: ShellKind) -> &'static str {
    match s {
        ShellKind::PowerShell => "PowerShell",
        ShellKind::Pwsh => "PowerShell 7",
        ShellKind::Cmd => "CMD",
        ShellKind::GitBash => "Git Bash",
        ShellKind::Wsl => "WSL",
        ShellKind::ClaudeCli => "Claude Code",
        ShellKind::CodexCli => "Codex",
        ShellKind::GithubLogin => "GitHub",
    }
}

/// `distros`: registered names (empty when WSL is off or reading it was switched off)
pub fn options(f: &Finder, distros: &[String]) -> Vec<ShellOption> {
    ALL.iter()
        .map(|&shell| {
            let found = program(shell, f).is_some()
                || shell == ShellKind::CodexCli && f.codex_script().is_some();
            let usable = distros.iter().any(|d| usable_distro(d));
            let reason = match shell {
                _ if !found => Some("dev.sh.missing"),
                ShellKind::Wsl if !usable => Some("dev.sh.noDistro"),
                _ => None,
            };
            ShellOption {
                shell,
                available: reason.is_none(),
                reason: reason.map(str::to_owned),
                needs_project: matches!(shell, ShellKind::ClaudeCli | ShellKind::CodexCli),
            }
        })
        .collect()
}

/// `project`: canonical project folder. `venv`: canonical environment folder inside it.
pub fn spec(
    r: &ShellRequest,
    f: &Finder,
    project: Option<&Path>,
    venv: Option<&Path>,
    distros: &[String],
) -> Result<Spec, SError> {
    let mut args: Vec<OsString> = vec![];
    let exe = match (program(r.shell, f), r.shell) {
        (Some(p), _) => p,
        (None, ShellKind::CodexCli) => {
            let (node, js) = f.codex_script().ok_or_else(|| refuse("dev.sh.missing"))?;
            args.push(js.into());
            node
        }
        _ => return Err(refuse("dev.sh.missing")),
    };
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
    let cwd = match project {
        Some(p) => p.to_path_buf(),
        None => home
            .filter(|h| h.is_dir())
            .ok_or_else(|| refuse("dev.err.folder"))?,
    };
    let mut env: Vec<(String, Option<String>)> = vec![
        ("TERM_PROGRAM".into(), Some("S".into())),
        ("COLORTERM".into(), Some("truecolor".into())),
    ];
    match r.shell {
        ShellKind::PowerShell | ShellKind::Pwsh => args.push("-NoLogo".into()),
        ShellKind::Cmd => {}
        ShellKind::GitBash => {
            args.extend(["--login".into(), "-i".into()]);
            // start in the given folder instead of the home folder
            env.push(("CHERE_INVOKING".into(), Some("1".into())));
            env.push(("MSYSTEM".into(), Some("MINGW64".into())));
        }
        ShellKind::Wsl => {
            let name = r.distro.as_deref().unwrap_or("");
            // only a name Windows itself lists; the distribution's own default user, never root by choice of S
            if !distros.iter().any(|d| d == name) || !usable_distro(name) {
                return Err(SError::invalid("dev.err.distro", "distro"));
            }
            args.extend(["-d".into(), name.into(), "--cd".into(), cwd.clone().into()]);
        }
        ShellKind::ClaudeCli | ShellKind::CodexCli => {
            if project.is_none() {
                return Err(SError::invalid("dev.err.needProject", "projectId"));
            }
        }
        ShellKind::GithubLogin => {
            args.extend(["auth", "login", "--hostname", "github.com"].map(Into::into));
        }
    }
    if let Some(v) = venv {
        if matches!(r.shell, ShellKind::Wsl | ShellKind::GithubLogin) {
            return Err(SError::invalid("errors.input.invalid", "venv"));
        }
        env.extend(venv_env(v));
    }
    Ok(Spec {
        exe,
        args,
        cwd,
        env,
    })
}

/// What `activate` does, without running a script of the project: for this program only.
pub fn venv_env(dir: &Path) -> Vec<(String, Option<String>)> {
    let path = std::env::var("PATH").unwrap_or_default();
    vec![
        (
            "VIRTUAL_ENV".into(),
            Some(dir.to_string_lossy().into_owned()),
        ),
        ("PYTHONHOME".into(), None),
        (
            "PATH".into(),
            Some(format!("{};{path}", dir.join("Scripts").display())),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(shell: ShellKind) -> ShellRequest {
        ShellRequest {
            shell,
            project_id: None,
            distro: None,
            venv: None,
        }
    }

    #[test]
    fn a_shell_start_never_carries_a_command() {
        let f = Finder::new(&[]);
        let d = vec!["Ubuntu".to_string(), "docker-desktop".into(), "-e".into()];
        for s in [ShellKind::PowerShell, ShellKind::Cmd] {
            let x = spec(&req(s), &f, None, None, &d).unwrap();
            assert!(
                !x.args
                    .iter()
                    .any(|a| a == "-Command" || a == "/c" || a == "-c")
            );
        }
        for bad in ["", "docker-desktop", "-e", "Ubuntu; calc", "ubuntu"] {
            let mut r = req(ShellKind::Wsl);
            r.distro = Some(bad.into());
            assert!(spec(&r, &f, None, None, &d).is_err(), "{bad}");
        }
        assert!(
            spec(&req(ShellKind::ClaudeCli), &f, None, None, &d).is_err(),
            "needs a project"
        );
        // Codex: the program itself or node with exactly its entry file, nothing else
        if let Ok(x) = spec(
            &req(ShellKind::CodexCli),
            &f,
            Some(Path::new("C:/")),
            None,
            &d,
        ) {
            assert!(x.args.len() <= 1 && x.args.iter().all(|a| Path::new(a).ends_with("codex.js")));
        }
        let j = r#"{"shell":"cmd","projectId":null,"distro":null,"venv":null"#;
        assert!(serde_json::from_str::<ShellRequest>(&format!("{j}}}")).is_ok());
        assert!(
            serde_json::from_str::<ShellRequest>(&format!(r#"{j},"command":"calc"}}"#)).is_err()
        );
    }

    #[test]
    fn missing_shells_are_reported() {
        let o = options(&Finder::new(&[]), &["docker-desktop".into()]);
        assert_eq!(o.len(), 8);
        assert!(o.iter().all(|x| x.available == x.reason.is_none()));
        assert!(
            !o.iter()
                .find(|x| x.shell == ShellKind::Wsl)
                .unwrap()
                .available
        );
    }
}
