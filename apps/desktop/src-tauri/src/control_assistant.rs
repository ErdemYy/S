//! Phase 14: the S Assistant's Windows-control tools, bridged to the Windows Control Engine. Reads come from the
//! engine's adapters; a controlled tool is resolved against live state here (which display, which audio session,
//! which window) and turned into an `s-control` plan with `Origin::Assistant`. The Assistant's approval card keeps
//! that engine token server-side; only the user's approval redeems it, once — the engine re-checks the target and
//! refuses a stale one. Names the user says are matched against open sessions / windows only: never a path.
use crate::state::AppState;
use s_assistant::host::{HostError, ToolData};
use s_assistant::model::{ContextKind, Row};
use s_assistant::tools::ToolCall;
use s_control::{
    Action, CaptureTarget, CaptureTo, CtlError, Origin, RadioKind, SettingsPage, WinOp,
};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

fn row(k: &str, v: impl Into<String>) -> Row {
    Row {
        k: k.into(),
        v: v.into(),
        literal: false,
    }
}
fn lit(k: impl Into<String>, v: impl Into<String>) -> Row {
    Row {
        k: k.into(),
        v: v.into(),
        literal: true,
    }
}

fn herr(e: CtlError) -> HostError {
    match e {
        CtlError::Stale => HostError::Changed,
        CtlError::NotFound => HostError::NotFound,
        CtlError::NotAllowed => HostError::Forbidden,
        CtlError::Unsupported(_) | CtlError::PermissionRequired(_) => HostError::Unavailable,
        _ => HostError::Failed,
    }
}

/// Common spoken names → executable file names (lowercase). Anything else is matched as a substring of the exe.
const ALIASES: [(&str, &str); 14] = [
    ("vs code", "code.exe"),
    ("vscode", "code.exe"),
    ("visual studio code", "code.exe"),
    ("code", "code.exe"),
    ("chrome", "chrome.exe"),
    ("edge", "msedge.exe"),
    ("firefox", "firefox.exe"),
    ("discord", "discord.exe"),
    ("spotify", "spotify.exe"),
    ("unity", "unity.exe"),
    ("terminal", "windowsterminal.exe"),
    ("explorer", "explorer.exe"),
    ("dosya gezgini", "explorer.exe"),
    ("teams", "ms-teams.exe"),
];

fn fold(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .replace('ı', "i")
        .replace('ş', "s")
        .replace('ğ', "g")
        .replace('ü', "u")
        .replace('ö', "o")
        .replace('ç', "c")
}

fn matches_exe(name: &str, exe: &str) -> bool {
    let n = fold(name);
    let e = exe.to_ascii_lowercase();
    if let Some((_, x)) = ALIASES.iter().find(|(a, _)| *a == n) {
        return e == *x;
    }
    let stem = e.trim_end_matches(".exe");
    !n.is_empty() && (stem == n.replace(' ', "") || stem.contains(&n.replace(' ', "")))
}

/// Several different programs match the spoken name ("visual" → two IDEs): never a silent pick.
fn one_app<'a>(exes: impl Iterator<Item = &'a str>) -> Result<(), HostError> {
    let set: std::collections::HashSet<String> = exes.map(str::to_ascii_lowercase).collect();
    match set.len() {
        0 => Err(HostError::NotFound),
        1 => Ok(()),
        _ => Err(HostError::Ambiguous),
    }
}

fn st(app: &AppHandle) -> Result<tauri::State<'_, AppState>, HostError> {
    app.try_state::<AppState>().ok_or(HostError::Unavailable)
}

/// Read tools. `None` = not a Phase 14 tool.
pub fn read(app: &AppHandle, call: &ToolCall) -> Option<Result<ToolData, HostError>> {
    if !matches!(
        call,
        ToolCall::GetWindowsStatus { .. } | ToolCall::FindAuthorizedFile { .. }
    ) {
        return None;
    }
    let data = |value: Value, rows: Vec<Row>, category: ContextKind| ToolData {
        value,
        rows,
        sources: Vec::new(),
        category,
        untrusted: false,
    };
    Some((|| -> Result<ToolData, HostError> {
        let st = st(app)?;
        let e = st.control.engine.clone();
        match call {
            ToolCall::GetWindowsStatus { topic } => match *topic {
                "audio" => {
                    st.desktop.desk.set_audio(true);
                    let a = st.desktop.desk.audio();
                    let sessions = st.desktop.desk.sessions().unwrap_or_default();
                    let mut rows = vec![
                        row(
                            "asl.r.volume",
                            a.volume
                                .map(|v| format!("{v}%"))
                                .unwrap_or_else(|| "?".into()),
                        ),
                        row(
                            "asl.r.mute",
                            if a.muted == Some(true) {
                                "asl.v.on"
                            } else {
                                "asl.v.off"
                            },
                        ),
                    ];
                    if let Some(d) = &a.device {
                        rows.push(row("asl.r.device", d.name.clone()));
                    }
                    if let Some(d) = &a.input {
                        rows.push(row("asl.r.input", d.name.clone()));
                    }
                    for s in sessions.iter().filter(|s| !s.system).take(8) {
                        rows.push(lit(
                            s.app.clone(),
                            format!("{}%{}", s.volume, if s.muted { " · mute" } else { "" }),
                        ));
                    }
                    Ok(data(
                        json!({"volume": a.volume, "muted": a.muted, "output": a.device.as_ref().map(|d| &d.name),
                            "input": a.input.as_ref().map(|d| &d.name),
                            "apps": sessions.iter().filter(|s| !s.system).map(|s| json!({"app": s.app, "volume": s.volume, "muted": s.muted})).collect::<Vec<_>>()}),
                        rows,
                        ContextKind::System,
                    ))
                }
                "display" => {
                    let d = e.displays();
                    let rows = d
                        .list
                        .iter()
                        .map(|x| {
                            lit(
                                x.name.clone().unwrap_or_else(|| x.key.clone()),
                                format!(
                                    "{}×{} @ {} Hz · {}",
                                    x.mode.width,
                                    x.mode.height,
                                    x.mode.hz,
                                    x.brightness
                                        .percent
                                        .map(|p| format!("{p}%"))
                                        .unwrap_or_else(|| "—".into())
                                ),
                            )
                        })
                        .collect();
                    Ok(data(
                        json!({"displays": d.list.iter().map(|x| json!({"name": x.name, "internal": x.internal, "primary": x.primary,
                            "width": x.mode.width, "height": x.mode.height, "hz": x.mode.hz, "brightness": x.brightness.percent,
                            "brightnessControllable": x.brightness.avail == s_control::Avail::Available})).collect::<Vec<_>>()}),
                        rows,
                        ContextKind::System,
                    ))
                }
                "network" | "bluetooth" => {
                    let n = e.os().network();
                    let mut rows = vec![row(
                        "asl.r.connectivity",
                        format!("asl.net.{:?}", n.connectivity).to_lowercase(),
                    )];
                    if *topic == "network" {
                        match &n.wifi.connected {
                            Some(s) => rows.push(row("asl.r.wifi", s.clone())),
                            None if n.wifi.avail == s_control::Avail::PermissionRequired => {
                                rows.push(row("asl.r.wifi", "asl.v.permission"))
                            }
                            None => rows.push(row("asl.r.wifi", "asl.v.none")),
                        }
                        if let Some(s) = n.wifi.signal {
                            rows.push(row("asl.r.signal", format!("{s}%")));
                        }
                    }
                    let radio =
                        |k: RadioKind| n.radios.iter().find(|r| r.kind == k).and_then(|r| r.on);
                    let bt = radio(RadioKind::Bluetooth);
                    if *topic == "bluetooth" {
                        rows.push(row(
                            "asl.r.bluetooth",
                            match bt {
                                Some(true) => "asl.v.on",
                                Some(false) => "asl.v.off",
                                None => "asl.v.unknown",
                            },
                        ));
                        let devs = e.os().devices();
                        for d in devs
                            .list
                            .iter()
                            .filter(|d| d.bus == s_control::Bus::Bluetooth)
                            .take(10)
                        {
                            rows.push(lit(d.name.clone(), format!("{:?}", d.kind).to_lowercase()));
                        }
                    }
                    Ok(data(
                        json!({"connectivity": n.connectivity, "wifi": n.wifi.connected, "wifiAvailability": n.wifi.avail, "signal": n.wifi.signal,
                            "wifiRadio": radio(RadioKind::Wifi), "bluetoothRadio": bt,
                            "note": "a device's own connection state and battery are not reported by Windows here"}),
                        rows,
                        ContextKind::System,
                    ))
                }
                "battery" => {
                    let b = st.desktop.desk.battery();
                    let rows = if b.present {
                        vec![
                            row(
                                "asl.r.battery",
                                b.percent
                                    .map(|p| format!("{p}%"))
                                    .unwrap_or_else(|| "?".into()),
                            ),
                            row(
                                "asl.r.charging",
                                if b.charging { "asl.v.on" } else { "asl.v.off" },
                            ),
                        ]
                    } else {
                        vec![row("asl.r.battery", "asl.v.none")]
                    };
                    Ok(data(
                        json!({"present": b.present, "percent": b.percent, "charging": b.charging, "ac": b.ac, "minutesLeft": b.seconds_left.map(|s| s / 60)}),
                        rows,
                        ContextKind::System,
                    ))
                }
                "power" => {
                    let p = e.power();
                    let mut rows: Vec<Row> = p
                        .plans
                        .iter()
                        .filter(|x| x.active)
                        .map(|x| row("asl.r.powerPlan", x.name.clone()))
                        .collect();
                    if let Some(x) = &p.pending {
                        rows.push(row(
                            "asl.r.pending",
                            format!("asl.pw.{:?}", x.kind).to_lowercase(),
                        ));
                    }
                    Ok(data(
                        json!({"plans": p.plans.iter().map(|x| json!({"name": x.name, "active": x.active})).collect::<Vec<_>>(),
                            "canSleep": p.can_sleep, "canHibernate": p.can_hibernate, "pending": p.pending}),
                        rows,
                        ContextKind::System,
                    ))
                }
                _ => {
                    let d = e.os().devices();
                    Ok(data(
                        json!({"devices": d.list.iter().map(|x| json!({"name": x.name, "kind": x.kind, "bus": x.bus, "connected": x.connected})).collect::<Vec<_>>()}),
                        d.list
                            .iter()
                            .take(12)
                            .map(|x| lit(x.name.clone(), format!("{:?}", x.kind).to_lowercase()))
                            .collect(),
                        ContextKind::System,
                    ))
                }
            },
            ToolCall::FindAuthorizedFile { query, ext } => {
                let found = e
                    .search_files(query.as_deref().unwrap_or(""), ext.as_deref())
                    .map_err(herr)?;
                Ok(data(
                    json!({"files": found.iter().take(20).map(|i| json!({"name": i.name, "folder": i.root, "path": i.rel})).collect::<Vec<_>>(),
                        "note": "names only, inside folders the user authorised; contents are not read"}),
                    found
                        .iter()
                        .take(12)
                        .map(|i| lit(i.name.clone(), format!("{} / {}", i.root, i.rel)))
                        .collect(),
                    ContextKind::Projects,
                ))
            }
            _ => Err(HostError::Failed),
        }
    })())
}

/// Resolve a controlled tool to one typed action (live state) + approval-card rows.
fn resolve(app: &AppHandle, call: &ToolCall) -> Result<(Action, String, Vec<Row>), HostError> {
    let st = st(app)?;
    let e = st.control.engine.clone();
    Ok(match call {
        ToolCall::SetBrightness { percent, delta } => {
            let d = e.displays();
            let x = d
                .list
                .iter()
                .filter(|x| x.brightness.avail == s_control::Avail::Available)
                .max_by_key(|x| (x.internal, x.primary))
                .ok_or(HostError::Unavailable)?;
            let now = x.brightness.percent;
            let to = match (percent, delta) {
                (Some(p), _) => *p as u8,
                (None, Some(dv)) => (now.unwrap_or(50) as i32 + dv).clamp(0, 100) as u8,
                _ => return Err(HostError::Failed),
            };
            (
                Action::SetBrightness {
                    display: x.key.clone(),
                    percent: to,
                },
                x.name.clone().unwrap_or_else(|| x.key.clone()),
                vec![row(
                    "asl.r.brightness",
                    format!(
                        "{} → {to}%",
                        now.map(|v| v.to_string()).unwrap_or_else(|| "?".into())
                    ),
                )],
            )
        }
        ToolCall::SetAppVolume {
            app: name,
            percent,
            delta,
        } => {
            let sessions = st
                .desktop
                .desk
                .sessions()
                .map_err(|_| HostError::Unavailable)?;
            let hits: Vec<_> = sessions
                .iter()
                .filter(|s| !s.system && matches_exe(name, &s.app))
                .collect();
            one_app(hits.iter().map(|s| s.app.as_str()))?;
            let s = hits.first().ok_or(HostError::NotFound)?;
            let to = match (percent, delta) {
                (Some(p), _) => *p as u8,
                (None, Some(dv)) => (s.volume as i32 + dv).clamp(0, 100) as u8,
                _ => return Err(HostError::Failed),
            };
            (
                Action::SetAppVolume {
                    session: s.id.clone(),
                    percent: to,
                },
                s.app.clone(),
                vec![row("asl.r.volume", format!("{} → {to}", s.volume))],
            )
        }
        ToolCall::ArrangeWindow { app: name, op } => {
            let wins = e.os().windows();
            let hits: Vec<_> = wins
                .iter()
                .filter(|w| w.manage == s_window::Manage::Manageable && matches_exe(name, &w.app))
                .collect();
            one_app(hits.iter().map(|w| w.app.as_str()))?;
            // several windows of one program: Windows lists them front to back, so this is the one used last (the card
            // says so)
            let w = hits.first().ok_or(HostError::NotFound)?;
            let op: WinOp = serde_json::from_value(json!(op)).map_err(|_| HostError::Failed)?;
            let mut rows = vec![row(
                "asl.r.op",
                format!(
                    "asl.wo.{}",
                    serde_json::to_value(op)
                        .ok()
                        .and_then(|v| v.as_str().map(str::to_owned))
                        .unwrap_or_default()
                ),
            )];
            if hits.len() > 1 {
                rows.push(row("asl.r.windows", format!("1 / {}", hits.len())));
            }
            (
                Action::Window {
                    window: w.key.clone(),
                    op,
                },
                w.app.clone(),
                rows,
            )
        }
        ToolCall::PowerAction { op, delay_minutes } => {
            let d = delay_minutes.unwrap_or(0) * 60;
            let a = match *op {
                "lock" => Action::Lock,
                "sleep" => Action::Sleep,
                "hibernate" => Action::Hibernate,
                "shutdown" => Action::Shutdown { delay_s: d },
                "restart" => Action::Restart { delay_s: d },
                _ => Action::CancelPower,
            };
            let mut rows = vec![row("asl.r.action", format!("asl.pw.{op}"))];
            if matches!(*op, "shutdown" | "restart") {
                rows.push(row(
                    "asl.r.delay",
                    format!("{}", d.max(s_control::MIN_GRACE_S).div_ceil(60)),
                ));
            }
            (a, "Windows".into(), rows)
        }
        ToolCall::SetRadio { radio, on } => (
            Action::SetRadio {
                radio: if *radio == "wifi" {
                    RadioKind::Wifi
                } else {
                    RadioKind::Bluetooth
                },
                on: *on,
            },
            if *radio == "wifi" {
                "Wi-Fi".into()
            } else {
                "Bluetooth".into()
            },
            vec![row(
                "asl.r.state",
                if *on { "asl.v.on" } else { "asl.v.off" },
            )],
        ),
        ToolCall::OpenWindowsSettings { page } => {
            let p: SettingsPage =
                serde_json::from_value(json!(page)).map_err(|_| HostError::Failed)?;
            (
                Action::OpenSettings { page: p },
                "Windows".into(),
                vec![row("asl.r.page", format!("asl.sp.{page}"))],
            )
        }
        ToolCall::CopyToClipboard { text } => (
            Action::ClipboardWrite { text: text.clone() },
            "Clipboard".into(),
            vec![row("asl.r.chars", text.chars().count().to_string())],
        ),
        ToolCall::TakeScreenshot { to } => {
            let d = e.displays();
            let x = d
                .list
                .iter()
                .find(|x| x.primary)
                .or(d.list.first())
                .ok_or(HostError::Unavailable)?;
            (
                Action::Screenshot {
                    target: CaptureTarget::Display {
                        display: x.key.clone(),
                    },
                    to: if *to == "file" {
                        CaptureTo::File
                    } else {
                        CaptureTo::Clipboard
                    },
                },
                x.name.clone().unwrap_or_else(|| x.key.clone()),
                vec![row(
                    "asl.r.to",
                    if *to == "file" {
                        "asl.v.file"
                    } else {
                        "asl.v.clipboard"
                    },
                )],
            )
        }
        _ => return Err(HostError::Failed),
    })
}

pub fn is_control(call: &ToolCall) -> bool {
    matches!(
        call,
        ToolCall::SetBrightness { .. }
            | ToolCall::SetAppVolume { .. }
            | ToolCall::ArrangeWindow { .. }
            | ToolCall::PowerAction { .. }
            | ToolCall::SetRadio { .. }
            | ToolCall::OpenWindowsSettings { .. }
            | ToolCall::CopyToClipboard { .. }
            | ToolCall::TakeScreenshot { .. }
    )
}

/// Prepare: (title, rows, warnings, engine token). The plan is the engine's own (Origin::Assistant).
pub fn prepare(
    app: &AppHandle,
    call: &ToolCall,
) -> Result<(String, Vec<Row>, Vec<String>, String), HostError> {
    let (action, title, rows) = resolve(app, call)?;
    let st = st(app)?;
    let plan = st
        .control
        .engine
        .plan(action, Origin::Assistant)
        .map_err(herr)?;
    Ok((title, rows, plan.warnings, plan.token))
}

/// Apply: redeem the engine token once (the engine re-checks the target first).
pub fn apply(app: &AppHandle, token: &str) -> Result<Vec<Row>, HostError> {
    let st = st(app)?;
    let o = st.control.engine.execute(token).map_err(herr)?;
    let mut rows = vec![row("asl.r.done", o.result.clone())];
    if let Some(v) = o.verified {
        rows.push(row("asl.r.verify", v));
    }
    if let Some(p) = o.pending {
        rows.push(row("asl.r.pending", p));
    }
    Ok(rows)
}

pub fn discard(app: &AppHandle, token: &str) {
    if let Ok(st) = st(app) {
        st.control.engine.reject(token);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_programs_are_never_picked_from() {
        assert_eq!(one_app([].into_iter()), Err(HostError::NotFound));
        assert_eq!(one_app(["Chrome.exe", "chrome.exe"].into_iter()), Ok(()));
        assert_eq!(
            one_app(["code.exe", "codium.exe"].into_iter()),
            Err(HostError::Ambiguous)
        );
    }

    #[test]
    fn spoken_names_match_exes_only() {
        assert!(matches_exe("VS Code", "Code.exe"));
        assert!(matches_exe("spotify", "Spotify.exe"));
        assert!(matches_exe("Chrome", "chrome.exe"));
        assert!(!matches_exe("chrome", "msedge.exe"));
        assert!(!matches_exe("", "x.exe"));
        assert!(matches_exe("dosya gezgini", "explorer.exe"));
        assert!(!matches_exe("code", "vscodium.exe"), "alias is exact");
    }
}
