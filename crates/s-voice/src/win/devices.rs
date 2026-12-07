//! Capture endpoints (names only — no stream is opened) and Windows' microphone privacy switches (registry, read
//! only). S never changes these settings; when access is off it says so and links to Windows Settings.
use super::Com;
use serde::Serialize;
use specta::Type;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture,
    eCommunications, eConsole,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Mic {
    pub id: String,
    pub name: String,
    /// Windows' default capture device (console role)
    pub default: bool,
    /// default communications device
    pub communications: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Permission {
    Allowed,
    /// "Microphone access" is off for this device (all apps)
    DeniedBySystem,
    /// "Let apps access your microphone" is off for this user
    DeniedForUser,
    /// "Let desktop apps access your microphone" is off
    DeniedForDesktopApps,
    /// the switches could not be read; the real answer comes when a stream opens
    Unknown,
}

fn id_of(d: &IMMDevice) -> Option<String> {
    // SAFETY: GetId returns a CoTaskMem string that is freed once here
    unsafe {
        let p = d.GetId().ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

fn name_of(d: &IMMDevice) -> String {
    // SAFETY: property store read; the PROPVARIANT string is CoTaskMem and freed here
    unsafe {
        let Ok(store) = d.OpenPropertyStore(STGM_READ) else {
            return String::new();
        };
        let Ok(v) = store.GetValue(&PKEY_Device_FriendlyName) else {
            return String::new();
        };
        let Ok(p) = PropVariantToStringAlloc(&v) else {
            return String::new();
        };
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const _));
        s.chars().filter(|c| !c.is_control()).take(80).collect()
    }
}

/// Active capture endpoints.
pub fn list() -> Vec<Mic> {
    let _com = Com::mta();
    let mut v = Vec::new();
    // SAFETY: COM enumeration of audio endpoints on this thread
    unsafe {
        let Ok(en): windows_core::Result<IMMDeviceEnumerator> =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return v;
        };
        let def = en
            .GetDefaultAudioEndpoint(eCapture, eConsole)
            .ok()
            .and_then(|d| id_of(&d));
        let comm = en
            .GetDefaultAudioEndpoint(eCapture, eCommunications)
            .ok()
            .and_then(|d| id_of(&d));
        if let Ok(c) = en.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) {
            let n = c.GetCount().unwrap_or(0).min(32);
            for i in 0..n {
                if let Ok(d) = c.Item(i) {
                    let Some(id) = id_of(&d) else { continue };
                    v.push(Mic {
                        default: def.as_deref() == Some(id.as_str()),
                        communications: comm.as_deref() == Some(id.as_str()),
                        name: name_of(&d),
                        id,
                    });
                }
            }
        }
    }
    v
}

const STORE: &str =
    r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";

fn value(root: &windows_registry::Key, path: &str) -> Option<String> {
    root.open(path).ok()?.get_string("Value").ok()
}

/// Windows' microphone privacy switches as they apply to a desktop (unpackaged) app like S.
pub fn permission() -> Permission {
    let denied = |v: Option<String>| v.as_deref().is_some_and(|x| x.eq_ignore_ascii_case("Deny"));
    if denied(value(windows_registry::LOCAL_MACHINE, STORE)) {
        return Permission::DeniedBySystem;
    }
    let user = value(windows_registry::CURRENT_USER, STORE);
    if denied(user.clone()) {
        return Permission::DeniedForUser;
    }
    let desktop = value(
        windows_registry::CURRENT_USER,
        &format!(r"{STORE}\NonPackaged"),
    );
    if denied(desktop.clone()) {
        return Permission::DeniedForDesktopApps;
    }
    if user.is_none() && desktop.is_none() {
        return Permission::Unknown;
    }
    Permission::Allowed
}
