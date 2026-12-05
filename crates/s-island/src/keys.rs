//! Global shortcut specs. A shortcut is registered through Windows' documented `RegisterHotKey` only — there is no
//! keyboard hook and no key is ever observed except the registered combination. Rules:
//! - at least two of Ctrl / Alt / Shift, or one modifier with a function key;
//! - the Windows key is never used (reserved for the shell);
//! - keys: Space, A–Z, 0–9, F1–F24.
//!
//! Ctrl+Alt is AltGr on many layouts (Turkish Q: AltGr+Q = @). The shell checks the current layout and refuses a
//! combination that types a character there (`keys::altgr_conflict` is decided by the OS layer).
use serde::{Deserialize, Serialize};
use specta::Type;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", tag = "k", content = "v")]
pub enum Key {
    Space,
    Letter(char),
    Digit(u8),
    F(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shortcut {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: Key,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum KeyError {
    Empty,
    TooLong,
    UnknownPart,
    NoKey,
    TwoKeys,
    WinKey,
    TooFewModifiers,
}

pub const MOD_ALT: u32 = 0x0001;
pub const MOD_CONTROL: u32 = 0x0002;
pub const MOD_SHIFT: u32 = 0x0004;
pub const MOD_NOREPEAT: u32 = 0x4000;

impl Shortcut {
    /// `RegisterHotKey` modifier flags (no auto-repeat).
    pub fn mods(&self) -> u32 {
        let mut m = MOD_NOREPEAT;
        if self.ctrl {
            m |= MOD_CONTROL;
        }
        if self.alt {
            m |= MOD_ALT;
        }
        if self.shift {
            m |= MOD_SHIFT;
        }
        m
    }
    /// Windows virtual-key code.
    pub fn vk(&self) -> u32 {
        match self.key {
            Key::Space => 0x20,
            Key::Letter(c) => c as u32,
            Key::Digit(d) => 0x30 + d as u32,
            Key::F(n) => 0x6F + n as u32,
        }
    }
    /// Ctrl+Alt without Shift — the combination Windows maps to AltGr.
    pub fn is_altgr(&self) -> bool {
        self.ctrl && self.alt && !self.shift
    }
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.ctrl {
            f.write_str("Ctrl+")?;
        }
        if self.alt {
            f.write_str("Alt+")?;
        }
        if self.shift {
            f.write_str("Shift+")?;
        }
        match self.key {
            Key::Space => f.write_str("Space"),
            Key::Letter(c) => write!(f, "{c}"),
            Key::Digit(d) => write!(f, "{d}"),
            Key::F(n) => write!(f, "F{n}"),
        }
    }
}

pub fn parse(spec: &str) -> Result<Shortcut, KeyError> {
    let spec = spec.trim();
    if spec.is_empty() {
        return Err(KeyError::Empty);
    }
    if spec.len() > 32 {
        return Err(KeyError::TooLong);
    }
    let (mut ctrl, mut alt, mut shift) = (false, false, false);
    let mut key: Option<Key> = None;
    for part in spec.split('+').map(str::trim) {
        let lower = part.to_ascii_lowercase();
        let k = match lower.as_str() {
            "ctrl" | "control" => {
                ctrl = true;
                continue;
            }
            "alt" => {
                alt = true;
                continue;
            }
            "shift" => {
                shift = true;
                continue;
            }
            "win" | "super" | "meta" | "cmd" => return Err(KeyError::WinKey),
            "space" => Key::Space,
            s if s.len() == 1 && s.as_bytes()[0].is_ascii_lowercase() => {
                Key::Letter(s.as_bytes()[0].to_ascii_uppercase() as char)
            }
            s if s.len() == 1 && s.as_bytes()[0].is_ascii_digit() => {
                Key::Digit(s.as_bytes()[0] - b'0')
            }
            s if s.starts_with('f') && s.len() <= 3 => match s[1..].parse::<u8>() {
                Ok(n @ 1..=24) => Key::F(n),
                _ => return Err(KeyError::UnknownPart),
            },
            _ => return Err(KeyError::UnknownPart),
        };
        if key.is_some() {
            return Err(KeyError::TwoKeys);
        }
        key = Some(k);
    }
    let key = key.ok_or(KeyError::NoKey)?;
    let n = ctrl as u8 + alt as u8 + shift as u8;
    let fkey = matches!(key, Key::F(_));
    if n < 2 && !(fkey && n == 1) {
        return Err(KeyError::TooFewModifiers);
    }
    Ok(Shortcut {
        ctrl,
        alt,
        shift,
        key,
    })
}
