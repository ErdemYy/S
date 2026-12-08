//! Process start for terminals and approved run profiles (Win32). The process is created suspended, put into its Job
//! Object and only then resumed, so nothing it starts can be outside the tree S manages.
use s_security::console::{self, Job};
use std::ffi::{OsStr, OsString, c_void};
use std::fs::File;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::FromRawHandle;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{
    CloseHandle, HANDLE, HANDLE_FLAG_INHERIT, SetHandleInformation, WAIT_OBJECT_0,
};
use windows::Win32::Security::SECURITY_ATTRIBUTES;
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_GENERIC_READ, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
use windows::Win32::System::Console::{
    COORD, ClosePseudoConsole, CreatePseudoConsole, HPCON, ResizePseudoConsole,
};
use windows::Win32::System::Pipes::CreatePipe;
use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessW,
    DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT, GetExitCodeProcess,
    InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST, OpenProcess,
    PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE, PROCESS_INFORMATION,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    ResumeThread, STARTF_USESTDHANDLES, STARTUPINFOEXW, TerminateProcess,
    UpdateProcThreadAttribute, WaitForSingleObject,
};
use windows::core::{PCWSTR, PWSTR, w};

/// One program start. `exe` must already be resolved and vetted by the caller; arguments are separate values.
#[derive(Debug, Clone)]
pub struct Spec {
    pub exe: PathBuf,
    pub args: Vec<OsString>,
    pub cwd: PathBuf,
    /// changes to S's own environment for this program (`None` removes the variable)
    pub env: Vec<(String, Option<String>)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpawnError {
    /// not an absolute path to an existing `.exe`
    BadExecutable,
    BadArgument,
    BadFolder,
    Failed,
}

/// Variables that steer S itself (test switches, its WebView) and never belong to a program the user runs.
fn s_only(name: &str) -> bool {
    let n = name.to_ascii_uppercase();
    n.starts_with("S_TEST_")
        || n.starts_with("S_QA_")
        || n.starts_with("WEBVIEW2_")
        || n.starts_with("TAURI_")
}

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

/// Quote one argument the way `CommandLineToArgvW` and the C runtime read it.
pub fn quote(arg: &OsStr, out: &mut Vec<u16>) -> Result<(), SpawnError> {
    let a: Vec<u16> = arg.encode_wide().collect();
    if a.contains(&0) {
        return Err(SpawnError::BadArgument);
    }
    let plain = !a.is_empty()
        && !a
            .iter()
            .any(|c| matches!(*c, 0x20 | 0x09 | 0x0a | 0x0b | 0x22));
    if plain {
        out.extend(a);
        return Ok(());
    }
    out.push(b'"' as u16);
    let mut slashes = 0;
    for c in a {
        if c == b'\\' as u16 {
            slashes += 1;
        } else {
            if c == b'"' as u16 {
                // 2n + 1 backslashes, then a literal quote
                out.extend(std::iter::repeat_n(b'\\' as u16, slashes + 1));
            }
            slashes = 0;
        }
        out.push(c);
    }
    // backslashes before the closing quote are doubled
    out.extend(std::iter::repeat_n(b'\\' as u16, slashes));
    out.push(b'"' as u16);
    Ok(())
}

fn env_block(changes: &[(String, Option<String>)]) -> Vec<u16> {
    let mut vars: Vec<(OsString, OsString)> = std::env::vars_os()
        .filter(|(k, _)| {
            let k = k.to_string_lossy();
            !s_only(&k) && !changes.iter().any(|(c, _)| c.eq_ignore_ascii_case(&k))
        })
        .collect();
    vars.extend(
        changes
            .iter()
            .filter_map(|(k, v)| Some((k.into(), v.as_ref()?.into()))),
    );
    vars.sort_by_key(|(k, _)| k.to_string_lossy().to_uppercase());
    let mut b = Vec::new();
    for (k, v) in vars {
        b.extend(k.encode_wide());
        b.push(b'=' as u16);
        b.extend(v.encode_wide().filter(|c| *c != 0));
        b.push(0);
    }
    b.push(0);
    b
}

struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: a handle this value owns, closed once
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// A running program S started and its process tree.
pub struct Child {
    process: Owned,
    pub pid: u32,
    pub job: Job,
}
// SAFETY: process handles may be used from any thread
unsafe impl Send for Child {}
// SAFETY: only waits / queries / terminate, all thread-safe
unsafe impl Sync for Child {}

impl Child {
    /// `Some(code)` once the program itself ended (its children may still run; see `job`).
    pub fn wait(&self, ms: u32) -> Option<i32> {
        // SAFETY: the handle lives as long as `self`
        unsafe {
            if WaitForSingleObject(self.process.0, ms) != WAIT_OBJECT_0 {
                return None;
            }
            let mut code = 0u32;
            GetExitCodeProcess(self.process.0, &mut code).ok()?;
            Some(code as i32)
        }
    }
    /// Is something of the tree left after `ms` that the user could not see any more? A tree that shows a window is
    /// not a leftover: the user has it in front of them and closes it there.
    pub fn leftover(&self, ms: u64) -> bool {
        let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
        loop {
            let left = self.job.pids();
            if left.is_empty() || has_window(&left) {
                return false;
            }
            if std::time::Instant::now() >= end {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    /// Programs of this tree that are running now: file name only.
    pub fn programs(&self) -> Vec<String> {
        self.job.pids().into_iter().filter_map(image_name).collect()
    }
    /// Working set of the whole tree in bytes.
    pub fn memory(&self) -> u64 {
        self.job.pids().into_iter().filter_map(working_set).sum()
    }
}

fn open_limited(pid: u32) -> Option<Owned> {
    // SAFETY: limited query right only
    unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
        .ok()
        .map(Owned)
}
fn image_name(pid: u32) -> Option<String> {
    let h = open_limited(pid)?;
    let mut b = [0u16; 1024];
    let mut n = b.len() as u32;
    // SAFETY: buffer and length match
    unsafe { QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n) }
        .ok()?;
    let p = String::from_utf16_lossy(&b[..n as usize]);
    Some(p.rsplit('\\').next().unwrap_or(&p).to_owned())
}
fn working_set(pid: u32) -> Option<u64> {
    let h = open_limited(pid)?;
    let mut m = PROCESS_MEMORY_COUNTERS::default();
    // SAFETY: the structure size is passed
    unsafe { K32GetProcessMemoryInfo(h.0, &mut m, std::mem::size_of_val(&m) as u32) }
        .as_bool()
        .then_some(m.WorkingSetSize as u64)
}

/// A Windows pseudoconsole. `close` tells every console program attached to it to end (CTRL_CLOSE_EVENT).
pub struct Pty(std::sync::Mutex<Option<HPCON>>);
// SAFETY: the handle is only used under the mutex
unsafe impl Send for Pty {}
// SAFETY: see above
unsafe impl Sync for Pty {}

impl Pty {
    pub fn resize(&self, cols: u16, rows: u16) -> bool {
        let g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: the handle is open while the lock is held
        g.is_some_and(|h| unsafe { ResizePseudoConsole(h, size(cols, rows)) }.is_ok())
    }
    /// May block on Windows versions before 11 24H2 until the remaining output was read: never call it on the thread
    /// that reads the output.
    pub fn close(&self) {
        let h = self.0.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(h) = h {
            // SAFETY: taken out of the option, so closed exactly once
            unsafe { ClosePseudoConsole(h) };
        }
    }
}
impl Drop for Pty {
    fn drop(&mut self) {
        self.close();
    }
}

fn size(cols: u16, rows: u16) -> COORD {
    COORD {
        X: cols as i16,
        Y: rows as i16,
    }
}

/// (read end, write end), not inheritable
fn pipe() -> Result<(Owned, Owned), SpawnError> {
    let (mut r, mut w) = (HANDLE::default(), HANDLE::default());
    // SAFETY: out parameters of this frame
    unsafe { CreatePipe(&mut r, &mut w, None, 0) }.map_err(|_| SpawnError::Failed)?;
    Ok((Owned(r), Owned(w)))
}
fn into_file(h: Owned) -> File {
    let raw = h.0.0;
    std::mem::forget(h);
    // SAFETY: ownership moves from `Owned` to `File`
    unsafe { File::from_raw_handle(raw) }
}

pub struct OnPty {
    pub child: Child,
    pub pty: Pty,
    pub input: File,
    pub output: File,
}

/// Does one of these processes own a visible top-level window?
fn has_window(pids: &[u32]) -> bool {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsWindowVisible,
    };
    use windows::core::BOOL;
    struct Find<'a>(&'a [u32], bool);
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        // SAFETY: `l` is the `Find` of the synchronous call below
        let f = unsafe { &mut *(l.0 as *mut Find) };
        let mut pid = 0;
        // SAFETY: plain queries; a window that is gone gives 0 / false
        unsafe {
            GetWindowThreadProcessId(h, Some(&mut pid));
            f.1 |= f.0.contains(&pid) && IsWindowVisible(h).as_bool();
        }
        BOOL::from(!f.1)
    }
    let mut f = Find(pids, false);
    // SAFETY: the callback runs only during this call
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut f as *mut _ as isize));
    }
    f.1
}

/// Start `s` on a new pseudoconsole. The tree is tracked by a job that does *not* kill on close: a window program
/// started from the prompt (an editor) stays open when the terminal closes, as in any other terminal. Console
/// programs end with the pseudoconsole, also when S dies; `Child::leftover` finds background programs that do not.
pub fn on_pty(s: &Spec, cols: u16, rows: u16) -> Result<OnPty, SpawnError> {
    let (in_r, in_w) = pipe()?;
    let (out_r, out_w) = pipe()?;
    let g = console::console_guard();
    console::settle(&g);
    // SAFETY: both pipe ends are open; the pseudoconsole duplicates them
    let hpc = unsafe { CreatePseudoConsole(size(cols, rows), in_r.0, out_w.0, 0) }
        .map_err(|_| SpawnError::Failed)?;
    let pty = Pty(std::sync::Mutex::new(Some(hpc)));
    drop((in_r, out_w));
    let job = Job::new(false).ok_or(SpawnError::Failed)?;
    console::inheritable_ctrl_c(true);
    let r = create(
        s,
        job,
        PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize,
        hpc.0 as *const c_void,
        std::mem::size_of::<HPCON>(),
        None,
    );
    console::inheritable_ctrl_c(false);
    Ok(OnPty {
        child: r?,
        pty,
        input: into_file(in_w),
        output: into_file(out_r),
    })
}

/// Start `s` without a window, standard input empty, standard output and error in one pipe. Its whole tree ends when
/// S closes the job (or dies).
pub fn on_pipe(s: &Spec) -> Result<(Child, File), SpawnError> {
    let (out_r, out_w) = pipe()?;
    let sa = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        bInheritHandle: true.into(),
        ..Default::default()
    };
    // SAFETY: constant name; the handle is owned below
    let nul = Owned(
        unsafe {
            CreateFileW(
                w!("NUL"),
                FILE_GENERIC_READ.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                Some(&sa),
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )
        }
        .map_err(|_| SpawnError::Failed)?,
    );
    // SAFETY: S's own handle
    unsafe { SetHandleInformation(out_w.0, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT) }
        .map_err(|_| SpawnError::Failed)?;
    // only these two handles are inherited, whatever else S has open
    let list = [nul.0, out_w.0];
    let job = Job::new(true).ok_or(SpawnError::Failed)?;
    let g = console::console_guard();
    console::settle(&g);
    console::inheritable_ctrl_c(true);
    let r = create(
        s,
        job,
        PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
        list.as_ptr() as *const c_void,
        std::mem::size_of_val(&list),
        Some((nul.0, out_w.0)),
    );
    console::inheritable_ctrl_c(false);
    Ok((r?, into_file(out_r)))
}

fn create(
    s: &Spec,
    job: Job,
    attr: usize,
    value: *const c_void,
    value_len: usize,
    std_handles: Option<(HANDLE, HANDLE)>,
) -> Result<Child, SpawnError> {
    if !is_program(&s.exe) {
        return Err(SpawnError::BadExecutable);
    }
    if !s.cwd.is_absolute() || !s.cwd.is_dir() {
        return Err(SpawnError::BadFolder);
    }
    let exe = wide(s.exe.as_os_str());
    let cwd = wide(s.cwd.as_os_str());
    let mut cmd = Vec::new();
    quote(s.exe.as_os_str(), &mut cmd)?;
    for a in &s.args {
        cmd.push(b' ' as u16);
        quote(a, &mut cmd)?;
    }
    cmd.push(0);
    if cmd.len() > 32_000 {
        return Err(SpawnError::BadArgument);
    }
    let env = env_block(&s.env);
    let mut bytes = 0usize;
    // SAFETY: the first call only reports the size; the list lives in `store` until it is deleted below
    unsafe {
        let _ = InitializeProcThreadAttributeList(None, 1, None, &mut bytes);
        let mut store = vec![0usize; bytes.div_ceil(std::mem::size_of::<usize>())];
        let list = LPPROC_THREAD_ATTRIBUTE_LIST(store.as_mut_ptr() as *mut c_void);
        InitializeProcThreadAttributeList(Some(list), 1, None, &mut bytes)
            .map_err(|_| SpawnError::Failed)?;
        let mut pi = PROCESS_INFORMATION::default();
        let made = UpdateProcThreadAttribute(list, 0, attr, Some(value), value_len, None, None)
            .and_then(|_| {
                let mut si = STARTUPINFOEXW::default();
                si.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
                // without this a console program would write to S's own redirected handles
                si.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
                let mut flags =
                    EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT | CREATE_SUSPENDED;
                if let Some((i, o)) = std_handles {
                    si.StartupInfo.hStdInput = i;
                    si.StartupInfo.hStdOutput = o;
                    si.StartupInfo.hStdError = o;
                    flags |= CREATE_NO_WINDOW;
                }
                si.lpAttributeList = list;
                CreateProcessW(
                    PCWSTR(exe.as_ptr()),
                    Some(PWSTR(cmd.as_mut_ptr())),
                    None,
                    None,
                    std_handles.is_some(),
                    flags,
                    Some(env.as_ptr() as *const c_void),
                    PCWSTR(cwd.as_ptr()),
                    &si.StartupInfo,
                    &mut pi,
                )
            });
        DeleteProcThreadAttributeList(list);
        made.map_err(|_| SpawnError::Failed)?;
        let (process, thread) = (Owned(pi.hProcess), Owned(pi.hThread));
        // a process S cannot keep track of never runs
        if !job.assign(process.0) || ResumeThread(thread.0) == u32::MAX {
            let _ = TerminateProcess(process.0, 1);
            return Err(SpawnError::Failed);
        }
        Ok(Child {
            process,
            pid: pi.dwProcessId,
            job,
        })
    }
}

/// An absolute path to an existing `.exe` (never `.cmd` / `.bat` / `.ps1`, never a name looked up through PATH).
pub fn is_program(p: &Path) -> bool {
    p.is_absolute() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) && p.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(a: &str) -> String {
        let mut v = Vec::new();
        quote(OsStr::new(a), &mut v).unwrap();
        String::from_utf16(&v).unwrap()
    }

    #[test]
    fn arguments_are_quoted_like_windows_reads_them() {
        assert_eq!(q("plain"), "plain");
        assert_eq!(q(""), "\"\"");
        assert_eq!(q("two words"), "\"two words\"");
        assert_eq!(q(r#"a"b"#), r#""a\"b""#);
        assert_eq!(q(r"C:\a b\"), r#""C:\a b\\""#);
        assert_eq!(q(r#"\" & calc"#), r#""\\\" & calc""#);
        assert!(quote(OsStr::new("a\0b"), &mut Vec::new()).is_err());
    }

    #[test]
    fn only_real_programs_start() {
        for bad in [
            "cmd.exe",
            r"C:\Windows\System32\drivers\etc\hosts",
            r"C:\x.cmd",
        ] {
            assert!(!is_program(Path::new(bad)), "{bad}");
        }
    }

    #[test]
    fn s_own_variables_are_not_passed_on() {
        assert!(s_only("S_TEST_DATA_DIR") && s_only("WebView2_ADDITIONAL_BROWSER_ARGUMENTS"));
        assert!(!s_only("PATH") && !s_only("SYSTEMROOT"));
        let b = String::from_utf16_lossy(&env_block(&[
            ("S_DEV_X".into(), Some("1".into())),
            ("PATH".into(), None),
        ]));
        assert!(b.contains("S_DEV_X=1\0"));
        assert!(!b.to_uppercase().contains("\0PATH="));
    }
}
