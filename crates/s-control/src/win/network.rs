//! Network: adapters (IP Helper), connectivity (Network List Manager), Wi-Fi (Native Wifi: current connection,
//! available networks, connect with a *saved* profile, disconnect) and radios (WinRT `Windows.Devices.Radios`).
//! Since Windows 11 24H2 Wi-Fi names need the user's precise-location consent: S reports `permissionRequired` and
//! never changes privacy settings. No password is read, no packet is captured.
use super::{Com, wide};
use crate::error::CtlError;
use crate::model::*;
use std::ffi::c_void;
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind as WinRadioKind, RadioState};
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_BUFFER_OVERFLOW, HANDLE, WIN32_ERROR};
use windows::Win32::NetworkManagement::IpHelper::{
    GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses,
    IF_TYPE_ETHERNET_CSMACD, IF_TYPE_IEEE80211, IF_TYPE_PPP, IF_TYPE_PROP_VIRTUAL,
    IF_TYPE_SOFTWARE_LOOPBACK, IF_TYPE_TUNNEL, IF_TYPE_WWANPP, IF_TYPE_WWANPP2,
    IP_ADAPTER_ADDRESSES_LH,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::NetworkManagement::WiFi::{
    WLAN_AVAILABLE_NETWORK_CONNECTED, WLAN_AVAILABLE_NETWORK_HAS_PROFILE,
    WLAN_AVAILABLE_NETWORK_LIST, WLAN_CONNECTION_ATTRIBUTES, WLAN_CONNECTION_PARAMETERS,
    WLAN_INTERFACE_INFO_LIST, WlanCloseHandle, WlanConnect, WlanDisconnect, WlanEnumInterfaces,
    WlanFreeMemory, WlanGetAvailableNetworkList, WlanOpenHandle, WlanQueryInterface,
    dot11_BSS_type_any, wlan_connection_mode_profile, wlan_intf_opcode_current_connection,
};
use windows::Win32::Networking::NetworkListManager::{
    INetworkListManager, NLM_CONNECTIVITY_IPV4_INTERNET, NLM_CONNECTIVITY_IPV4_LOCALNETWORK,
    NLM_CONNECTIVITY_IPV6_INTERNET, NLM_CONNECTIVITY_IPV6_LOCALNETWORK, NetworkListManager,
};
use windows::Win32::Networking::WinSock::{AF_INET, AF_UNSPEC, SOCKADDR_IN};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::{GUID, PCWSTR};

fn adapters() -> Vec<Adapter> {
    let mut out = Vec::new();
    unsafe {
        let mut size: u32 = 16 * 1024;
        let mut buf: Vec<u8>;
        let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
        loop {
            buf = vec![0u8; size as usize];
            let r = GetAdaptersAddresses(
                AF_UNSPEC.0 as u32,
                flags,
                None,
                Some(buf.as_mut_ptr() as *mut _),
                &mut size,
            );
            if r == ERROR_BUFFER_OVERFLOW.0 && size < 1 << 22 {
                continue;
            }
            if r != 0 {
                return out;
            }
            break;
        }
        let mut p = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !p.is_null() {
            let a = &*p;
            p = a.Next;
            let kind = match a.IfType {
                IF_TYPE_IEEE80211 => AdapterKind::Wifi,
                IF_TYPE_ETHERNET_CSMACD => AdapterKind::Ethernet,
                IF_TYPE_WWANPP | IF_TYPE_WWANPP2 => AdapterKind::Cellular,
                IF_TYPE_PPP | IF_TYPE_TUNNEL | IF_TYPE_PROP_VIRTUAL => AdapterKind::Vpn,
                IF_TYPE_SOFTWARE_LOOPBACK => continue,
                _ => AdapterKind::Other,
            };
            let name = a.FriendlyName.to_string().unwrap_or_default();
            let mut ipv4 = Vec::new();
            let mut u = a.FirstUnicastAddress;
            while !u.is_null() {
                let ua = &*u;
                u = ua.Next;
                let sa = ua.Address.lpSockaddr;
                if !sa.is_null() && (*sa).sa_family == AF_INET {
                    let s = &*(sa as *const SOCKADDR_IN);
                    let b = s.sin_addr.S_un.S_un_b;
                    ipv4.push(format!("{}.{}.{}.{}", b.s_b1, b.s_b2, b.s_b3, b.s_b4));
                }
            }
            out.push(Adapter {
                id: format!("{:016x}", a.Luid.Value),
                name,
                kind,
                up: a.OperStatus == IfOperStatusUp,
                ipv4,
                speed: (a.TransmitLinkSpeed != u64::MAX && a.TransmitLinkSpeed > 0)
                    .then_some(a.TransmitLinkSpeed as f64),
            });
        }
    }
    out
}

fn connectivity() -> Connectivity {
    let _com = Com::mta();
    unsafe {
        let Ok(nlm) =
            CoCreateInstance::<_, INetworkListManager>(&NetworkListManager, None, CLSCTX_ALL)
        else {
            return Connectivity::Unknown;
        };
        match nlm.GetConnectivity() {
            Ok(c) => {
                if c.0 & (NLM_CONNECTIVITY_IPV4_INTERNET.0 | NLM_CONNECTIVITY_IPV6_INTERNET.0) != 0
                {
                    Connectivity::Internet
                } else if c.0
                    & (NLM_CONNECTIVITY_IPV4_LOCALNETWORK.0 | NLM_CONNECTIVITY_IPV6_LOCALNETWORK.0)
                    != 0
                {
                    Connectivity::Local
                } else {
                    Connectivity::None
                }
            }
            Err(_) => Connectivity::Unknown,
        }
    }
}

/// Memory returned by a Native Wifi call (non-null by type), freed once with `WlanFreeMemory`.
struct WlanMem<T>(std::ptr::NonNull<T>);
impl<T> WlanMem<T> {
    /// SAFETY (caller): `p` was written by a successful Wlan* call that allocates with WlanFreeMemory semantics.
    unsafe fn new(p: *mut T) -> Option<Self> {
        std::ptr::NonNull::new(p).map(WlanMem)
    }
    fn get(&self) -> &T {
        // SAFETY: non-null, allocated and initialised by the WLAN API, valid until Drop
        unsafe { self.0.as_ref() }
    }
}
impl<T> Drop for WlanMem<T> {
    fn drop(&mut self) {
        // SAFETY: allocated by the WLAN API, freed exactly once here
        unsafe { WlanFreeMemory(self.0.as_ptr() as *const c_void) };
    }
}

struct Wlan(HANDLE);
impl Wlan {
    fn open() -> Option<Wlan> {
        let mut neg = 0u32;
        let mut h = HANDLE::default();
        (unsafe { WlanOpenHandle(2, None, &mut neg, &mut h) } == 0).then_some(Wlan(h))
    }
    /// First Wi-Fi interface GUID.
    fn iface(&self) -> Option<GUID> {
        unsafe {
            let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
            if WlanEnumInterfaces(self.0, None, &mut list) != 0 {
                return None;
            }
            let m = WlanMem::new(list)?;
            let l = m.get();
            (l.dwNumberOfItems > 0).then(|| l.InterfaceInfo[0].InterfaceGuid)
        }
    }
}
impl Drop for Wlan {
    fn drop(&mut self) {
        unsafe {
            WlanCloseHandle(self.0, None);
        }
    }
}

fn ssid_text(s: &windows::Win32::NetworkManagement::WiFi::DOT11_SSID) -> String {
    let n = (s.uSSIDLength as usize).min(32);
    String::from_utf8_lossy(&s.ucSSID[..n]).into_owned()
}

fn wifi() -> Wifi {
    let none = |avail, reason: &str| Wifi {
        avail,
        reason: Some(reason.into()),
        connected: None,
        signal: None,
        networks: Vec::new(),
    };
    let Some(w) = Wlan::open() else {
        return none(Avail::Unsupported, "ctl.r.noWlanService");
    };
    let Some(g) = w.iface() else {
        return none(Avail::Unsupported, "ctl.r.noWifiAdapter");
    };
    let mut out = Wifi {
        avail: Avail::Available,
        reason: None,
        connected: None,
        signal: None,
        networks: Vec::new(),
    };
    unsafe {
        let mut size = 0u32;
        let mut data: *mut c_void = std::ptr::null_mut();
        let r = WlanQueryInterface(
            w.0,
            &g,
            wlan_intf_opcode_current_connection,
            None,
            &mut size,
            &mut data,
            None,
        );
        let conn = if r == 0 {
            WlanMem::new(data as *mut WLAN_CONNECTION_ATTRIBUTES)
        } else {
            None
        };
        if let Some(m) = conn {
            let c = m.get();
            if c.isState.0 == 1 {
                out.connected = Some(ssid_text(&c.wlanAssociationAttributes.dot11Ssid));
                out.signal = Some(c.wlanAssociationAttributes.wlanSignalQuality.min(100) as u8);
            }
        } else if WIN32_ERROR(r) == ERROR_ACCESS_DENIED {
            return none(Avail::PermissionRequired, "ctl.r.wifiLocation");
        }
        let mut list: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
        let r = WlanGetAvailableNetworkList(w.0, &g, 0, None, &mut list);
        if WIN32_ERROR(r) == ERROR_ACCESS_DENIED {
            return none(Avail::PermissionRequired, "ctl.r.wifiLocation");
        }
        if let Some(m) = (r == 0).then(|| WlanMem::new(list)).flatten() {
            let l = m.get();
            // API contract: `Network` holds `dwNumberOfItems` contiguous entries (declared `Network[1]`)
            let items = std::slice::from_raw_parts(l.Network.as_ptr(), l.dwNumberOfItems as usize);
            for n in items {
                let ssid = ssid_text(&n.dot11Ssid);
                if ssid.is_empty() {
                    continue;
                }
                let known = n.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0;
                let connected = n.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0;
                if let Some(x) = out.networks.iter_mut().find(|x| x.ssid == ssid) {
                    x.known |= known;
                    x.connected |= connected;
                    x.signal = x.signal.max(n.wlanSignalQuality.min(100) as u8);
                    continue;
                }
                out.networks.push(WifiNet {
                    ssid,
                    signal: n.wlanSignalQuality.min(100) as u8,
                    secured: n.bSecurityEnabled.as_bool(),
                    known,
                    connected,
                });
            }
            drop(m);
            out.networks
                .sort_by(|a, b| b.connected.cmp(&a.connected).then(b.signal.cmp(&a.signal)));
            out.networks.truncate(30);
        }
    }
    out
}

pub fn wifi_connect(ssid: &str) -> Result<(), CtlError> {
    let w = Wlan::open().ok_or(CtlError::Unsupported("ctl.r.noWlanService".into()))?;
    let g = w
        .iface()
        .ok_or(CtlError::Unsupported("ctl.r.noWifiAdapter".into()))?;
    // a saved profile carries the credentials; S never handles a password
    let profile = wide(ssid);
    let p = WLAN_CONNECTION_PARAMETERS {
        wlanConnectionMode: wlan_connection_mode_profile,
        strProfile: PCWSTR(profile.as_ptr()),
        pDot11Ssid: std::ptr::null_mut(),
        pDesiredBssidList: std::ptr::null_mut(),
        dot11BssType: dot11_BSS_type_any,
        dwFlags: 0,
    };
    let r = unsafe { WlanConnect(w.0, &g, &p, None) };
    match WIN32_ERROR(r) {
        e if e.0 == 0 => Ok(()),
        ERROR_ACCESS_DENIED => Err(CtlError::PermissionRequired("ctl.r.wifiLocation".into())),
        _ => Err(CtlError::Failed("ctl.r.wifiFailed".into())),
    }
}

pub fn wifi_disconnect() -> Result<(), CtlError> {
    let w = Wlan::open().ok_or(CtlError::Unsupported("ctl.r.noWlanService".into()))?;
    let g = w
        .iface()
        .ok_or(CtlError::Unsupported("ctl.r.noWifiAdapter".into()))?;
    if unsafe { WlanDisconnect(w.0, &g, None) } == 0 {
        Ok(())
    } else {
        Err(CtlError::Failed("ctl.r.wifiFailed".into()))
    }
}

// ── radios (WinRT) ──

fn win_radios() -> Option<Vec<Radio>> {
    let list = Radio::GetRadiosAsync().ok()?.join().ok()?;
    Some(list.into_iter().collect())
}

fn radio_kind(r: &Radio) -> Option<RadioKind> {
    match r.Kind().ok()? {
        WinRadioKind::WiFi => Some(RadioKind::Wifi),
        WinRadioKind::Bluetooth => Some(RadioKind::Bluetooth),
        _ => None,
    }
}

fn access() -> RadioAccessStatus {
    Radio::RequestAccessAsync()
        .and_then(|op| op.join())
        .unwrap_or(RadioAccessStatus::Unspecified)
}

fn radios() -> Vec<Radio_> {
    let Some(list) = win_radios() else {
        return Vec::new();
    };
    let acc = access();
    let mut out: Vec<Radio_> = Vec::new();
    for r in list {
        let Some(kind) = radio_kind(&r) else { continue };
        if out.iter().any(|x| x.kind == kind) {
            continue;
        }
        let state = r.State().ok();
        let on = match state {
            Some(RadioState::On) => Some(true),
            Some(RadioState::Off) => Some(false),
            _ => None,
        };
        let (avail, reason) = match state {
            Some(RadioState::Disabled) => {
                (Avail::Unavailable, Some("ctl.r.radioDisabled".to_string()))
            }
            _ => (Avail::Available, None),
        };
        let controllable = acc == RadioAccessStatus::Allowed && avail == Avail::Available;
        out.push(Radio_ {
            kind,
            avail,
            on,
            controllable,
            reason: reason.or_else(|| (!controllable).then(|| "ctl.r.radioDenied".to_string())),
        });
    }
    out
}

type Radio_ = crate::model::Radio;

pub fn set_radio(kind: RadioKind, on: bool) -> Result<Option<bool>, CtlError> {
    if access() != RadioAccessStatus::Allowed {
        return Err(CtlError::Unsupported("ctl.r.radioDenied".into()));
    }
    let list = win_radios().ok_or(CtlError::Unsupported("ctl.r.noRadio".into()))?;
    let r = list
        .into_iter()
        .find(|r| radio_kind(r) == Some(kind))
        .ok_or(CtlError::NotFound)?;
    let st = r
        .SetStateAsync(if on { RadioState::On } else { RadioState::Off })
        .and_then(|op| op.join())
        .map_err(|_| CtlError::Failed("ctl.r.radioFailed".into()))?;
    if st != RadioAccessStatus::Allowed {
        return Err(CtlError::Unsupported("ctl.r.radioDenied".into()));
    }
    // hardware switches or policy may override an allowed request: read it back
    std::thread::sleep(std::time::Duration::from_millis(400));
    Ok(match r.State() {
        Ok(RadioState::On) => Some(true),
        Ok(RadioState::Off) => Some(false),
        _ => None,
    })
}

pub fn network() -> Network {
    Network {
        connectivity: connectivity(),
        adapters: adapters(),
        wifi: wifi(),
        radios: radios(),
    }
}
