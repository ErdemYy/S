//! The accept-only event bridge transport (Windows named pipe).
//!
//! - Name `\\.\pipe\s-ai-bridge-<hash of the user SID (+ test data dir)>`; created with `FIRST_PIPE_INSTANCE`
//!   (if another process already owns the name, the bridge stays off) and `PIPE_REJECT_REMOTE_CLIENTS`.
//! - DACL `D:P(A;;GA;;;<user SID>)`: only the current user's processes can open it.
//! - Mutual process identity instead of a shared secret: S accepts a client only if its image is the
//!   `s-ai-hook.exe` next to S; the helper sends only if the server's image is the `S.exe` next to it.
//!   No key material exists in the repository, on a command line or in a log.
//! - One frame per connection: 2-byte little-endian length + JSON (≤ `MAX_FRAME`), a 2 s deadline, a 1-byte
//!   answer (0 accepted, 1 rejected). Frames update state only — nothing a frame says can start an action.
use std::path::{Path, PathBuf};

/// FNV-1a 64 → 16 hex characters (naming only, not a security property: the ACL is).
pub fn short_hash(parts: &[&str]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in parts {
        for b in p.bytes().chain(std::iter::once(0)) {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    format!("{h:016x}")
}

pub fn pipe_name(sid: &str, test_dir: Option<&str>) -> String {
    match test_dir {
        Some(t) => format!(r"\\.\pipe\s-ai-bridge-{}-t", short_hash(&[sid, t])),
        None => format!(r"\\.\pipe\s-ai-bridge-{}", short_hash(&[sid])),
    }
}

/// Case-insensitive full-path equality (Windows paths; a `\\?\` verbatim prefix is ignored on either side).
pub fn same_path(a: &Path, b: &Path) -> bool {
    fn norm(p: &Path) -> String {
        let s = p.to_string_lossy().replace('/', "\\");
        match s.strip_prefix(r"\\?\") {
            Some(rest) if !rest.starts_with("UNC\\") => rest.to_string(),
            _ => s,
        }
    }
    norm(a).eq_ignore_ascii_case(&norm(b))
}

/// The sibling executable `name` next to the running program.
pub fn sibling(name: &str) -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(|d| d.join(name))
}

#[cfg(windows)]
pub mod win {
    use std::path::PathBuf;
    use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree, STILL_ACTIVE};
    use windows::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        SDDL_REVISION_1,
    };
    use windows::Win32::Security::{
        GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
        TokenUser,
    };
    use windows::Win32::System::Pipes::{GetNamedPipeClientProcessId, GetNamedPipeServerProcessId};
    use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
    use windows::Win32::System::Threading::{
        GetCurrentProcess, GetExitCodeProcess, GetProcessTimes, OpenProcess, OpenProcessToken,
        PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };
    use windows::core::{PCWSTR, PWSTR};

    /// The current user's SID as a string (`S-1-5-21-…`).
    pub fn user_sid() -> Option<String> {
        unsafe {
            let mut tok = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok).ok()?;
            let mut need = 0u32;
            let _ = GetTokenInformation(tok, TokenUser, None, 0, &mut need);
            let mut buf = vec![0u8; need.max(64) as usize];
            let r = GetTokenInformation(
                tok,
                TokenUser,
                Some(buf.as_mut_ptr().cast()),
                buf.len() as u32,
                &mut need,
            );
            let _ = CloseHandle(tok);
            r.ok()?;
            let user = &*(buf.as_ptr() as *const TOKEN_USER);
            let mut s = PWSTR::null();
            ConvertSidToStringSidW(user.User.Sid, &mut s).ok()?;
            let out = s.to_string().ok();
            let _ = LocalFree(Some(HLOCAL(s.0.cast())));
            out.filter(|x| {
                x.starts_with("S-1-") && x.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            })
        }
    }

    /// Security attributes granting access to `sid` only. Owns the descriptor (freed on drop).
    pub struct UserOnly {
        pub attrs: SECURITY_ATTRIBUTES,
        sd: PSECURITY_DESCRIPTOR,
    }
    unsafe impl Send for UserOnly {}
    unsafe impl Sync for UserOnly {}

    impl UserOnly {
        pub fn new(sid: &str) -> Option<UserOnly> {
            let sddl: Vec<u16> = format!("D:P(A;;GA;;;{sid})")
                .encode_utf16()
                .chain([0])
                .collect();
            let mut sd = PSECURITY_DESCRIPTOR::default();
            unsafe {
                ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    PCWSTR(sddl.as_ptr()),
                    SDDL_REVISION_1,
                    &mut sd,
                    None,
                )
                .ok()?;
            }
            Some(UserOnly {
                attrs: SECURITY_ATTRIBUTES {
                    nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                    lpSecurityDescriptor: sd.0,
                    bInheritHandle: false.into(),
                },
                sd,
            })
        }
    }
    impl UserOnly {
        /// Pointer for APIs taking `SECURITY_ATTRIBUTES*`; valid while `self` lives.
        pub fn as_ptr(&self) -> *mut core::ffi::c_void {
            &self.attrs as *const SECURITY_ATTRIBUTES as *mut core::ffi::c_void
        }
    }
    impl Drop for UserOnly {
        fn drop(&mut self) {
            unsafe {
                let _ = LocalFree(Some(HLOCAL(self.sd.0)));
            }
        }
    }

    /// Current system time in FILETIME ticks (100 ns since 1601, UTC).
    pub fn now_ticks() -> u64 {
        let ft = unsafe { GetSystemTimeAsFileTime() };
        (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime)
    }

    /// Image path of the pipe peer `pid`, read through one process handle that also proves identity in time:
    /// the process must still be running and must have been created no later than `connected_at`
    /// (`now_ticks()` taken right after the connection). A process that reused the PID of an exited peer is
    /// created later and is rejected; holding the handle pins the PID while it is checked. PID 0/4 and our own
    /// PID are refused. Fails closed (`None`) on any error.
    pub fn peer_image(pid: u32, connected_at: u64) -> Option<PathBuf> {
        if pid == 0 || pid == 4 || pid == std::process::id() {
            return None;
        }
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let out = (|| {
                let mut code = 0u32;
                GetExitCodeProcess(h, &mut code).ok()?;
                if code != STILL_ACTIVE.0 as u32 {
                    return None;
                }
                let (mut c, mut e, mut k, mut u) = Default::default();
                GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u).ok()?;
                let created = (u64::from(c.dwHighDateTime) << 32) | u64::from(c.dwLowDateTime);
                if created == 0 || created > connected_at {
                    return None;
                }
                let mut buf = [0u16; 1024];
                let mut n = buf.len() as u32;
                QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n)
                    .ok()?;
                Some(PathBuf::from(String::from_utf16_lossy(&buf[..n as usize])))
            })();
            let _ = CloseHandle(h);
            out
        }
    }

    pub fn client_pid(h: HANDLE) -> Option<u32> {
        let mut pid = 0;
        unsafe { GetNamedPipeClientProcessId(h, &mut pid).ok()? };
        Some(pid)
    }

    pub fn server_pid(h: HANDLE) -> Option<u32> {
        let mut pid = 0;
        unsafe { GetNamedPipeServerProcessId(h, &mut pid).ok()? };
        Some(pid)
    }
}

/// Helper side: deliver one frame. Returns `Some(accepted)` or `None` if S is not reachable/verified.
/// Never blocks long: 3 open attempts, then the hook simply ends (the AI tool is never delayed or blocked).
#[cfg(windows)]
pub fn send(name: &str, frame: &[u8], expected_server: &Path) -> Option<bool> {
    use std::io::{Read, Write};
    use std::os::windows::io::AsRawHandle;
    if frame.len() > crate::wire::MAX_FRAME {
        return None;
    }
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
    let mut f = f?;
    let connected_at = win::now_ticks();
    let h = windows::Win32::Foundation::HANDLE(f.as_raw_handle());
    let server = win::server_pid(h).and_then(|pid| win::peer_image(pid, connected_at))?;
    if !same_path(&server, expected_server) {
        return None;
    }
    let mut msg = (frame.len() as u16).to_le_bytes().to_vec();
    msg.extend_from_slice(frame);
    f.write_all(&msg).ok()?;
    let mut ack = [0u8; 1];
    f.read_exact(&mut ack).ok()?;
    Some(ack[0] == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_per_user_and_per_test_dir() {
        let a = pipe_name("S-1-5-21-1", None);
        assert!(
            a.starts_with(r"\\.\pipe\s-ai-bridge-")
                && a.len() == r"\\.\pipe\s-ai-bridge-".len() + 16
        );
        assert_ne!(a, pipe_name("S-1-5-21-2", None));
        assert_ne!(
            pipe_name("S-1-5-21-1", Some("C:/t/s-test-a")),
            pipe_name("S-1-5-21-1", Some("C:/t/s-test-b"))
        );
        assert!(same_path(Path::new("C:/A/s.exe"), Path::new(r"c:\a\S.EXE")));
        assert!(!same_path(
            Path::new("C:/A/s.exe"),
            Path::new(r"c:\b\S.EXE")
        ));
        assert!(same_path(
            Path::new(r"\\?\C:\A\s.exe"),
            Path::new(r"c:\a\S.EXE")
        ));
        assert!(!same_path(
            Path::new(r"\\?\UNC\h\A\s.exe"),
            Path::new(r"\\h\A\s.exe")
        ));
    }

    #[cfg(windows)]
    #[test]
    fn current_user_sid_and_acl() {
        let sid = win::user_sid().expect("token user SID");
        assert!(sid.starts_with("S-1-"));
        assert!(win::UserOnly::new(&sid).is_some());
        assert!(
            win::UserOnly::new("not a sid)(A;;GA;;;WD").is_none(),
            "SDDL injection is refused"
        );
    }

    #[test]
    #[ignore = "child process for peer_image_rejects_reused_or_dead_pids"]
    fn sleeper_child() {
        std::thread::sleep(std::time::Duration::from_secs(5));
    }

    /// PID-reuse guard: a process created after the "connection" moment, an exited process, PID 0/4 and S's
    /// own PID are all rejected; a live process created before the moment is accepted with its real image.
    #[cfg(windows)]
    #[test]
    fn peer_image_rejects_reused_or_dead_pids() {
        let before = win::now_ticks();
        let me = std::env::current_exe().expect("test binary");
        // the test binary itself, running only the ignored sleeper below (no shell)
        let mut child = std::process::Command::new(&me)
            .args([
                "--ignored",
                "--exact",
                "pipe::tests::sleeper_child",
                "--test-threads",
                "1",
            ])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("spawn the sleeper child");
        let pid = child.id();
        std::thread::sleep(std::time::Duration::from_millis(30));
        assert!(
            win::peer_image(pid, before).is_none(),
            "created after the connection → reused PID"
        );
        let img = win::peer_image(pid, win::now_ticks()).expect("live peer created earlier");
        assert!(same_path(&img, &me));
        child.kill().ok();
        child.wait().ok();
        assert!(
            win::peer_image(pid, win::now_ticks()).is_none(),
            "exited peer"
        );
        assert!(win::peer_image(0, u64::MAX).is_none());
        assert!(win::peer_image(4, u64::MAX).is_none());
        assert!(win::peer_image(std::process::id(), u64::MAX).is_none());
    }
}
