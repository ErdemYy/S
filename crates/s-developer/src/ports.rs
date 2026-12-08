//! Local services: which ports this computer listens on and who owns them. Read from Windows on request; a port number
//! alone never names a service. The only connection S makes is to this computer, to a port the user registered on a
//! run profile, and only when asked.
use serde::Serialize;
use specta::Type;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevLocalPort")]
pub struct LocalPort {
    pub port: u16,
    pub proto: String,
    /// loopback · all · specific
    pub bind: String,
    pub address: String,
    pub pid: u32,
    /// file name of the owning program; `None` when Windows does not tell
    pub process: Option<String>,
    pub connections: u32,
    /// started by S: a run or a terminal session
    pub run_id: Option<String>,
    pub terminal_id: Option<String>,
    /// project of that run / terminal, or the project the program file itself belongs to
    pub project_id: Option<String>,
    /// registered on a run profile, so it may be checked
    pub registered: bool,
}

/// A process tree S started.
pub struct Owned {
    pub pids: Vec<u32>,
    pub run_id: Option<String>,
    pub terminal_id: Option<String>,
    pub project_id: Option<String>,
}

pub fn list(
    owned: &[Owned],
    projects: &[(String, std::path::PathBuf)],
    registered: &[u16],
) -> Option<Vec<LocalPort>> {
    let rows = s_system::win::ports::list(&HashMap::new()).ok()?;
    let mut images: HashMap<u32, Option<String>> = HashMap::new();
    Some(
        rows.into_iter()
            .take(2000)
            .map(|r| {
                let exe = images
                    .entry(r.pid)
                    .or_insert_with(|| s_system::win::procs::image_path(r.pid))
                    .clone();
                let o = owned.iter().find(|o| o.pids.contains(&r.pid));
                let by_file = exe.as_ref().and_then(|e| {
                    let hit = |p: &&(String, std::path::PathBuf)| {
                        s_security::scope::is_within(std::path::Path::new(e), &p.1)
                    };
                    projects.iter().find(hit).map(|p| p.0.clone())
                });
                LocalPort {
                    registered: r.proto == "tcp" && registered.contains(&r.port),
                    port: r.port,
                    proto: r.proto,
                    bind: r.bind,
                    address: r.addr,
                    pid: r.pid,
                    process: exe.map(|e| e.rsplit('\\').next().unwrap_or(&e).to_owned()),
                    connections: r.connections,
                    run_id: o.and_then(|o| o.run_id.clone()),
                    terminal_id: o.and_then(|o| o.terminal_id.clone()),
                    project_id: match o {
                        Some(o) => o.project_id.clone(),
                        None => by_file,
                    },
                }
            })
            .collect(),
    )
}

/// TCP ports something listens on now (conflict check before a run).
pub fn listening() -> Vec<u16> {
    s_system::win::ports::list(&HashMap::new())
        .map(|v| {
            v.iter()
                .filter(|r| r.proto == "tcp")
                .map(|r| r.port)
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevPortCheck")]
pub struct PortCheck {
    pub open: bool,
    /// status of `HEAD /` when the program speaks HTTP
    pub http: Option<u16>,
    pub ms: u32,
}

/// Connect to this computer only.
pub fn check(port: u16) -> PortCheck {
    let t = Instant::now();
    let to = |a: SocketAddr| TcpStream::connect_timeout(&a, Duration::from_millis(800)).ok();
    let s =
        to((Ipv4Addr::LOCALHOST, port).into()).or_else(|| to((Ipv6Addr::LOCALHOST, port).into()));
    let http = s.as_ref().and_then(|s| head(s, port));
    PortCheck {
        open: s.is_some(),
        http,
        ms: t.elapsed().as_millis() as u32,
    }
}

fn head(mut s: &TcpStream, port: u16) -> Option<u16> {
    let limit = Some(Duration::from_millis(1500));
    s.set_read_timeout(limit).ok()?;
    s.set_write_timeout(limit).ok()?;
    let req = format!("HEAD / HTTP/1.1\r\nHost: localhost:{port}\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).ok()?;
    let mut b = [0u8; 64];
    let n = s.read(&mut b).ok()?;
    status(&b[..n])
}

fn status(b: &[u8]) -> Option<u16> {
    let t = std::str::from_utf8(b.get(..12)?).ok()?;
    t.starts_with("HTTP/1.").then(|| t[9..].parse().ok())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_local_service_is_found_and_answers() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let h = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut b = [0u8; 256];
            let n = s.read(&mut b).unwrap();
            s.write_all(b"HTTP/1.1 204 No Content\r\n\r\n").unwrap();
            (String::from_utf8_lossy(&b[..n]).into_owned(), l)
        });
        let c = check(port);
        assert_eq!((c.open, c.http), (true, Some(204)));
        let (req, l) = h.join().unwrap();
        assert!(req.starts_with("HEAD / HTTP/1.1\r\n"));
        assert!(listening().contains(&port));
        let me = std::process::id();
        let own = Owned {
            pids: vec![me],
            run_id: Some("r".into()),
            terminal_id: None,
            project_id: Some("p".into()),
        };
        let v = list(&[own], &[], &[port]).unwrap();
        let row = v
            .iter()
            .find(|r| r.port == port && r.proto == "tcp")
            .unwrap();
        assert!(row.pid == me && row.registered && row.run_id.is_some() && row.process.is_some());
        let other = list(&[], &[], &[]).unwrap();
        let row = other
            .iter()
            .find(|r| r.port == port && r.proto == "tcp")
            .unwrap();
        assert!(row.run_id.is_none() && row.project_id.is_none() && !row.registered);
        drop(l);
        assert!(!check(port).open);
        assert_eq!(status(b"SSH-2.0-OpenSSH"), None);
    }
}
