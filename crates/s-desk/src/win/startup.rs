//! S's own start-up value under the per-user Run key (`HKCU\…\CurrentVersion\Run`, documented, no elevation). Only
//! the value named by the shell is ever read, written or removed; other entries are never enumerated. Tests pass an
//! isolated `Software\S-test-*` key so the user's real start-up configuration is never touched.
pub const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

fn allowed(key: &str) -> bool {
    key == RUN_KEY
        || (key.starts_with("Software\\S-test-")
            && key.len() < 96
            && key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '\\' | '-' | '_')))
}

fn name_ok(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 32
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
}

/// The current value (the command line Windows would run), if S's value exists.
pub fn value(key: &str, name: &str) -> Option<String> {
    if !allowed(key) || !name_ok(name) {
        return None;
    }
    windows_registry::CURRENT_USER
        .open(key)
        .ok()?
        .get_string(name)
        .ok()
}

pub fn is_registered(key: &str, name: &str) -> Option<bool> {
    if !allowed(key) || !name_ok(name) {
        return None;
    }
    Some(value(key, name).is_some())
}

pub fn register(key: &str, name: &str, cmd: &str) -> Result<(), crate::StartupRefused> {
    if !allowed(key)
        || !name_ok(name)
        || cmd.is_empty()
        || cmd.len() > 1024
        || cmd.contains(['\r', '\n', '\0'])
    {
        return Err(crate::StartupRefused);
    }
    windows_registry::CURRENT_USER
        .create(key)
        .and_then(|k| k.set_string(name, cmd))
        .map_err(|_| crate::StartupRefused)
}

/// Removes only S's value (missing value = success).
pub fn unregister(key: &str, name: &str) -> Result<(), crate::StartupRefused> {
    if !allowed(key) || !name_ok(name) {
        return Err(crate::StartupRefused);
    }
    match windows_registry::CURRENT_USER.create(key) {
        Ok(k) => match k.remove_value(name) {
            Ok(()) => Ok(()),
            Err(e) if e.code().0 as u32 == 0x8007_0002 => Ok(()),
            Err(_) => Err(crate::StartupRefused),
        },
        Err(_) => Err(crate::StartupRefused),
    }
}

/// Delete an isolated test key (tests only; refuses anything else).
pub fn remove_test_key(key: &str) -> Result<(), crate::StartupRefused> {
    if key == RUN_KEY || !allowed(key) {
        return Err(crate::StartupRefused);
    }
    let root = key.trim_end_matches("\\Run");
    windows_registry::CURRENT_USER
        .remove_tree(root)
        .map_err(|_| crate::StartupRefused)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_s_value_in_allowed_keys() {
        assert!(allowed(RUN_KEY));
        assert!(allowed("Software\\S-test-abc123\\Run"));
        assert!(!allowed(
            "Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce"
        ));
        assert!(!allowed("Software\\S-test-x\\..\\..\\Run"));
        assert!(!allowed("SYSTEM\\CurrentControlSet"));
        assert!(register("Software\\Other\\Run", "S", "x").is_err());
        assert!(register(RUN_KEY, "", "x").is_err());
        assert!(register(RUN_KEY, "S", "a\nb").is_err());
        assert!(unregister("Software\\Other", "S").is_err());
        assert!(remove_test_key(RUN_KEY).is_err());
    }

    #[test]
    fn isolated_roundtrip() {
        let key = format!("Software\\S-test-unit{}\\Run", std::process::id());
        assert_eq!(is_registered(&key, "S"), Some(false));
        register(&key, "S", "\"C:\\x\\S.exe\" --autostart").unwrap();
        assert_eq!(is_registered(&key, "S"), Some(true));
        assert_eq!(
            value(&key, "S").as_deref(),
            Some("\"C:\\x\\S.exe\" --autostart")
        );
        unregister(&key, "S").unwrap();
        unregister(&key, "S").unwrap();
        assert_eq!(is_registered(&key, "S"), Some(false));
        remove_test_key(&key).unwrap();
    }
}
