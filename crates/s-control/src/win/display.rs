//! Displays: inventory (Connecting and Configuring Displays API + GDI display settings), brightness (WMI for the
//! built-in panel, DDC/CI Monitor Configuration API for external monitors) and reversible mode / orientation /
//! topology changes. Mode changes are dynamic only (no `CDS_UPDATEREGISTRY`): a reboot always restores the saved
//! configuration, and the engine reverts automatically after 15 s unless the user keeps the change.
use super::{Com, from_wide, wide};
use crate::action::Action;
use crate::error::CtlError;
use crate::model::*;
use windows::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
    DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED,
    DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME,
    DestroyPhysicalMonitors, DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes,
    GetMonitorBrightness, GetMonitorCapabilities, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, PHYSICAL_MONITOR, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
    SDC_ALLOW_CHANGES, SDC_APPLY, SDC_SAVE_TO_DATABASE, SDC_TOPOLOGY_CLONE, SDC_TOPOLOGY_EXTEND,
    SDC_TOPOLOGY_EXTERNAL, SDC_TOPOLOGY_INTERNAL, SDC_USE_SUPPLIED_DISPLAY_CONFIG,
    SetDisplayConfig, SetMonitorBrightness,
};
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    CDS_TEST, CDS_TYPE, ChangeDisplaySettingsExW, DEVMODE_DISPLAY_ORIENTATION, DEVMODEW,
    DISP_CHANGE_SUCCESSFUL, DM_DISPLAYFREQUENCY, DM_DISPLAYORIENTATION, DM_PELSHEIGHT,
    DM_PELSWIDTH, DMDO_90, DMDO_180, DMDO_270, DMDO_DEFAULT, ENUM_CURRENT_SETTINGS,
    ENUM_DISPLAY_SETTINGS_FLAGS, ENUM_DISPLAY_SETTINGS_MODE, EnumDisplayMonitors,
    EnumDisplaySettingsExW, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, CoSetProxyBlanket, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL,
    RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
use windows::Win32::System::Variant::{
    VARIANT, VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_UI1, VT_UI4, VariantClear,
    VariantToStringAlloc, VariantToUInt32,
};
use windows::Win32::System::Wmi::{
    IWbemClassObject, IWbemLocator, IWbemServices, WBEM_FLAG_FORWARD_ONLY,
    WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_INFINITE, WbemLocator,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::core::{BOOL, BSTR, PCWSTR};

const MAX_MODES: usize = 40;

struct Gdi {
    key: String,
    hmon: HMONITOR,
    primary: bool,
}

fn gdi_monitors() -> Vec<Gdi> {
    unsafe extern "system" fn cb(h: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        let v = unsafe { &mut *(l.0 as *mut Vec<Gdi>) };
        let mut mi = MONITORINFOEXW::default();
        mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if unsafe { GetMonitorInfoW(h, &mut mi as *mut _ as *mut _) }.as_bool() {
            v.push(Gdi {
                key: from_wide(&mi.szDevice),
                hmon: h,
                primary: mi.monitorInfo.dwFlags & 1 == 1,
            });
        }
        true.into()
    }
    let mut v: Vec<Gdi> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut v as *mut _ as isize));
    }
    v
}

/// (GDI name → (friendly name, internal)) from the active display configuration.
fn config_names() -> Vec<(String, Option<String>, bool)> {
    let mut out = Vec::new();
    unsafe {
        let (mut np, mut nm) = (0u32, 0u32);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm).is_err() {
            return out;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
        if QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut np,
            paths.as_mut_ptr(),
            &mut nm,
            modes.as_mut_ptr(),
            None,
        )
        .is_err()
        {
            return out;
        }
        paths.truncate(np as usize);
        for p in &paths {
            let mut src = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            src.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            src.header.size = std::mem::size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
            src.header.adapterId = p.sourceInfo.adapterId;
            src.header.id = p.sourceInfo.id;
            if DisplayConfigGetDeviceInfo(&mut src.header) != 0 {
                continue;
            }
            let mut tgt = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            tgt.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            tgt.header.size = std::mem::size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
            tgt.header.adapterId = p.targetInfo.adapterId;
            tgt.header.id = p.targetInfo.id;
            let (name, internal) = if DisplayConfigGetDeviceInfo(&mut tgt.header) == 0 {
                let n = from_wide(&tgt.monitorFriendlyDeviceName);
                let t = tgt.outputTechnology;
                (
                    (!n.is_empty()).then_some(n),
                    t == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL
                        || t == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED
                        || t == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED,
                )
            } else {
                (None, false)
            };
            out.push((from_wide(&src.viewGdiDeviceName), name, internal));
        }
    }
    out
}

fn devmode(key: &str, n: ENUM_DISPLAY_SETTINGS_MODE) -> Option<DEVMODEW> {
    let w = wide(key);
    let mut dm = DEVMODEW {
        dmSize: std::mem::size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    unsafe {
        EnumDisplaySettingsExW(
            PCWSTR(w.as_ptr()),
            n,
            &mut dm,
            ENUM_DISPLAY_SETTINGS_FLAGS(0),
        )
    }
    .as_bool()
    .then_some(dm)
}

fn orientation_of(dm: &DEVMODEW) -> Orientation {
    match unsafe { dm.Anonymous1.Anonymous2.dmDisplayOrientation } {
        DMDO_90 => Orientation::Portrait,
        DMDO_180 => Orientation::LandscapeFlipped,
        DMDO_270 => Orientation::PortraitFlipped,
        _ => Orientation::Landscape,
    }
}

fn modes_of(key: &str, cur: &DEVMODEW) -> Vec<DisplayMode> {
    let mut v: Vec<DisplayMode> = Vec::new();
    let bpp = cur.dmBitsPerPel;
    for i in 0..4000u32 {
        let Some(dm) = devmode(key, ENUM_DISPLAY_SETTINGS_MODE(i)) else {
            break;
        };
        // same colour depth and the current orientation's axis only (portrait modes are listed rotated)
        if dm.dmBitsPerPel != bpp || dm.dmDisplayFrequency < 24 {
            continue;
        }
        let m = DisplayMode {
            width: dm.dmPelsWidth,
            height: dm.dmPelsHeight,
            hz: dm.dmDisplayFrequency,
        };
        if m.width >= 640 && m.height >= 480 && !v.contains(&m) {
            v.push(m);
        }
    }
    v.sort_by_key(|m| std::cmp::Reverse((m.width * m.height, m.hz)));
    v.truncate(MAX_MODES);
    v
}

pub fn displays() -> Displays {
    let gdi = gdi_monitors();
    if gdi.is_empty() {
        return Displays {
            avail: Avail::Unavailable,
            list: Vec::new(),
            pending: None,
        };
    }
    let names = config_names();
    let wmi = wmi_brightness();
    let mut list = Vec::new();
    for g in gdi {
        let Some(cur) = devmode(&g.key, ENUM_CURRENT_SETTINGS) else {
            continue;
        };
        let (name, internal) = names
            .iter()
            .find(|(k, ..)| k == &g.key)
            .map(|(_, n, i)| (n.clone(), *i))
            .unwrap_or((None, false));
        let (mut dx, mut dy) = (0u32, 0u32);
        let dpi = unsafe { GetDpiForMonitor(g.hmon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) }
            .map(|_| dx)
            .unwrap_or(96);
        let brightness = if internal {
            match wmi {
                Some(v) => Brightness {
                    avail: Avail::Available,
                    percent: Some(v),
                    via: Some(BrightnessVia::Wmi),
                    reason: None,
                },
                None => Brightness {
                    avail: Avail::Unsupported,
                    percent: None,
                    via: None,
                    reason: Some("ctl.r.noWmiBrightness".into()),
                },
            }
        } else {
            ddc_read(g.hmon)
        };
        list.push(Display {
            modes: modes_of(&g.key, &cur),
            orientation: orientation_of(&cur),
            mode: DisplayMode {
                width: cur.dmPelsWidth,
                height: cur.dmPelsHeight,
                hz: cur.dmDisplayFrequency,
            },
            key: g.key,
            name,
            internal,
            primary: g.primary,
            dpi,
            brightness,
        });
    }
    Displays {
        avail: Avail::Available,
        list,
        pending: None,
    }
}

// ── DDC/CI (external monitors) ──

fn with_physical<R>(h: HMONITOR, f: impl FnOnce(&PHYSICAL_MONITOR) -> Option<R>) -> Option<R> {
    unsafe {
        let mut n = 0u32;
        GetNumberOfPhysicalMonitorsFromHMONITOR(h, &mut n).ok()?;
        if n == 0 {
            return None;
        }
        let mut pm = vec![PHYSICAL_MONITOR::default(); n as usize];
        GetPhysicalMonitorsFromHMONITOR(h, &mut pm).ok()?;
        let r = f(&pm[0]);
        let _ = DestroyPhysicalMonitors(&pm);
        r
    }
}

const MC_CAPS_BRIGHTNESS: u32 = 0x2;

fn ddc_read(h: HMONITOR) -> Brightness {
    let r = with_physical(h, |pm| unsafe {
        let (mut caps, mut temps) = (0u32, 0u32);
        if GetMonitorCapabilities(pm.hPhysicalMonitor, &mut caps, &mut temps) == 0
            || caps & MC_CAPS_BRIGHTNESS == 0
        {
            return Some(None);
        }
        let (mut min, mut cur, mut max) = (0u32, 0u32, 0u32);
        if GetMonitorBrightness(pm.hPhysicalMonitor, &mut min, &mut cur, &mut max) == 0
            || max <= min
        {
            return Some(None);
        }
        Some(Some(
            ((cur.saturating_sub(min)) * 100 / (max - min)).min(100) as u8,
        ))
    });
    match r.flatten() {
        Some(v) => Brightness {
            avail: Avail::Available,
            percent: Some(v),
            via: Some(BrightnessVia::Ddc),
            reason: None,
        },
        None => Brightness {
            avail: Avail::Unsupported,
            percent: None,
            via: None,
            reason: Some("ctl.r.noDdc".into()),
        },
    }
}

fn ddc_set(h: HMONITOR, percent: u8) -> Result<(), CtlError> {
    with_physical(h, |pm| unsafe {
        let (mut min, mut cur, mut max) = (0u32, 0u32, 0u32);
        if GetMonitorBrightness(pm.hPhysicalMonitor, &mut min, &mut cur, &mut max) == 0
            || max <= min
        {
            return Some(false);
        }
        let v = min + (max - min) * percent as u32 / 100;
        Some(SetMonitorBrightness(pm.hPhysicalMonitor, v) != 0)
    })
    .filter(|ok| *ok)
    .map(|_| ())
    .ok_or_else(|| CtlError::Unsupported("ctl.r.noDdc".into()))
}

// ── WMI (built-in panel) ──

fn wmi() -> Option<IWbemServices> {
    unsafe {
        let loc: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| dbg_wmi("locator", &e))
            .ok()?;
        let svc = loc
            .ConnectServer(
                &BSTR::from("ROOT\\WMI"),
                &BSTR::new(),
                &BSTR::new(),
                &BSTR::new(),
                0,
                &BSTR::new(),
                None,
            )
            .map_err(|e| dbg_wmi("connect", &e))
            .ok()?;
        // the documented WMI client setup: impersonate the caller on the proxy
        let _ = CoSetProxyBlanket(
            &svc,
            RPC_C_AUTHN_WINNT,
            RPC_C_AUTHZ_NONE,
            None,
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        );
        Some(svc)
    }
}

fn dbg_wmi(step: &str, e: &windows::core::Error) {
    if std::env::var_os("S_CONTROL_DEBUG").is_some() {
        eprintln!("wmi {step}: {e:?}");
    }
}

fn first(svc: &IWbemServices, query: &str) -> Option<IWbemClassObject> {
    unsafe {
        let e = svc
            .ExecQuery(
                &BSTR::from("WQL"),
                &BSTR::from(query),
                WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                None,
            )
            .map_err(|x| dbg_wmi("query", &x))
            .ok()?;
        let mut row = [None];
        let mut n = 0u32;
        let hr = e.Next(WBEM_INFINITE, &mut row, &mut n);
        if n == 0 {
            dbg_wmi("next", &windows::core::Error::from(hr));
        }
        if n == 0 { None } else { row[0].take() }
    }
}

fn get_u32(o: &IWbemClassObject, name: &str) -> Option<u32> {
    let w = wide(name);
    let mut v = VARIANT::default();
    unsafe {
        o.Get(PCWSTR(w.as_ptr()), 0, &mut v, None, None).ok()?;
        let r = VariantToUInt32(&v).ok();
        let _ = VariantClear(&mut v);
        r
    }
}

fn get_text(o: &IWbemClassObject, name: &str) -> Option<String> {
    let w = wide(name);
    let mut v = VARIANT::default();
    unsafe {
        o.Get(PCWSTR(w.as_ptr()), 0, &mut v, None, None).ok()?;
        let r = VariantToStringAlloc(&v).ok().map(|p| {
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as *const _));
            s
        });
        let _ = VariantClear(&mut v);
        r
    }
}

/// A plain-number VARIANT (no allocation, nothing to clear).
fn num(vt: windows::Win32::System::Variant::VARENUM, x: u32) -> VARIANT {
    let mut v = VARIANT_0_0 {
        vt,
        ..Default::default()
    };
    v.Anonymous = if vt == VT_UI1 {
        VARIANT_0_0_0 { bVal: x as u8 }
    } else {
        VARIANT_0_0_0 { ulVal: x }
    };
    VARIANT {
        Anonymous: VARIANT_0 {
            Anonymous: std::mem::ManuallyDrop::new(v),
        },
    }
}

fn wmi_brightness() -> Option<u8> {
    let _com = Com::mta();
    let svc = wmi()?;
    let o = first(
        &svc,
        "SELECT CurrentBrightness FROM WmiMonitorBrightness WHERE Active=TRUE",
    )?;
    get_u32(&o, "CurrentBrightness").map(|x| x.min(100) as u8)
}

fn wmi_set(percent: u8) -> Result<(), CtlError> {
    let fail = || CtlError::Unsupported("ctl.r.noWmiBrightness".into());
    let _com = Com::mta();
    let svc = wmi().ok_or_else(fail)?;
    let inst = first(
        &svc,
        "SELECT * FROM WmiMonitorBrightnessMethods WHERE Active=TRUE",
    )
    .ok_or_else(fail)?;
    let path = BSTR::from(get_text(&inst, "__PATH").ok_or_else(fail)?);
    unsafe {
        let mut class: Option<IWbemClassObject> = None;
        svc.GetObject(
            &BSTR::from("WmiMonitorBrightnessMethods"),
            Default::default(),
            None,
            Some(&mut class),
            None,
        )
        .map_err(|_| fail())?;
        let class = class.ok_or_else(fail)?;
        let mut ins: Option<IWbemClassObject> = None;
        class
            .GetMethod(
                PCWSTR(wide("WmiSetBrightness").as_ptr()),
                0,
                &mut ins,
                std::ptr::null_mut(),
            )
            .map_err(|_| fail())?;
        let params = ins.ok_or_else(fail)?.SpawnInstance(0).map_err(|_| fail())?;
        params
            .Put(PCWSTR(wide("Timeout").as_ptr()), 0, &num(VT_UI4, 0), 0)
            .map_err(|_| fail())?;
        params
            .Put(
                PCWSTR(wide("Brightness").as_ptr()),
                0,
                &num(VT_UI1, percent as u32),
                0,
            )
            .map_err(|_| fail())?;
        svc.ExecMethod(
            &path,
            &BSTR::from("WmiSetBrightness"),
            Default::default(),
            None,
            &params,
            None,
            None,
        )
        .map_err(|_| CtlError::Failed("ctl.r.brightnessFailed".into()))?;
    }
    Ok(())
}

pub fn set_brightness(key: &str, percent: u8) -> Result<Option<u8>, CtlError> {
    let d = displays();
    let x = d
        .list
        .iter()
        .find(|x| x.key == key)
        .ok_or(CtlError::NotFound)?;
    match x.brightness.via {
        Some(BrightnessVia::Wmi) => {
            wmi_set(percent)?;
            Ok(wmi_brightness())
        }
        Some(BrightnessVia::Ddc) => {
            let g = gdi_monitors()
                .into_iter()
                .find(|g| g.key == key)
                .ok_or(CtlError::NotFound)?;
            ddc_set(g.hmon, percent)?;
            Ok(match ddc_read(g.hmon) {
                Brightness {
                    percent: Some(v), ..
                } => Some(v),
                _ => None,
            })
        }
        None => Err(CtlError::Unsupported(
            x.brightness
                .reason
                .clone()
                .unwrap_or_else(|| "ctl.r.noBrightness".into()),
        )),
    }
}

// ── mode / orientation / topology (reversible) ──

fn change(key: &str, dm: &DEVMODEW, flags: CDS_TYPE) -> bool {
    let w = wide(key);
    unsafe {
        ChangeDisplaySettingsExW(PCWSTR(w.as_ptr()), Some(dm), None, flags, None)
            == DISP_CHANGE_SUCCESSFUL
    }
}

pub fn apply(a: &Action) -> Result<Box<dyn FnOnce() + Send>, CtlError> {
    match a {
        Action::SetDisplayMode {
            display,
            width,
            height,
            hz,
        } => {
            let before = devmode(display, ENUM_CURRENT_SETTINGS).ok_or(CtlError::NotFound)?;
            let mut dm = before;
            dm.dmPelsWidth = *width;
            dm.dmPelsHeight = *height;
            dm.dmDisplayFrequency = *hz;
            dm.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY;
            if !change(display, &dm, CDS_TEST) {
                return Err(CtlError::Unsupported("ctl.r.modeUnsupported".into()));
            }
            if !change(display, &dm, CDS_TYPE(0)) {
                return Err(CtlError::Failed("ctl.r.displayFailed".into()));
            }
            Ok(restore(display.clone(), before))
        }
        Action::SetOrientation {
            display,
            orientation,
        } => {
            let before = devmode(display, ENUM_CURRENT_SETTINGS).ok_or(CtlError::NotFound)?;
            let mut dm = before;
            let was_portrait = matches!(
                orientation_of(&before),
                Orientation::Portrait | Orientation::PortraitFlipped
            );
            let to_portrait = matches!(
                orientation,
                Orientation::Portrait | Orientation::PortraitFlipped
            );
            if was_portrait != to_portrait {
                std::mem::swap(&mut dm.dmPelsWidth, &mut dm.dmPelsHeight);
            }
            dm.Anonymous1.Anonymous2.dmDisplayOrientation = match orientation {
                Orientation::Landscape => DMDO_DEFAULT,
                Orientation::Portrait => DMDO_90,
                Orientation::LandscapeFlipped => DMDO_180,
                Orientation::PortraitFlipped => DMDO_270,
            }
                as DEVMODE_DISPLAY_ORIENTATION;
            dm.dmFields = DM_DISPLAYORIENTATION | DM_PELSWIDTH | DM_PELSHEIGHT;
            if !change(display, &dm, CDS_TEST) {
                return Err(CtlError::Unsupported("ctl.r.orientationUnsupported".into()));
            }
            if !change(display, &dm, CDS_TYPE(0)) {
                return Err(CtlError::Failed("ctl.r.displayFailed".into()));
            }
            Ok(restore(display.clone(), before))
        }
        Action::SetTopology { topology } => unsafe {
            let (mut np, mut nm) = (0u32, 0u32);
            GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm)
                .ok()
                .map_err(|_| CtlError::Failed("ctl.r.displayFailed".into()))?;
            let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
            let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
            QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut np,
                paths.as_mut_ptr(),
                &mut nm,
                modes.as_mut_ptr(),
                None,
            )
            .ok()
            .map_err(|_| CtlError::Failed("ctl.r.displayFailed".into()))?;
            paths.truncate(np as usize);
            modes.truncate(nm as usize);
            let flag = match topology {
                Topology::Extend => SDC_TOPOLOGY_EXTEND,
                Topology::Clone => SDC_TOPOLOGY_CLONE,
                Topology::Internal => SDC_TOPOLOGY_INTERNAL,
                Topology::External => SDC_TOPOLOGY_EXTERNAL,
            };
            if SetDisplayConfig(None, None, flag | SDC_APPLY) != 0 {
                return Err(CtlError::Unsupported("ctl.r.topologyUnsupported".into()));
            }
            Ok(Box::new(move || {
                let _ = SetDisplayConfig(
                    Some(&paths),
                    Some(&modes),
                    SDC_APPLY
                        | SDC_USE_SUPPLIED_DISPLAY_CONFIG
                        | SDC_ALLOW_CHANGES
                        | SDC_SAVE_TO_DATABASE,
                );
            }))
        },
        _ => Err(CtlError::Invalid("action".into())),
    }
}

fn restore(key: String, before: DEVMODEW) -> Box<dyn FnOnce() + Send> {
    // DEVMODEW is plain data; copy the fields the revert needs
    let (w, h, hz, o) = (
        before.dmPelsWidth,
        before.dmPelsHeight,
        before.dmDisplayFrequency,
        unsafe { before.Anonymous1.Anonymous2.dmDisplayOrientation },
    );
    Box::new(move || {
        if let Some(mut dm) = devmode(&key, ENUM_CURRENT_SETTINGS) {
            dm.dmPelsWidth = w;
            dm.dmPelsHeight = h;
            dm.dmDisplayFrequency = hz;
            dm.Anonymous1.Anonymous2.dmDisplayOrientation = o;
            dm.dmFields =
                DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY | DM_DISPLAYORIENTATION;
            change(&key, &dm, CDS_TYPE(0));
        }
    })
}
