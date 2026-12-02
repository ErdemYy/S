//! Evidence-based runtime correlation from the Phase 03 sampler caches (no new collector, no command lines, no
//! environment, no process memory, no working directories — S cannot read a process's working directory
//! safely, so it is never assumed).
//! - Verified process: its executable file lies inside the project folder (e.g. `target\debug\app.exe`).
//! - Verified port: owned by a verified process.
//! - Verified container: its Compose `working_dir` label is the project folder (or inside it).
//! - Probable container: only the Compose project name equals the folder name, and the project has a compose
//!   file. Never presented as certain.
//!
//! A `python.exe` or `node.exe` outside the folder, or a common port such as 3000, is never attributed.
use crate::model::{
    Confidence, RuntimeContainer, RuntimeInfo, RuntimePort, RuntimeProcess, RuntimeState,
};
use s_security::scope::is_within;
use s_system::model::RuntimeSnapshot;
use std::collections::HashSet;
use std::path::Path;

fn compose_name(folder: &str) -> String {
    // Compose normalises project names to lowercase [a-z0-9_-]
    folder
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .collect()
}

/// `image_path` resolves a pid's executable (injected so tests need no real processes).
pub fn correlate(
    root: &Path,
    has_compose: bool,
    snap: &RuntimeSnapshot,
    image_path: &dyn Fn(u32) -> Option<String>,
) -> RuntimeInfo {
    let mut gaps = Vec::new();
    let mut processes = Vec::new();
    let mut verified_pids = HashSet::new();
    match &snap.procs {
        Some(procs) => {
            for p in procs.iter().filter(|p| p.pid > 4) {
                if let Some(exe) = image_path(p.pid)
                    && is_within(Path::new(&exe), root)
                {
                    verified_pids.insert(p.pid);
                    processes.push(RuntimeProcess {
                        pid: p.pid,
                        start: p.start,
                        name: p.name.clone(),
                        confidence: Confidence::Verified,
                        evidence: "proj.ev.exeUnderRoot".into(),
                    });
                }
            }
        }
        None => gaps.push("proj.rt.noProcesses".to_string()),
    }
    let mut ports = Vec::new();
    match &snap.ports {
        Some(rows) => {
            for r in rows.iter().filter(|r| verified_pids.contains(&r.pid)) {
                ports.push(RuntimePort {
                    port: r.port,
                    proto: r.proto.clone(),
                    bind: r.bind.clone(),
                    pid: r.pid,
                    confidence: Confidence::Verified,
                    evidence: "proj.ev.portOfVerifiedProcess".into(),
                });
            }
        }
        None => gaps.push("proj.rt.noPorts".to_string()),
    }
    let mut containers = Vec::new();
    match &snap.containers {
        Some(cs) => {
            let folder = compose_name(
                &root
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            );
            for c in cs {
                let published: Vec<u16> = c.ports.iter().filter_map(|p| p.public).collect();
                let verified = c
                    .compose_dir
                    .as_deref()
                    .is_some_and(|d| is_within(Path::new(d), root));
                let probable = !verified
                    && has_compose
                    && !folder.is_empty()
                    && c.compose_project.as_deref() == Some(folder.as_str());
                if verified || probable {
                    containers.push(RuntimeContainer {
                        name: c.name.clone(),
                        state: c.state.clone(),
                        published,
                        confidence: if verified {
                            Confidence::Verified
                        } else {
                            Confidence::Probable
                        },
                        evidence: if verified {
                            "proj.ev.composeWorkdir".into()
                        } else {
                            "proj.ev.composeName".into()
                        },
                    });
                }
            }
        }
        None => gaps.push("proj.rt.noDocker".to_string()),
    }
    let any_verified = !processes.is_empty()
        || containers
            .iter()
            .any(|c| c.confidence == Confidence::Verified && c.state == "running");
    let any_probable = containers
        .iter()
        .any(|c| c.confidence == Confidence::Probable && c.state == "running");
    let state = if snap.procs.is_none() && snap.containers.is_none() {
        RuntimeState::Unknown
    } else if any_verified {
        if any_probable || !gaps.is_empty() {
            RuntimeState::Partial
        } else {
            RuntimeState::Running
        }
    } else if any_probable {
        RuntimeState::Partial
    } else {
        RuntimeState::NoVerified
    };
    RuntimeInfo {
        state,
        processes,
        ports,
        containers,
        gaps,
        at: snap.at,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use s_system::model::{Container, PortMap, PortRow, ProcRow};

    fn proc(pid: u32, name: &str) -> ProcRow {
        ProcRow {
            pid,
            ppid: 0,
            start: 1.0,
            name: name.into(),
            group: name.into(),
            cpu: None,
            working_set: 0.0,
            private_ws: 0.0,
            private_bytes: 0.0,
            threads: 1,
            handles: 1,
            session: 1,
            suspended: false,
        }
    }
    fn port(pid: u32, n: u16) -> PortRow {
        PortRow {
            proto: "tcp".into(),
            ipv6: false,
            addr: "127.0.0.1".into(),
            port: n,
            bind: "loopback".into(),
            state: "listen".into(),
            pid,
            process: None,
            connections: 0,
        }
    }
    fn container(name: &str, project: Option<&str>, dir: Option<&str>) -> Container {
        Container {
            id: "x".into(),
            name: name.into(),
            image: "img".into(),
            state: "running".into(),
            status: "Up".into(),
            ports: vec![PortMap {
                private: 80,
                public: Some(8080),
                proto: "tcp".into(),
                ip: None,
            }],
            compose_project: project.map(Into::into),
            compose_dir: dir.map(Into::into),
        }
    }

    #[test]
    fn only_evidence_creates_links() {
        let root = Path::new(r"C:\Work\Shop");
        let snap = RuntimeSnapshot {
            procs: Some(vec![
                proc(100, "shop.exe"),
                proc(200, "python.exe"),
                proc(300, "node.exe"),
            ]),
            ports: Some(vec![port(100, 7000), port(200, 8000), port(300, 3000)]),
            containers: Some(vec![
                container("shop-db-1", Some("shop"), Some(r"C:\Work\Shop")),
                container("other", Some("shop"), None),
                container("x", Some("other"), Some(r"C:\Elsewhere")),
            ]),
            at: 1.0,
        };
        let paths = |pid: u32| match pid {
            100 => Some(r"C:\Work\Shop\target\release\shop.exe".to_string()),
            200 => Some(r"C:\Python312\python.exe".to_string()),
            300 => Some(r"C:\Program Files\nodejs\node.exe".to_string()),
            _ => None,
        };
        let r = correlate(root, true, &snap, &paths);
        assert_eq!(
            r.processes.iter().map(|p| p.pid).collect::<Vec<_>>(),
            vec![100],
            "python/node outside the folder are not attributed"
        );
        assert_eq!(
            r.ports.iter().map(|p| p.port).collect::<Vec<_>>(),
            vec![7000],
            "port 3000/8000 alone proves nothing"
        );
        assert_eq!(r.containers.len(), 2);
        assert_eq!(r.containers[0].confidence, Confidence::Verified);
        assert_eq!(
            r.containers[1].confidence,
            Confidence::Probable,
            "name-only match is probable, never verified"
        );
        assert_eq!(r.state, RuntimeState::Partial);
        // no compose file in the project → no name-based guess at all
        let r2 = correlate(root, false, &snap, &paths);
        assert_eq!(r2.containers.len(), 1);
        // prefix is not containment
        let r3 = correlate(Path::new(r"C:\Work\Sho"), false, &snap, &paths);
        assert!(r3.processes.is_empty());
    }

    #[test]
    fn missing_inputs_are_unknown_not_stopped() {
        let r = correlate(
            Path::new(r"C:\W\P"),
            false,
            &RuntimeSnapshot::default(),
            &|_| None,
        );
        assert_eq!(r.state, RuntimeState::Unknown);
        assert_eq!(
            r.gaps,
            vec!["proj.rt.noProcesses", "proj.rt.noPorts", "proj.rt.noDocker"]
        );
        let none = RuntimeSnapshot {
            procs: Some(vec![]),
            ports: Some(vec![]),
            containers: Some(vec![]),
            at: 1.0,
        };
        assert_eq!(
            correlate(Path::new(r"C:\W\P"), false, &none, &|_| None).state,
            RuntimeState::NoVerified
        );
    }
}
