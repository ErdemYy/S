//! Short captured calls of a resolved tool (version checks, `gh` reads): no window, no input, time and output limits,
//! whole tree ended afterwards.
use s_terminal::spawn::{Spec, on_pipe};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub struct Captured {
    pub code: Option<i32>,
    pub text: String,
    pub cut: bool,
}

/// A folder with nothing a tool would pick up as project configuration.
pub fn neutral_dir() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map(|r| PathBuf::from(r).join("System32"))
        .unwrap_or_else(std::env::temp_dir)
}

pub fn capture(
    exe: &Path,
    args: &[&str],
    cwd: &Path,
    env: &[(&str, &str)],
    timeout: Duration,
    limit: usize,
) -> Option<Captured> {
    let spec = Spec {
        exe: exe.to_owned(),
        args: args.iter().map(Into::into).collect(),
        cwd: cwd.to_owned(),
        env: env
            .iter()
            .map(|(k, v)| (k.to_string(), Some(v.to_string())))
            .collect(),
    };
    let (child, out) = on_pipe(&spec).ok()?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("s-dev-read".into())
        .spawn(move || {
            let mut b = Vec::new();
            let _ = out.take(limit as u64).read_to_end(&mut b);
            let _ = tx.send(b);
        })
        .ok()?;
    let got = rx.recv_timeout(timeout).ok();
    let code = got.as_ref().and_then(|_| child.wait(2000));
    child.job.terminate();
    let b = got?;
    Some(Captured {
        code,
        cut: b.len() >= limit,
        text: String::from_utf8_lossy(&b).into_owned(),
    })
}
