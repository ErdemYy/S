//! Core Audio (documented MMDevice API): the default render endpoint's master volume / mute, its friendly name and
//! form factor, the list of active outputs, and endpoint add / remove / default-change events. Changing the default
//! output device has no documented API, so S only shows it (and opens Windows' own sound settings on request).
use crate::model::*;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::{
    AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE, DEVICE_STATE_ACTIVE, DEVICE_STATEMASK_ALL,
    EDataFlow, ERole, IMMDevice, IMMDeviceEnumerator, IMMNotificationClient,
    IMMNotificationClient_Impl, MMDeviceEnumerator, PKEY_AudioEndpoint_FormFactor, eConsole,
    eRender,
};
use windows::Win32::System::Com::StructuredStorage::{
    PropVariantToStringAlloc, PropVariantToUInt32,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};
use windows_core::{GUID, PCWSTR, implement};

/// Marks volume changes S itself made (the HUD is not shown for the user's own drag in the Island).
pub const OWN_CONTEXT: GUID = GUID::from_u128(0x5f1d9a3e_2b7c_4e11_9d0a_532d7a6c1100);
/// devpkey.h: PKEY_Device_EnumeratorName ("BTHENUM", "USB", "HDAUDIO", …)
const PKEY_ENUMERATOR: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 24,
};

pub enum Cmd {
    Refresh,
    Rebind,
    Device(DeviceChange, String),
    Volume { own: bool },
    SetVolume(u32, Sender<Result<(), DeskError>>),
    SetMute(bool, Sender<Result<(), DeskError>>),
    Stop,
}

pub struct Audio {
    pub tx: Sender<Cmd>,
    pub state: Arc<Mutex<AudioState>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Audio {
    pub fn start(sink: Sink) -> Audio {
        let (tx, rx) = channel();
        let state = Arc::new(Mutex::new(AudioState::off(Avail::Unavailable)));
        let st = state.clone();
        let tx2 = tx.clone();
        let thread = std::thread::Builder::new()
            .name("s-desk-audio".into())
            .spawn(move || worker(rx, tx2, st, sink))
            .ok();
        Audio { tx, state, thread }
    }
    pub fn stop(mut self) {
        let _ = self.tx.send(Cmd::Stop);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[implement(IMMNotificationClient)]
struct Notif {
    tx: Sender<Cmd>,
}

fn wide(p: &PCWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe { p.to_string().unwrap_or_default() }
}

impl IMMNotificationClient_Impl for Notif_Impl {
    fn OnDeviceStateChanged(&self, id: &PCWSTR, state: DEVICE_STATE) -> windows_core::Result<()> {
        let c = if state == DEVICE_STATE_ACTIVE {
            DeviceChange::Connected
        } else {
            DeviceChange::Removed
        };
        let _ = self.tx.send(Cmd::Device(c, wide(id)));
        Ok(())
    }
    fn OnDeviceAdded(&self, _id: &PCWSTR) -> windows_core::Result<()> {
        // a newly installed endpoint reports its ACTIVE state through OnDeviceStateChanged as well
        let _ = self.tx.send(Cmd::Refresh);
        Ok(())
    }
    fn OnDeviceRemoved(&self, id: &PCWSTR) -> windows_core::Result<()> {
        let _ = self.tx.send(Cmd::Device(DeviceChange::Removed, wide(id)));
        Ok(())
    }
    fn OnDefaultDeviceChanged(
        &self,
        flow: EDataFlow,
        role: ERole,
        id: &PCWSTR,
    ) -> windows_core::Result<()> {
        if flow == eRender && role == eConsole {
            let _ = self.tx.send(Cmd::Rebind);
            let _ = self.tx.send(Cmd::Device(DeviceChange::Default, wide(id)));
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _id: &PCWSTR, _key: &PROPERTYKEY) -> windows_core::Result<()> {
        Ok(())
    }
}

#[implement(IAudioEndpointVolumeCallback)]
struct VolCb {
    tx: Sender<Cmd>,
}

impl IAudioEndpointVolumeCallback_Impl for VolCb_Impl {
    fn OnNotify(&self, data: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows_core::Result<()> {
        let own = !data.is_null() && unsafe { (*data).guidEventContext } == OWN_CONTEXT;
        let _ = self.tx.send(Cmd::Volume { own });
        Ok(())
    }
}

struct Bound {
    vol: IAudioEndpointVolume,
    cb: IAudioEndpointVolumeCallback,
    device: Option<AudioDevice>,
}

fn prop_string(dev: &IMMDevice, key: &PROPERTYKEY) -> Option<String> {
    unsafe {
        let store = dev.OpenPropertyStore(STGM_READ).ok()?;
        let v = store.GetValue(key).ok()?;
        let p = PropVariantToStringAlloc(&v).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

fn describe(dev: &IMMDevice) -> AudioDevice {
    let name = prop_string(dev, &PKEY_Device_FriendlyName)
        .unwrap_or_default()
        .chars()
        .take(80)
        .collect::<String>();
    let ff = unsafe {
        dev.OpenPropertyStore(STGM_READ)
            .ok()
            .and_then(|s| s.GetValue(&PKEY_AudioEndpoint_FormFactor).ok())
            .and_then(|v| PropVariantToUInt32(&v).ok())
    };
    // EndpointFormFactor: 1 Speakers, 2 LineLevel, 3 Headphones, 5 Headset, 8 SPDIF, 9 DigitalAudioDisplayDevice
    let kind = match ff {
        Some(1) => DeviceKind::Speakers,
        Some(2) => DeviceKind::LineOut,
        Some(3) => DeviceKind::Headphones,
        Some(5) => DeviceKind::Headset,
        Some(8) => DeviceKind::Spdif,
        Some(9) => DeviceKind::Hdmi,
        _ => DeviceKind::Other,
    };
    let en = prop_string(dev, &PKEY_ENUMERATOR)
        .unwrap_or_default()
        .to_ascii_uppercase();
    let bus = if en.starts_with("BTH") {
        DeviceBus::Bluetooth
    } else if en.starts_with("USB") {
        DeviceBus::Usb
    } else if en.is_empty() {
        DeviceBus::Unknown
    } else {
        DeviceBus::Internal
    };
    AudioDevice {
        name: if name.is_empty() { "—".into() } else { name },
        kind,
        bus,
    }
}

fn id_of(dev: &IMMDevice) -> Option<String> {
    unsafe {
        let p = dev.GetId().ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

fn bind(en: &IMMDeviceEnumerator, tx: &Sender<Cmd>) -> Option<Bound> {
    unsafe {
        let dev = en.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        let vol: IAudioEndpointVolume = dev.Activate(CLSCTX_ALL, None).ok()?;
        let cb: IAudioEndpointVolumeCallback = VolCb { tx: tx.clone() }.into();
        vol.RegisterControlChangeNotify(&cb).ok()?;
        Some(Bound {
            vol,
            cb,
            device: Some(describe(&dev)),
        })
    }
}

fn unbind(b: Option<Bound>) {
    if let Some(b) = b {
        unsafe {
            let _ = b.vol.UnregisterControlChangeNotify(&b.cb);
        }
    }
}

/// Render endpoints (all states) by id → description; used to name a removed device and to list active outputs.
fn render_endpoints(en: &IMMDeviceEnumerator) -> (HashMap<String, AudioDevice>, Vec<AudioDevice>) {
    let mut all = HashMap::new();
    let mut active = Vec::new();
    unsafe {
        if let Ok(c) = en.EnumAudioEndpoints(eRender, DEVICE_STATE(DEVICE_STATEMASK_ALL)) {
            let n = c.GetCount().unwrap_or(0).min(64);
            for i in 0..n {
                let Ok(d) = c.Item(i) else { continue };
                let Some(id) = id_of(&d) else { continue };
                let info = describe(&d);
                if d.GetState().is_ok_and(|s| s == DEVICE_STATE_ACTIVE) {
                    active.push(info.clone());
                }
                all.insert(id, info);
            }
        }
    }
    (all, active)
}

fn read(b: &Option<Bound>, outputs: Vec<AudioDevice>) -> AudioState {
    let Some(b) = b else {
        // no default output (all devices disabled / unplugged)
        return AudioState {
            outputs,
            ..AudioState::off(Avail::Unavailable)
        };
    };
    unsafe {
        let v = b.vol.GetMasterVolumeLevelScalar().ok();
        let m = b.vol.GetMute().ok().map(|x| x.as_bool());
        AudioState {
            availability: Avail::Available,
            volume: v.map(|v| (v.clamp(0.0, 1.0) * 100.0).round() as u32),
            muted: m,
            device: b.device.clone(),
            outputs,
        }
    }
}

fn worker(rx: Receiver<Cmd>, tx: Sender<Cmd>, state: Arc<Mutex<AudioState>>, sink: Sink) {
    let _com = super::Com::mta();
    let en: IMMDeviceEnumerator =
        match unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) } {
            Ok(e) => e,
            Err(_) => {
                *super::lock(&state) = AudioState::off(Avail::Unavailable);
                sink(DeskEvent::Audio { own: false });
                for c in rx {
                    match c {
                        Cmd::Stop => break,
                        Cmd::SetVolume(_, r) | Cmd::SetMute(_, r) => {
                            let _ = r.send(Err(DeskError::Unavailable));
                        }
                        _ => {}
                    }
                }
                return;
            }
        };
    let notif: IMMNotificationClient = Notif { tx: tx.clone() }.into();
    let registered = unsafe { en.RegisterEndpointNotificationCallback(&notif).is_ok() };
    let mut bound = bind(&en, &tx);
    let (mut names, outputs) = render_endpoints(&en);
    let publish = |b: &Option<Bound>, outputs: Vec<AudioDevice>, own: bool| {
        let next = read(b, outputs);
        let changed = {
            let mut g = super::lock(&state);
            let c = *g != next;
            *g = next;
            c
        };
        if changed {
            sink(DeskEvent::Audio { own });
        }
    };
    publish(&bound, outputs, false);
    for c in rx.iter() {
        match c {
            Cmd::Stop => break,
            Cmd::Volume { own } => {
                let outs = super::lock(&state).outputs.clone();
                publish(&bound, outs, own);
            }
            Cmd::Refresh => {
                let (n, o) = render_endpoints(&en);
                names = n;
                publish(&bound, o, false);
            }
            Cmd::Rebind => {
                unbind(bound.take());
                bound = bind(&en, &tx);
                let (n, o) = render_endpoints(&en);
                names = n;
                publish(&bound, o, false);
            }
            Cmd::Device(change, id) => {
                // only render endpoints: capture devices (microphones) are not reported at all
                let (n, o) = render_endpoints(&en);
                let info = n.get(&id).or_else(|| names.get(&id)).cloned();
                names.extend(n);
                if let Some(info) = info {
                    if change != DeviceChange::Default {
                        // a removed default device leaves no default: rebind
                        unbind(bound.take());
                        bound = bind(&en, &tx);
                    }
                    publish(&bound, o, false);
                    sink(DeskEvent::Device {
                        change,
                        name: info.name,
                    });
                }
            }
            Cmd::SetVolume(pct, reply) => {
                let r = match &bound {
                    None => Err(DeskError::Unavailable),
                    Some(b) if pct <= 100 => unsafe {
                        b.vol
                            .SetMasterVolumeLevelScalar(pct as f32 / 100.0, &OWN_CONTEXT)
                            .map_err(|_| DeskError::Refused)
                    },
                    Some(_) => Err(DeskError::Invalid),
                };
                let _ = reply.send(r);
            }
            Cmd::SetMute(on, reply) => {
                let r = match &bound {
                    None => Err(DeskError::Unavailable),
                    Some(b) => unsafe {
                        b.vol
                            .SetMute(on, &OWN_CONTEXT)
                            .map_err(|_| DeskError::Refused)
                    },
                };
                let _ = reply.send(r);
            }
        }
    }
    unbind(bound.take());
    if registered {
        unsafe {
            let _ = en.UnregisterEndpointNotificationCallback(&notif);
        }
    }
}
