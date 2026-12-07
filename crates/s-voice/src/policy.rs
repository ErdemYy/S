//! What voice may and may not do.

use crate::names::fold;

/// A spoken "evet" / "tamam" / "yes" never decides an approval card — of any risk. Approvals are decided on screen,
/// with the card the Assistant shows (ADR-0021). The wake word is not authentication either.
pub const fn spoken_approval_allowed() -> bool {
    false
}

/// Longest transcript handed to the Assistant (characters).
pub const MAX_TRANSCRIPT: usize = 2000;

/// Clean a recogniser result: control characters removed, whitespace collapsed, length capped. `None` if nothing
/// is left (silence / noise never becomes a request).
pub fn clean(t: &str) -> Option<String> {
    let s: String = t
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let s: String = s.chars().take(MAX_TRANSCRIPT).collect();
    // recognisers emit bracketed non-speech tags on noise ("[Music]", "(gürültü)")
    let bare = s
        .trim_matches(|c: char| c.is_ascii_punctuation() || c.is_whitespace())
        .to_string();
    if bare.is_empty() || (s.starts_with(['[', '(']) && s.ends_with([']', ')'])) {
        return None;
    }
    Some(s)
}

/// Words that ask for a change to the computer, files, projects or tasks. A transcript containing one is always
/// shown for checking before it is sent — a misheard word must never silently become such a request.
const ACTION_WORDS: &[&str] = &[
    // Turkish
    "sil",
    "silin",
    "kaldir",
    "kapat",
    "yeniden baslat",
    "uyku",
    "uyut",
    "kilitle",
    "oturumu kapat",
    "bicimlendir",
    "durdur",
    "iptal",
    "gonder",
    "calistir",
    "baslat",
    "degistir",
    "tasi",
    "yaz",
    "commit",
    "push",
    "merge",
    "onayla",
    // English
    "delete",
    "remove",
    "shut down",
    "shutdown",
    "restart",
    "reboot",
    "sleep",
    "lock",
    "sign out",
    "log off",
    "format",
    "stop",
    "cancel",
    "send",
    "run",
    "start",
    "change",
    "move",
    "write",
    "approve",
];

/// Does the transcript ask for an action (as opposed to a question)? Word-start match, so Turkish suffixes count
/// ("silmek", "kapatır"); erring towards review is the safe direction.
pub fn mentions_action(t: &str) -> bool {
    let f = format!(" {}", fold(t));
    ACTION_WORDS.iter().any(|w| f.contains(&format!(" {w}")))
}

/// Should the transcript be shown for review before it goes to the Assistant?
pub fn needs_review(t: &str, review_always: bool, ambiguous: bool) -> bool {
    review_always || ambiguous || mentions_action(t)
}
