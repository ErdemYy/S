//! Devices through WinRT device enumeration (documented AQS properties only): paired Bluetooth devices (their
//! device nodes — instant, no radio inquiry; connection state unknown at this level) plus present keyboards and
//! mice. Raw Windows device ids are hashed (`short_id`), never sent or stored. Device files are never scanned.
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
    // paired Bluetooth devices: their device nodes (instant; no radio inquiry). Connection state is not part of
    // the node, so it stays unknown here (the audio endpoint list shows whether a headset is the active output).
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
        list.push(Device {
            id,
            kind: name_kind(&name),
            name,
            bus: Bus::Bluetooth,
            paired: true,
            connected: None,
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
