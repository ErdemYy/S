//! Docker Center over the local engine pipe. [`Req`] is the whole vocabulary: there is no way to send another path, a
//! body, or anything that pulls, builds, creates, removes or prunes. Container inspection is not used, because it
//! carries environment variables. Access to the engine is as powerful as an administrator; S adds nothing to it.
use crate::{line, refuse};
use s_core::SError;
use s_system::docker::{complete, json, parse_http};
use s_system::model::{Container, DockerImage, DockerVolume};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use specta::Type;
use std::io::{Read, Write};
use std::time::Duration;

const RES_MAX: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContainerId(String);
impl ContainerId {
    pub fn parse(s: &str) -> Option<Self> {
        let ok = (12..=64).contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        ok.then(|| ContainerId(s.to_owned()))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DockerAction {
    Start,
    Stop,
    Restart,
}

enum Req<'a> {
    Version,
    Containers,
    Images,
    Volumes,
    Networks,
    Stats(&'a ContainerId),
    Logs(&'a ContainerId),
    Act(&'a ContainerId, DockerAction),
}
impl Req<'_> {
    fn line(&self) -> (&'static str, String) {
        match self {
            Req::Version => ("GET", "/version".into()),
            Req::Containers => ("GET", "/containers/json?all=1".into()),
            Req::Images => ("GET", "/images/json".into()),
            Req::Volumes => ("GET", "/volumes".into()),
            Req::Networks => ("GET", "/networks".into()),
            Req::Stats(c) => ("GET", format!("/containers/{}/stats?stream=false", c.0)),
            Req::Logs(c) => (
                "GET",
                format!("/containers/{}/logs?stdout=1&stderr=1&tail=300", c.0),
            ),
            Req::Act(c, DockerAction::Start) => ("POST", format!("/containers/{}/start", c.0)),
            Req::Act(c, DockerAction::Stop) => ("POST", format!("/containers/{}/stop?t=10", c.0)),
            Req::Act(c, DockerAction::Restart) => {
                ("POST", format!("/containers/{}/restart?t=10", c.0))
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DockerNetwork {
    pub name: String,
    pub driver: String,
    pub scope: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ComposeProject {
    pub name: String,
    pub running: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DockerOverview {
    /// running · notRunning · denied · error
    pub state: String,
    pub installed: bool,
    pub version: Option<String>,
    /// DOCKER_HOST / DOCKER_CONTEXT point elsewhere; S still uses only the local engine
    pub external_context: bool,
    pub containers: Vec<Container>,
    pub images: Vec<DockerImage>,
    pub volumes: Vec<DockerVolume>,
    pub networks: Vec<DockerNetwork>,
    pub compose: Vec<ComposeProject>,
    pub at: f64,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DockerStats {
    pub cpu_percent: Option<f64>,
    pub memory_bytes: Option<f64>,
    pub memory_limit: Option<f64>,
    pub processes: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PipeErr {
    NoPipe,
    Denied,
    Other,
}

pub struct Docker {
    pipe: String,
}

impl Docker {
    /// `pipe`: a synthetic engine for automated tests; the product uses Docker's own pipe.
    pub fn new(pipe: Option<String>) -> Self {
        Self {
            pipe: pipe.unwrap_or_else(|| s_system::win::docker_pipe::PIPE.into()),
        }
    }

    fn send(&self, r: &Req, timeout: Duration) -> Result<Vec<u8>, PipeErr> {
        let (method, path) = r.line();
        let req = format!(
            "{method} {path} HTTP/1.1\r\nHost: docker\r\nUser-Agent: S-local\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        let pipe = self.pipe.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        // a synchronous pipe read cannot be given a time limit; the thread ends with the engine's answer
        std::thread::Builder::new()
            .name("s-dev-docker".into())
            .spawn(move || {
                let _ = tx.send(exchange(&pipe, req.as_bytes()));
            })
            .map_err(|_| PipeErr::Other)?;
        rx.recv_timeout(timeout).map_err(|_| PipeErr::Other)?
    }
    fn get(&self, r: Req) -> Result<Value, PipeErr> {
        let b = self.send(&r, Duration::from_secs(8))?;
        json(&b).ok_or(PipeErr::Other)
    }

    pub fn overview(&self) -> DockerOverview {
        let mut o = DockerOverview {
            state: "running".into(),
            installed: s_system::win::docker_pipe::installed(),
            version: None,
            external_context: s_system::docker::external_context(),
            containers: vec![],
            images: vec![],
            volumes: vec![],
            networks: vec![],
            compose: vec![],
            at: crate::now_ms(),
        };
        let v = match self.get(Req::Version) {
            Ok(v) => v,
            Err(e) => {
                o.state = match e {
                    PipeErr::NoPipe => "notRunning",
                    PipeErr::Denied => "denied",
                    PipeErr::Other => "error",
                }
                .into();
                return o;
            }
        };
        o.version = v["Version"].as_str().map(|s| line(s, 40));
        let list = |r| self.get(r).unwrap_or(Value::Null);
        o.containers = s_system::docker::containers(&list(Req::Containers));
        for c in &mut o.containers {
            c.compose_dir = None; // a local path the screen does not need
        }
        o.images = s_system::docker::images(&list(Req::Images));
        o.volumes = s_system::docker::volumes(&list(Req::Volumes));
        o.networks = networks(&list(Req::Networks));
        o.compose = compose(&o.containers);
        o
    }

    pub fn stats(&self, id: &str) -> Result<DockerStats, SError> {
        let id = container(id)?;
        self.get(Req::Stats(&id))
            .map(|v| stats(&v))
            .map_err(|_| refuse("dev.err.docker"))
    }

    /// The last lines of a container's own output, only when the user asks. At most 300 lines / 200 KB.
    pub fn logs(&self, id: &str) -> Result<String, SError> {
        let id = container(id)?;
        let b = self
            .send(&Req::Logs(&id), Duration::from_secs(8))
            .map_err(|_| refuse("dev.err.docker"))?;
        match parse_http(&b) {
            Some((200, body)) => {
                let t = crate::results::plain(&String::from_utf8_lossy(&demux(&body)));
                let skip = t.chars().count().saturating_sub(200_000);
                Ok(t.chars().skip(skip).collect())
            }
            _ => Err(refuse("dev.err.docker")),
        }
    }

    /// (full name, state) of a container right now.
    pub fn find(&self, id: &str) -> Result<(ContainerId, String, String), SError> {
        let id = container(id)?;
        let v = self
            .get(Req::Containers)
            .map_err(|_| refuse("dev.err.docker"))?;
        let c = s_system::docker::containers(&v)
            .into_iter()
            .find(|c| id.0.starts_with(&c.id))
            .ok_or_else(|| refuse("dev.err.containerGone"))?;
        Ok((id, c.name, c.state))
    }

    /// Run an approved action.
    pub fn act(&self, id: &ContainerId, a: DockerAction) -> Result<(), SError> {
        let b = self
            .send(&Req::Act(id, a), Duration::from_secs(40))
            .map_err(|_| refuse("dev.err.docker"))?;
        match parse_http(&b).map(|r| r.0) {
            // 304: already in that state
            Some(204 | 304) => Ok(()),
            _ => Err(refuse("dev.err.dockerRefused")),
        }
    }
}

fn container(id: &str) -> Result<ContainerId, SError> {
    ContainerId::parse(id).ok_or_else(|| SError::invalid("errors.input.invalid", "container"))
}

fn exchange(pipe: &str, req: &[u8]) -> Result<Vec<u8>, PipeErr> {
    let mut f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(pipe)
        .map_err(|e| match e.raw_os_error() {
            Some(2) => PipeErr::NoPipe,
            Some(5) => PipeErr::Denied,
            _ => PipeErr::Other,
        })?;
    f.write_all(req).map_err(|_| PipeErr::Other)?;
    let mut out = vec![];
    let mut b = vec![0u8; 64 * 1024];
    while out.len() < RES_MAX && !complete(&out) {
        match f.read(&mut b) {
            Ok(n) if n > 0 => out.extend_from_slice(&b[..n]),
            _ => break,
        }
    }
    if out.is_empty() {
        Err(PipeErr::Other)
    } else {
        Ok(out)
    }
}

/// Container output without a terminal arrives in frames: 1 byte stream, 3 zero bytes, 4 bytes length, data.
fn demux(b: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    let mut i = 0;
    while let Some(h) = b.get(i..i + 8) {
        if h[0] > 2 || h[1..4] != [0, 0, 0] {
            return b.to_vec(); // a container with a terminal: plain output
        }
        let n = u32::from_be_bytes([h[4], h[5], h[6], h[7]]) as usize;
        let end = (i + 8).saturating_add(n).min(b.len());
        out.extend_from_slice(&b[i + 8..end]);
        i = end;
    }
    if i == 0 { b.to_vec() } else { out }
}

fn networks(v: &Value) -> Vec<DockerNetwork> {
    let t = |x: &Value| line(x.as_str().unwrap_or(""), 120);
    v.as_array()
        .into_iter()
        .flatten()
        .take(200)
        .map(|n| DockerNetwork {
            name: t(&n["Name"]),
            driver: t(&n["Driver"]),
            scope: t(&n["Scope"]),
        })
        .collect()
}

fn compose(c: &[Container]) -> Vec<ComposeProject> {
    let mut m = std::collections::BTreeMap::<String, (u32, u32)>::new();
    for c in c {
        if let Some(p) = &c.compose_project {
            let e = m.entry(p.clone()).or_default();
            e.0 += u32::from(c.state == "running");
            e.1 += 1;
        }
    }
    m.into_iter()
        .map(|(name, (running, total))| ComposeProject {
            name,
            running,
            total,
        })
        .collect()
}

/// Same calculation as `docker stats` (Linux containers); missing values stay unknown.
fn stats(v: &Value) -> DockerStats {
    let n = |p: &str| v.pointer(p).and_then(Value::as_f64);
    let cpu = (|| {
        let d = n("/cpu_stats/cpu_usage/total_usage")? - n("/precpu_stats/cpu_usage/total_usage")?;
        let s = n("/cpu_stats/system_cpu_usage")? - n("/precpu_stats/system_cpu_usage")?;
        (s > 0.0 && d >= 0.0).then(|| d / s * n("/cpu_stats/online_cpus").unwrap_or(1.0) * 100.0)
    })();
    DockerStats {
        cpu_percent: cpu,
        memory_bytes: n("/memory_stats/usage")
            .map(|u| (u - n("/memory_stats/stats/inactive_file").unwrap_or(0.0)).max(0.0)),
        memory_limit: n("/memory_stats/limit"),
        processes: n("/pids_stats/current"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_listed_requests_exist() {
        let id = ContainerId::parse(&"a".repeat(64)).unwrap();
        for bad in [
            "",
            "abc",
            "a/../../../images/prune",
            "AAAAAAAAAAAA",
            "aaaaaaaaaaaa?x=1",
            "my-container1",
        ] {
            assert!(ContainerId::parse(bad).is_none(), "{bad}");
        }
        for r in [
            Req::Version,
            Req::Containers,
            Req::Images,
            Req::Volumes,
            Req::Networks,
            Req::Stats(&id),
            Req::Logs(&id),
        ] {
            assert_eq!(r.line().0, "GET");
        }
        for a in [
            DockerAction::Start,
            DockerAction::Stop,
            DockerAction::Restart,
        ] {
            let (m, p) = Req::Act(&id, a).line();
            assert!(m == "POST" && p.starts_with("/containers/a"));
            for w in ["prune", "create", "exec", "build", "kill", "force"] {
                assert!(!p.contains(w));
            }
        }
    }

    #[test]
    fn logs_and_stats() {
        let f = [
            &[1, 0, 0, 0, 0, 0, 0, 3][..],
            b"ab\n",
            &[2, 0, 0, 0, 0, 0, 0, 2],
            b"c\n",
        ]
        .concat();
        assert_eq!(demux(&f), b"ab\nc\n");
        assert_eq!(demux(b"plain terminal output"), b"plain terminal output");
        assert_eq!(
            demux(&[1, 0, 0, 0, 255, 255, 255, 255, b'x']),
            b"x",
            "a length beyond the data is cut"
        );
        let s = stats(
            &json!({"cpu_stats":{"cpu_usage":{"total_usage":200},"system_cpu_usage":2000,"online_cpus":4},"precpu_stats":{"cpu_usage":{"total_usage":100},"system_cpu_usage":1000},"memory_stats":{"usage":500,"limit":1000,"stats":{"inactive_file":100}}}),
        );
        assert_eq!(
            (s.cpu_percent, s.memory_bytes, s.processes),
            (Some(40.0), Some(400.0), None)
        );
        assert_eq!(stats(&json!({})).cpu_percent, None);
    }

    #[test]
    fn a_missing_engine_is_not_an_empty_engine() {
        let d = Docker::new(Some(r"\\.\pipe\s-test-docker-none".into()));
        assert_eq!(d.overview().state, "notRunning");
        assert!(
            d.act(
                &ContainerId::parse(&"a".repeat(12)).unwrap(),
                DockerAction::Stop
            )
            .is_err()
        );
    }
}
