//! Installation detection by file existence only (S never runs an AI tool to ask), and attribution of running
//! processes to a provider by exact image name. A running process is reported as "process detected" — it is
//! never treated as evidence of AI activity. Ambiguous hosts (`node.exe`) are not attributed.
use crate::model::{AiInstallState, AiProcessUse, ProviderId};
use std::collections::HashSet;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub install: AiInstallState,
    /// `native` · `npm` · `cli` · `storeApp` · `app`
    pub kind: Option<&'static str>,
    /// a real executable S's typed launcher can start (npm shims and Store apps are not started)
    pub launchable: bool,
}

fn env_dir(k: &str) -> Option<PathBuf> {
    std::env::var_os(k)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

fn file(base: Option<PathBuf>, rel: &str) -> bool {
    base.map(|b| b.join(rel)).is_some_and(|p| p.is_file())
}

fn found(kind: &'static str, launchable: bool) -> Found {
    Found {
        install: AiInstallState::Installed,
        kind: Some(kind),
        launchable,
    }
}

const NONE: Found = Found {
    install: AiInstallState::NotInstalled,
    kind: None,
    launchable: false,
};

pub fn detect(p: ProviderId) -> Found {
    match p {
        ProviderId::Claude => {
            if file(env_dir("USERPROFILE"), r".local\bin\claude.exe") {
                found("native", true)
            } else if file(env_dir("APPDATA"), r"npm\claude.cmd") {
                found("npm", false)
            } else {
                NONE
            }
        }
        ProviderId::Codex => {
            if file(
                env_dir("APPDATA"),
                r"npm\node_modules\@openai\codex\vendor\x86_64-pc-windows-msvc\codex\codex.exe",
            ) || file(env_dir("USERPROFILE"), r".local\bin\codex.exe")
            {
                found("cli", true)
            } else if file(env_dir("APPDATA"), r"npm\codex.cmd") {
                found("npm", false)
            } else if store_app("OpenAI.Codex_") {
                found("storeApp", false)
            } else {
                NONE
            }
        }
        ProviderId::Antigravity => {
            if file(
                env_dir("LOCALAPPDATA"),
                r"Programs\Antigravity\Antigravity.exe",
            ) {
                found("app", false)
            } else {
                NONE
            }
        }
        ProviderId::Gemini => {
            if file(env_dir("APPDATA"), r"npm\gemini.cmd") {
                found("npm", false)
            } else {
                NONE
            }
        }
        ProviderId::Ollama => {
            if file(env_dir("LOCALAPPDATA"), r"Programs\Ollama\ollama.exe") {
                found("app", false)
            } else {
                NONE
            }
        }
    }
}

/// A Microsoft Store app's execution-alias folder (`WindowsApps\<PackageFamilyPrefix>*`); names only.
fn store_app(prefix: &str) -> bool {
    let Some(dir) = env_dir("LOCALAPPDATA").map(|d| d.join(r"Microsoft\WindowsApps")) else {
        return false;
    };
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| {
            e.file_name().to_string_lossy().starts_with(prefix)
                && e.file_type().is_ok_and(|t| t.is_dir())
        })
}

/// One running process as sampled by the System Engine (passed in by the shell).
#[derive(Debug, Clone)]
pub struct ProcSample {
    pub pid: u32,
    pub name: String,
    pub cpu: Option<f64>,
    pub memory: f64,
}

pub fn image_names(p: ProviderId) -> &'static [&'static str] {
    match p {
        ProviderId::Claude => &["claude.exe"],
        ProviderId::Codex => &["codex.exe"],
        ProviderId::Antigravity => &["antigravity.exe"],
        // runs inside node.exe, which many programs share: not attributed
        ProviderId::Gemini => &[],
        ProviderId::Ollama => &["ollama.exe", "ollama app.exe"],
    }
}

/// Sum the provider's processes; each PID counts once even if listed twice. `None` without a process list.
pub fn attribute(p: ProviderId, procs: Option<&[ProcSample]>) -> Option<AiProcessUse> {
    let procs = procs?;
    let names = image_names(p);
    let mut seen = HashSet::new();
    let (mut count, mut cpu, mut mem, mut cpu_known) = (0u32, 0.0, 0.0, true);
    for r in procs {
        if names.iter().any(|n| r.name.eq_ignore_ascii_case(n)) && seen.insert(r.pid) {
            count += 1;
            mem += r.memory;
            match r.cpu {
                Some(c) => cpu += c,
                None => cpu_known = false,
            }
        }
    }
    Some(AiProcessUse {
        count,
        cpu: (cpu_known && count > 0).then_some(cpu),
        memory: mem,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(pid: u32, name: &str, cpu: Option<f64>, mem: f64) -> ProcSample {
        ProcSample {
            pid,
            name: name.into(),
            cpu,
            memory: mem,
        }
    }

    #[test]
    fn attribution_counts_each_pid_once_and_skips_shared_hosts() {
        let procs = vec![
            s(1, "Antigravity.exe", Some(1.0), 100.0),
            s(2, "antigravity.exe", Some(2.0), 50.0),
            s(2, "antigravity.exe", Some(2.0), 50.0),
            s(3, "node.exe", Some(9.0), 900.0),
            s(4, "claude.exe", None, 10.0),
        ];
        let a = attribute(ProviderId::Antigravity, Some(&procs)).unwrap();
        assert_eq!((a.count, a.cpu, a.memory), (2, Some(3.0), 150.0));
        let g = attribute(ProviderId::Gemini, Some(&procs)).unwrap();
        assert_eq!(g.count, 0, "node.exe is never attributed");
        let c = attribute(ProviderId::Claude, Some(&procs)).unwrap();
        assert_eq!((c.count, c.cpu), (1, None), "unknown CPU stays unknown");
        assert!(
            attribute(ProviderId::Claude, None).is_none(),
            "no process list → no claim"
        );
    }
}
