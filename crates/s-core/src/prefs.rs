//! User preference document, schema 2 (+ Phase 02 `prefs.app`), validated field by field.
//!
//! Rust port of `validateState` / `validatePrefs` from the approved prototype (`core/store.ts`). Rust is the
//! authority: whatever the frontend sends is rebuilt from an allow-list of fields and values; unknown fields
//! are dropped, invalid values fall back to the default *for that field only*, so a broken or old record
//! never prevents the app from opening and never wipes the other preferences.
use serde_json::{Map, Value, json};

pub const SCHEMA: u32 = 2;
pub const MAX_DOC_BYTES: usize = 64 * 1024;

pub const MODULE_IDS: [&str; 14] = [
    "home",
    "projects",
    "workspaces",
    "system",
    "storage",
    "ai",
    "knowledge",
    "atlas",
    "automations",
    "timeline",
    "focus",
    "assistant",
    "command",
    "island",
];
/// Modules a v1 record (no `dockKnown`) already knew about (Phase 01B.1/01B.2).
const V1_KNOWN: [&str; 11] = [
    "home",
    "projects",
    "workspaces",
    "system",
    "storage",
    "ai",
    "knowledge",
    "atlas",
    "command",
    "focus",
    "island",
];
pub const GO_DEFAULT: [(&str, &str); 13] = [
    ("home", "h"),
    ("projects", "p"),
    ("workspaces", "w"),
    ("system", "s"),
    ("storage", "d"),
    ("ai", "a"),
    ("knowledge", "k"),
    ("atlas", "t"),
    ("automations", "o"),
    ("timeline", "l"),
    ("focus", "f"),
    ("assistant", "i"),
    ("settings", ","),
];

/// What the main-window close button does. `Ask` until the user chooses (no silent background mode).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseAction {
    Ask,
    Tray,
    Quit,
}

pub fn default_prefs() -> Value {
    let go: Map<String, Value> = GO_DEFAULT
        .iter()
        .map(|(k, v)| ((*k).to_owned(), json!(v)))
        .collect();
    json!({
        "startScreen": "home", "clock": "24h", "dateFmt": "long",
        "notify": { "system": true, "ai": true, "automations": true, "quietInFocus": true },
        "accent": "signal", "density": "comfortable", "textScale": 100, "glass": true, "dockTips": "on", "dockAlwaysHide": false,
        "island": { "enabled": true, "expand": "click", "size": "m", "ai": true, "focus": true, "system": true, "media": false,
                    "automations": true, "hideFullscreen": true, "monitor": "primary", "startup": false },
        "keys": { "command": "Ctrl+K", "go": go },
        "perf": { "profile": "standard", "quality": "medium", "renderScale": 1.75, "effects": true, "background": "pause" },
        "privacy": { "activity": "off", "aiShare": "ask", "telemetry": false, "logs": true },
        "focus": { "preset": "25/5", "customMin": 40, "breakMin": 8, "ambient": "silent", "hideDock": true, "goal": "" },
        "app": { "closeAction": "ask" },
        "system": {
            "enabled": true, "profile": "balanced", "history": true, "historyDays": 7, "background": false,
            "sources": { "gpuVendor": true, "processes": true, "services": true, "ports": true, "docker": true, "wsl": true },
            "alerts": { "enabled": true, "cpuPct": 90, "ramPct": 90, "diskPct": 90 }
        }
    })
}

pub fn default_state() -> Value {
    let pinned: Vec<&str> = MODULE_IDS
        .iter()
        .copied()
        .filter(|x| *x != "island")
        .collect();
    json!({
        "schema": SCHEMA, "theme": "system", "lang": "tr", "motion": "system", "homeState": "development",
        "dock": { "position": "bottom", "compact": false, "autoHideInFocus": true, "order": MODULE_IDS, "pinned": pinned },
        "dockKnown": MODULE_IDS,
        "favorites": ["s", "afet360", "wrong-floor"],
        "recentCommands": [],
        "projectsView": "gallery",
        "island": "workspace",
        "prefs": default_prefs()
    })
}

// ── helpers ──
fn obj(v: Option<&Value>) -> Map<String, Value> {
    match v {
        Some(Value::Object(m)) => m.clone(),
        _ => Map::new(),
    }
}
fn one(v: Option<&Value>, list: &[&str], d: &Value) -> Value {
    match v {
        Some(Value::String(s)) if list.contains(&s.as_str()) => json!(s),
        _ => d.clone(),
    }
}
fn one_num(v: Option<&Value>, list: &[f64], d: &Value) -> Value {
    match v.and_then(Value::as_f64) {
        Some(n) if list.iter().any(|x| (x - n).abs() < 1e-9) => {
            v.cloned().unwrap_or_else(|| d.clone())
        }
        _ => d.clone(),
    }
}
fn boolean(v: Option<&Value>, d: &Value) -> Value {
    match v {
        Some(Value::Bool(b)) => json!(b),
        _ => d.clone(),
    }
}
fn int(v: Option<&Value>, min: i64, max: i64, d: &Value) -> Value {
    match v.and_then(Value::as_f64) {
        Some(n) if n.is_finite() => json!((n.round() as i64).clamp(min, max)),
        _ => d.clone(),
    }
}
/// Deduplicated string list (order kept). `allow` restricts values; `max_len`/`max_items` bound size.
fn strs(
    v: Option<&Value>,
    allow: Option<&[&str]>,
    max_len: usize,
    max_items: usize,
) -> Option<Vec<String>> {
    let arr = v?.as_array()?;
    let mut out: Vec<String> = Vec::new();
    for x in arr {
        if let Some(s) = x.as_str() {
            let ok = allow.is_none_or(|a| a.contains(&s))
                && s.chars().count() <= max_len
                && !s.chars().any(char::is_control);
            if ok && !out.iter().any(|o| o == s) {
                out.push(s.to_owned());
            }
        }
        if out.len() >= max_items {
            break;
        }
    }
    Some(out)
}
fn g<'a>(m: &'a Map<String, Value>, k: &str) -> Option<&'a Value> {
    m.get(k)
}

pub fn validate_prefs(raw: Option<&Value>) -> Value {
    let r = obj(raw);
    let d = default_prefs();
    let dd = |path: &[&str]| -> Value {
        let mut cur = &d;
        for p in path {
            cur = &cur[*p];
        }
        cur.clone()
    };
    let n = obj(g(&r, "notify"));
    let i = obj(g(&r, "island"));
    let k = obj(g(&r, "keys"));
    let go_in = obj(g(&k, "go"));
    let p = obj(g(&r, "perf"));
    let pr = obj(g(&r, "privacy"));
    let f = obj(g(&r, "focus"));
    let a = obj(g(&r, "app"));
    let sy = obj(g(&r, "system"));
    let sys_src = obj(g(&sy, "sources"));
    let sys_al = obj(g(&sy, "alerts"));

    let mut go = Map::new();
    for (id, def) in GO_DEFAULT {
        let v = match go_in.get(id) {
            Some(Value::String(s))
                if s.len() == 1
                    && s.chars().all(|c| {
                        c.is_ascii_lowercase() || c.is_ascii_digit() || c == ',' || c == '.'
                    }) =>
            {
                s.clone()
            }
            _ => def.to_owned(),
        };
        go.insert(id.to_owned(), json!(v));
    }
    let goal = match g(&f, "goal") {
        Some(Value::String(s)) => json!(crate::text::clean(s, 120)),
        _ => dd(&["focus", "goal"]),
    };
    json!({
        "startScreen": one(g(&r, "startScreen"), &["home", "projects", "workspaces", "focus", "timeline", "assistant"], &dd(&["startScreen"])),
        "clock": one(g(&r, "clock"), &["24h", "12h"], &dd(&["clock"])),
        "dateFmt": one(g(&r, "dateFmt"), &["long", "numeric", "iso"], &dd(&["dateFmt"])),
        "notify": {
            "system": boolean(g(&n, "system"), &dd(&["notify", "system"])),
            "ai": boolean(g(&n, "ai"), &dd(&["notify", "ai"])),
            "automations": boolean(g(&n, "automations"), &dd(&["notify", "automations"])),
            "quietInFocus": boolean(g(&n, "quietInFocus"), &dd(&["notify", "quietInFocus"])),
        },
        "accent": one(g(&r, "accent"), &["signal", "graphite"], &dd(&["accent"])),
        "density": one(g(&r, "density"), &["comfortable", "compact", "spacious"], &dd(&["density"])),
        "textScale": one_num(g(&r, "textScale"), &[100.0, 110.0, 125.0], &dd(&["textScale"])),
        "glass": boolean(g(&r, "glass"), &dd(&["glass"])),
        "dockTips": one(g(&r, "dockTips"), &["on", "delay", "off"], &dd(&["dockTips"])),
        "dockAlwaysHide": boolean(g(&r, "dockAlwaysHide"), &dd(&["dockAlwaysHide"])),
        "island": {
            "enabled": boolean(g(&i, "enabled"), &dd(&["island", "enabled"])),
            "expand": one(g(&i, "expand"), &["click", "hover"], &dd(&["island", "expand"])),
            "size": one(g(&i, "size"), &["s", "m", "l"], &dd(&["island", "size"])),
            "ai": boolean(g(&i, "ai"), &dd(&["island", "ai"])),
            "focus": boolean(g(&i, "focus"), &dd(&["island", "focus"])),
            "system": boolean(g(&i, "system"), &dd(&["island", "system"])),
            "media": boolean(g(&i, "media"), &dd(&["island", "media"])),
            "automations": boolean(g(&i, "automations"), &dd(&["island", "automations"])),
            "hideFullscreen": boolean(g(&i, "hideFullscreen"), &dd(&["island", "hideFullscreen"])),
            "monitor": one(g(&i, "monitor"), &["primary", "active", "cursor"], &dd(&["island", "monitor"])),
            "startup": boolean(g(&i, "startup"), &dd(&["island", "startup"])),
        },
        "keys": { "command": one(g(&k, "command"), &["Ctrl+K", "Ctrl+Space", "Alt+Space"], &dd(&["keys", "command"])), "go": go },
        "perf": {
            "profile": one(g(&p, "profile"), &["standard", "low", "high", "custom"], &dd(&["perf", "profile"])),
            "quality": one(g(&p, "quality"), &["low", "medium", "high"], &dd(&["perf", "quality"])),
            "renderScale": one_num(g(&p, "renderScale"), &[1.0, 1.25, 1.5, 1.75, 2.0], &dd(&["perf", "renderScale"])),
            "effects": boolean(g(&p, "effects"), &dd(&["perf", "effects"])),
            "background": one(g(&p, "background"), &["pause", "reduce"], &dd(&["perf", "background"])),
        },
        "privacy": {
            "activity": one(g(&pr, "activity"), &["off", "projects", "apps"], &dd(&["privacy", "activity"])),
            "aiShare": one(g(&pr, "aiShare"), &["never", "ask"], &dd(&["privacy", "aiShare"])),
            "telemetry": boolean(g(&pr, "telemetry"), &dd(&["privacy", "telemetry"])),
            "logs": boolean(g(&pr, "logs"), &dd(&["privacy", "logs"])),
        },
        "focus": {
            "preset": one(g(&f, "preset"), &["25/5", "50/10", "free", "custom"], &dd(&["focus", "preset"])),
            "customMin": int(g(&f, "customMin"), 5, 180, &dd(&["focus", "customMin"])),
            "breakMin": int(g(&f, "breakMin"), 1, 60, &dd(&["focus", "breakMin"])),
            "ambient": one(g(&f, "ambient"), &["silent", "space", "rain", "workspace"], &dd(&["focus", "ambient"])),
            "hideDock": boolean(g(&f, "hideDock"), &dd(&["focus", "hideDock"])),
            "goal": goal,
        },
        "app": { "closeAction": one(g(&a, "closeAction"), &["ask", "tray", "quit"], &dd(&["app", "closeAction"])) },
        "system": {
            "enabled": boolean(g(&sy, "enabled"), &dd(&["system", "enabled"])),
            "profile": one(g(&sy, "profile"), &["balanced", "economy", "detailed"], &dd(&["system", "profile"])),
            "history": boolean(g(&sy, "history"), &dd(&["system", "history"])),
            "historyDays": one_num(g(&sy, "historyDays"), &[1.0, 7.0, 30.0], &dd(&["system", "historyDays"])),
            "background": boolean(g(&sy, "background"), &dd(&["system", "background"])),
            "sources": {
                "gpuVendor": boolean(g(&sys_src, "gpuVendor"), &dd(&["system", "sources", "gpuVendor"])),
                "processes": boolean(g(&sys_src, "processes"), &dd(&["system", "sources", "processes"])),
                "services": boolean(g(&sys_src, "services"), &dd(&["system", "sources", "services"])),
                "ports": boolean(g(&sys_src, "ports"), &dd(&["system", "sources", "ports"])),
                "docker": boolean(g(&sys_src, "docker"), &dd(&["system", "sources", "docker"])),
                "wsl": boolean(g(&sys_src, "wsl"), &dd(&["system", "sources", "wsl"])),
            },
            "alerts": {
                "enabled": boolean(g(&sys_al, "enabled"), &dd(&["system", "alerts", "enabled"])),
                "cpuPct": int(g(&sys_al, "cpuPct"), 50, 99, &dd(&["system", "alerts", "cpuPct"])),
                "ramPct": int(g(&sys_al, "ramPct"), 50, 99, &dd(&["system", "alerts", "ramPct"])),
                "diskPct": int(g(&sys_al, "diskPct"), 50, 99, &dd(&["system", "alerts", "diskPct"])),
            },
        },
    })
}

/// Result of validating a stored or submitted document.
#[derive(Debug, Clone)]
pub struct Validated {
    pub state: Value,
    /// top-level fields that were present but invalid and were reset to their default
    pub repaired: Vec<String>,
    /// the record had no `schema` field (a v1 record) and was migrated
    pub migrated: bool,
}

pub fn validate_state(raw: &Value) -> Validated {
    let r = obj(Some(raw));
    let d = default_state();
    let mut repaired: Vec<String> = Vec::new();
    let mut pick = |k: &str, v: Value| -> Value {
        if let Some(orig) = r.get(k)
            && *orig != v
        {
            repaired.push(k.to_owned());
        }
        v
    };
    let dk = obj(g(&r, "dock"));
    let all: Vec<&str> = MODULE_IDS.to_vec();
    let order0 = strs(g(&dk, "order"), Some(&all), 32, 32)
        .unwrap_or_else(|| MODULE_IDS.iter().map(|s| (*s).to_owned()).collect());
    let pinned0 = strs(g(&dk, "pinned"), Some(&all), 32, 32).unwrap_or_else(|| {
        MODULE_IDS
            .iter()
            .filter(|x| **x != "island")
            .map(|s| (*s).to_owned())
            .collect()
    });
    let known = strs(g(&r, "dockKnown"), Some(&all), 32, 32).unwrap_or_else(|| {
        if r.get("schema").is_none() {
            V1_KNOWN.iter().map(|s| (*s).to_owned()).collect()
        } else {
            MODULE_IDS.iter().map(|s| (*s).to_owned()).collect()
        }
    });
    let fresh: Vec<String> = MODULE_IDS
        .iter()
        .filter(|id| !known.iter().any(|k| k == *id))
        .map(|s| (*s).to_owned())
        .collect();
    let mut order = order0;
    let mut pinned = pinned0;
    if !fresh.is_empty() {
        let add: Vec<String> = fresh
            .iter()
            .filter(|x| !order.contains(x))
            .cloned()
            .collect();
        match order.iter().position(|x| x == "command") {
            Some(at) => {
                let tail = order.split_off(at);
                order.extend(add);
                order.extend(tail);
            }
            None => order.extend(add),
        }
        for x in fresh.iter().filter(|x| *x != "island") {
            if !pinned.contains(x) {
                pinned.push(x.clone());
            }
        }
    }
    for id in MODULE_IDS {
        if !order.iter().any(|o| o == id) {
            order.push(id.to_owned());
        }
    }
    if pinned.is_empty() {
        pinned = vec!["home".to_owned()];
    }
    let theme = pick(
        "theme",
        one(g(&r, "theme"), &["system", "dark", "light"], &d["theme"]),
    );
    let lang = pick("lang", one(g(&r, "lang"), &["tr", "en"], &d["lang"]));
    let motion = pick(
        "motion",
        one(
            g(&r, "motion"),
            &["system", "full", "reduced"],
            &d["motion"],
        ),
    );
    let home = pick(
        "homeState",
        one(
            g(&r, "homeState"),
            &["neutral", "development", "gamedev", "study", "focus"],
            &d["homeState"],
        ),
    );
    let prefs = validate_prefs(g(&r, "prefs"));
    if let Some(p) = r.get("prefs") {
        // repaired when the submitted prefs differ from (defaults ⊕ submitted) after validation
        let mut merged = default_prefs();
        if let (Some(m), Some(src)) = (merged.as_object_mut(), p.as_object()) {
            for (k, v) in src {
                m.insert(k.clone(), v.clone());
            }
        }
        if merged != prefs {
            repaired.push("prefs".to_owned());
        }
    }
    let state = json!({
        "schema": SCHEMA,
        "theme": theme, "lang": lang, "motion": motion, "homeState": home,
        "dock": {
            "position": one(g(&dk, "position"), &["bottom", "left"], &d["dock"]["position"]),
            "compact": boolean(g(&dk, "compact"), &d["dock"]["compact"]),
            "autoHideInFocus": boolean(g(&dk, "autoHideInFocus"), &d["dock"]["autoHideInFocus"]),
            "order": order, "pinned": pinned,
        },
        "dockKnown": MODULE_IDS,
        "favorites": strs(g(&r, "favorites"), None, 64, 64).unwrap_or_else(|| vec!["s".into(), "afet360".into(), "wrong-floor".into()]),
        "recentCommands": strs(g(&r, "recentCommands"), None, 120, 5).unwrap_or_default(),
        "projectsView": one(g(&r, "projectsView"), &["gallery", "list"], &d["projectsView"]),
        "island": one(g(&r, "island"), &["idle", "workspace", "focus", "ai", "background", "warning", "automation"], &d["island"]),
        "prefs": prefs,
    });
    Validated {
        state,
        repaired,
        migrated: r.get("schema").is_none() && !r.is_empty(),
    }
}

pub fn close_action(state: &Value) -> CloseAction {
    match state["prefs"]["app"]["closeAction"].as_str() {
        Some("tray") => CloseAction::Tray,
        Some("quit") => CloseAction::Quit,
        _ => CloseAction::Ask,
    }
}

/// Phase 03 system-telemetry preferences (already validated by `validate_prefs`).
#[derive(Debug, Clone, PartialEq)]
pub struct SystemPrefs {
    pub enabled: bool,
    pub profile: String,
    pub history: bool,
    pub history_days: u32,
    pub background: bool,
    pub gpu_vendor: bool,
    pub processes: bool,
    pub services: bool,
    pub ports: bool,
    pub docker: bool,
    pub wsl: bool,
    pub alerts: bool,
    pub cpu_pct: f64,
    pub ram_pct: f64,
    pub disk_pct: f64,
}

pub fn system(state: &Value) -> SystemPrefs {
    let s = &state["prefs"]["system"];
    let d = &default_prefs()["system"];
    let b = |v: &Value, dv: &Value| v.as_bool().or(dv.as_bool()).unwrap_or(false);
    let n = |v: &Value, dv: &Value| v.as_f64().or(dv.as_f64()).unwrap_or(0.0);
    SystemPrefs {
        enabled: b(&s["enabled"], &d["enabled"]),
        profile: s["profile"].as_str().unwrap_or("balanced").to_owned(),
        history: b(&s["history"], &d["history"]),
        history_days: n(&s["historyDays"], &d["historyDays"]) as u32,
        background: b(&s["background"], &d["background"]),
        gpu_vendor: b(&s["sources"]["gpuVendor"], &d["sources"]["gpuVendor"]),
        processes: b(&s["sources"]["processes"], &d["sources"]["processes"]),
        services: b(&s["sources"]["services"], &d["sources"]["services"]),
        ports: b(&s["sources"]["ports"], &d["sources"]["ports"]),
        docker: b(&s["sources"]["docker"], &d["sources"]["docker"]),
        wsl: b(&s["sources"]["wsl"], &d["sources"]["wsl"]),
        alerts: b(&s["alerts"]["enabled"], &d["alerts"]["enabled"]),
        cpu_pct: n(&s["alerts"]["cpuPct"], &d["alerts"]["cpuPct"]),
        ram_pct: n(&s["alerts"]["ramPct"], &d["alerts"]["ramPct"]),
        disk_pct: n(&s["alerts"]["diskPct"], &d["alerts"]["diskPct"]),
    }
}

pub fn lang(state: &Value) -> &str {
    if state["lang"].as_str() == Some("en") {
        "en"
    } else {
        "tr"
    }
}
pub fn theme(state: &Value) -> &str {
    state["theme"].as_str().unwrap_or("system")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_stable() {
        let v = validate_state(&default_state());
        assert_eq!(v.state, default_state());
        assert!(v.repaired.is_empty(), "{:?}", v.repaired);
        assert!(!v.migrated);
    }

    #[test]
    fn corrupt_fields_fall_back_one_by_one() {
        let mut s = default_state();
        s["theme"] = json!("neon");
        s["lang"] = json!("en");
        s["prefs"]["focus"]["customMin"] = json!(99999);
        s["prefs"]["keys"]["go"]["home"] = json!("<script>");
        s["prefs"]["textScale"] = json!(300);
        s["dock"]["order"] = json!(["home", "evil", "home"]);
        let v = validate_state(&s);
        assert_eq!(v.state["theme"], "system");
        assert_eq!(v.state["lang"], "en", "valid fields are kept");
        assert_eq!(
            v.state["prefs"]["focus"]["customMin"], 180,
            "clamped, not reset"
        );
        assert_eq!(v.state["prefs"]["keys"]["go"]["home"], "h");
        assert_eq!(v.state["prefs"]["textScale"], 100);
        let order: Vec<&str> = v.state["dock"]["order"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_str().unwrap())
            .collect();
        assert_eq!(order.len(), MODULE_IDS.len());
        assert_eq!(order[0], "home");
        assert!(v.repaired.contains(&"theme".to_owned()));
        assert!(v.repaired.contains(&"prefs".to_owned()));
    }

    #[test]
    fn non_object_and_wrong_types_open_with_defaults() {
        for raw in [
            json!(null),
            json!([1, 2]),
            json!("x"),
            json!(42),
            json!({ "prefs": "nope", "dock": 5 }),
        ] {
            let v = validate_state(&raw);
            assert_eq!(v.state["schema"], SCHEMA);
            assert_eq!(v.state["prefs"], default_prefs());
        }
    }

    #[test]
    fn v1_record_migrates_and_adds_new_modules_before_command() {
        let raw = json!({ "theme": "dark", "dock": { "order": ["home", "projects", "command", "island"], "pinned": ["home"] } });
        let v = validate_state(&raw);
        assert!(v.migrated);
        assert_eq!(v.state["theme"], "dark");
        let order: Vec<&str> = v.state["dock"]["order"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_str().unwrap())
            .collect();
        let cmd = order.iter().position(|x| *x == "command").unwrap();
        let auto = order.iter().position(|x| *x == "automations").unwrap();
        assert!(
            auto < cmd,
            "fresh modules are inserted before command: {order:?}"
        );
        let pinned = v.state["dock"]["pinned"].as_array().unwrap();
        assert!(pinned.contains(&json!("automations")));
        assert!(!pinned.contains(&json!("island")));
    }

    #[test]
    fn unpinned_module_is_not_repinned_on_schema2() {
        let mut s = default_state();
        s["dock"]["pinned"] = json!(["home"]);
        let v = validate_state(&s);
        assert_eq!(v.state["dock"]["pinned"], json!(["home"]));
    }

    #[test]
    fn unknown_fields_are_dropped_and_goal_is_cleaned() {
        let mut s = default_state();
        s["apiKey"] = json!("sk-should-not-survive");
        s["prefs"]["focus"]["goal"] = json!(format!("a\u{0000}b{}", "x".repeat(300)));
        let v = validate_state(&s);
        assert!(v.state.get("apiKey").is_none());
        let goal = v.state["prefs"]["focus"]["goal"].as_str().unwrap();
        assert!(goal.starts_with("ab") && goal.chars().count() == 120);
    }

    #[test]
    fn system_prefs_validate_and_parse() {
        let mut st = default_state();
        let sp = system(&st);
        assert!(sp.enabled && sp.history && !sp.background && sp.docker);
        assert_eq!((sp.history_days, sp.cpu_pct), (7, 90.0));
        st["prefs"]["system"]["historyDays"] = json!(3); // not an allowed value
        st["prefs"]["system"]["alerts"]["cpuPct"] = json!(250);
        st["prefs"]["system"]["sources"]["docker"] = json!(false);
        st["prefs"]["system"]["profile"] = json!("turbo");
        let v = validate_state(&st).state;
        let sp = system(&v);
        assert_eq!(sp.history_days, 7);
        assert_eq!(sp.cpu_pct, 99.0);
        assert!(!sp.docker);
        assert_eq!(sp.profile, "balanced");
    }

    #[test]
    fn close_action_defaults_to_ask() {
        assert_eq!(close_action(&default_state()), CloseAction::Ask);
        let mut s = default_state();
        s["prefs"]["app"]["closeAction"] = json!("tray");
        assert_eq!(close_action(&validate_state(&s).state), CloseAction::Tray);
        s["prefs"]["app"]["closeAction"] = json!("background-forever");
        assert_eq!(close_action(&validate_state(&s).state), CloseAction::Ask);
    }
}
