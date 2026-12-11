//! The two named pipes (docs/BROWSER_SECURITY_MODEL.md §7): the link to S (client side) and this window's command
//! pipe (server side). Identity is the peer process image checked through a handle that pins the PID — not the
//! same-user ACL alone. Both run on background threads and hand plain data to the UI thread.
use crate::ev::{Remote, post_remote};
use s_ai::pipe::{same_path, sibling, win};
use s_browser::gateway::{self, Command, FromS, ToS};
use std::io::{Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::path::PathBuf;
use windows::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};

#[derive(Clone)]
pub struct Names {
    pub sid: String,
    pub link: String,
    pub cmd: String,
}

pub fn names(data_dir: &str, profile: &str, test: Option<&str>) -> Option<Names> {
    let sid = win::user_sid()?;
    Some(Names {
        link: gateway::link_pipe(&sid, test),
        cmd: gateway::cmd_pipe(&sid, data_dir, profile),
        sid,
    })
}

fn open_verified(name: &str, expected: &[PathBuf]) -> Option<std::fs::File> {
    let mut f = None;
    for _ in 0..3 {
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(name)
        {
            Ok(x) => {
                f = Some(x);
                break;
            }
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(40)),
        }
    }
    let f = f?;
    let at = win::now_ticks();
    let h = HANDLE(f.as_raw_handle());
    let img = win::server_pid(h).and_then(|pid| win::peer_image(pid, at))?;
    expected.iter().any(|e| same_path(&img, e)).then_some(f)
}

/// One request to S. `Err` = S is not running, not verified, or refused.
pub fn ask_s(link: &str, req: &ToS) -> Result<FromS, String> {
    if !req.valid() {
        return Err("brw.err.invalid".into());
    }
    let s_exe = sibling(gateway::S_EXE).ok_or("brw.s.off")?;
    let mut f = open_verified(link, &[s_exe]).ok_or("brw.s.off")?;
    let body = serde_json::to_vec(req).map_err(|_| "brw.err.invalid")?;
    f.write_all(&gateway::frame(&body))
        .map_err(|_| "brw.s.off")?;
    let buf = gateway::read_frame(&mut f, gateway::MAX_LINK_FRAME).map_err(|_| "brw.s.off")?;
    match serde_json::from_slice::<FromS>(&buf).map_err(|_| "brw.s.bad")? {
        FromS::Err { key } => Err(key),
        x => Ok(x),
    }
}

/// Runs `ask_s` on a worker thread; the answer is delivered to the UI thread.
pub fn ask_async(link: String, req: ToS, reply: Option<u32>) {
    std::thread::spawn(move || {
        let res = ask_s(&link, &req);
        post_remote(Remote::Link { req: reply, res });
    });
}

/// Second start of the same profile: hand the command to the running window. `true` = delivered.
pub fn forward(cmd_pipe: &str, c: &Command) -> bool {
    let Ok(me) = std::env::current_exe() else {
        return false;
    };
    let Some(mut f) = open_verified(cmd_pipe, &[me]) else {
        return false;
    };
    let Ok(body) = serde_json::to_vec(c) else {
        return false;
    };
    f.write_all(&gateway::frame(&body)).is_ok() && gateway::read_frame(&mut f, 64).is_ok()
}

fn make_pipe(name: &[u16], acl: &win::UserOnly, first: bool) -> HANDLE {
    let mode = if first {
        PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE
    } else {
        PIPE_ACCESS_DUPLEX
    };
    unsafe {
        CreateNamedPipeW(
            windows::core::PCWSTR(name.as_ptr()),
            mode,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            4,
            4096,
            4096,
            0,
            Some(acl.as_ptr().cast()),
        )
    }
}

/// Serves this window's command pipe. Returns `false` if the name is already taken (another window of this profile).
pub fn serve_commands(n: &Names) -> bool {
    let Some(acl) = win::UserOnly::new(&n.sid) else {
        return false;
    };
    let name = crate::util::wide(&n.cmd);
    let first = make_pipe(&name, &acl, true);
    if first == INVALID_HANDLE_VALUE || first.is_invalid() {
        return false;
    }
    let allowed: Vec<PathBuf> = [std::env::current_exe().ok(), sibling(gateway::S_EXE)]
        .into_iter()
        .flatten()
        .collect();
    let first_raw = first.0 as isize;
    std::thread::spawn(move || {
        let mut h = HANDLE(first_raw as _);
        loop {
            let ok = unsafe { ConnectNamedPipe(h, None) }.is_ok()
                || std::io::Error::last_os_error().raw_os_error() == Some(535); // ERROR_PIPE_CONNECTED
            let at = win::now_ticks();
            if ok {
                let verified = win::client_pid(h)
                    .and_then(|pid| win::peer_image(pid, at))
                    .is_some_and(|img| allowed.iter().any(|a| same_path(&img, a)));
                let mut f = unsafe { std::fs::File::from_raw_handle(h.0 as _) };
                if verified
                    && let Ok(buf) = gateway::read_frame(&mut f, gateway::MAX_CMD_FRAME)
                    && let Ok(c) = serde_json::from_slice::<Command>(&buf)
                    && c.valid()
                {
                    let body = if c.answers() {
                        // the window answers when it is ready (it may still be starting)
                        let (tx, rx) = std::sync::mpsc::channel();
                        post_remote(Remote::Ask(c, tx));
                        rx.recv_timeout(std::time::Duration::from_secs(20))
                            .ok()
                            .and_then(|r| serde_json::to_vec(&r).ok())
                    } else {
                        post_remote(Remote::Command(c));
                        Some(b"{}".to_vec())
                    };
                    if let Some(b) = body {
                        let _ = f.write_all(&gateway::frame(&b));
                        let _ = f.flush();
                    }
                }
                // let the client read before the instance goes away
                let mut sink = [0u8; 1];
                let _ = f.read(&mut sink);
                unsafe {
                    let _ = DisconnectNamedPipe(HANDLE(f.as_raw_handle()));
                }
                drop(f);
            } else {
                unsafe {
                    let _ = windows::Win32::Foundation::CloseHandle(h);
                }
            }
            let next = make_pipe(&name, &acl, false);
            if next == INVALID_HANDLE_VALUE || next.is_invalid() {
                return;
            }
            h = next;
        }
    });
    true
}
