//! Engine rules with fake adapters: validation, backend risk, origin limits, single-use plan-bound approvals,
//! stale-target refusal, display revert and power countdown / cancel. Nothing here touches Windows.
use crate::action::*;
use crate::engine::*;
use crate::model::*;
use crate::os::{Host, Os};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const WIN: &str = "1a2b-10-abc";

#[derive(Default)]
struct FakeOs {
    calls: Mutex<Vec<String>>,
    window_gen: AtomicU32,
    reverted: Arc<AtomicBool>,
    suspended: AtomicBool,
    radio_allowed: bool,
}

impl FakeOs {
    fn rec(&self, s: &str) {
        self.calls.lock().unwrap().push(s.into());
    }
    fn called(&self, s: &str) -> bool {
        self.calls.lock().unwrap().iter().any(|c| c == s)
    }
}

fn display(key: &str, internal: bool) -> Display {
    Display {
        key: key.into(),
        name: None,
        internal,
        primary: internal,
        mode: DisplayMode {
            width: 1920,
            height: 1080,
            hz: 60,
        },
        dpi: 96,
        orientation: Orientation::Landscape,
        brightness: Brightness {
            avail: Avail::Available,
            percent: Some(40),
            via: Some(BrightnessVia::Wmi),
            reason: None,
        },
        modes: vec![
            DisplayMode {
                width: 1920,
                height: 1080,
                hz: 60,
            },
            DisplayMode {
                width: 1280,
                height: 720,
                hz: 60,
            },
        ],
    }
}

impl Os for FakeOs {
    fn displays(&self) -> Displays {
        Displays {
            avail: Avail::Available,
            list: vec![display(r"\\.\DISPLAY1", true)],
            pending: None,
        }
    }
    fn set_brightness(&self, _: &str, p: u8) -> Result<Option<u8>, CtlError> {
        self.rec("brightness");
        Ok(Some(p))
    }
    fn apply_display(&self, _: &Action) -> Result<Box<dyn FnOnce() + Send>, CtlError> {
        self.rec("applyDisplay");
        let r = self.reverted.clone();
        Ok(Box::new(move || r.store(true, Ordering::SeqCst)))
    }
    fn network(&self) -> Network {
        Network {
            connectivity: Connectivity::Internet,
            adapters: vec![],
            wifi: Wifi {
                avail: Avail::Available,
                reason: None,
                connected: Some("home".into()),
                signal: Some(80),
                networks: vec![
                    WifiNet {
                        ssid: "home".into(),
                        signal: 80,
                        secured: true,
                        known: true,
                        connected: true,
                    },
                    WifiNet {
                        ssid: "cafe".into(),
                        signal: 40,
                        secured: false,
                        known: false,
                        connected: false,
                    },
                ],
            },
            radios: vec![Radio {
                kind: RadioKind::Wifi,
                avail: Avail::Available,
                on: Some(true),
                controllable: self.radio_allowed,
                reason: (!self.radio_allowed).then(|| "ctl.r.radioDenied".into()),
            }],
        }
    }
    fn set_radio(&self, _: RadioKind, on: bool) -> Result<Option<bool>, CtlError> {
        self.rec("radio");
        Ok(Some(on))
    }
    fn wifi_connect(&self, _: &str) -> Result<(), CtlError> {
        self.rec("wifiConnect");
        Ok(())
    }
    fn wifi_disconnect(&self) -> Result<(), CtlError> {
        self.rec("wifiDisconnect");
        Ok(())
    }
    fn devices(&self) -> Devices {
        Devices {
            avail: Avail::Available,
            list: vec![],
        }
    }
    fn power(&self) -> Power {
        Power {
            plans: vec![PowerPlan {
                id: "381b4222-f694-41f0-9685-ff5bb260df2e".into(),
                name: "Balanced".into(),
                active: true,
            }],
            plans_avail: Avail::Available,
            can_sleep: true,
            can_hibernate: false,
            pending: None,
        }
    }
    fn set_power_plan(&self, _: &str) -> Result<(), CtlError> {
        self.rec("plan");
        Ok(())
    }
    fn lock(&self) -> Result<(), CtlError> {
        self.rec("lock");
        Ok(())
    }
    fn suspend(&self, _: bool) -> Result<(), CtlError> {
        self.suspended.store(true, Ordering::SeqCst);
        Ok(())
    }
    fn shutdown(&self, restart: bool, grace: u32) -> Result<(), CtlError> {
        self.rec(&format!(
            "{}:{grace}",
            if restart { "restart" } else { "shutdown" }
        ));
        Ok(())
    }
    fn abort_shutdown(&self) -> Result<(), CtlError> {
        self.rec("abort");
        Ok(())
    }
    fn windows(&self) -> Vec<WindowRow> {
        vec![]
    }
    fn window_fingerprint(&self, k: &s_window::WindowKey) -> Result<String, CtlError> {
        Ok(format!(
            "{}#{}",
            win_key_text(k),
            self.window_gen.load(Ordering::SeqCst)
        ))
    }
    fn window_op(&self, _: &s_window::WindowKey, _: WinOp) -> Result<(), CtlError> {
        self.rec("windowOp");
        Ok(())
    }
    fn close_window(&self, _: &s_window::WindowKey) -> Result<(), CtlError> {
        self.rec("close");
        Ok(())
    }
    fn clipboard_read(&self) -> Result<Option<String>, CtlError> {
        Ok(None)
    }
    fn clipboard_write(&self, _: &str) -> Result<(), CtlError> {
        self.rec("clip");
        Ok(())
    }
    fn capture(&self, _: &CaptureTarget) -> Result<Vec<u8>, CtlError> {
        Ok(vec![1, 2, 3])
    }
    fn capture_to_clipboard(&self, _: &CaptureTarget) -> Result<(), CtlError> {
        self.rec("shotClip");
        Ok(())
    }
    fn open_settings(&self, p: SettingsPage) -> Result<(), CtlError> {
        self.rec(p.uri());
        Ok(())
    }
    fn open_path(&self, _: &std::path::Path, reveal: bool) -> Result<(), CtlError> {
        self.rec(if reveal { "reveal" } else { "open" });
        Ok(())
    }
    fn save_png(&self, _: &[u8]) -> Result<bool, CtlError> {
        Ok(true)
    }
}

struct FakeHost {
    volume: Mutex<u8>,
    session_alive: AtomicBool,
    launched: AtomicBool,
    roots: Mutex<Vec<(String, String, std::path::PathBuf)>>,
}

impl Host for FakeHost {
    fn master_volume(&self) -> Option<u8> {
        Some(*self.volume.lock().unwrap())
    }
    fn set_master_volume(&self, p: u8) -> Result<(), CtlError> {
        *self.volume.lock().unwrap() = p;
        Ok(())
    }
    fn set_master_mute(&self, _: bool) -> Result<(), CtlError> {
        Ok(())
    }
    fn audio_available(&self) -> Avail {
        Avail::Available
    }
    fn session_fingerprint(&self, s: &str) -> Result<String, CtlError> {
        if self.session_alive.load(Ordering::SeqCst) {
            Ok(s.into())
        } else {
            Err(CtlError::Stale)
        }
    }
    fn set_session_volume(&self, _: &str, p: u8) -> Result<u8, CtlError> {
        Ok(p)
    }
    fn set_session_mute(&self, _: &str, _: bool) -> Result<(), CtlError> {
        Ok(())
    }
    fn app_fingerprint(&self, a: &str) -> Result<String, CtlError> {
        if a == "k:code" {
            Ok("code-fp".into())
        } else {
            Err(CtlError::NotFound)
        }
    }
    fn app_name(&self, _: &str) -> Option<String> {
        Some("VS Code".into())
    }
    fn launch_app(&self, _: &str) -> Result<String, CtlError> {
        self.launched.store(true, Ordering::SeqCst);
        Ok("launch.r.started".into())
    }
    fn roots(&self) -> Vec<(String, String, std::path::PathBuf)> {
        self.roots.lock().unwrap().clone()
    }
}

struct Rig {
    os: Arc<FakeOs>,
    host: Arc<FakeHost>,
    events: Arc<Mutex<Vec<Event>>>,
    e: Engine,
}

fn rig_with(os: FakeOs) -> Rig {
    let os = Arc::new(os);
    let host = Arc::new(FakeHost {
        volume: Mutex::new(50),
        session_alive: AtomicBool::new(true),
        launched: AtomicBool::new(false),
        roots: Mutex::new(Vec::new()),
    });
    let events = Arc::new(Mutex::new(Vec::new()));
    let ev = events.clone();
    let e = Engine::new(
        os.clone(),
        host.clone(),
        Arc::new(move |x| ev.lock().unwrap().push(x)),
    )
    .with_timings(Duration::from_millis(150), Duration::from_millis(150));
    Rig {
        os,
        host,
        events,
        e,
    }
}
fn rig() -> Rig {
    rig_with(FakeOs::default())
}

#[test]
fn validation_refuses_bad_fields() {
    let bad = [
        Action::SetMasterVolume { percent: 101 },
        Action::StepMasterVolume { delta: 0 },
        Action::StepBrightness {
            display: r"\\.\DISPLAY1".into(),
            delta: 90,
        },
        Action::SetBrightness {
            display: "C:\\x".into(),
            percent: 10,
        },
        Action::SetDisplayMode {
            display: r"\\.\DISPLAY1".into(),
            width: 1,
            height: 1,
            hz: 60,
        },
        Action::WifiConnect { ssid: "".into() },
        Action::WifiConnect {
            ssid: "x".repeat(33),
        },
        Action::SetPowerPlan {
            plan: "not-a-guid".into(),
        },
        Action::Shutdown {
            delay_s: MAX_DELAY_S + 1,
        },
        Action::LaunchApp {
            app: "C:\\Windows\\cmd.exe".into(),
        },
        Action::LaunchApp {
            app: "calc.exe /c del".into(),
        },
        Action::RenameItem {
            item: "i1".into(),
            name: "..\\evil".into(),
        },
        Action::RenameItem {
            item: "i1".into(),
            name: "CON.txt".into(),
        },
        Action::RenameItem {
            item: "i1".into(),
            name: "a.".into(),
        },
        Action::NewFolder {
            parent: "i1".into(),
            name: "a/b".into(),
        },
        Action::ClipboardWrite {
            text: String::new(),
        },
        Action::ClipboardWrite {
            text: "x".repeat(MAX_CLIP + 1),
        },
        Action::Window {
            window: "zz".into(),
            op: WinOp::Focus,
        },
        Action::CloseWindow {
            window: "1-2-3-4".into(),
        },
        Action::Screenshot {
            target: CaptureTarget::Display {
                display: "DISPLAY1".into(),
            },
            to: CaptureTo::File,
        },
    ];
    let r = rig();
    for a in bad {
        assert!(
            matches!(
                r.e.direct(a.clone(), Origin::User),
                Err(CtlError::Invalid(_))
            ),
            "{a:?}"
        );
        assert!(
            matches!(r.e.plan(a.clone(), Origin::User), Err(CtlError::Invalid(_))),
            "{a:?}"
        );
    }
    // unknown fields / kinds are refused at deserialisation
    assert!(serde_json::from_str::<Action>(r#"{"kind":"runCommand","cmd":"calc"}"#).is_err());
    assert!(
        serde_json::from_str::<Action>(
            r#"{"kind":"setMasterVolume","percent":5,"risk":"readOnly"}"#
        )
        .is_err()
    );
}

#[test]
fn risk_is_decided_by_the_backend() {
    use Risk::*;
    let cases = [
        (Action::SetMasterVolume { percent: 3 }, Direct),
        (
            Action::OpenSettings {
                page: SettingsPage::Sound,
            },
            Direct,
        ),
        (
            Action::LaunchApp {
                app: "k:code".into(),
            },
            Confirm,
        ),
        (Action::Lock, Confirm),
        (
            Action::SetRadio {
                radio: RadioKind::Wifi,
                on: true,
            },
            Confirm,
        ),
        (
            Action::SetRadio {
                radio: RadioKind::Wifi,
                on: false,
            },
            HighRisk,
        ),
        (Action::WifiDisconnect, HighRisk),
        (Action::Sleep, HighRisk),
        (Action::Shutdown { delay_s: 0 }, HighRisk),
        (Action::Restart { delay_s: 3600 }, HighRisk),
        (
            Action::MoveItem {
                item: "a".into(),
                dest: "b".into(),
            },
            Confirm,
        ),
        (
            Action::SetDisplayMode {
                display: r"\\.\DISPLAY1".into(),
                width: 1280,
                height: 720,
                hz: 60,
            },
            Confirm,
        ),
    ];
    for (a, risk) in cases {
        assert_eq!(a.risk(), risk, "{a:?}");
    }
    let r = rig();
    assert_eq!(
        r.e.direct(Action::Lock, Origin::User),
        Err(CtlError::NeedsApproval)
    );
    assert_eq!(
        r.e.direct(Action::Shutdown { delay_s: 0 }, Origin::User),
        Err(CtlError::NeedsApproval)
    );
    assert!(r.os.calls.lock().unwrap().is_empty(), "nothing ran");
}

#[test]
fn origins_are_limited() {
    let r = rig();
    for a in [
        Action::Shutdown { delay_s: 60 },
        Action::Restart { delay_s: 60 },
        Action::Sleep,
        Action::WifiDisconnect,
        Action::MoveItem {
            item: "a".into(),
            dest: "b".into(),
        },
        Action::RenameItem {
            item: "a".into(),
            name: "b".into(),
        },
        Action::CloseWindow { window: WIN.into() },
        Action::ClipboardWrite { text: "x".into() },
    ] {
        assert_eq!(
            r.e.plan(a.clone(), Origin::Automation).map(|_| ()),
            Err(CtlError::NotAllowed),
            "{a:?}"
        );
    }
    assert!(
        r.e.plan(Action::Shutdown { delay_s: 60 }, Origin::Assistant)
            .is_ok(),
        "the Assistant may propose"
    );
    assert_eq!(
        r.e.direct(Action::KeepDisplay, Origin::Assistant),
        Err(CtlError::NotAllowed)
    );
}

#[test]
fn direct_actions_run_and_report_real_values() {
    let r = rig();
    let o =
        r.e.direct(Action::StepMasterVolume { delta: -10 }, Origin::User)
            .unwrap();
    assert_eq!(o.verified.as_deref(), Some("40%"));
    let o =
        r.e.direct(
            Action::SetBrightness {
                display: r"\\.\DISPLAY1".into(),
                percent: 70,
            },
            Origin::User,
        )
        .unwrap();
    assert_eq!(o.verified.as_deref(), Some("70%"));
    r.e.direct(
        Action::OpenSettings {
            page: SettingsPage::Bluetooth,
        },
        Origin::User,
    )
    .unwrap();
    assert!(r.os.called("ms-settings:bluetooth"));
    assert!(
        r.events
            .lock()
            .unwrap()
            .iter()
            .any(|x| matches!(x, Event::Done { kind, .. } if kind == "setBrightness"))
    );
}

#[test]
fn tokens_are_single_use_bound_and_unforgeable() {
    let r = rig();
    let p =
        r.e.plan(
            Action::LaunchApp {
                app: "k:code".into(),
            },
            Origin::User,
        )
        .unwrap();
    assert_eq!(p.risk, Risk::Confirm);
    assert!(p.lines.iter().any(|l| l.v == "VS Code"));
    assert!(
        !r.host.launched.load(Ordering::SeqCst),
        "planning runs nothing"
    );
    r.e.execute(&p.token).unwrap();
    assert!(r.host.launched.load(Ordering::SeqCst));
    assert_eq!(r.e.execute(&p.token), Err(CtlError::Token), "single use");
    assert_eq!(
        r.e.execute("0123456789abcdef0123456789abcdef"),
        Err(CtlError::Token),
        "cannot be minted"
    );
    assert_eq!(r.e.execute("../../x"), Err(CtlError::Token));
    let p2 = r.e.plan(Action::Lock, Origin::User).unwrap();
    r.e.reject(&p2.token);
    assert_eq!(
        r.e.execute(&p2.token),
        Err(CtlError::Token),
        "rejected plans are gone"
    );
    assert!(!r.os.called("lock"));
    // unknown app → no plan at all
    assert_eq!(
        r.e.plan(
            Action::LaunchApp {
                app: "k:nope".into()
            },
            Origin::User
        )
        .map(|_| ()),
        Err(CtlError::NotFound)
    );
}

#[test]
fn stale_targets_are_refused() {
    let r = rig();
    let p =
        r.e.plan(Action::CloseWindow { window: WIN.into() }, Origin::User)
            .unwrap();
    r.os.window_gen.fetch_add(1, Ordering::SeqCst); // the window was recycled meanwhile
    assert_eq!(r.e.execute(&p.token), Err(CtlError::Stale));
    assert!(!r.os.called("close"));
    let p =
        r.e.plan(
            Action::SetAppVolume {
                session: "s1".into(),
                percent: 20,
            },
            Origin::User,
        )
        .unwrap();
    r.host.session_alive.store(false, Ordering::SeqCst);
    assert_eq!(r.e.execute(&p.token), Err(CtlError::Stale));
    // unsupported targets never get a plan
    let unknown_mode = Action::SetDisplayMode {
        display: r"\\.\DISPLAY1".into(),
        width: 800,
        height: 600,
        hz: 60,
    };
    assert!(matches!(
        r.e.plan(unknown_mode, Origin::User),
        Err(CtlError::Unsupported(_))
    ));
    assert!(
        matches!(
            r.e.plan(
                Action::WifiConnect {
                    ssid: "cafe".into()
                },
                Origin::User
            ),
            Err(CtlError::Unsupported(_))
        ),
        "no saved profile"
    );
    assert!(
        matches!(
            r.e.plan(
                Action::SetTopology {
                    topology: Topology::Extend
                },
                Origin::User
            ),
            Err(CtlError::Unsupported(_))
        ),
        "one display"
    );
    assert!(matches!(
        r.e.plan(Action::Hibernate, Origin::User),
        Err(CtlError::Unsupported(_))
    ));
    assert!(
        matches!(
            r.e.plan(
                Action::SetRadio {
                    radio: RadioKind::Wifi,
                    on: false
                },
                Origin::User
            ),
            Err(CtlError::Unsupported(_))
        ),
        "Windows denied radio access"
    );
}

#[test]
fn display_changes_revert_unless_kept() {
    let r = rig();
    let a = Action::SetDisplayMode {
        display: r"\\.\DISPLAY1".into(),
        width: 1280,
        height: 720,
        hz: 60,
    };
    let p = r.e.plan(a.clone(), Origin::User).unwrap();
    assert!(p.warnings.contains(&"ctl.w.revert".to_string()));
    r.e.execute(&p.token).unwrap();
    assert!(r.e.displays().pending.is_some());
    std::thread::sleep(Duration::from_millis(400));
    assert!(
        r.os.reverted.load(Ordering::SeqCst),
        "reverted automatically"
    );
    assert!(r.e.displays().pending.is_none());

    let r = rig();
    let p = r.e.plan(a, Origin::User).unwrap();
    r.e.execute(&p.token).unwrap();
    r.e.direct(Action::KeepDisplay, Origin::User).unwrap();
    std::thread::sleep(Duration::from_millis(400));
    assert!(!r.os.reverted.load(Ordering::SeqCst), "kept");
    assert_eq!(
        r.e.direct(Action::RevertDisplay, Origin::User),
        Err(CtlError::NotFound)
    );
}

#[test]
fn an_old_revert_timer_never_reverts_a_newer_change() {
    let r = rig(); // revert window 150 ms
    let a = Action::SetDisplayMode {
        display: r"\\.\DISPLAY1".into(),
        width: 1280,
        height: 720,
        hz: 60,
    };
    let p = r.e.plan(a.clone(), Origin::User).unwrap();
    r.e.execute(&p.token).unwrap();
    r.e.direct(Action::KeepDisplay, Origin::User).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    // a second change while the first change's timer is still sleeping
    let p = r.e.plan(a, Origin::User).unwrap();
    r.e.execute(&p.token).unwrap();
    std::thread::sleep(Duration::from_millis(90)); // first timer has fired (t≈190), second has not (due t≈250)
    assert!(
        !r.os.reverted.load(Ordering::SeqCst),
        "first timer must not take the second change"
    );
    assert!(r.e.displays().pending.is_some());
    std::thread::sleep(Duration::from_millis(250));
    assert!(
        r.os.reverted.load(Ordering::SeqCst),
        "second change reverted by its own timer"
    );
}

#[test]
fn exit_reverts_pending_display_and_cancels_s_countdown() {
    let r = rig_with(FakeOs::default());
    let a = Action::SetDisplayMode {
        display: r"\\.\DISPLAY1".into(),
        width: 1280,
        height: 720,
        hz: 60,
    };
    let p = r.e.plan(a, Origin::User).unwrap();
    r.e.execute(&p.token).unwrap();
    let p = r.e.plan(Action::Sleep, Origin::User).unwrap();
    r.e.execute(&p.token).unwrap();
    r.e.shutdown();
    assert!(r.os.reverted.load(Ordering::SeqCst), "reverted at exit");
    assert!(r.e.displays().pending.is_none() && r.e.power().pending.is_none());
    std::thread::sleep(Duration::from_millis(400));
    assert!(
        !r.os.suspended.load(Ordering::SeqCst),
        "countdown cancelled at exit"
    );
}

#[test]
fn power_uses_windows_timer_or_cancellable_countdown() {
    let r = rig();
    let p =
        r.e.plan(Action::Shutdown { delay_s: 0 }, Origin::User)
            .unwrap();
    assert!(
        p.warnings.contains(&"ctl.w.unsaved".to_string())
            && p.warnings.contains(&"ctl.w.windowsTimer".to_string())
    );
    let o = r.e.execute(&p.token).unwrap();
    assert_eq!(o.pending.as_deref(), Some("ctl.p.windowsTimer"));
    assert!(
        r.os.called(&format!("shutdown:{MIN_GRACE_S}")),
        "never shorter than the grace period"
    );
    assert_eq!(
        r.e.power().pending.unwrap().mechanism,
        PowerMechanism::WindowsTimer
    );
    r.e.direct(Action::CancelPower, Origin::User).unwrap();
    assert!(r.os.called("abort"));
    assert!(r.e.power().pending.is_none());

    let p = r.e.plan(Action::Sleep, Origin::User).unwrap();
    r.e.execute(&p.token).unwrap();
    r.e.direct(Action::CancelPower, Origin::User).unwrap();
    std::thread::sleep(Duration::from_millis(400));
    assert!(
        !r.os.suspended.load(Ordering::SeqCst),
        "cancelled countdown never suspends"
    );

    let p = r.e.plan(Action::Sleep, Origin::User).unwrap();
    r.e.execute(&p.token).unwrap();
    std::thread::sleep(Duration::from_millis(400));
    assert!(r.os.suspended.load(Ordering::SeqCst));
}

#[test]
fn registry_reports_real_support_and_redirects() {
    let r = rig_with(FakeOs {
        radio_allowed: true,
        ..Default::default()
    });
    let caps = r.e.capabilities();
    assert_eq!(caps.len(), CapId::ALL.len());
    let get = |id| caps.iter().find(|c| c.id == id).unwrap();
    assert!(
        get(CapId::DefaultAudioDevice).redirect_only,
        "no documented API → Settings only"
    );
    assert!(get(CapId::NightLight).redirect_only);
    assert_eq!(get(CapId::DisplayTopology).avail, Avail::Unsupported);
    assert_eq!(get(CapId::ExternalBrightness).avail, Avail::Unsupported);
    assert_eq!(get(CapId::InternalBrightness).avail, Avail::Available);
    assert_eq!(get(CapId::WifiRadio).avail, Avail::Available);
    assert_eq!(get(CapId::Hibernate).avail, Avail::Unsupported);
    assert_eq!(
        get(CapId::DeviceBattery).avail,
        Avail::Unsupported,
        "never estimated"
    );
    assert!(get(CapId::Shutdown).approval && get(CapId::Shutdown).risk == Risk::HighRisk);
    assert!(!get(CapId::MasterVolume).approval);
    for c in &caps {
        assert!(
            c.avail == Avail::Available || c.reason.is_some(),
            "{:?} needs a reason",
            c.id
        );
    }
}

#[test]
fn settings_links_are_a_fixed_allowlist() {
    for p in SettingsPage::ALL {
        let u = p.uri();
        assert!(
            u.starts_with("ms-settings:") || u == "windowsdefender:" || u == "ms-screenclip:",
            "{u}"
        );
        assert!(!u.contains(' ') && !u.contains('/') && !u.contains('\\'));
    }
    assert!(
        serde_json::from_str::<SettingsPage>(r#""ms-settings:display""#).is_err(),
        "raw URIs are not accepted"
    );
}

#[test]
fn window_keys_round_trip_and_reject_junk() {
    let k = s_window::WindowKey {
        hwnd: 0x1a2b,
        pid: 4321,
        started: 133_000_000_000_000_000,
    };
    let t = win_key_text(&k);
    assert_eq!(parse_win_key(&t), Some(k));
    for bad in [
        "",
        "1-2",
        "1-2-3-4",
        "g-1-1",
        "1--1",
        "A-1-1",
        &"f".repeat(17),
    ] {
        assert!(parse_win_key(bad).is_none(), "{bad}");
    }
    assert!(
        display_ok(r"\\.\DISPLAY12")
            && !display_ok(r"\\.\DISPLAY")
            && !display_ok(r"\\.\DISPLAY1\..")
            && !display_ok("DISPLAY1")
    );
    assert!(file_name_ok("Rapor 2026.pdf") && !file_name_ok("nul") && !file_name_ok("a:b"));
}

#[test]
fn short_ids_hide_raw_device_ids() {
    let raw = r"Bluetooth#Bluetooth00:11:22:33:44:55-aa:bb:cc:dd:ee:ff";
    let id = short_id("bt", raw);
    assert!(id.starts_with("bt") && id.len() == 18 && !id.contains(':'));
    assert_eq!(id, short_id("bt", &raw.to_uppercase()));
}

fn temp_root(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!(
        "s-test-ctl-{tag}-{}",
        s_security::confirm::random_hex(4)
    ));
    std::fs::create_dir_all(d.join("docs")).unwrap();
    std::fs::create_dir_all(d.join("out")).unwrap();
    std::fs::write(d.join("docs").join("rapor.pdf"), b"%PDF-1.4 fixture").unwrap();
    std::fs::write(d.join("docs").join("setup.exe"), b"MZ fixture").unwrap();
    std::fs::write(d.join("out").join("rapor.pdf"), b"existing").unwrap();
    d
}

#[test]
fn file_actions_stay_in_roots_and_never_overwrite() {
    let r = rig();
    let root = temp_root("a");
    let outside = temp_root("b");
    *r.host.roots.lock().unwrap() = vec![("p:1".into(), "Proje".into(), root.clone())];
    let roots = r.e.roots();
    assert_eq!(roots.len(), 1);
    let kids = r.e.items.list(&roots[0].id).unwrap();
    let docs = kids.iter().find(|i| i.name == "docs").unwrap().id.clone();
    let out = kids.iter().find(|i| i.name == "out").unwrap().id.clone();
    let files = r.e.items.list(&docs).unwrap();
    let pdf = files
        .iter()
        .find(|i| i.name == "rapor.pdf")
        .unwrap()
        .clone();
    let exe = files
        .iter()
        .find(|i| i.name == "setup.exe")
        .unwrap()
        .clone();
    assert!(exe.open_blocked && !pdf.open_blocked);
    assert_eq!(pdf.rel, "docs/rapor.pdf");

    // search by extension, bounded to the roots (the other temp tree is never seen)
    let found = r.e.search_files("", Some("pdf")).unwrap();
    assert_eq!(found.len(), 2);
    assert!(found.iter().all(|i| i.root == "Proje"));
    assert!(matches!(
        r.e.search_files("x\u{7}", None),
        Err(CtlError::Invalid(_))
    ));

    // executables are never opened (reveal only)
    let p =
        r.e.plan(
            Action::OpenItem {
                item: exe.id.clone(),
            },
            Origin::User,
        )
        .map(|_| ());
    assert!(p.is_ok(), "planning an open is harmless");
    assert!(matches!(
        r.e.direct(
            Action::OpenItem {
                item: exe.id.clone()
            },
            Origin::User
        ),
        Err(CtlError::Unsupported(_))
    ));
    r.e.direct(
        Action::RevealItem {
            item: exe.id.clone(),
        },
        Origin::User,
    )
    .unwrap();

    // copy into a folder that already has the name: refused, existing file untouched
    let p =
        r.e.plan(
            Action::CopyItem {
                item: pdf.id.clone(),
                dest: out.clone(),
            },
            Origin::User,
        )
        .unwrap();
    assert!(p.warnings.contains(&"ctl.w.noOverwrite".to_string()));
    assert_eq!(
        r.e.execute(&p.token),
        Err(CtlError::Failed("ctl.r.exists".into()))
    );
    assert_eq!(
        std::fs::read(root.join("out").join("rapor.pdf")).unwrap(),
        b"existing"
    );

    // rename then move
    let p =
        r.e.plan(
            Action::RenameItem {
                item: pdf.id.clone(),
                name: "rapor-2026.pdf".into(),
            },
            Origin::User,
        )
        .unwrap();
    r.e.execute(&p.token).unwrap();
    assert!(root.join("docs").join("rapor-2026.pdf").exists());
    let moved =
        r.e.items
            .list(&docs)
            .unwrap()
            .into_iter()
            .find(|i| i.name == "rapor-2026.pdf")
            .unwrap();
    let p =
        r.e.plan(
            Action::MoveItem {
                item: moved.id.clone(),
                dest: out.clone(),
            },
            Origin::User,
        )
        .unwrap();
    r.e.execute(&p.token).unwrap();
    assert!(
        root.join("out").join("rapor-2026.pdf").exists()
            && !root.join("docs").join("rapor-2026.pdf").exists()
    );

    // a file that changed after it was listed is stale
    let p =
        r.e.plan(
            Action::RenameItem {
                item: exe.id.clone(),
                name: "x.exe".into(),
            },
            Origin::User,
        )
        .unwrap();
    std::thread::sleep(Duration::from_millis(20));
    std::fs::write(root.join("docs").join("setup.exe"), b"MZ changed meanwhile").unwrap();
    assert_eq!(r.e.execute(&p.token), Err(CtlError::Stale));

    // new folder; duplicate name refused
    let p =
        r.e.plan(
            Action::NewFolder {
                parent: out.clone(),
                name: "Yeni".into(),
            },
            Origin::User,
        )
        .unwrap();
    r.e.execute(&p.token).unwrap();
    let p =
        r.e.plan(
            Action::NewFolder {
                parent: out.clone(),
                name: "Yeni".into(),
            },
            Origin::User,
        )
        .unwrap();
    assert_eq!(
        r.e.execute(&p.token),
        Err(CtlError::Failed("ctl.r.exists".into()))
    );

    // ids are opaque and session-bound; revoking the root hides everything below it from new listings
    assert_eq!(
        r.e.items.list("it0000000000000000"),
        Err(CtlError::NotFound)
    );
    assert!(matches!(
        r.e.items.list(r"C:\Windows"),
        Err(CtlError::Invalid(_))
    ));
    r.host.roots.lock().unwrap().clear();
    assert!(r.e.roots().is_empty());
    assert!(matches!(
        r.e.search_files("rapor", None),
        Err(CtlError::PermissionRequired(_))
    ));
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&outside);
}

#[test]
fn copying_a_folder_into_itself_is_refused() {
    let r = rig();
    let root = temp_root("c");
    *r.host.roots.lock().unwrap() = vec![("p:1".into(), "Proje".into(), root.clone())];
    let top = r.e.roots().remove(0);
    let kids = r.e.items.list(&top.id).unwrap();
    let docs = kids.iter().find(|i| i.name == "docs").unwrap().id.clone();
    assert!(matches!(
        r.e.items.copy(&docs, &docs, false),
        Err(CtlError::Invalid(_))
    ));
    let _ = std::fs::remove_dir_all(&root);
}

struct FakeExtras {
    paused: AtomicBool,
}
impl crate::profiles::Extras for FakeExtras {
    fn pause_media(&self) -> Result<(), CtlError> {
        self.paused.store(true, Ordering::SeqCst);
        Ok(())
    }
    fn start_focus(&self, _: u32) -> Result<(), CtlError> {
        Err(CtlError::Failed("ctl.r.focusBusy".into()))
    }
    fn island_quiet(&self, _: bool) -> Result<(), CtlError> {
        Ok(())
    }
    fn workspace_name(&self, id: &str) -> Option<String> {
        (id == "ws1").then(|| "Geliştirme".into())
    }
    fn sessions(&self) -> Vec<(String, String)> {
        vec![("as0000000000000001".into(), "spotify.exe".into())]
    }
}

#[test]
fn profiles_validate_preview_and_report_each_step() {
    use crate::profiles::*;
    let base = Profile {
        id: String::new(),
        name: "Gece".into(),
        kind: ProfileKind::Night,
        volume: Some(20),
        app_volumes: vec![
            AppVolume {
                app: "spotify.exe".into(),
                percent: 30,
            },
            AppVolume {
                app: "discord.exe".into(),
                percent: 80,
            },
        ],
        brightness: Some(30),
        power_plan: Some("381b4222-f694-41f0-9685-ff5bb260df2e".into()),
        pause_media: true,
        focus_minutes: Some(25),
        island_quiet: Some(true),
        workspace_id: Some("ws1".into()),
    };
    for bad in [
        Profile {
            name: " ".into(),
            ..base.clone()
        },
        Profile {
            volume: Some(150),
            ..base.clone()
        },
        Profile {
            app_volumes: vec![AppVolume {
                app: r"C:\x\a.exe".into(),
                percent: 3,
            }],
            ..base.clone()
        },
        Profile {
            app_volumes: vec![AppVolume {
                app: "notes.txt".into(),
                percent: 3,
            }],
            ..base.clone()
        },
        Profile {
            focus_minutes: Some(1),
            ..base.clone()
        },
        Profile {
            power_plan: Some("high".into()),
            ..base.clone()
        },
        Profile {
            id: "../x".into(),
            ..base.clone()
        },
        Profile {
            volume: None,
            app_volumes: vec![],
            brightness: None,
            power_plan: None,
            pause_media: false,
            focus_minutes: None,
            island_quiet: None,
            workspace_id: None,
            ..base.clone()
        },
    ] {
        assert!(
            matches!(bad.validate(), Err(CtlError::Invalid(_))),
            "{bad:?}"
        );
    }
    // a profile cannot carry anything else (process kill, registry, security…)
    assert!(
        serde_json::from_str::<Profile>(
            r#"{"id":"","name":"G","kind":"gaming","killProcesses":["x.exe"]}"#
        )
        .is_err()
    );

    let r = rig();
    let x = FakeExtras {
        paused: AtomicBool::new(false),
    };
    let ps = Profiles::default();
    let plan = ps.plan(&r.e, &x, base).unwrap();
    assert!(plan.warnings.contains(&"ctl.w.noRollback".to_string()));
    let discord = plan
        .steps
        .iter()
        .find(|s| s.v.starts_with("discord.exe"))
        .unwrap();
    assert!(!discord.supported && discord.reason.as_deref() == Some("ctl.r.appNotPlaying"));
    assert!(
        *r.host.volume.lock().unwrap() == 50,
        "planning changed nothing"
    );
    let res = ps.apply(&r.e, &x, &plan.token).unwrap();
    assert_eq!(*r.host.volume.lock().unwrap(), 20);
    assert!(x.paused.load(Ordering::SeqCst));
    assert!(
        res.iter().any(|s| s.k == "ctl.pf.focus" && !s.ok),
        "a failed step is reported, not hidden"
    );
    assert!(
        res.iter()
            .any(|s| s.k == "ctl.pf.appVolume" && s.v.starts_with("discord") && !s.ok)
    );
    assert!(
        res.iter()
            .any(|s| s.k == "ctl.pf.workspace" && s.ok && s.result == "ctl.r.workspaceOffered")
    );
    assert!(r.os.called("plan"));
    assert_eq!(
        ps.apply(&r.e, &x, &plan.token),
        Err(CtlError::Token),
        "single use"
    );
}
