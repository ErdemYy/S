//! Core Audio (documented MMDevice API): the default render endpoint's master volume / mute, its friendly name and
//! form factor, the list of active outputs, and endpoint add / remove / default-change events. Changing the default
//! output device has no documented API, so S only shows it (and opens Windows' own sound settings on request).
//! Phase 14: per-application sessions of the default output (volume / mute, re-enumerated per request) and the
//! names of capture endpoints — no capture stream is ever opened.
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
    AUDIO_VOLUME_NOTIFICATION_DATA, AudioSessionStateActive, AudioSessionStateExpired,
    DEVICE_STATE, DEVICE_STATE_ACTIVE, DEVICE_STATEMASK_ALL, EDataFlow, ERole,
    IAudioSessionControl2, IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator,
    IMMNotificationClient, IMMNotificationClient_Impl, ISimpleAudioVolume, MMDeviceEnumerator,
    PKEY_AudioEndpoint_FormFactor, eCapture, eConsole, eRender,
};
use windows::Win32::System::Com::StructuredStorage::{
    PropVariantToStringAlloc, PropVariantToUInt32,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};
use windows_core::{GUID, Interface, PCWSTR, implement};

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
    Volume {
        own: bool,
    },
    SetVolume(u32, Sender<Result<(), DeskError>>),
    SetMute(bool, Sender<Result<(), DeskError>>),
    Sessions(Sender<Result<Vec<AppSession>, DeskError>>),
    SetSession {
        id: String,
        volume: Option<u32>,
        mute: Option<bool>,
        reply: Sender<Result<AppSession, DeskError>>,
    },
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

/// Active capture endpoints + the default one: names only (property store), no stream is opened.
fn capture_endpoints(en: &IMMDeviceEnumerator) -> (Vec<AudioDevice>, Option<AudioDevice>) {
    let mut v = Vec::new();
    unsafe {
        if let Ok(c) = en.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) {
            let n = c.GetCount().unwrap_or(0).min(32);
            for i in 0..n {
                if let Ok(d) = c.Item(i) {
                    v.push(describe(&d));
                }
            }
        }
        let def = en
            .GetDefaultAudioEndpoint(eCapture, eConsole)
            .ok()
            .map(|d| describe(&d));
        (v, def)
    }
}

fn exe_of(pid: u32) -> String {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            h,
            PROCESS_NAME_WIN32,
            windows_core::PWSTR(buf.as_mut_ptr()),
            &mut n,
        )
        .is_ok();
        let _ = CloseHandle(h);
        if !ok {
            return String::new();
        }
        let full = String::from_utf16_lossy(&buf[..n as usize]);
        full.rsplit(['\\', '/']).next().unwrap_or("").to_string()
    }
}

fn session_hash(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("as{h:016x}")
}

/// Sessions of the default output with their volume objects (re-enumerated on every request: a closed or replaced
/// session can never be addressed by a stale id).
fn sessions(en: &IMMDeviceEnumerator) -> Result<Vec<(AppSession, ISimpleAudioVolume)>, DeskError> {
    unsafe {
        let dev = en
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|_| DeskError::Unavailable)?;
        let mgr: IAudioSessionManager2 = dev
            .Activate(CLSCTX_ALL, None)
            .map_err(|_| DeskError::Unavailable)?;
        let list = mgr
            .GetSessionEnumerator()
            .map_err(|_| DeskError::Unavailable)?;
        let n = list.GetCount().unwrap_or(0).min(64);
        let mut out = Vec::new();
        for i in 0..n {
            let Ok(c) = list.GetSession(i) else { continue };
            let Ok(c2) = c.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let state = c2.GetState().unwrap_or(AudioSessionStateExpired);
            if state == AudioSessionStateExpired {
                continue;
            }
            let Ok(inst) = c2.GetSessionInstanceIdentifier() else {
                continue;
            };
            let inst_s = inst.to_string().unwrap_or_default();
            CoTaskMemFree(Some(inst.0 as *const _));
            let Ok(vol) = c2.cast::<ISimpleAudioVolume>() else {
                continue;
            };
            let system = c2.IsSystemSoundsSession() == windows_core::HRESULT(0);
            let pid = c2.GetProcessId().unwrap_or(0);
            out.push((
                AppSession {
                    id: session_hash(&inst_s),
                    app: if system { String::new() } else { exe_of(pid) },
                    pid,
                    system,
                    active: state == AudioSessionStateActive,
                    volume: vol
                        .GetMasterVolume()
                        .map(|v| (v.clamp(0.0, 1.0) * 100.0).round() as u32)
                        .unwrap_or(0),
                    muted: vol.GetMute().map(|m| m.as_bool()).unwrap_or(false),
                },
                vol,
            ));
        }
        Ok(out)
    }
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
            inputs: Vec::new(),
            input: None,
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
                        Cmd::Sessions(r) => {
                            let _ = r.send(Err(DeskError::Unavailable));
                        }
                        Cmd::SetSession { reply, .. } => {
                            let _ = reply.send(Err(DeskError::Unavailable));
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
        let mut next = read(b, outputs);
        (next.inputs, next.input) = capture_endpoints(&en);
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
            Cmd::Sessions(reply) => {
                let _ = reply.send(sessions(&en).map(|v| v.into_iter().map(|(s, _)| s).collect()));
            }
            Cmd::SetSession {
                id,
                volume,
                mute,
                reply,
            } => {
                let r = sessions(&en).and_then(|v| {
                    let (s, vol) = v
                        .into_iter()
                        .find(|(s, _)| s.id == id)
                        .ok_or(DeskError::StaleSession)?;
                    unsafe {
                        if let Some(p) = volume {
                            vol.SetMasterVolume(p.min(100) as f32 / 100.0, &OWN_CONTEXT)
                                .map_err(|_| DeskError::Refused)?;
                        }
                        if let Some(m) = mute {
                            vol.SetMute(m, &OWN_CONTEXT)
                                .map_err(|_| DeskError::Refused)?;
                        }
                        Ok(AppSession {
                            volume: vol
                                .GetMasterVolume()
                                .map(|v| (v.clamp(0.0, 1.0) * 100.0).round() as u32)
                                .unwrap_or(s.volume),
                            muted: vol.GetMute().map(|m| m.as_bool()).unwrap_or(s.muted),
                            ..s
                        })
                    }
                });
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
