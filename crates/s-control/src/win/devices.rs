//! Devices through WinRT device enumeration (documented AQS properties only): paired Bluetooth devices (their
//! device nodes — instant, no radio inquiry) plus present keyboards and mice. Whether a classic Bluetooth device is
//! connected comes from `BluetoothFindFirstDevice` without an inquiry; Bluetooth LE devices stay unknown. Raw Windows device ids are hashed (`short_id`), never sent or stored. Device files are never scanned.
//! Battery levels of Bluetooth devices have no general documented API: they are reported as unknown (None).
use crate::model::*;
use windows::Devices::Enumeration::{DeviceInformation, DeviceInformationKind};
use windows::core::HSTRING;
use windows_collections::IIterable;

const BT_CLASS: &str = "System.Devices.ClassGuid:=\"{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}\" AND System.Devices.Present:=System.StructuredQueryType.Boolean#True";
// device setup classes (keyboard / mouse): keyboard and mouse *interfaces* are not enumerable by apps
const KEYBOARD: &str = "System.Devices.ClassGuid:=\"{4d36e96b-e325-11ce-bfc1-08002be10318}\" AND System.Devices.Present:=System.StructuredQueryType.Boolean#True";
const MOUSE: &str = "System.Devices.ClassGuid:=\"{4d36e96f-e325-11ce-bfc1-08002be10318}\" AND System.Devices.Present:=System.StructuredQueryType.Boolean#True";

fn find(aqs: &str, kind: DeviceInformationKind) -> Vec<DeviceInformation> {
    let r = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(
        &HSTRING::from(aqs),
        None::<&IIterable<HSTRING>>,
        kind,
    );
    let t = std::time::Instant::now();
    let out: Vec<DeviceInformation> = r
        .and_then(|op| op.join())
        .map(|c| c.into_iter().collect())
        .unwrap_or_default();
    if std::env::var_os("S_CONTROL_DEBUG").is_some() {
        eprintln!(
            "devices query {} → {} in {} ms",
            &aqs[..40.min(aqs.len())],
            out.len(),
            t.elapsed().as_millis()
        );
    }
    out
}

pub fn devices() -> Devices {
    let mut list: Vec<Device> = Vec::new();
    // paired Bluetooth devices: their device nodes (instant; no radio inquiry)
    let classic = classic();
    for d in find(BT_CLASS, DeviceInformationKind::Device) {
        let Ok(raw) = d.Id() else { continue };
        let raw = raw.to_string();
        let up = raw.to_ascii_uppercase();
        if !(up.starts_with(r"BTHENUM\DEV_") || up.starts_with(r"BTHLE\DEV_")) {
            continue; // the radio itself and per-service child nodes
        }
        let name = d.Name().map(|n| n.to_string()).unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let id = short_id("bt", &raw);
        if list.iter().any(|x| x.id == id) {
            continue;
        }
        let seen = address(&up).and_then(|a| classic.iter().find(|c| c.0 == a));
        list.push(Device {
            id,
            kind: match name_kind(&name) {
                DeviceKind::Other => seen.map_or(DeviceKind::Other, |c| class_kind(c.2)),
                k => k,
            },
            name,
            bus: Bus::Bluetooth,
            paired: true,
            connected: seen.map(|c| c.1),
            battery: None,
        });
    }
    for (aqs, kind) in [(KEYBOARD, DeviceKind::Keyboard), (MOUSE, DeviceKind::Mouse)] {
        for d in find(aqs, DeviceInformationKind::Device) {
            let Ok(raw) = d.Id() else { continue };
            let raw = raw.to_string();
            let up = raw.to_ascii_uppercase();
            // Bluetooth HID shows up here too (listed above); virtual / converted devices are not hardware the user owns
            if up.contains("BTHENUM")
                || up.contains("BTHLE")
                || up.contains("{00001124-")
                || up.starts_with(r"ROOT\")
                || up.contains(r"HID\CONVERTED")
            {
                continue;
            }
            let bus = if up.contains("USB") || up.contains("VID_") {
                Bus::Usb
            } else {
                Bus::Other
            };
            let name = d.Name().map(|n| n.to_string()).unwrap_or_default();
            list.push(Device {
                id: short_id("hid", &raw),
                name: if name.is_empty() {
                    format!("{kind:?}")
                } else {
                    name
                },
                kind,
                bus,
                paired: false,
                connected: Some(true),
                battery: None,
            });
        }
    }
    Devices {
        avail: Avail::Available,
        list,
    }
}

/// Address part of a classic device node (`BTHENUM\DEV_<12 hex>\…`); None for Bluetooth LE.
fn address(up: &str) -> Option<u64> {
    let hex = up.strip_prefix(r"BTHENUM\DEV_")?.get(..12)?;
    u64::from_str_radix(hex, 16).ok()
}

/// (address, connected now, class of device) of the devices Windows remembers. No inquiry: the radio is not used.
fn classic() -> Vec<(u64, bool, u32)> {
    use windows::Win32::Devices::Bluetooth::*;
    let p = BLUETOOTH_DEVICE_SEARCH_PARAMS {
        dwSize: size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
        fReturnAuthenticated: true.into(),
        fReturnRemembered: true.into(),
        fReturnConnected: true.into(),
        ..Default::default()
    };
    let mut d = BLUETOOTH_DEVICE_INFO {
        dwSize: size_of::<BLUETOOTH_DEVICE_INFO>() as u32,
        ..Default::default()
    };
    let mut out = Vec::new();
    // SAFETY: both structs are initialised with their size and outlive the calls; the handle is closed once
    unsafe {
        let Ok(h) = BluetoothFindFirstDevice(&p, &mut d) else {
            return out; // no radio, or nothing remembered
        };
        while out.len() < 256 {
            out.push((
                d.Address.Anonymous.ullLong & 0xffff_ffff_ffff,
                d.fConnected.as_bool(),
                d.ulClassofDevice,
            ));
            if BluetoothFindNextDevice(h, &mut d).is_err() {
                break;
            }
        }
        let _ = BluetoothFindDeviceClose(h);
    }
    out
}

/// Bluetooth SIG class of device: major class in bits 8–12, minor class in bits 2–7.
fn class_kind(cod: u32) -> DeviceKind {
    let minor = (cod >> 2) & 0x3f;
    match (cod >> 8) & 0x1f {
        2 => DeviceKind::Phone,
        4 if [1, 2, 6].contains(&minor) => DeviceKind::Headset,
        4 if [5, 7, 10].contains(&minor) => DeviceKind::Speaker,
        5 if minor & 0x30 == 0x10 => DeviceKind::Keyboard,
        5 if minor & 0x30 == 0x20 => DeviceKind::Mouse,
        5 if minor & 0x0f == 2 => DeviceKind::Controller,
        _ => DeviceKind::Other,
    }
}

/// Bluetooth device nodes carry no Class-of-Device; the kind is only taken from unambiguous words in the name
/// Windows shows (otherwise `other` — never guessed further).
fn name_kind(name: &str) -> DeviceKind {
    let n = name.to_lowercase();
    let has = |w: &[&str]| w.iter().any(|x| n.contains(x));
    if has(&["airpods", "headphone", "headset", "buds", "kulakl"]) {
        DeviceKind::Headset
    } else if has(&["speaker", "hoparl", "soundbar"]) {
        DeviceKind::Speaker
    } else if has(&["keyboard", "klavye"]) {
        DeviceKind::Keyboard
    } else if has(&["mouse", "fare"]) {
        DeviceKind::Mouse
    } else if has(&["controller", "gamepad", "xbox", "dualsense", "dualshock"]) {
        DeviceKind::Controller
    } else if has(&["iphone", "galaxy", "pixel", "phone", "telefon"]) {
        DeviceKind::Phone
    } else {
        DeviceKind::Other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classic_address_and_class() {
        assert_eq!(
            address(r"BTHENUM\DEV_0011AABBCCDD\8&1&0&BLUETOOTHDEVICE"),
            Some(0x0011_AABB_CCDD)
        );
        // Bluetooth LE and malformed nodes stay unknown
        assert_eq!(address(r"BTHLE\DEV_0011AABBCCDD\8&1"), None);
        assert_eq!(address(r"BTHENUM\DEV_00"), None);
        assert_eq!(address(r"BTHENUM\DEV_ZZ11AABBCCDD\8"), None);
        assert_eq!(class_kind(0x24_0404), DeviceKind::Headset);
        assert_eq!(class_kind(0x00_2580), DeviceKind::Mouse);
        assert_eq!(class_kind(0x00_2540), DeviceKind::Keyboard);
        assert_eq!(class_kind(0x5a_020c), DeviceKind::Phone);
        assert_eq!(class_kind(0), DeviceKind::Other);
    }

    #[test]
    fn reading_remembered_devices_does_not_start_an_inquiry() {
        let t = std::time::Instant::now();
        let n = classic().len();
        // an inquiry takes at least 1.28 s per step (default 10 s)
        assert!(t.elapsed().as_millis() < 1200, "{n} in {:?}", t.elapsed());
    }
}
