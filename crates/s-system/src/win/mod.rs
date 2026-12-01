//! Windows collectors. Everything here is read-only and runs on S's own sampler threads, never on the UI thread.
//! No WMI, no PowerShell, no elevation: PDH (English counter paths, so Turkish Windows works), documented
//! Win32 calls, NtQuerySystemInformation, IP Helper, SCM, DXGI, SMBIOS, storage IOCTLs on handles opened with
//! zero access rights, NVML from System32 and the local Docker engine pipe.
pub mod cpu;
pub mod disk;
pub mod docker_pipe;
pub mod gpu;
pub mod memory;
pub mod net;
pub mod nvml;
pub mod pdh;
pub mod ports;
pub mod procs;
pub mod services;
pub mod smbios;
pub mod wsl;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn from_wide(buf: &[u16]) -> String {
    let n = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..n])
}

/// Read a NUL-terminated wide string from a raw pointer (bounded).
///
/// # Safety
/// `p` must be null or point to a NUL-terminated UTF-16 string inside a live buffer.
pub unsafe fn pwstr(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut n = 0usize;
    while n < 4096 && unsafe { *p.add(n) } != 0 {
        n += 1;
    }
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, n) })
}

/// Win32 error code → (status, reason key). Raw OS text never leaves the engine.
pub fn classify(code: u32) -> (s_core::MetricStatus, &'static str) {
    use s_core::MetricStatus as M;
    match code {
        5 => (M::PermissionDenied, "sys.reason.permissionDenied"),
        1 | 50 | 87 | 1117 => (M::Unsupported, "sys.reason.unsupported"),
        2 | 3 | 21 | 1167 => (M::Unavailable, "sys.reason.deviceUnavailable"),
        _ => (M::Error, "sys.reason.osError"),
    }
}

/// HRESULT/`windows::core::Error` → Win32 code when it wraps one.
pub fn win32_code(e: &windows::core::Error) -> u32 {
    let h = e.code().0 as u32;
    if h & 0xFFFF_0000 == 0x8007_0000 {
        h & 0xFFFF
    } else {
        h
    }
}
