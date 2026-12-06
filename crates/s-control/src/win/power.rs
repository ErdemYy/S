//! Power: plans (PowrProf), capabilities, lock, sleep / hibernate, and shutdown / restart through Windows' own
//! timer (`InitiateShutdownW` without any force flag — applications may still block for unsaved work; Windows shows
//! its own notice; `AbortSystemShutdownW` cancels during the grace period). `SE_SHUTDOWN_NAME` is held by every
//! interactive user; S only enables it in its own token (no elevation).
use super::{from_wide, wide};
use crate::error::CtlError;
use crate::model::*;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LUID, LocalFree};
use windows::Win32::Security::{
    AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED,
    SE_SHUTDOWN_NAME, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows::Win32::System::Power::{
    ACCESS_SCHEME, GetPwrCapabilities, PowerEnumerate, PowerGetActiveScheme, PowerReadFriendlyName,
    PowerSetActiveScheme, SYSTEM_POWER_CAPABILITIES, SetSuspendState,
};
use windows::Win32::System::Shutdown::{
    AbortSystemShutdownW, InitiateShutdownW, LockWorkStation, SHTDN_REASON_FLAG_PLANNED,
    SHTDN_REASON_MAJOR_OTHER, SHTDN_REASON_MINOR_OTHER, SHUTDOWN_FLAGS, SHUTDOWN_POWEROFF,
    SHUTDOWN_RESTART,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::{GUID, PCWSTR};

fn guid_text(g: &GUID) -> String {
    format!("{g:?}")
        .trim_matches(|c| c == '{' || c == '}')
        .to_ascii_lowercase()
}

fn parse_guid(s: &str) -> Option<GUID> {
    let h: String = s.chars().filter(|c| *c != '-').collect();
    u128::from_str_radix(&h, 16)
        .ok()
        .filter(|_| h.len() == 32)
        .map(GUID::from_u128)
}

pub fn power() -> Power {
    let mut plans = Vec::new();
    let mut plans_avail = Avail::Available;
    unsafe {
        let active = {
            let mut p: *mut GUID = std::ptr::null_mut();
            if PowerGetActiveScheme(None, &mut p).is_ok() {
                // SAFETY: on success PowerGetActiveScheme writes a LocalAlloc'd GUID (non-null checked by NonNull);
                // it is copied out and freed exactly once
                std::ptr::NonNull::new(p).map(|nn| {
                    let g = nn.read();
                    let _ = LocalFree(Some(HLOCAL(nn.as_ptr() as *mut _)));
                    g
                })
            } else {
                None
            }
        };
        for i in 0..32u32 {
            let mut g = GUID::zeroed();
            let mut size = std::mem::size_of::<GUID>() as u32;
            if PowerEnumerate(
                None,
                None,
                None,
                ACCESS_SCHEME,
                i,
                Some(&mut g as *mut GUID as *mut u8),
                &mut size,
            )
            .is_err()
            {
                break;
            }
            let mut n = 0u32;
            let _ = PowerReadFriendlyName(None, Some(&g), None, None, None, &mut n);
            let mut buf = vec![0u8; n.max(2) as usize];
            let name = if PowerReadFriendlyName(
                None,
                Some(&g),
                None,
                None,
                Some(buf.as_mut_ptr()),
                &mut n,
            )
            .is_ok()
            {
                let w: Vec<u16> = buf
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|c| u16::from_le_bytes(*c))
                    .collect();
                from_wide(&w)
            } else {
                String::new()
            };
            plans.push(PowerPlan {
                id: guid_text(&g),
                name,
                active: active == Some(g),
            });
        }
        if plans.is_empty() {
            plans_avail = Avail::Unavailable;
        }
    }
    let mut caps = SYSTEM_POWER_CAPABILITIES::default();
    let ok = unsafe { GetPwrCapabilities(&mut caps) };
    Power {
        plans,
        plans_avail,
        can_sleep: ok && (caps.SystemS3 || caps.AoAc || caps.SystemS1),
        can_hibernate: ok && caps.SystemS4 && caps.HiberFilePresent,
        pending: None,
    }
}

pub fn set_plan(id: &str) -> Result<(), CtlError> {
    let g = parse_guid(id).ok_or(CtlError::Invalid("plan".into()))?;
    let r = unsafe { PowerSetActiveScheme(None, Some(&g)) };
    if r.is_ok() {
        Ok(())
    } else {
        Err(CtlError::Failed("ctl.r.planFailed".into()))
    }
}

pub fn lock() -> Result<(), CtlError> {
    unsafe { LockWorkStation() }.map_err(|_| CtlError::Failed("ctl.r.lockFailed".into()))
}

/// Enable SE_SHUTDOWN_NAME in S's own process token (the user already holds it).
fn shutdown_privilege() -> Result<(), CtlError> {
    unsafe {
        let mut tok = HANDLE::default();
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut tok,
        )
        .map_err(|_| CtlError::Failed("ctl.r.privilege".into()))?;
        let mut luid = LUID::default();
        let r = LookupPrivilegeValueW(PCWSTR::null(), SE_SHUTDOWN_NAME, &mut luid).and_then(|_| {
            let tp = TOKEN_PRIVILEGES {
                PrivilegeCount: 1,
                Privileges: [LUID_AND_ATTRIBUTES {
                    Luid: luid,
                    Attributes: SE_PRIVILEGE_ENABLED,
                }],
            };
            AdjustTokenPrivileges(tok, false, Some(&tp), 0, None, None)
        });
        let _ = CloseHandle(tok);
        r.map_err(|_| CtlError::Failed("ctl.r.privilege".into()))
    }
}

pub fn suspend(hibernate: bool) -> Result<(), CtlError> {
    shutdown_privilege()?;
    // force = FALSE: applications and drivers may veto (no data loss is forced)
    if unsafe { SetSuspendState(hibernate, false, false) } {
        Ok(())
    } else {
        Err(CtlError::Failed("ctl.r.suspendFailed".into()))
    }
}

pub fn shutdown(restart: bool, grace_s: u32) -> Result<(), CtlError> {
    shutdown_privilege()?;
    let flags: SHUTDOWN_FLAGS = if restart {
        SHUTDOWN_RESTART
    } else {
        SHUTDOWN_POWEROFF
    };
    let msg = wide("S");
    let r = unsafe {
        InitiateShutdownW(
            PCWSTR::null(),
            PCWSTR(msg.as_ptr()),
            grace_s,
            flags,
            SHTDN_REASON_MAJOR_OTHER | SHTDN_REASON_MINOR_OTHER | SHTDN_REASON_FLAG_PLANNED,
        )
    };
    if r == 0 {
        Ok(())
    } else {
        Err(CtlError::Failed("ctl.r.shutdownFailed".into()))
    }
}

pub fn abort() -> Result<(), CtlError> {
    shutdown_privilege()?;
    unsafe { AbortSystemShutdownW(PCWSTR::null()) }.map_err(|_| CtlError::NotFound)
}
