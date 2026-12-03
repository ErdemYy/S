//! `s-ai-hook <claude|codex>` — the command S adds to an AI tool's hooks (with the user's consent).
//!
//! Reads the official hook input from stdin (≤ 1 MiB), keeps metadata only (`s_ai::wire::extract`), and hands it
//! to S over the user-only pipe after checking that the pipe belongs to the `S.exe` next to this helper.
//! It never prints anything, never blocks or changes the AI tool's decision and always exits 0, so the tool
//! behaves exactly as without S. If S is not running the event is simply dropped. Nothing is logged.
#![cfg_attr(not(windows), allow(unused))]
use std::io::Read;

fn main() {
    #[cfg(windows)]
    run();
    std::process::exit(0);
}

#[cfg(windows)]
fn run() {
    use s_ai::wire::{self, HookProvider};
    let mut args = std::env::args().skip(1);
    let (Some(p), None) = (args.next(), args.next()) else {
        return;
    };
    let Some(provider) = HookProvider::parse(&p) else {
        return;
    };
    let mut buf = Vec::new();
    if std::io::stdin()
        .take(wire::MAX_INPUT as u64 + 1)
        .read_to_end(&mut buf)
        .is_err()
        || buf.len() > wire::MAX_INPUT
    {
        return;
    }
    let Ok(input) = serde_json::from_slice::<serde_json::Value>(&buf) else {
        return;
    };
    drop(buf);
    let id = s_security::confirm::random_hex(16);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let Some(frame) = wire::extract(provider, &input, id, now) else {
        return;
    };
    let Some(sid) = s_ai::pipe::win::user_sid() else {
        return;
    };
    let test = std::env::var("S_TEST_DATA_DIR").ok();
    let name = s_ai::pipe::pipe_name(&sid, test.as_deref());
    let Some(server) = s_ai::pipe::sibling("S.exe") else {
        return;
    };
    let _ = s_ai::pipe::send(&name, &frame.encode(), &server);
}
