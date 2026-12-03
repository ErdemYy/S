//! Ollama local API, used only when the user connects it: three fixed GET requests to `127.0.0.1:11434`
//! (`/api/version`, `/api/tags`, `/api/ps`). No model download, no inference, no other host, no proxying;
//! 1.5 s timeouts and a 256 KiB response limit. Plain HTTP/1.1 over a loopback socket — no HTTP client dependency.
use crate::model::{OllamaInfo, OllamaModel};
use serde_json::Value;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream};
use std::time::Duration;

pub const PORT: u16 = 11434;
const VERSION: &str = "/api/version";
const TAGS: &str = "/api/tags";
const PS: &str = "/api/ps";
const MAX_BODY: usize = 256 * 1024;
const TIMEOUT: Duration = Duration::from_millis(1500);

fn get(port: u16, path: &'static str) -> Option<Value> {
    let addr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port));
    let mut s = TcpStream::connect_timeout(&addr, TIMEOUT).ok()?;
    s.set_read_timeout(Some(TIMEOUT)).ok()?;
    s.set_write_timeout(Some(TIMEOUT)).ok()?;
    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccept: application/json\r\nConnection: close\r\n\r\n"
    );
    s.write_all(req.as_bytes()).ok()?;
    let mut buf = Vec::new();
    s.take((MAX_BODY + 8192) as u64)
        .read_to_end(&mut buf)
        .ok()?;
    let split = buf.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&buf[..split]).ok()?;
    let status = head.lines().next()?;
    if !(status.starts_with("HTTP/1.1 200") || status.starts_with("HTTP/1.0 200")) {
        return None;
    }
    let mut body = buf[split + 4..].to_vec();
    if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        body = dechunk(&body)?;
    }
    if body.len() > MAX_BODY {
        return None;
    }
    serde_json::from_slice(&body).ok()
}

fn dechunk(mut b: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let eol = b.windows(2).position(|w| w == b"\r\n")?;
        let line = std::str::from_utf8(&b[..eol]).ok()?;
        let size = usize::from_str_radix(line.split(';').next()?.trim(), 16).ok()?;
        b = &b[eol + 2..];
        if size == 0 {
            return Some(out);
        }
        if b.len() < size || out.len() + size > MAX_BODY {
            return None;
        }
        out.extend_from_slice(&b[..size]);
        b = b.get(size + 2..)?;
    }
}

fn models(v: Option<&Value>) -> Vec<OllamaModel> {
    v.and_then(|v| v.get("models"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(50)
        .filter_map(|m| {
            let name = m.get("name").or_else(|| m.get("model"))?.as_str()?;
            if name.is_empty() || name.len() > 120 || name.chars().any(char::is_control) {
                return None;
            }
            Some(OllamaModel {
                name: name.to_owned(),
                size: m
                    .get("size")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0)
                    .max(0.0),
                vram: m.get("size_vram").and_then(Value::as_f64),
            })
        })
        .collect()
}

/// `None` if Ollama does not answer `/api/version` on loopback.
pub fn probe(port: u16, now: f64) -> Option<OllamaInfo> {
    let v = get(port, VERSION)?;
    let version = v
        .get("version")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty() && s.len() <= 40 && s.bytes().all(|b| b.is_ascii_graphic()))
        .map(str::to_owned);
    Some(OllamaInfo {
        version,
        installed: models(get(port, TAGS).as_ref()),
        loaded: models(get(port, PS).as_ref()),
        at: now,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    /// A synthetic loopback server answering the fixed paths; returns the request lines it saw.
    fn serve(answers: Vec<(&'static str, String)>) -> (u16, std::thread::JoinHandle<Vec<String>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let h = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for _ in 0..answers.len() {
                let (mut c, _) = l.accept().unwrap();
                let mut b = [0u8; 2048];
                let n = c.read(&mut b).unwrap();
                let line = String::from_utf8_lossy(&b[..n])
                    .lines()
                    .next()
                    .unwrap_or("")
                    .to_string();
                let body = answers
                    .iter()
                    .find(|(p, _)| line.contains(&format!("GET {p} ")))
                    .map(|a| a.1.clone())
                    .unwrap_or_default();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{body}\r\n0\r\n\r\n",
                    body.len()
                );
                c.write_all(resp.as_bytes()).unwrap();
                seen.push(line);
            }
            seen
        });
        (port, h)
    }

    #[test]
    fn probe_reads_fixed_endpoints_only() {
        let (port, h) = serve(vec![
            ("/api/version", r#"{"version":"0.12.6"}"#.into()),
            (
                "/api/tags",
                r#"{"models":[{"name":"llama3:8b","size":4661224676},{"name":"bad\u0000name","size":1}]}"#
                    .into(),
            ),
            (
                "/api/ps",
                r#"{"models":[{"name":"llama3:8b","size":5137025024,"size_vram":5137025024}]}"#.into(),
            ),
        ]);
        let info = probe(port, 1.0).unwrap();
        assert_eq!(info.version.as_deref(), Some("0.12.6"));
        assert_eq!(
            info.installed.len(),
            1,
            "control characters in names are dropped"
        );
        assert_eq!(info.loaded[0].vram, Some(5137025024.0));
        let seen = h.join().unwrap();
        assert_eq!(
            seen,
            [
                "GET /api/version HTTP/1.1",
                "GET /api/tags HTTP/1.1",
                "GET /api/ps HTTP/1.1"
            ]
        );
    }

    #[test]
    fn probe_fails_closed() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        drop(l);
        assert!(
            probe(port, 1.0).is_none(),
            "nothing listening → unavailable"
        );
        assert!(dechunk(b"zz\r\n").is_none());
    }
}
