//! Redaction (SECURITY_MODEL §10): user profile paths become `%USERPROFILE%`, the account name is not echoed
//! through paths. Applied to executable paths in process details and to audit details.

/// Replace the current user's profile directory (case-insensitive) with `%USERPROFILE%`.
pub fn redact(s: &str) -> String {
    let profile = std::env::var("USERPROFILE").unwrap_or_default();
    redact_with(s, &profile)
}

pub fn redact_with(s: &str, profile: &str) -> String {
    if profile.len() < 4 {
        return s.to_owned();
    }
    let lower = s.to_ascii_lowercase(); // ASCII-only: byte offsets stay aligned with `s`
    let pl = profile.to_ascii_lowercase();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while let Some(pos) = lower[i..].find(&pl) {
        let at = i + pos;
        out.push_str(&s[i..at]);
        out.push_str("%USERPROFILE%");
        i = at + profile.len();
    }
    out.push_str(&s[i..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_paths_are_hidden() {
        let p = r"C:\Users\Someone";
        assert_eq!(
            redact_with(r"c:\users\someone\AppData\Local\x.exe", p),
            r"%USERPROFILE%\AppData\Local\x.exe"
        );
        assert_eq!(
            redact_with(r"C:\Windows\System32\svchost.exe", p),
            r"C:\Windows\System32\svchost.exe"
        );
        assert_eq!(redact_with("abc", ""), "abc");
    }
}
