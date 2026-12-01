//! Policy for the keyed local state the frontend may store (`state_set`). The frontend never chooses the
//! scope: Rust derives it from an allow-list, so demo fixture state can never masquerade as user data.
use s_core::SError;
use s_persistence::Scope;

pub const MAX_VALUE_BYTES: usize = 256 * 1024;
const NOTE_PREFIX: &str = "s-exp-note-";

pub fn scope_for(key: &str) -> Result<Scope, SError> {
    match key {
        // real user state: the Focus timer is a working native feature
        "s-focus-run-v1" | "s-focus-history-v1" => Ok(Scope::User),
        // demo fixtures: automation drafts and notes on demo projects
        "s-automations-v1" => Ok(Scope::Demo),
        k if k.starts_with(NOTE_PREFIX) => {
            let id = &k[NOTE_PREFIX.len()..];
            let ok = !id.is_empty()
                && id.len() <= 48
                && id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
            if ok {
                Ok(Scope::Demo)
            } else {
                Err(SError::invalid("errors.state.key_not_allowed", "key"))
            }
        }
        _ => Err(SError::invalid("errors.state.key_not_allowed", "key")),
    }
}

pub fn check_value(v: &str) -> Result<(), SError> {
    s_core::text::check_text("value", v, MAX_VALUE_BYTES, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn allow_list() {
        assert_eq!(scope_for("s-focus-run-v1").unwrap(), Scope::User);
        assert_eq!(scope_for("s-focus-history-v1").unwrap(), Scope::User);
        assert_eq!(scope_for("s-automations-v1").unwrap(), Scope::Demo);
        assert_eq!(scope_for("s-exp-note-afet360").unwrap(), Scope::Demo);
    }
    #[test]
    fn rejects_unknown_and_malformed_keys() {
        for k in [
            "",
            "s-experience-v1",
            "token",
            "s-exp-note-",
            "s-exp-note-../../x",
            "s-exp-note-A",
            "s-exp-note-a b",
            &format!("s-exp-note-{}", "a".repeat(49)),
        ] {
            let e = scope_for(k).unwrap_err();
            assert_eq!(e.code, s_core::ErrorCode::InvalidInput, "{k}");
        }
    }
    #[test]
    fn value_limits() {
        assert!(check_value("line1\nline2\ttab").is_ok());
        assert!(check_value("bell\u{0007}").is_err());
        assert!(check_value(&"x".repeat(MAX_VALUE_BYTES + 1)).is_err());
    }
}
