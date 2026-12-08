//! Read-only probe of the real desktop services on this machine (developer / QA aid). Prints availability and
//! counts only — never titles, device names or paths — so its output is safe to paste into a report. Changes
//! nothing: volume is written back with the value just read, no shortcut that could collide is registered.
use s_desk::*;
use std::sync::Arc;
use std::time::Duration;

fn main() {
    let sink: Sink = Arc::new(|e: DeskEvent| {
        let k = match e {
            DeskEvent::Media => "media",
            DeskEvent::Audio { .. } => "audio",
            DeskEvent::Device { .. } => "device",
            DeskEvent::Power => "power",
            DeskEvent::Network { .. } => "network",
            DeskEvent::Hotkey(_) => "hotkey",
            DeskEvent::Display => "display",
            DeskEvent::Foreground(_) => "foreground",
            DeskEvent::Viz(_) => "viz",
            DeskEvent::VizStopped => "vizStopped",
        };
        eprintln!("event {k}");
    });
    let d = Desk::new(sink);
    d.set_media(true);
    d.set_audio(true);
    std::thread::sleep(Duration::from_millis(1500));
    let m = d.media();
    let cur = m.current();
    println!(
        "media availability={:?} sessions={} selected={} reason={:?} status={:?} caps={:?} hasTitle={} hasArt={} timeline={}",
        m.availability,
        m.sessions.len(),
        m.selected.is_some(),
        m.reason,
        cur.map(|c| c.status),
        cur.map(|c| c.caps),
        cur.is_some_and(|c| !c.title.is_empty()),
        cur.is_some_and(|c| c.has_art),
        cur.is_some_and(|c| c.duration_ms.is_some())
    );
    if let Some(c) = cur.filter(|c| c.has_art) {
        {
            let art = d.media_art(&c.token);
            println!(
                "art dataUrl={}",
                art.as_ref()
                    .map(|a| a.as_ref().map(|s| &s[..22.min(s.len())]).unwrap_or("none"))
                    .unwrap_or("err")
            );
        }
    }
    println!(
        "stale token → {:?}",
        d.media_control("m999", MediaAction::Next)
    );
    let a = d.audio();
    println!(
        "audio availability={:?} volumeKnown={} muteKnown={} device={:?} outputs={}",
        a.availability,
        a.volume.is_some(),
        a.muted.is_some(),
        a.device.as_ref().map(|x| (x.kind, x.bus)),
        a.outputs.len()
    );
    if let Some(v) = a.volume {
        println!("write-back same volume → {:?}", d.set_volume(v));
    }
    println!("battery {:?}", {
        let b = d.battery();
        (b.present, b.percent.is_some(), b.ac, b.charging)
    });
    // a combination no application uses by default; registered and immediately released
    let s = s_island::settings::ShortcutSettings {
        command: "Ctrl+Alt+Shift+F24".into(),
        assistant: String::new(),
        island: String::new(),
        main: String::new(),
        ..Default::default()
    };
    println!(
        "hotkeys {:?}",
        d.set_hotkeys(&s)
            .iter()
            .map(|h| (h.action, h.status))
            .collect::<Vec<_>>()
    );
    let f = d.foreground_now();
    println!(
        "foreground state={:?} window={} shell={:?}",
        f.state,
        f.window.is_some(),
        f.window.as_ref().map(|w| w.shell)
    );
    d.set_foreground_watch(true);
    d.set_viz(true);
    std::thread::sleep(Duration::from_millis(1200));
    println!("viz running={}", d.viz_running());
    d.shutdown();
    println!("shutdown ok; viz running={}", d.viz_running());
}
