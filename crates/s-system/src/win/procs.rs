//! Processes, READ_ONLY. One NtQuerySystemInformation(SystemProcessInformation) call returns every process with
//! times, memory and threads — no per-process handle is needed for the list. Identity = (PID, creation time):
//! a reused PID is a different process and never inherits CPU history or a cached group.
//! Not collected: command lines, environment variables, process memory, window titles.
use crate::calc;
use crate::model::{ProcRow, ProcessDetail};
use s_core::MetricStatus;
use std::collections::HashMap;
use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{
    GetTokenInformation, LookupAccountSidW, SID_NAME_USE, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::System::Threading::{
    OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::core::{PCWSTR, PWSTR};

#[repr(C)]
struct UnicodeString {
    len: u16,
    max: u16,
    buf: *const u16,
}

#[repr(C)]
struct Spi {
    next: u32,
    threads: u32,
    ws_private: i64,
    hard_faults: u32,
    threads_hwm: u32,
    cycle_time: u64,
    create_time: i64,
    user_time: i64,
    kernel_time: i64,
    image_name: UnicodeString,
    base_priority: i32,
    pid: usize,
    ppid: usize,
    handle_count: u32,
    session_id: u32,
    unique_process_key: usize,
    peak_virtual: usize,
    virtual_size: usize,
    page_faults: u32,
    peak_ws: usize,
    ws: usize,
    q_peak_paged: usize,
    q_paged: usize,
    q_peak_nonpaged: usize,
    q_nonpaged: usize,
    pagefile: usize,
    peak_pagefile: usize,
    private_pages: usize,
    io: [i64; 6],
}

#[repr(C)]
struct Sti {
    kernel: i64,
    user: i64,
    create: i64,
    wait_time: u32,
    start: usize,
    client: [usize; 2],
    priority: i32,
    base_priority: i32,
    ctx_switches: u32,
    state: u32,
    wait_reason: u32,
}

const STATUS_INFO_LENGTH_MISMATCH: i32 = 0xC000_0004_u32 as i32;
const THREAD_WAITING: u32 = 5;
const WAIT_SUSPENDED: u32 = 5;

struct Prev {
    cpu: u64,
    at_100ns: u64,
}

pub struct Procs {
    buf: Vec<u64>,
    prev: HashMap<(u32, i64), Prev>,
    groups: HashMap<(u32, i64), String>,
    versions: HashMap<String, Option<String>>,
    logical: u32,
}

/// 100 ns ticks since an arbitrary origin (QueryUnbiasedInterruptTime-free: wall clock is fine here).
fn now_100ns() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| (d.as_nanos() / 100) as u64)
        .unwrap_or(0)
}

impl Procs {
    pub fn new(logical: u32) -> Self {
        Self {
            buf: vec![0u64; 64 * 1024],
            prev: HashMap::new(),
            groups: HashMap::new(),
            versions: HashMap::new(),
            logical,
        }
    }

    fn query(&mut self) -> Result<(), i32> {
        for _ in 0..6 {
            let mut ret = 0u32;
            let bytes = (self.buf.len() * 8) as u32;
            let st = unsafe {
                NtQuerySystemInformation(
                    SystemProcessInformation,
                    self.buf.as_mut_ptr() as *mut _,
                    bytes,
                    &mut ret,
                )
            };
            if st.0 >= 0 {
                return Ok(());
            }
            if st.0 != STATUS_INFO_LENGTH_MISMATCH {
                return Err(st.0);
            }
            let need = (ret as usize).max(bytes as usize * 2) + 64 * 1024;
            self.buf = vec![0u64; need.div_ceil(8)];
        }
        Err(STATUS_INFO_LENGTH_MISMATCH)
    }

    /// Returns rows (CPU `None` while a process warms up) or an error status.
    pub fn sample(
        &mut self,
        group_budget: usize,
    ) -> Result<Vec<ProcRow>, (MetricStatus, &'static str)> {
        self.query()
            .map_err(|_| (MetricStatus::Error, "sys.reason.osError"))?;
        let t_now = now_100ns();
        let base = self.buf.as_ptr() as *const u8;
        let mut off = 0usize;
        let mut rows = Vec::with_capacity(400);
        let mut next_prev = HashMap::with_capacity(self.prev.len() + 16);
        let mut budget = group_budget;
        loop {
            let p = unsafe { &*(base.add(off) as *const Spi) };
            let pid = p.pid as u32;
            if pid != 0 {
                let name = if p.image_name.buf.is_null() {
                    if pid == 4 {
                        "System".to_owned()
                    } else {
                        format!("pid {pid}")
                    }
                } else {
                    String::from_utf16_lossy(unsafe {
                        std::slice::from_raw_parts(
                            p.image_name.buf,
                            (p.image_name.len / 2) as usize,
                        )
                    })
                };
                let key = (pid, p.create_time);
                let cpu_now = (p.user_time + p.kernel_time).max(0) as u64;
                let cpu = self.prev.get(&key).and_then(|old| {
                    calc::process_cpu_pct(
                        old.cpu,
                        cpu_now,
                        t_now.saturating_sub(old.at_100ns),
                        self.logical,
                    )
                });
                next_prev.insert(
                    key,
                    Prev {
                        cpu: cpu_now,
                        at_100ns: t_now,
                    },
                );
                // suspended = every thread waits with reason "Suspended" (e.g. a suspended UWP app)
                let threads = unsafe {
                    std::slice::from_raw_parts(
                        base.add(off + std::mem::size_of::<Spi>()) as *const Sti,
                        p.threads as usize,
                    )
                };
                let suspended = !threads.is_empty()
                    && threads
                        .iter()
                        .all(|t| t.state == THREAD_WAITING && t.wait_reason == WAIT_SUSPENDED);
                let group = match self.groups.get(&key) {
                    Some(g) => g.clone(),
                    None if budget > 0 => {
                        budget -= 1;
                        let g = self.group_for(pid, &name);
                        self.groups.insert(key, g.clone());
                        g
                    }
                    None => display_name(&name),
                };
                rows.push(ProcRow {
                    pid,
                    ppid: p.ppid as u32,
                    start: calc::filetime_to_unix_ms(p.create_time),
                    name,
                    group,
                    cpu,
                    working_set: p.ws as f64,
                    private_ws: p.ws_private.max(0) as f64,
                    private_bytes: p.pagefile as f64,
                    threads: p.threads,
                    handles: p.handle_count,
                    session: p.session_id,
                    suspended,
                });
            }
            if p.next == 0 {
                break;
            }
            off += p.next as usize;
            if off >= self.buf.len() * 8 {
                break;
            }
        }
        // forget exited processes (bounded caches; PID reuse can never match an old entry)
        self.groups.retain(|k, _| next_prev.contains_key(k));
        self.prev = next_prev;
        if self.versions.len() > 1024 {
            self.versions.clear();
        }
        Ok(rows)
    }

    fn group_for(&mut self, pid: u32, name: &str) -> String {
        let Some(path) = image_path(pid) else {
            return display_name(name);
        };
        let desc = self
            .versions
            .entry(path.to_lowercase())
            .or_insert_with(|| version_strings(&path).0)
            .clone();
        desc.unwrap_or_else(|| display_name(name))
    }
}

fn display_name(image: &str) -> String {
    image
        .strip_suffix(".exe")
        .or_else(|| image.strip_suffix(".EXE"))
        .unwrap_or(image)
        .to_owned()
}

struct H(HANDLE);
impl Drop for H {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn open_limited(pid: u32) -> Result<H, u32> {
    unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
        .map(H)
        .map_err(|e| super::win32_code(&e))
}

pub fn image_path(pid: u32) -> Option<String> {
    let h = open_limited(pid).ok()?;
    let mut buf = [0u16; 1024];
    let mut n = buf.len() as u32;
    unsafe { QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n) }
        .ok()?;
    Some(String::from_utf16_lossy(&buf[..n as usize]))
}

/// Up to `n` UTF-16 units at `p`, only when `p` points into `data`; cut at the end of the buffer.
fn words_in(data: &[u32], p: *const u16, n: usize) -> Option<&[u16]> {
    let (lo, hi) = (data.as_ptr() as usize, data.as_ptr_range().end as usize);
    let at = p as usize;
    if at < lo || at >= hi || !(at - lo).is_multiple_of(2) {
        return None;
    }
    let n = n.min((hi - at) / 2);
    // SAFETY: `at .. at + 2 * n` lies inside `data` (checked above), is aligned for u16, and shares its lifetime
    Some(unsafe { std::slice::from_raw_parts(p, n) })
}

/// (FileDescription, CompanyName, FileVersion) from the executable's version resource.
pub fn version_strings(path: &str) -> (Option<String>, Option<String>, Option<String>) {
    let w = super::wide(path);
    let size = unsafe { GetFileVersionInfoSizeW(PCWSTR(w.as_ptr()), None) };
    if size == 0 || size > 4 * 1024 * 1024 {
        return (None, None, None);
    }
    // u32 words: the values inside are 32-bit aligned
    let mut data = vec![0u32; (size as usize).div_ceil(4)];
    if unsafe { GetFileVersionInfoW(PCWSTR(w.as_ptr()), None, size, data.as_mut_ptr() as *mut _) }
        .is_err()
    {
        return (None, None, None);
    }
    let mut p: *mut core::ffi::c_void = std::ptr::null_mut();
    let mut len = 0u32;
    let tr = super::wide(r"\VarFileInfo\Translation");
    let (lang, cp) = if unsafe {
        VerQueryValueW(
            data.as_ptr() as *const _,
            PCWSTR(tr.as_ptr()),
            &mut p,
            &mut len,
        )
    }
    .as_bool()
        && len >= 4
    {
        match words_in(&data, p as *const u16, 2) {
            Some(t) => (t[0], t[1]),
            None => return (None, None, None),
        }
    } else {
        (0x0409, 0x04B0)
    };
    let get = |field: &str| -> Option<String> {
        let q = super::wide(&format!(r"\StringFileInfo\{lang:04x}{cp:04x}\{field}"));
        let mut p: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        if !unsafe {
            VerQueryValueW(
                data.as_ptr() as *const _,
                PCWSTR(q.as_ptr()),
                &mut p,
                &mut len,
            )
        }
        .as_bool()
            || len == 0
        {
            return None;
        }
        // the resource comes from the executable itself: never read past the buffer looking for a terminator
        let s = super::from_wide(words_in(&data, p as *const u16, (len as usize).min(1024))?)
            .trim()
            .to_owned();
        (!s.is_empty()).then_some(s)
    };
    (
        get("FileDescription"),
        get("CompanyName"),
        get("FileVersion"),
    )
}

fn owner(pid: u32) -> Result<String, u32> {
    let h = open_limited(pid)?;
    let mut tok = HANDLE::default();
    unsafe { OpenProcessToken(h.0, TOKEN_QUERY, &mut tok) }.map_err(|e| super::win32_code(&e))?;
    let tok = H(tok);
    let mut need = 0u32;
    let _ = unsafe { GetTokenInformation(tok.0, TokenUser, None, 0, &mut need) };
    if need == 0 || need > 4096 {
        return Err(87);
    }
    let mut buf = vec![0u64; (need as usize).div_ceil(8)];
    unsafe {
        GetTokenInformation(
            tok.0,
            TokenUser,
            Some(buf.as_mut_ptr() as *mut _),
            need,
            &mut need,
        )
    }
    .map_err(|e| super::win32_code(&e))?;
    let tu = unsafe { &*(buf.as_ptr() as *const TOKEN_USER) };
    let (mut name, mut dom) = ([0u16; 256], [0u16; 256]);
    let (mut nl, mut dl) = (name.len() as u32, dom.len() as u32);
    let mut use_ = SID_NAME_USE::default();
    unsafe {
        LookupAccountSidW(
            PCWSTR::null(),
            tu.User.Sid,
            Some(PWSTR(name.as_mut_ptr())),
            &mut nl,
            Some(PWSTR(dom.as_mut_ptr())),
            &mut dl,
            &mut use_,
        )
    }
    .map_err(|e| super::win32_code(&e))?;
    let n = super::from_wide(&name);
    let d = super::from_wide(&dom);
    Ok(if d.is_empty() { n } else { format!("{d}\\{n}") })
}

/// On-demand detail for one process. `start` must match the process creation time (PID reuse guard);
/// otherwise the caller gets `None` (NOT_FOUND).
pub fn detail(pid: u32, start: f64, current_start: Option<f64>) -> Option<ProcessDetail> {
    let cur = current_start?;
    if (cur - start).abs() > 1.0 {
        return None;
    }
    let path = image_path(pid);
    let access = match (&path, open_limited(pid)) {
        (Some(_), _) => MetricStatus::Available,
        (None, Err(5)) => MetricStatus::PermissionDenied,
        _ => MetricStatus::Unavailable,
    };
    let (description, company, version) = path
        .as_deref()
        .map(version_strings)
        .unwrap_or((None, None, None));
    Some(ProcessDetail {
        pid,
        start,
        path: path.map(|p| s_security::redact::redact(&p)),
        description,
        company,
        version,
        owner: owner(pid).ok(),
        access,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_struct_layouts_match_x64() {
        assert_eq!(std::mem::size_of::<Sti>(), 80);
        assert_eq!(std::mem::size_of::<Spi>(), 256);
    }

    #[test]
    fn reads_this_process_and_respects_pid_identity() {
        let mut p = Procs::new(crate::win::cpu::logical_count());
        let rows = p.sample(8).unwrap();
        let me = std::process::id();
        let row = rows
            .iter()
            .find(|r| r.pid == me)
            .expect("own process listed");
        assert!(row.cpu.is_none(), "first sample warms up");
        assert!(row.working_set > 0.0 && row.start > 0.0);
        let rows = p.sample(8).unwrap();
        assert!(rows.iter().find(|r| r.pid == me).unwrap().cpu.is_some());
        // a detail request with a different start time (PID reuse) is refused
        assert!(detail(me, row.start + 10_000.0, Some(row.start)).is_none());
        let d = detail(me, row.start, Some(row.start)).unwrap();
        assert_eq!(d.access, MetricStatus::Available);
        assert!(
            !d.path.unwrap_or_default().to_lowercase().contains(
                &std::env::var("USERNAME")
                    .unwrap_or("§".into())
                    .to_lowercase()
            ) || std::env::var("USERPROFILE").is_err()
        );
    }
}

#[cfg(test)]
mod version_tests {
    use super::*;

    #[test]
    fn version_values_never_leave_the_buffer() {
        let data = [0x0042_0041u32, 0x0044_0043];
        let p = data.as_ptr() as *const u16;
        assert_eq!(words_in(&data, p, 2), Some(&[0x41u16, 0x42][..]));
        assert_eq!(words_in(&data, p, 4096).map(<[u16]>::len), Some(4), "cut");
        assert_eq!(words_in(&data, std::ptr::null(), 2), None);
        assert_eq!(
            words_in(&data, p.wrapping_add(4), 1),
            None,
            "one past the end"
        );
        assert_eq!(words_in(&data, p.wrapping_sub(1), 1), None);
        // a real system file still reads
        let sys = std::env::var("SystemRoot").unwrap() + r"/System32/notepad.exe";
        assert!(
            version_strings(&sys)
                .1
                .is_some_and(|c| c.contains("Microsoft"))
        );
    }
}
