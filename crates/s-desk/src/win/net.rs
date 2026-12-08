//! Windows' own connectivity notifications (`NotifyNetworkConnectivityHintChange`): event driven, no polling, no probe
//! traffic, read only. S learns only "internet access came / went", never which network or address.
use super::lock;
use crate::model::{DeskEvent, Sink};
use std::sync::Mutex;
use windows::Win32::Foundation::{ERROR_SUCCESS, HANDLE};
use windows::Win32::NetworkManagement::IpHelper::{
    CancelMibChangeNotify2, NotifyNetworkConnectivityHintChange,
};
use windows::Win32::Networking::WinSock::*;

/// `None` = Windows does not say (unknown / hidden): never taken for "offline".
fn online(level: NL_NETWORK_CONNECTIVITY_LEVEL_HINT) -> Option<bool> {
    #[allow(non_upper_case_globals)]
    match level {
        NetworkConnectivityLevelHintInternetAccess
        | NetworkConnectivityLevelHintConstrainedInternetAccess => Some(true),
        NetworkConnectivityLevelHintNone | NetworkConnectivityLevelHintLocalAccess => Some(false),
        _ => None,
    }
}

/// The change to report. The first known state is only the starting point, not an event.
fn change(last: &mut Option<bool>, now: Option<bool>) -> Option<bool> {
    let now = now?;
    let before = last.replace(now);
    before.filter(|b| *b != now).map(|_| now)
}

struct Ctx {
    sink: Sink,
    last: Mutex<Option<bool>>,
}

pub struct Net {
    handle: isize,
    ctx: *mut Ctx,
}
// SAFETY: `ctx` is only read by the callback (its contents are Sync) and freed once in `drop`, after the cancel
unsafe impl Send for Net {}

unsafe extern "system" fn on_change(
    ctx: *const core::ffi::c_void,
    hint: NL_NETWORK_CONNECTIVITY_HINT,
) {
    // SAFETY: `ctx` is the box of a live `Net`: it is freed only after CancelMibChangeNotify2 returned
    let c = unsafe { &*(ctx as *const Ctx) };
    let ev = change(&mut lock(&c.last), online(hint.ConnectivityLevel));
    if let Some(online) = ev {
        (c.sink)(DeskEvent::Network { online });
    }
}

impl Net {
    pub fn start(sink: Sink) -> Option<Net> {
        let ctx = Box::into_raw(Box::new(Ctx {
            sink,
            last: Mutex::new(None),
        }));
        let mut h = HANDLE::default();
        // SAFETY: the callback and its context outlive the registration (see `drop`)
        let r = unsafe {
            NotifyNetworkConnectivityHintChange(
                Some(on_change),
                Some(ctx as *const _),
                true,
                &mut h,
            )
        };
        if r != ERROR_SUCCESS {
            // SAFETY: not registered, so nothing else holds the box
            drop(unsafe { Box::from_raw(ctx) });
            return None;
        }
        Some(Net {
            handle: h.0 as isize,
            ctx,
        })
    }
}

impl Drop for Net {
    fn drop(&mut self) {
        // SAFETY: cancelling waits for running callbacks; afterwards the box has no other user. If Windows refused the
        // cancel, the small box is left alone rather than freed under a live callback.
        unsafe {
            if CancelMibChangeNotify2(HANDLE(self.handle as *mut _)) == ERROR_SUCCESS {
                drop(Box::from_raw(self.ctx));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn only_real_transitions_are_events() {
        let mut last = None;
        assert_eq!(change(&mut last, None), None);
        assert_eq!(change(&mut last, Some(true)), None, "starting point");
        assert_eq!(change(&mut last, Some(true)), None);
        assert_eq!(change(&mut last, None), None, "unknown is not offline");
        assert_eq!(change(&mut last, Some(false)), Some(false));
        assert_eq!(change(&mut last, Some(true)), Some(true));
        assert_eq!(online(NetworkConnectivityLevelHintHidden), None);
        assert_eq!(online(NetworkConnectivityLevelHintLocalAccess), Some(false));
    }

    #[test]
    fn windows_accepts_the_registration_and_releases_it() {
        for _ in 0..3 {
            let n = Net::start(Arc::new(|_| {})).expect("registered");
            drop(n);
        }
    }
}
