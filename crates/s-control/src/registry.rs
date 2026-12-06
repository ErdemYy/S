//! Builds the capability registry from what Windows reports right now. A capability is `available` only when the
//! adapter actually found the API / hardware; otherwise it carries the reason and the Windows Settings fallback.
use crate::model::*;
use crate::os::{Host, Os};

pub fn build(os: &dyn Os, host: &dyn Host, now: f64) -> Vec<Capability> {
    let d = os.displays();
    let n = os.network();
    let dev = os.devices();
    let p = os.power();
    let audio = host.audio_available();
    let a = |ok: bool| {
        if ok {
            Avail::Available
        } else {
            Avail::Unavailable
        }
    };
    let mut out = Vec::with_capacity(CapId::ALL.len());
    for id in CapId::ALL {
        let c = match id {
            CapId::MasterVolume => Capability::new(
                id,
                audio,
                &["set", "step", "mute"],
                reason(audio, "ctl.r.noAudio"),
                now,
            ),
            CapId::AppVolume => Capability::new(
                id,
                audio,
                &["set", "mute"],
                reason(audio, "ctl.r.noAudio"),
                now,
            ),
            CapId::AudioDevices => {
                Capability::new(id, audio, &["list"], reason(audio, "ctl.r.noAudio"), now)
            }
            CapId::DefaultAudioDevice => Capability::redirect(id, "ctl.r.noDefaultDeviceApi", now),
            CapId::DisplayInfo => Capability::new(
                id,
                d.avail,
                &["list"],
                reason(d.avail, "ctl.r.noDisplayInfo"),
                now,
            ),
            CapId::InternalBrightness | CapId::ExternalBrightness => {
                let internal = id == CapId::InternalBrightness;
                let ds: Vec<&Display> = d.list.iter().filter(|x| x.internal == internal).collect();
                if ds.is_empty() {
                    Capability::new(
                        id,
                        Avail::Unsupported,
                        &[],
                        Some(if internal {
                            "ctl.r.noInternalPanel"
                        } else {
                            "ctl.r.noExternal"
                        }),
                        now,
                    )
                } else if ds.iter().any(|x| x.brightness.avail == Avail::Available) {
                    Capability::new(id, Avail::Available, &["set", "step"], None, now)
                } else {
                    let r = ds.iter().find_map(|x| x.brightness.reason.clone());
                    let mut c = Capability::new(id, Avail::Unsupported, &[], None, now);
                    c.reason = r.or_else(|| Some("ctl.r.noBrightness".into()));
                    c
                }
            }
            CapId::DisplayMode => Capability::new(
                id,
                d.avail,
                &["mode", "orientation", "keep", "revert"],
                reason(d.avail, "ctl.r.noDisplayInfo"),
                now,
            ),
            CapId::DisplayTopology => {
                if d.list.len() >= 2 {
                    Capability::new(id, Avail::Available, &["extend", "clone"], None, now)
                } else {
                    Capability::new(
                        id,
                        Avail::Unsupported,
                        &[],
                        Some("ctl.r.singleDisplay"),
                        now,
                    )
                }
            }
            CapId::NightLight => Capability::redirect(id, "ctl.r.noNightLightApi", now),
            CapId::NetworkStatus => {
                let ok = n.connectivity != Connectivity::Unknown || !n.adapters.is_empty();
                Capability::new(
                    id,
                    a(ok),
                    &["status"],
                    (!ok).then_some("ctl.r.noNetwork"),
                    now,
                )
            }
            CapId::WifiInfo => {
                let mut c = Capability::new(id, n.wifi.avail, &["status", "list"], None, now);
                c.reason = n.wifi.reason.clone();
                c
            }
            CapId::WifiConnect => {
                let mut c =
                    Capability::new(id, n.wifi.avail, &["connect", "disconnect"], None, now);
                c.reason = n.wifi.reason.clone();
                c
            }
            CapId::WifiRadio | CapId::BluetoothRadio => {
                let kind = if id == CapId::WifiRadio {
                    RadioKind::Wifi
                } else {
                    RadioKind::Bluetooth
                };
                match n.radios.iter().find(|r| r.kind == kind) {
                    Some(r) if r.controllable => {
                        Capability::new(id, Avail::Available, &["on", "off"], None, now)
                    }
                    Some(r) => {
                        let mut c = Capability::new(id, r.avail, &[], None, now);
                        c.reason = r
                            .reason
                            .clone()
                            .or_else(|| Some("ctl.r.radioDenied".into()));
                        if c.avail == Avail::Available {
                            c.avail = Avail::Unsupported;
                        }
                        c
                    }
                    None => {
                        Capability::new(id, Avail::Unsupported, &[], Some("ctl.r.noRadio"), now)
                    }
                }
            }
            CapId::BluetoothDevices | CapId::DeviceList => Capability::new(
                id,
                dev.avail,
                &["list"],
                reason(dev.avail, "ctl.r.noDevices"),
                now,
            ),
            CapId::DeviceBattery => {
                let any = dev.list.iter().any(|x| x.battery.is_some());
                if any {
                    Capability::new(id, Avail::Available, &["read"], None, now)
                } else {
                    Capability::new(
                        id,
                        Avail::Unsupported,
                        &[],
                        Some("ctl.r.noDeviceBattery"),
                        now,
                    )
                }
            }
            CapId::Battery => Capability::new(id, Avail::Available, &["read"], None, now),
            CapId::PowerPlan => Capability::new(
                id,
                p.plans_avail,
                &["list", "set"],
                reason(p.plans_avail, "ctl.r.noPlans"),
                now,
            ),
            CapId::Lock => Capability::new(id, Avail::Available, &["lock"], None, now),
            CapId::Sleep => Capability::new(
                id,
                a(p.can_sleep),
                &["sleep"],
                (!p.can_sleep).then_some("ctl.r.noSleep"),
                now,
            ),
            CapId::Hibernate => Capability::new(
                id,
                if p.can_hibernate {
                    Avail::Available
                } else {
                    Avail::Unsupported
                },
                &["hibernate"],
                (!p.can_hibernate).then_some("ctl.r.noHibernate"),
                now,
            ),
            CapId::Shutdown | CapId::Restart | CapId::ScheduledPower => Capability::new(
                id,
                Avail::Available,
                &["now", "schedule", "cancel"],
                None,
                now,
            ),
            CapId::AppLaunch => Capability::new(id, Avail::Available, &["launch"], None, now),
            CapId::WindowControl => Capability::new(
                id,
                Avail::Available,
                &[
                    "focus",
                    "minimize",
                    "maximize",
                    "restore",
                    "snap",
                    "center",
                    "nextMonitor",
                ],
                None,
                now,
            ),
            CapId::WindowClose => Capability::new(id, Avail::Available, &["close"], None, now),
            CapId::FileActions => {
                let ok = !host.roots().is_empty();
                Capability::new(
                    id,
                    if ok {
                        Avail::Available
                    } else {
                        Avail::PermissionRequired
                    },
                    &["open", "reveal", "copy", "move", "rename", "newFolder"],
                    (!ok).then_some("ctl.r.noRoots"),
                    now,
                )
            }
            CapId::Clipboard => {
                Capability::new(id, Avail::Available, &["read", "write"], None, now)
            }
            CapId::Snippets => Capability::new(
                id,
                Avail::Available,
                &["save", "copy", "edit", "remove"],
                None,
                now,
            ),
            CapId::Screenshot => Capability::new(
                id,
                Avail::Available,
                &["display", "window", "clipboard", "file"],
                None,
                now,
            ),
            CapId::RegionCapture => {
                let mut c = Capability::redirect(id, "ctl.r.regionViaSnip", now);
                c.settings = Some(SettingsPage::Snip);
                c
            }
            CapId::SettingsLinks => Capability::new(id, Avail::Available, &["open"], None, now),
        };
        out.push(c);
    }
    out
}

fn reason(a: Avail, key: &'static str) -> Option<&'static str> {
    (a != Avail::Available).then_some(key)
}
