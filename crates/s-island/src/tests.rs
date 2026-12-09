use crate::arbiter::{Input, Surface, arbitrate, step};
use crate::fullscreen::{Foreground, UserState, classify, covers, hides};
use crate::keys::{self, Key, KeyError};
use crate::notify::{Moment, NoticeKind, Queue, Refusal, in_quiet, redact};
use crate::place;
use crate::settings::*;
use s_window::geom::{Monitor, Rect};

fn mon(key: &str, primary: bool, b: Rect, taskbar: i32, dpi: u32) -> Monitor {
    Monitor {
        key: key.into(),
        index: 0,
        primary,
        bounds: b,
        work: Rect::new(b.x, b.y, b.w, b.h - taskbar),
        dpi,
    }
}

fn three() -> Vec<Monitor> {
    vec![
        mon(
            "\\\\.\\DISPLAY1",
            true,
            Rect::new(0, 0, 2560, 1440),
            72,
            144,
        ),
        // left of primary: negative coordinates, 100 %
        mon(
            "\\\\.\\DISPLAY2",
            false,
            Rect::new(-1920, 200, 1920, 1080),
            40,
            96,
        ),
        // above primary at 125 %, taskbar not on this one
        mon(
            "\\\\.\\DISPLAY3",
            false,
            Rect::new(320, -1200, 1920, 1200),
            0,
            120,
        ),
    ]
}

// ── settings ──
#[test]
fn settings_defaults_and_normalisation() {
    let d = DesktopSettings::default().normalized();
    assert!(d.island.enabled && d.island.always_on_top && !d.dock.enabled && !d.startup.enabled);
    assert!(!d.media.visualizer, "audio analysis needs its own opt-in");
    assert_eq!(d.shortcuts.command, "Ctrl+Alt+Space");
    let mut s = DesktopSettings::default();
    s.island.offset_y = 9999;
    s.island.auto_collapse_ms = 1;
    s.island.notify_ms = 999_999;
    s.island.monitor = MonitorChoice::Chosen;
    s.island.monitor_key = "../../etc".into();
    s.island.order = vec![
        ActivityKind::Media,
        ActivityKind::Approval,
        ActivityKind::Media,
    ];
    s.island.fullscreen_exceptions = vec![
        "vlc.exe".into(),
        "VLC.EXE".into(),
        "C:\\games\\x.exe".into(),
        "notexe".into(),
    ];
    s.dock.apps = vec!["known:chrome".into(), "../x".into(), "known:chrome".into()];
    s.notify.per_minute = 0;
    s.notify.quiet_start = 5000;
    s.shortcuts.command = "ctrl+alt+space".into();
    s.shortcuts.assistant = "Ctrl+Alt+Space".into(); // duplicate → disabled
    s.shortcuts.island = "Win+I".into(); // invalid → disabled
    s.shortcuts.main = "A".into(); // no modifier → disabled
    let n = s.normalized();
    assert_eq!(n.island.offset_y, 48);
    assert_eq!(n.island.auto_collapse_ms, 2000);
    assert_eq!(n.island.notify_ms, 15_000);
    assert_eq!(
        n.island.monitor,
        MonitorChoice::Primary,
        "invalid key → primary"
    );
    assert!(n.island.monitor_key.is_empty());
    assert_eq!(
        n.island.order,
        vec![
            ActivityKind::Media,
            ActivityKind::Focus,
            ActivityKind::Automation,
            ActivityKind::Ai
        ]
    );
    assert_eq!(n.island.fullscreen_exceptions, vec!["vlc.exe".to_string()]);
    assert_eq!(n.dock.apps, vec!["known:chrome".to_string()]);
    assert_eq!(n.notify.per_minute, 1);
    assert_eq!(n.notify.quiet_start, 1439);
    assert_eq!(n.shortcuts.command, "Ctrl+Alt+Space");
    assert_eq!(n.shortcuts.assistant, "");
    assert_eq!(n.shortcuts.island, "");
    assert_eq!(n.shortcuts.main, "");
    assert_eq!(n.clone().normalized(), n, "idempotent");
}

#[test]
fn settings_parse_is_strict() {
    assert!(DesktopSettings::parse("{}").is_ok());
    assert_eq!(
        DesktopSettings::parse(r#"{"island":{"shell":"cmd"}}"#),
        Err("desk.err.invalid")
    );
    assert_eq!(
        DesktopSettings::parse(r#"{"sql":1}"#),
        Err("desk.err.invalid")
    );
    assert_eq!(
        DesktopSettings::parse(r#"{"island":{"size":"xxl"}}"#),
        Err("desk.err.invalid")
    );
    let big = format!(r#"{{"island":{{"monitorKey":"{}"}}}}"#, "a".repeat(20_000));
    assert_eq!(DesktopSettings::parse(&big), Err("desk.err.tooLarge"));
    let p = DesktopSettings::parse(r#"{"island":{"offsetY":300},"media":{"visualizer":true}}"#)
        .unwrap();
    assert_eq!(p.island.offset_y, 48);
    assert!(p.media.visualizer);
}

// ── shortcuts ──
#[test]
fn shortcut_specs() {
    let k = keys::parse("Ctrl+Alt+Space").unwrap();
    assert_eq!((k.vk(), k.mods()), (0x20, 0x4003));
    assert!(k.is_altgr());
    assert_eq!(
        keys::parse("ctrl + shift + p").unwrap().to_string(),
        "Ctrl+Shift+P"
    );
    assert_eq!(keys::parse("Alt+F9").unwrap().vk(), 0x78);
    assert_eq!(keys::parse("Ctrl+Alt+7").unwrap().vk(), 0x37);
    assert!(!keys::parse("Ctrl+Alt+Shift+A").unwrap().is_altgr());
    assert_eq!(keys::parse(""), Err(KeyError::Empty));
    assert_eq!(keys::parse("Win+Space"), Err(KeyError::WinKey));
    assert_eq!(keys::parse("Ctrl+A"), Err(KeyError::TooFewModifiers));
    assert_eq!(keys::parse("F5"), Err(KeyError::TooFewModifiers));
    assert_eq!(keys::parse("Ctrl+Alt+A+B"), Err(KeyError::TwoKeys));
    assert_eq!(keys::parse("Ctrl+Alt+Delete"), Err(KeyError::UnknownPart));
    assert_eq!(keys::parse("Ctrl+Alt+F25"), Err(KeyError::UnknownPart));
    assert_eq!(keys::parse("Ctrl+Alt"), Err(KeyError::NoKey));
    assert_eq!(keys::parse("Ctrl+Alt+ş"), Err(KeyError::UnknownPart));
    assert!(matches!(
        keys::parse("Ctrl+Alt+Q").unwrap().key,
        Key::Letter('Q')
    ));
    assert_eq!(
        ShortcutAction::from_id(ShortcutAction::Main.id()),
        Some(ShortcutAction::Main)
    );
    assert_eq!(ShortcutAction::from_id(99), None);
}

// ── placement ──
#[test]
fn island_placement_dpi_negative_and_fallback() {
    let m = three();
    let ctx = place::Context::default();
    // primary at 150 %: 360×44 logical → 540×66 physical, centred, 8 dip (12 px) below the work-area top
    let p = place::island(&m, MonitorChoice::Primary, "", ctx, (360, 44), 8).unwrap();
    assert_eq!(p.rect, Rect::new((2560 - 540) / 2, 12, 540, 66));
    assert!(!p.fallback);
    // chosen monitor with negative coordinates at 100 %
    let p = place::island(
        &m,
        MonitorChoice::Chosen,
        "\\\\.\\DISPLAY2",
        ctx,
        (360, 44),
        0,
    )
    .unwrap();
    assert_eq!(p.rect, Rect::new(-1920 + (1920 - 360) / 2, 200, 360, 44));
    // monitor above the primary at 125 %
    let p = place::island(
        &m,
        MonitorChoice::Chosen,
        "\\\\.\\DISPLAY3",
        ctx,
        (400, 40),
        48,
    )
    .unwrap();
    assert_eq!(p.rect.y, -1200 + 60);
    assert_eq!((p.rect.w, p.rect.h), (500, 50));
    // disconnected chosen monitor → primary, reported
    let p = place::island(
        &m,
        MonitorChoice::Chosen,
        "\\\\.\\DISPLAY9",
        ctx,
        (360, 44),
        8,
    )
    .unwrap();
    assert_eq!(p.monitor_key, "\\\\.\\DISPLAY1");
    assert!(p.fallback);
    // cursor on the left monitor
    let c = place::Context {
        cursor: Some((-100, 900)),
        foreground: None,
    };
    let p = place::island(&m, MonitorChoice::Cursor, "", c, (300, 40), 8).unwrap();
    assert_eq!(p.monitor_key, "\\\\.\\DISPLAY2");
    // active window mostly on the top monitor
    let c = place::Context {
        cursor: None,
        foreground: Some(Rect::new(400, -1000, 800, 600)),
    };
    assert_eq!(
        place::island(&m, MonitorChoice::Active, "", c, (300, 40), 8)
            .unwrap()
            .monitor_key,
        "\\\\.\\DISPLAY3"
    );
    // no monitors at all → nothing (the shell keeps the Island hidden)
    assert!(place::island(&[], MonitorChoice::Primary, "", ctx, (300, 40), 8).is_none());
}

#[test]
fn placement_never_leaves_the_work_area() {
    let m = vec![mon(
        "\\\\.\\DISPLAY1",
        true,
        Rect::new(-800, -600, 800, 600),
        40,
        192,
    )];
    // 200 %: a 1000-dip-wide request is larger than the monitor → clamped inside
    let p = place::island(
        &m,
        MonitorChoice::Primary,
        "",
        place::Context::default(),
        (1000, 900),
        48,
    )
    .unwrap();
    let w = m[0].work;
    assert!(p.rect.x >= w.x && p.rect.right() <= w.right());
    assert!(p.rect.y >= w.y && p.rect.bottom() <= w.bottom());
    for edge in [DockEdge::Bottom, DockEdge::Left, DockEdge::Right] {
        let d = place::dock(
            &three(),
            MonitorChoice::Primary,
            "",
            place::Context::default(),
            edge,
            9,
        )
        .unwrap();
        let w = three()[0].work;
        assert!(d.rect.x >= w.x && d.rect.right() <= w.right(), "{edge:?}");
        assert!(
            d.rect.bottom() <= w.bottom(),
            "dock never covers the taskbar"
        );
    }
}

// ── fullscreen ──
#[test]
fn fullscreen_classification() {
    let m = three();
    let game = Foreground {
        rect: Rect::new(0, 0, 2560, 1440),
        shell: false,
        own: false,
        exe: Some("game.exe".into()),
    };
    let v = classify(Some(&game), &m, UserState::Normal, &[]);
    assert!(v.fullscreen);
    assert_eq!(v.monitor_key.as_deref(), Some("\\\\.\\DISPLAY1"));
    assert!(hides(&v, "\\\\.\\DISPLAY1"));
    assert!(
        !hides(&v, "\\\\.\\DISPLAY2"),
        "per-monitor: other monitors keep the Island"
    );
    // borderless window a few px larger than the monitor
    let b = Foreground {
        rect: Rect::new(-1928, 192, 1936, 1096),
        ..game.clone()
    };
    assert_eq!(
        classify(Some(&b), &m, UserState::Normal, &[])
            .monitor_key
            .as_deref(),
        Some("\\\\.\\DISPLAY2")
    );
    // maximised window = work area, not fullscreen
    let maxed = Foreground {
        rect: m[0].work,
        ..game.clone()
    };
    assert!(!classify(Some(&maxed), &m, UserState::Normal, &[]).fullscreen);
    // desktop / own window never count
    let desk = Foreground {
        shell: true,
        ..game.clone()
    };
    assert!(!classify(Some(&desk), &m, UserState::Normal, &[]).fullscreen);
    let own = Foreground {
        own: true,
        ..game.clone()
    };
    assert!(!classify(Some(&own), &m, UserState::Normal, &[]).fullscreen);
    // user exception
    assert!(!classify(Some(&game), &m, UserState::Normal, &["GAME.exe".into()]).fullscreen);
    // exclusive D3D reported by Windows without a covering rect
    let small = Foreground {
        rect: Rect::new(10, 10, 800, 600),
        ..game.clone()
    };
    assert!(classify(Some(&small), &m, UserState::D3dFullscreen, &[]).fullscreen);
    let v = classify(None, &m, UserState::D3dFullscreen, &[]);
    assert!(v.fullscreen && hides(&v, "\\\\.\\DISPLAY3"));
    assert!(!classify(None, &m, UserState::Busy, &[]).fullscreen);
    assert!(covers(&Rect::new(0, 0, 10, 10), &Rect::new(0, 0, 10, 10)));
}

// ── arbiter ──
#[test]
fn arbiter_priority_pin_and_end() {
    use ActivityKind as A;
    let order = ActivityKind::ORDERABLE.to_vec();
    let a = arbitrate(&[A::Media, A::Ai, A::Focus], &order, None);
    assert_eq!(a.primary, Some(A::Focus));
    assert_eq!(a.secondary, vec![A::Ai, A::Media]);
    let a = arbitrate(
        &[A::Media, A::Ai, A::Approval, A::Alert],
        &order,
        Some(A::Media),
    );
    assert_eq!(
        a.primary,
        Some(A::Approval),
        "approval always first, even over a pin"
    );
    assert_eq!(a.secondary, vec![A::Alert, A::Media, A::Ai]);
    let a = arbitrate(&[A::Media, A::Focus], &order, Some(A::Media));
    assert_eq!(a.primary, Some(A::Media), "pin over the order");
    let a = arbitrate(&[A::Focus], &order, Some(A::Media));
    assert_eq!(
        (a.primary, a.pinned),
        (Some(A::Focus), None),
        "ended pin is dropped"
    );
    let a = arbitrate(
        &[A::Media, A::Focus],
        &[A::Media, A::Focus, A::Ai, A::Automation],
        None,
    );
    assert_eq!(a.primary, Some(A::Media), "user order");
    let a = arbitrate(&[], &order, Some(A::Ai));
    assert_eq!(
        (a.primary, a.secondary.len()),
        (None, 0),
        "nothing live → idle"
    );
    // a pin can never be Approval/Alert (not orderable)
    let a = arbitrate(&[A::Alert, A::Focus], &order, Some(A::Alert));
    assert_eq!(a.pinned, None);
}

#[test]
fn surface_state_machine() {
    use Input as I;
    use Surface as S;
    assert_eq!(step(S::Hidden, I::Expand), S::Hidden);
    assert_eq!(step(S::Hidden, I::Toggle), S::Compact);
    assert_eq!(step(S::Compact, I::Preview), S::Preview);
    assert_eq!(step(S::Preview, I::Leave), S::Compact);
    assert_eq!(step(S::Preview, I::Expand), S::Expanded);
    assert_eq!(step(S::Expanded, I::Leave), S::Compact);
    assert_eq!(step(S::Expanded, I::Preview), S::Expanded);
    assert_eq!(step(S::Expanded, I::FullscreenOn), S::Suppressed);
    assert_eq!(
        step(S::Suppressed, I::Toggle),
        S::Suppressed,
        "no pop-over a game"
    );
    assert_eq!(step(S::Suppressed, I::FullscreenOff), S::Compact);
    assert_eq!(step(S::Suppressed, I::Hide), S::Hidden);
    assert_eq!(step(S::Compact, I::Hide), S::Hidden);
    assert!(!S::Suppressed.visible() && S::Preview.open() && !S::Compact.open());
}

// ── notifications ──
fn at(ms: f64) -> Moment {
    Moment {
        now_ms: ms,
        minute: 12 * 60,
        fullscreen: false,
    }
}

#[test]
fn notice_policy() {
    let s = NotifySettings::default();
    let mut q = Queue::new();
    assert!(
        q.offer(
            &s,
            4000,
            at(0.0),
            NoticeKind::FocusDone,
            "focus:1",
            "Focus",
            "",
            None
        )
        .is_ok()
    );
    // same key within a minute → duplicate
    assert_eq!(
        q.offer(
            &s,
            4000,
            at(1000.0),
            NoticeKind::FocusDone,
            "focus:1",
            "Focus",
            "",
            None
        ),
        Err(Refusal::Duplicate)
    );
    // rate limit: 4 per minute
    for i in 0..3 {
        q.offer(
            &s,
            4000,
            at(2000.0 + i as f64),
            NoticeKind::AutomationDone,
            &format!("a{i}"),
            "x",
            "",
            None,
        )
        .unwrap();
    }
    assert_eq!(
        q.offer(
            &s,
            4000,
            at(3000.0),
            NoticeKind::AiDone,
            "ai:1",
            "x",
            "",
            None
        ),
        Err(Refusal::RateLimited)
    );
    // approvals bypass the limit and lead the queue
    let id = q
        .offer(
            &s,
            4000,
            at(3000.0),
            NoticeKind::Approval,
            "ap:1",
            "x",
            "",
            None,
        )
        .unwrap();
    assert_eq!(q.current(3000.0).unwrap().id, id);
    // the window slides
    assert!(
        q.offer(
            &s,
            4000,
            at(62_500.0),
            NoticeKind::AiDone,
            "ai:2",
            "x",
            "",
            None
        )
        .is_ok()
    );
    // expiry + next wake-up
    let mut q = Queue::new();
    q.offer(
        &s,
        4000,
        at(0.0),
        NoticeKind::BatteryCharging,
        "b",
        "x",
        "",
        Some(55),
    )
    .unwrap();
    assert_eq!(q.next_expiry(), Some(4000.0));
    assert!(q.current(3999.0).is_some());
    assert!(q.current(4000.0).is_none());
    // disabled type
    let off = NotifySettings {
        devices: false,
        ..Default::default()
    };
    assert_eq!(
        q.offer(
            &off,
            4000,
            at(0.0),
            NoticeKind::DeviceConnected,
            "d",
            "x",
            "",
            None
        ),
        Err(Refusal::Disabled)
    );
    // fullscreen suppression (urgent still shown)
    let fs = Moment {
        fullscreen: true,
        ..at(0.0)
    };
    assert_eq!(
        q.offer(&s, 4000, fs, NoticeKind::AiDone, "z", "x", "", None),
        Err(Refusal::Fullscreen)
    );
    assert!(
        q.offer(&s, 4000, fs, NoticeKind::Approval, "z2", "x", "", None)
            .is_ok()
    );
}

#[test]
fn volume_hud_coalesces_and_quiet_hours() {
    let s = NotifySettings::default();
    let mut q = Queue::new();
    let a = q
        .offer(
            &s,
            1500,
            at(0.0),
            NoticeKind::Volume,
            "vol",
            "Volume",
            "",
            Some(30),
        )
        .unwrap();
    for i in 1..50 {
        let b = q
            .offer(
                &s,
                1500,
                at(i as f64 * 10.0),
                NoticeKind::Volume,
                "vol",
                "Volume",
                "",
                Some(30 + i),
            )
            .unwrap();
        assert_eq!(a, b, "one HUD notice while dragging");
    }
    assert_eq!(q.len(), 1);
    assert_eq!(q.current(500.0).unwrap().value, Some(79));
    assert!(in_quiet(23 * 60, 22 * 60, 7 * 60));
    assert!(in_quiet(60, 22 * 60, 7 * 60));
    assert!(!in_quiet(12 * 60, 22 * 60, 7 * 60));
    assert!(in_quiet(13 * 60, 12 * 60, 14 * 60));
    assert!(!in_quiet(13 * 60, 600, 600));
    let quiet = NotifySettings {
        quiet: true,
        quiet_start: 0,
        quiet_end: 1439,
        ..Default::default()
    };
    assert_eq!(
        q.offer(
            &quiet,
            4000,
            at(0.0),
            NoticeKind::AiDone,
            "q",
            "x",
            "",
            None
        ),
        Err(Refusal::Quiet)
    );
    assert!(
        q.offer(
            &quiet,
            4000,
            at(0.0),
            NoticeKind::BatteryLow,
            "low",
            "x",
            "",
            Some(9)
        )
        .is_ok()
    );
}

#[test]
fn redaction() {
    assert_eq!(
        redact("Build C:\\Users\\me\\secret\\x.txt done"),
        "Build … done"
    );
    assert_eq!(
        redact("see \\\\server\\share and /home/me/x"),
        "see … and …"
    );
    assert_eq!(redact("open https://example.com/?k=1 now"), "open … now");
    assert_eq!(redact("key sk-abcdefghijklmnopqrstuvwxyz0123"), "key •••");
    assert_eq!(redact("line\u{7}\nbreak\ttab"), "line break tab");
    assert_eq!(redact("%APPDATA%\\app.s.desktop"), "…");
    let long = "word ".repeat(40);
    assert!(redact(&long).chars().count() <= 80);
    assert_eq!(redact("Spotify — Track name"), "Spotify — Track name");
}

#[test]
fn shortcut_defaults_avoid_altgr_and_old_defaults_migrate() {
    let d = DesktopSettings::default().normalized();
    for k in [
        &d.shortcuts.assistant,
        &d.shortcuts.island,
        &d.shortcuts.main,
    ] {
        let sc = keys::parse(k).unwrap();
        assert!(!sc.is_altgr(), "{k}");
    }
    // settings saved before rev 1: unchanged old defaults move, a user's own choice stays
    let old: DesktopSettings = serde_json::from_str(
        r#"{"shortcuts":{"enabled":true,"command":"Ctrl+Alt+Space","assistant":"Ctrl+Alt+A","island":"Ctrl+Shift+K","main":"Ctrl+Alt+S"}}"#,
    )
    .unwrap();
    assert_eq!(old.shortcuts.rev, 0);
    let n = old.normalized();
    assert_eq!(n.shortcuts.rev, SHORTCUT_REV);
    assert_eq!(n.shortcuts.assistant, "Ctrl+Alt+Shift+A");
    assert_eq!(n.shortcuts.island, "Ctrl+Shift+K");
    assert_eq!(n.shortcuts.main, "Ctrl+Alt+Shift+S");
    // after migration a deliberate Ctrl+Alt+A is kept
    let mut again = n.clone();
    again.shortcuts.assistant = "Ctrl+Alt+A".into();
    assert_eq!(again.normalized().shortcuts.assistant, "Ctrl+Alt+A");
}

#[test]
fn an_open_microphone_is_shown_over_fullscreen() {
    use crate::arbiter::{Input as I, Surface as S, fullscreen_input, step};
    assert_eq!(fullscreen_input(true, false), I::FullscreenOn);
    assert_eq!(fullscreen_input(true, true), I::FullscreenOff);
    let s = step(S::Suppressed, fullscreen_input(true, true));
    assert_eq!(s, S::Compact, "small form only");
    assert_eq!(step(s, fullscreen_input(true, false)), S::Suppressed);
    // an Island the user hid stays hidden
    assert_eq!(step(S::Hidden, fullscreen_input(true, true)), S::Hidden);
}

#[test]
fn vision_follows_voice_and_keeps_the_other_order() {
    use ActivityKind as K;
    let order = [K::Focus, K::Media, K::Ai, K::Automation];
    let a = arbitrate(
        &[K::Media, K::Vision, K::Voice, K::Focus, K::Approval],
        &order,
        Some(K::Media),
    );
    assert_eq!(a.primary, Some(K::Approval));
    assert_eq!(a.secondary, [K::Voice, K::Vision, K::Media, K::Focus]);
    // it cannot be pinned or ordered, so it never stays after it ended
    let a = arbitrate(&[K::Media, K::Vision], &order, Some(K::Vision));
    assert_eq!((a.primary, a.pinned), (Some(K::Vision), None));
    assert_eq!(arbitrate(&[K::Media], &order, None).primary, Some(K::Media));
}

#[test]
fn vision_shortcuts_are_empty_and_old_settings_still_load() {
    let s = ShortcutSettings::default();
    let vision = &ShortcutAction::ALL[5..];
    assert_eq!(vision.len(), 4);
    assert!(vision.iter().all(|a| s.spec(*a).is_empty()));
    for a in ShortcutAction::ALL {
        assert_eq!(ShortcutAction::from_id(a.id()), Some(a));
    }
    let old = r#"{"rev":1,"enabled":true,"command":"Ctrl+Alt+Space","assistant":"","island":"","main":"","voice":""}"#;
    assert!(serde_json::from_str::<ShortcutSettings>(old).is_ok());
}
