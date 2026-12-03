//! User-consented hook setup for Claude Code (`~/.claude/settings.json`) and Codex (`~/.codex/hooks.json`).
//! Both use the same documented structure: `hooks.<Event>[] = { matcher?, hooks: [{ type: "command", command, timeout }] }`.
//!
//! Rules: S only adds its own handlers (recognised by the helper name in the command) and only removes those; the
//! user's handlers, other keys and key order are kept. A file that is not a JSON object is never overwritten. The
//! original is backed up next to it before every change; the write is atomic (temp file + rename). The command
//! holds the helper path and the provider name only — no secret, no flag, no shell syntax.
use serde_json::{Map, Value, json};
use std::fs;
use std::path::{Path, PathBuf};

pub const HELPER_EXE: &str = "s-ai-hook.exe";
/// Largest settings file S edits.
const MAX_FILE: u64 = 2 * 1024 * 1024;

pub const CLAUDE_EVENTS: &[&str] = &[
    "SessionStart",
    "SessionEnd",
    "UserPromptSubmit",
    "PreToolUse",
    "Notification",
    "Stop",
];
pub const CODEX_EVENTS: &[&str] = &[
    "SessionStart",
    "SessionEnd",
    "UserPromptSubmit",
    "PreToolUse",
    "PermissionRequest",
    "Stop",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookError {
    /// the file exists but is not a JSON object (S never overwrites it)
    Unreadable,
    /// `hooks` or an event entry has an unexpected shape
    Shape,
    TooLarge,
    /// the helper is missing or its path contains characters S does not put in a command
    Helper,
    Io,
}

/// Is this handler one of S's own?
fn is_s(handler: &Value) -> bool {
    handler
        .get("command")
        .and_then(Value::as_str)
        .is_some_and(|c| c.to_ascii_lowercase().contains(HELPER_EXE))
}

/// The command S writes: `<helper path with forward slashes> <provider>`. The path may contain only
/// `[A-Za-z0-9_.:/-]` so it needs no quoting in Git Bash, PowerShell or cmd and cannot add shell syntax.
pub fn command_for(helper: &Path, provider: &str) -> Result<String, HookError> {
    let p = helper.to_string_lossy().replace('\\', "/");
    let ok = p.len() <= 400
        && p.to_ascii_lowercase().ends_with(&format!("/{HELPER_EXE}"))
        && p.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'/' | b'-'));
    if !ok || !matches!(provider, "claude" | "codex") {
        return Err(HookError::Helper);
    }
    Ok(format!("{p} {provider}"))
}

/// (S handlers, user handlers, events that have an S handler)
pub fn census(doc: &Value) -> (u32, u32, Vec<String>) {
    let (mut s, mut u, mut ev) = (0, 0, Vec::new());
    if let Some(hooks) = doc.get("hooks").and_then(Value::as_object) {
        for (name, groups) in hooks {
            let mut here = false;
            for g in groups.as_array().into_iter().flatten() {
                for h in g
                    .get("hooks")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    if is_s(h) {
                        s += 1;
                        here = true;
                    } else {
                        u += 1;
                    }
                }
            }
            if here {
                ev.push(name.clone());
            }
        }
    }
    (s, u, ev)
}

/// Remove S's handlers only. Groups / events / `hooks` that become empty *because of this* are removed too;
/// anything the user left empty stays as it was. Returns the number of handlers removed.
pub fn remove(doc: &mut Value) -> Result<u32, HookError> {
    let Some(root) = doc.as_object_mut() else {
        return Err(HookError::Unreadable);
    };
    let Some(hooks_v) = root.get_mut("hooks") else {
        return Ok(0);
    };
    let Some(hooks) = hooks_v.as_object_mut() else {
        return Err(HookError::Shape);
    };
    let mut removed = 0;
    let mut emptied_events = Vec::new();
    for (name, groups_v) in hooks.iter_mut() {
        let Some(groups) = groups_v.as_array_mut() else {
            continue;
        };
        let before = groups.len();
        let mut touched = false;
        groups.retain_mut(|g| {
            let Some(hs) = g.get_mut("hooks").and_then(Value::as_array_mut) else {
                return true;
            };
            let n = hs.len();
            hs.retain(|h| !is_s(h));
            let gone = (n - hs.len()) as u32;
            removed += gone;
            if gone > 0 {
                touched = true;
            }
            !(gone > 0 && hs.is_empty())
        });
        if touched && groups.is_empty() && before > 0 {
            emptied_events.push(name.clone());
        }
    }
    for n in &emptied_events {
        hooks.shift_remove(n);
    }
    if !emptied_events.is_empty() && hooks.is_empty() {
        root.shift_remove("hooks");
    }
    Ok(removed)
}

/// Add one S handler to each event (after removing any previous S handlers). Returns the handlers added.
pub fn install(doc: &mut Value, events: &[&str], command: &str) -> Result<u32, HookError> {
    remove(doc)?;
    let root = doc.as_object_mut().ok_or(HookError::Unreadable)?;
    let hooks = root
        .entry("hooks")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or(HookError::Shape)?;
    for e in events {
        let groups = hooks
            .entry(e.to_string())
            .or_insert_with(|| Value::Array(Vec::new()))
            .as_array_mut()
            .ok_or(HookError::Shape)?;
        groups.push(json!({ "hooks": [{ "type": "command", "command": command, "timeout": 5 }] }));
    }
    Ok(events.len() as u32)
}

/// Read a settings file: `Ok(None)` if absent; an empty file reads as `{}`. A UTF-8 BOM is tolerated.
pub fn read(path: &Path) -> Result<Option<(Vec<u8>, Value)>, HookError> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(HookError::Io),
    };
    if !meta.is_file() {
        return Err(HookError::Unreadable);
    }
    if meta.len() > MAX_FILE {
        return Err(HookError::TooLarge);
    }
    let raw = fs::read(path).map_err(|_| HookError::Io)?;
    let body = raw.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&raw);
    let doc = if body.iter().all(u8::is_ascii_whitespace) {
        Value::Object(Map::new())
    } else {
        serde_json::from_slice::<Value>(body).map_err(|_| HookError::Unreadable)?
    };
    if !doc.is_object() {
        return Err(HookError::Unreadable);
    }
    Ok(Some((raw, doc)))
}

/// FNV-1a over the raw bytes: detects that the file changed between plan and execution (not a security hash).
pub fn digest(raw: Option<&[u8]>) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in raw.unwrap_or(b"\0absent") {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Back up the existing file (if any), then write `doc` atomically. Returns the backup file name.
pub fn write(
    path: &Path,
    existing: Option<&[u8]>,
    doc: &Value,
    now_ms: i64,
) -> Result<Option<String>, HookError> {
    let dir = path.parent().ok_or(HookError::Io)?;
    fs::create_dir_all(dir).map_err(|_| HookError::Io)?;
    let name = path
        .file_name()
        .ok_or(HookError::Io)?
        .to_string_lossy()
        .to_string();
    let mut backup = None;
    if let Some(raw) = existing {
        let b = format!("{name}.s-backup-{now_ms}");
        fs::write(dir.join(&b), raw).map_err(|_| HookError::Io)?;
        backup = Some(b);
    }
    let mut text = serde_json::to_string_pretty(doc).map_err(|_| HookError::Io)?;
    text.push('\n');
    let tmp: PathBuf = dir.join(format!("{name}.s-tmp"));
    fs::write(&tmp, text.as_bytes()).map_err(|_| HookError::Io)?;
    fs::rename(&tmp, path).map_err(|_| {
        let _ = fs::remove_file(&tmp);
        HookError::Io
    })?;
    Ok(backup)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CMD: &str = "C:/S/s-ai-hook.exe claude";

    fn user_doc() -> Value {
        json!({
            "model": "opus",
            "hooks": {
                "PreToolUse": [{ "matcher": "Bash", "hooks": [{ "type": "command", "command": "~/guard.sh" }] }],
                "PostToolUse": [{ "hooks": [{ "type": "command", "command": "fmt" }] }],
                "Stop": []
            },
            "permissions": { "allow": ["Read"] }
        })
    }

    #[test]
    fn install_keeps_user_hooks_and_order_and_remove_restores() {
        let mut d = user_doc();
        let original = d.clone();
        assert_eq!(install(&mut d, CLAUDE_EVENTS, CMD).unwrap(), 6);
        let (s, u, ev) = census(&d);
        assert_eq!((s, u, ev.len()), (6, 2, 6));
        let keys: Vec<_> = d.as_object().unwrap().keys().cloned().collect();
        assert_eq!(
            keys,
            ["model", "hooks", "permissions"],
            "top-level order kept"
        );
        let pre = &d["hooks"]["PreToolUse"];
        assert_eq!(
            pre[0]["hooks"][0]["command"], "~/guard.sh",
            "user's handler first and unchanged"
        );
        // reinstall is idempotent (no duplicates)
        install(&mut d, CLAUDE_EVENTS, CMD).unwrap();
        assert_eq!(census(&d).0, 6);
        assert_eq!(remove(&mut d).unwrap(), 6);
        // the user's empty `Stop: []` (S added to it and emptied it again) is dropped — an empty list and an
        // absent key mean the same to the tool; everything else is exactly the user's file
        let mut expected = original.clone();
        expected["hooks"]
            .as_object_mut()
            .unwrap()
            .shift_remove("Stop");
        assert_eq!(d, expected);
    }

    #[test]
    fn remove_from_file_without_hooks_and_shared_groups() {
        let mut empty = json!({});
        install(&mut empty, CODEX_EVENTS, CMD).unwrap();
        remove(&mut empty).unwrap();
        assert_eq!(empty, json!({}), "S-created keys disappear");
        // a group the user shares with S keeps the user's handler
        let mut d = json!({"hooks": {"Stop": [{"hooks": [
            {"type": "command", "command": "C:/S/S-AI-HOOK.EXE claude"},
            {"type": "command", "command": "notify-send done"}
        ]}]}});
        assert_eq!(remove(&mut d).unwrap(), 1);
        assert_eq!(d["hooks"]["Stop"][0]["hooks"].as_array().unwrap().len(), 1);
        assert_eq!(
            d["hooks"]["Stop"][0]["hooks"][0]["command"],
            "notify-send done"
        );
    }

    #[test]
    fn refuses_unexpected_shapes() {
        assert_eq!(
            install(&mut json!([]), CLAUDE_EVENTS, CMD),
            Err(HookError::Unreadable)
        );
        assert_eq!(
            install(&mut json!({"hooks": "x"}), CLAUDE_EVENTS, CMD),
            Err(HookError::Shape)
        );
        assert_eq!(
            install(&mut json!({"hooks": {"Stop": {}}}), CLAUDE_EVENTS, CMD),
            Err(HookError::Shape)
        );
    }

    #[test]
    fn command_is_plain() {
        assert_eq!(
            command_for(
                Path::new(r"C:\Proje\S\target\release\s-ai-hook.exe"),
                "claude"
            )
            .unwrap(),
            "C:/Proje/S/target/release/s-ai-hook.exe claude"
        );
        for bad in [
            r"C:\Program Files\S\s-ai-hook.exe",
            r"C:\a&b\s-ai-hook.exe",
            r"C:\x\other.exe",
            r#"C:\"q\s-ai-hook.exe"#,
        ] {
            assert_eq!(
                command_for(Path::new(bad), "claude"),
                Err(HookError::Helper),
                "{bad}"
            );
        }
        assert_eq!(
            command_for(Path::new("C:/S/s-ai-hook.exe"), "claude; rm"),
            Err(HookError::Helper)
        );
    }

    #[test]
    fn file_roundtrip_backup_bom_and_invalid() {
        let dir = std::env::temp_dir().join(format!("s-test-ai-hooks-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let p = dir.join(".claude").join("settings.json");
        assert!(read(&p).unwrap().is_none());
        let mut d = json!({});
        install(&mut d, CLAUDE_EVENTS, CMD).unwrap();
        assert_eq!(write(&p, None, &d, 1).unwrap(), None, "nothing to back up");
        // BOM + user content
        let user = "\u{feff}{\"z\":1,\"a\":2}";
        fs::write(&p, user).unwrap();
        let (raw, mut doc) = read(&p).unwrap().unwrap();
        install(&mut doc, CLAUDE_EVENTS, CMD).unwrap();
        let b = write(&p, Some(&raw), &doc, 7).unwrap().unwrap();
        assert_eq!(
            fs::read_to_string(dir.join(".claude").join(&b)).unwrap(),
            user,
            "backup is the original bytes"
        );
        let text = fs::read_to_string(&p).unwrap();
        assert!(!text.starts_with('\u{feff}'));
        assert!(
            text.find("\"z\"").unwrap() < text.find("\"a\"").unwrap(),
            "key order kept"
        );
        assert_ne!(digest(Some(&raw)), digest(Some(text.as_bytes())));
        fs::write(&p, "{ not json").unwrap();
        assert_eq!(read(&p).unwrap_err(), HookError::Unreadable);
        fs::write(&p, "[1,2]").unwrap();
        assert_eq!(read(&p).unwrap_err(), HookError::Unreadable);
        let _ = fs::remove_dir_all(&dir);
    }
}
