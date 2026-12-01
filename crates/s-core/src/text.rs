//! Input validation helpers (IPC_CONTRACTS §4.1): length limits, no control characters.
use crate::SError;

/// Reject strings that are too long (in bytes) or contain control characters (except \n, \r, \t when `multiline`).
pub fn check_text(field: &str, s: &str, max_bytes: usize, multiline: bool) -> Result<(), SError> {
    if s.len() > max_bytes {
        return Err(
            SError::invalid("errors.input.too_long", field).with("max", &max_bytes.to_string())
        );
    }
    let bad = s
        .chars()
        .any(|c| c.is_control() && !(multiline && matches!(c, '\n' | '\r' | '\t')));
    if bad {
        return Err(SError::invalid("errors.input.control_chars", field));
    }
    Ok(())
}

/// Truncate to at most `max` characters and drop control characters (used when *repairing* stored data).
pub fn clean(s: &str, max: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(max).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_long_and_control() {
        assert!(check_text("k", "abc", 3, false).is_ok());
        assert!(check_text("k", "abcd", 3, false).is_err());
        assert!(check_text("k", "a\u{0007}", 10, false).is_err());
        assert!(check_text("k", "a\nb", 10, false).is_err());
        assert!(check_text("k", "a\nb", 10, true).is_ok());
    }
    #[test]
    fn clean_truncates_by_char() {
        assert_eq!(clean("çğış\u{0000}x", 4), "çğış");
    }
}
