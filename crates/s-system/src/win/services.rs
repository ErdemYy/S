//! Windows services, READ_ONLY: SCM is opened with SC_MANAGER_ENUMERATE_SERVICE only; start type and binary
//! location come from the service's registry key (read). No start/stop/configure handle is ever requested.
use crate::model::SvcRow;
use s_core::MetricStatus;
use windows::Win32::System::Services::{
    CloseServiceHandle, ENUM_SERVICE_STATE, ENUM_SERVICE_STATUS_PROCESSW, ENUM_SERVICE_TYPE,
    EnumServicesStatusExW, OpenSCManagerW, SC_ENUM_PROCESS_INFO,
};
use windows::core::PCWSTR;

const SC_MANAGER_ENUMERATE_SERVICE: u32 = 0x0004;
const SERVICE_WIN32: u32 = 0x30;
const SERVICE_STATE_ALL: u32 = 0x3;

pub fn state_name(s: u32) -> &'static str {
    match s {
        1 => "stopped",
        2 => "startPending",
        3 => "stopPending",
        4 => "running",
        5 => "continuePending",
        6 => "pausePending",
        7 => "paused",
        _ => "other",
    }
}

pub fn start_name(start: Option<u32>, delayed: bool) -> &'static str {
    match start {
        Some(0) => "boot",
        Some(1) => "system",
        Some(2) if delayed => "autoDelayed",
        Some(2) => "auto",
        Some(3) => "manual",
        Some(4) => "disabled",
        _ => "unknown",
    }
}

pub fn kind_name(t: u32) -> &'static str {
    if t & 0x40 != 0 {
        "user"
    } else if t & 0x10 != 0 {
        "own"
    } else if t & 0x20 != 0 {
        "shared"
    } else {
        "other"
    }
}

/// windows = binary under the Windows directory; application = elsewhere; unknown = no readable path.
pub fn category(image: Option<&str>) -> &'static str {
    let Some(p) = image else { return "unknown" };
    let l = p.to_ascii_lowercase();
    let l = l.trim_start_matches('"');
    if l.starts_with("%systemroot%")
        || l.starts_with("%windir%")
        || l.starts_with(r"c:\windows\")
        || l.starts_with(r"\systemroot\")
        || l.starts_with("system32\\")
    {
        "windows"
    } else {
        "application"
    }
}

fn reg_info(name: &str) -> (Option<u32>, bool, Option<String>) {
    let base = r"SYSTEM\CurrentControlSet\Services\";
    let key = windows_registry::LOCAL_MACHINE
        .open(format!("{base}{name}"))
        .or_else(|_| {
            // per-user service instance "Name_1a2b3" → template key "Name"
            match name.rsplit_once('_') {
                Some((tpl, _)) => windows_registry::LOCAL_MACHINE.open(format!("{base}{tpl}")),
                None => Err(windows::core::Error::empty()),
            }
        });
    let Ok(k) = key else {
        return (None, false, None);
    };
    let start = k.get_u32("Start").ok();
    let delayed = k
        .get_u32("DelayedAutostart")
        .map(|v| v == 1)
        .unwrap_or(false);
    let image = k.get_string("ImagePath").ok();
    (start, delayed, image)
}

pub fn list() -> Result<Vec<SvcRow>, (MetricStatus, &'static str)> {
    let scm =
        unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_ENUMERATE_SERVICE) }
            .map_err(|e| super::classify(super::win32_code(&e)))?;
    let mut need = 0u32;
    let mut count = 0u32;
    let _ = unsafe {
        EnumServicesStatusExW(
            scm,
            SC_ENUM_PROCESS_INFO,
            ENUM_SERVICE_TYPE(SERVICE_WIN32),
            ENUM_SERVICE_STATE(SERVICE_STATE_ALL),
            None,
            &mut need,
            &mut count,
            None,
            PCWSTR::null(),
        )
    };
    let mut rows = Vec::new();
    if need > 0 && need < 8 * 1024 * 1024 {
        let mut buf = vec![0u64; (need as usize + 4096).div_ceil(8)];
        let bytes =
            unsafe { std::slice::from_raw_parts_mut(buf.as_mut_ptr() as *mut u8, buf.len() * 8) };
        let r = unsafe {
            EnumServicesStatusExW(
                scm,
                SC_ENUM_PROCESS_INFO,
                ENUM_SERVICE_TYPE(SERVICE_WIN32),
                ENUM_SERVICE_STATE(SERVICE_STATE_ALL),
                Some(bytes),
                &mut need,
                &mut count,
                None,
                PCWSTR::null(),
            )
        };
        if r.is_ok() {
            let items = unsafe {
                std::slice::from_raw_parts(
                    buf.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW,
                    count as usize,
                )
            };
            for it in items {
                let name = unsafe { super::pwstr(it.lpServiceName.0) };
                let display = unsafe { super::pwstr(it.lpDisplayName.0) };
                let st = &it.ServiceStatusProcess;
                let (start, delayed, image) = reg_info(&name);
                rows.push(SvcRow {
                    state: state_name(st.dwCurrentState.0).into(),
                    start: start_name(start, delayed).into(),
                    pid: (st.dwProcessId != 0).then_some(st.dwProcessId),
                    kind: kind_name(st.dwServiceType.0).into(),
                    category: category(image.as_deref()).into(),
                    name,
                    display,
                });
            }
        }
    }
    unsafe {
        let _ = CloseServiceHandle(scm);
    }
    if rows.is_empty() {
        return Err((MetricStatus::Error, "sys.reason.osError"));
    }
    rows.sort_by_key(|r| r.display.to_lowercase());
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifications() {
        assert_eq!(start_name(Some(2), true), "autoDelayed");
        assert_eq!(start_name(None, false), "unknown");
        assert_eq!(kind_name(0x60), "user");
        assert_eq!(kind_name(0x20), "shared");
        assert_eq!(
            category(Some(r"%SystemRoot%\system32\svchost.exe -k netsvcs")),
            "windows"
        );
        assert_eq!(
            category(Some(
                r#""C:\Program Files\Docker\Docker\com.docker.service""#
            )),
            "application"
        );
        assert_eq!(category(None), "unknown");
        assert_eq!(state_name(4), "running");
    }

    #[test]
    fn lists_real_services_read_only() {
        let rows = list().expect("SCM enumerate is allowed for standard users");
        assert!(rows.len() > 20);
        assert!(rows.iter().any(|r| r.state == "running" && r.pid.is_some()));
    }
}
