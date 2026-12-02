//! Validation of user input and stored specs, and the room templates.
use crate::model::*;
use s_security::apps::KnownApp;
use s_window::layout::Preset;
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Invalid(pub &'static str);

fn text(s: &str, max: usize, multiline: bool) -> bool {
    s.len() <= max
        && !s
            .chars()
            .any(|c| c.is_control() && !(multiline && (c == '\n' || c == '\t')))
}

pub fn check_input(i: &WorkspaceInput) -> Result<(), Invalid> {
    if i.name.trim().is_empty() || !text(&i.name, NAME_MAX, false) {
        return Err(Invalid("errors.workspaces.name"));
    }
    if !text(&i.description, DESC_MAX, true) {
        return Err(Invalid("errors.workspaces.description"));
    }
    if let Some(p) = &i.project_id
        && !valid_project_id(p)
    {
        return Err(Invalid("errors.workspaces.project"));
    }
    check_spec(&i.spec)
}

pub fn valid_project_id(id: &str) -> bool {
    id.len() == 17
        && id.starts_with('p')
        && id[1..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Shape rules only; whether custom apps / projects exist is checked by the engine.
pub fn check_spec(s: &WorkspaceSpec) -> Result<(), Invalid> {
    if s.v != SPEC_VERSION {
        return Err(Invalid("errors.workspaces.specVersion"));
    }
    if s.apps.len() > MAX_APPS {
        return Err(Invalid("errors.workspaces.tooManyApps"));
    }
    if s.focus.minutes < 5 || s.focus.minutes > 180 {
        return Err(Invalid("errors.workspaces.focus"));
    }
    let mut seen = HashSet::new();
    for a in &s.apps {
        // one entry per app: the activation never opens the same app twice
        if !seen.insert(a.app.key()) {
            return Err(Invalid("errors.workspaces.duplicateApp"));
        }
        if let AppRef::Custom(id) = &a.app
            && !valid_custom_id(id)
        {
            return Err(Invalid("errors.workspaces.app"));
        }
        if a.with_project && !matches!(&a.app, AppRef::Known(k) if k.project_tool().is_some()) {
            return Err(Invalid("errors.workspaces.projectTool"));
        }
        if let Some(sl) = &a.slot {
            if !sl.rect.valid() {
                return Err(Invalid("errors.workspaces.layout"));
            }
            if sl.monitor.key.is_empty()
                || !text(&sl.monitor.key, 64, false)
                || sl.monitor.index > 15
            {
                return Err(Invalid("errors.workspaces.monitor"));
            }
            if matches!(&a.app, AppRef::Known(k) if k.console()) {
                return Err(Invalid("errors.workspaces.consoleLayout"));
            }
        }
    }
    Ok(())
}

/// Parse a stored spec; any problem → None (the workspace is shown as damaged).
pub fn parse_stored(json: &str) -> Option<WorkspaceSpec> {
    let s: WorkspaceSpec = serde_json::from_str(json).ok()?;
    check_spec(&s).ok()?;
    Some(s)
}

/// Suggested apps per room. Suggestions only: S never installs anything and only adds apps found on this computer.
pub fn template_apps(room: Room) -> (&'static [KnownApp], Option<Preset>) {
    use KnownApp::*;
    match room {
        Room::Development => (
            &[VsCode, Terminal, Chrome, Edge, ClaudeCli],
            Some(Preset::Split60),
        ),
        Room::Gamedev => (
            &[UnityHub, Blender, VsCode, VisualStudio],
            Some(Preset::MainTwo),
        ),
        Room::Study => (&[Obsidian, Edge, Chrome, Firefox], Some(Preset::Split50)),
        Room::Creative => (&[Figma, Blender, Chrome], Some(Preset::Split70)),
        Room::Gaming => (&[Steam, Discord], Some(Preset::Split70)),
        Room::Personal => (&[Spotify, Explorer, Edge], Some(Preset::Split50)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use s_window::geom::NRect;

    fn input(apps: Vec<WsApp>) -> WorkspaceInput {
        WorkspaceInput {
            name: "Dev".into(),
            description: String::new(),
            category: Room::Development,
            project_id: None,
            spec: WorkspaceSpec {
                apps,
                ..Default::default()
            },
        }
    }
    fn app(a: AppRef) -> WsApp {
        WsApp {
            app: a,
            with_project: false,
            launch: true,
            slot: None,
        }
    }
    fn slot(r: NRect) -> Option<Slot> {
        Some(Slot {
            monitor: MonitorRef {
                key: "\\\\.\\DISPLAY1".into(),
                index: 0,
                primary: true,
            },
            rect: r,
            maximized: false,
        })
    }

    #[test]
    fn input_rules() {
        assert!(check_input(&input(vec![app(AppRef::Known(KnownApp::VsCode))])).is_ok());
        let mut i = input(vec![]);
        i.name = "  ".into();
        assert_eq!(check_input(&i), Err(Invalid("errors.workspaces.name")));
        i.name = "a\u{7}b".into();
        assert!(check_input(&i).is_err(), "control characters");
        i.name = "x".repeat(81);
        assert!(check_input(&i).is_err(), "length");
        let mut i = input(vec![]);
        i.project_id = Some("../../x".into());
        assert_eq!(check_input(&i), Err(Invalid("errors.workspaces.project")));
        assert_eq!(
            check_input(&input(vec![
                app(AppRef::Known(KnownApp::VsCode)),
                app(AppRef::Known(KnownApp::VsCode))
            ])),
            Err(Invalid("errors.workspaces.duplicateApp")),
            "the same app is never opened twice"
        );
        assert_eq!(
            check_input(&input(vec![app(AppRef::Custom("C:\\x.exe".into()))])),
            Err(Invalid("errors.workspaces.app"))
        );
        let mut f = app(AppRef::Known(KnownApp::Figma));
        f.with_project = true;
        assert_eq!(
            check_input(&input(vec![f])),
            Err(Invalid("errors.workspaces.projectTool"))
        );
        let mut l = app(AppRef::Known(KnownApp::Chrome));
        l.slot = slot(NRect::new(0.7, 0.0, 0.5, 1.0));
        assert_eq!(
            check_input(&input(vec![l])),
            Err(Invalid("errors.workspaces.layout")),
            "overflowing slot refused, not clipped"
        );
        let mut t = app(AppRef::Known(KnownApp::Terminal));
        t.slot = slot(NRect::FULL);
        assert_eq!(
            check_input(&input(vec![t])),
            Err(Invalid("errors.workspaces.consoleLayout"))
        );
        let too_many: Vec<_> = (0..13)
            .map(|i| app(AppRef::Custom(format!("c{i:016x}"))))
            .collect();
        assert_eq!(
            check_input(&input(too_many)),
            Err(Invalid("errors.workspaces.tooManyApps"))
        );
    }

    #[test]
    fn damaged_or_foreign_specs_are_not_used() {
        assert!(parse_stored(&serde_json::to_string(&WorkspaceSpec::default()).unwrap()).is_some());
        for bad in [
            "{}",
            "[]",
            r#"{"v":2,"apps":[],"preset":null,"focus":{"start":false,"minutes":25}}"#,
            r#"{"v":1,"apps":[],"preset":null,"focus":{"start":false,"minutes":25},"exe":"C:\\x.exe"}"#,
            r#"{"v":1,"apps":[{"app":{"kind":"known","id":"cmd"},"withProject":false,"launch":true,"slot":null}],"preset":null,"focus":{"start":false,"minutes":25}}"#,
        ] {
            assert!(parse_stored(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn every_room_has_a_template() {
        for r in Room::ALL {
            assert!(!template_apps(r).0.is_empty());
            assert_eq!(Room::parse(r.as_str()), Some(r));
        }
    }
}
