//! Docker provider, READ_ONLY. Pure HTTP/JSON parsing here (unit-tested); the pipe transport lives in
//! `win::docker_pipe`. Fixed GET paths only — no container start/stop, no pull, no prune, no volume reads.
use crate::model::{Container, DockerFrame, DockerImage, DockerVolume, PortMap};
use serde_json::Value;

pub const P_VERSION: &str = "/version";
pub const P_CONTAINERS: &str = "/containers/json?all=1";
pub const P_IMAGES: &str = "/images/json";
pub const P_VOLUMES: &str = "/volumes";
/// The complete list of Docker API paths S can request.
pub const PATHS: [&str; 4] = [P_VERSION, P_CONTAINERS, P_IMAGES, P_VOLUMES];

/// True once a full HTTP response (Content-Length reached or final chunk seen) is buffered.
pub fn complete(res: &[u8]) -> bool {
    let Some(h) = find(res, b"\r\n\r\n") else {
        return false;
    };
    let head = String::from_utf8_lossy(&res[..h]).to_ascii_lowercase();
    let body = &res[h + 4..];
    if head.contains("transfer-encoding: chunked") {
        return find(body, b"\r\n0\r\n\r\n").is_some() || body.starts_with(b"0\r\n\r\n");
    }
    match head
        .lines()
        .find_map(|l| l.strip_prefix("content-length:"))
        .and_then(|v| v.trim().parse::<usize>().ok())
    {
        Some(n) => body.len() >= n,
        None => false,
    }
}

fn find(h: &[u8], n: &[u8]) -> Option<usize> {
    h.windows(n.len()).position(|w| w == n)
}

/// (status code, decoded body)
pub fn parse_http(res: &[u8]) -> Option<(u16, Vec<u8>)> {
    let h = find(res, b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&res[..h]);
    let code: u16 = head
        .lines()
        .next()?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()?;
    let mut body = res[h + 4..].to_vec();
    if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        let mut out = Vec::new();
        let mut i = 0;
        while let Some(e) = find(&body[i..], b"\r\n") {
            let size = usize::from_str_radix(
                String::from_utf8_lossy(&body[i..i + e])
                    .split(';')
                    .next()?
                    .trim(),
                16,
            )
            .ok()?;
            i += e + 2;
            if size == 0 || i + size > body.len() {
                break;
            }
            out.extend_from_slice(&body[i..i + size]);
            i += size + 2;
        }
        body = out;
    }
    Some((code, body))
}

pub fn json(res: &[u8]) -> Option<Value> {
    let (code, body) = parse_http(res)?;
    if !(200..300).contains(&code) {
        return None;
    }
    serde_json::from_slice(&body).ok()
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

/// One container label as a bounded string (never the whole label map).
fn label(c: &Value, key: &str) -> Option<String> {
    c["Labels"][key]
        .as_str()
        .filter(|v| !v.is_empty() && v.len() <= 1024)
        .map(str::to_owned)
}

pub fn containers(v: &Value) -> Vec<Container> {
    v.as_array()
        .map(|a| {
            a.iter()
                .take(500)
                .map(|c| Container {
                    id: s(&c["Id"]).chars().take(12).collect(),
                    name: c["Names"]
                        .as_array()
                        .and_then(|n| n.first())
                        .map(|n| s(n).trim_start_matches('/').to_owned())
                        .unwrap_or_default(),
                    image: s(&c["Image"]),
                    compose_project: label(c, "com.docker.compose.project"),
                    compose_dir: label(c, "com.docker.compose.project.working_dir"),
                    state: s(&c["State"]),
                    status: s(&c["Status"]),
                    ports: c["Ports"]
                        .as_array()
                        .map(|ps| {
                            ps.iter()
                                .map(|p| PortMap {
                                    private: p["PrivatePort"].as_u64().unwrap_or(0) as u16,
                                    public: p["PublicPort"].as_u64().map(|x| x as u16),
                                    proto: s(&p["Type"]),
                                    ip: p["IP"].as_str().map(str::to_owned),
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn images(v: &Value) -> Vec<DockerImage> {
    v.as_array()
        .map(|a| {
            a.iter()
                .take(1000)
                .map(|i| DockerImage {
                    tags: i["RepoTags"]
                        .as_array()
                        .map(|t| t.iter().map(s).filter(|x| x != "<none>:<none>").collect())
                        .unwrap_or_default(),
                    size: i["Size"].as_f64().unwrap_or(0.0),
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn volumes(v: &Value) -> Vec<DockerVolume> {
    v["Volumes"]
        .as_array()
        .map(|a| {
            a.iter()
                .take(1000)
                .map(|x| DockerVolume {
                    name: s(&x["Name"]),
                    driver: s(&x["Driver"]),
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn empty(state: &str, reason: Option<&str>, at: f64, external: bool) -> DockerFrame {
    DockerFrame {
        state: state.into(),
        reason: reason.map(str::to_owned),
        at,
        version: None,
        os: None,
        external_context: external,
        containers: vec![],
        images: vec![],
        volumes: vec![],
    }
}

/// DOCKER_HOST / DOCKER_CONTEXT set → the CLI may target another engine; S still reads only the local pipe.
pub fn external_context() -> bool {
    let host = std::env::var("DOCKER_HOST").unwrap_or_default();
    let ctx = std::env::var("DOCKER_CONTEXT").unwrap_or_default();
    (!host.is_empty() && !host.starts_with("npipe://"))
        || (!ctx.is_empty() && ctx != "default" && !ctx.starts_with("desktop-"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_content_length_and_chunked() {
        let r = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n[]";
        assert!(complete(r));
        assert_eq!(json(r), Some(serde_json::json!([])));
        let c = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\n[1,\r\n2\r\n2]\r\n0\r\n\r\n";
        assert!(complete(c));
        assert_eq!(json(c), Some(serde_json::json!([1, 2])));
        assert!(!complete(
            b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\n[]"
        ));
        assert_eq!(
            json(b"HTTP/1.1 500 Internal\r\nContent-Length: 2\r\n\r\n{}"),
            None,
            "errors are not data"
        );
    }

    #[test]
    fn maps_containers_images_volumes() {
        let c = serde_json::json!([{ "Id": "0123456789abcdef", "Names": ["/db"], "Image": "postgres:16", "State": "running", "Status": "Up 2 hours",
            "Ports": [{ "PrivatePort": 5432, "PublicPort": 5432, "Type": "tcp", "IP": "0.0.0.0" }, { "PrivatePort": 9000, "Type": "tcp" }],
            "Labels": { "com.docker.compose.project": "shop", "com.docker.compose.project.working_dir": "C:/fixture/shop", "secret.token": "x" } }]);
        let x = containers(&c);
        assert_eq!(x[0].compose_project.as_deref(), Some("shop"));
        assert_eq!(x[0].compose_dir.as_deref(), Some("C:/fixture/shop"));
        assert_eq!(
            (x[0].id.as_str(), x[0].name.as_str(), x[0].state.as_str()),
            ("0123456789ab", "db", "running")
        );
        assert_eq!(x[0].ports[0].public, Some(5432));
        assert_eq!(
            x[0].ports[1].public, None,
            "unpublished port stays unpublished"
        );
        let i = images(
            &serde_json::json!([{ "RepoTags": ["<none>:<none>"], "Size": 10 }, { "RepoTags": ["a:1"], "Size": 20 }]),
        );
        assert!(i[0].tags.is_empty());
        assert_eq!(
            volumes(&serde_json::json!({ "Volumes": [{ "Name": "v", "Driver": "local" }] }))[0]
                .name,
            "v"
        );
        assert!(containers(&serde_json::json!({})).is_empty());
    }

    #[test]
    fn path_allowlist_is_get_only_and_fixed() {
        for p in PATHS {
            assert!(p.starts_with('/'));
            for bad in [
                "prune", "start", "stop", "kill", "create", "pull", "exec", "archive", "/delete",
            ] {
                assert!(!p.contains(bad), "{p}");
            }
        }
    }
}
