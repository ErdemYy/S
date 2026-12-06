//! What the Windows Control Engine keeps (SQLite `app_meta`, saved by the shell): control preferences and the
//! Quick Controls layout, the user's explicitly saved text snippets, Smart Profiles and a bounded operation history.
//! Never stored: clipboard contents (unless the user saves a snippet), screenshots, window titles, device ids, paths,
//! network names or traffic. History rows carry the action kind, origin and result key only.
use crate::action::Origin;
use crate::error::CtlError;
use crate::model::now_ms;
use crate::profiles::{MAX_PROFILES, Profile};
use serde::{Deserialize, Serialize};
use specta::Type;

pub const KEY_PREFS: &str = "control.prefs";
pub const KEY_SNIPPETS: &str = "control.snippets";
pub const KEY_PROFILES: &str = "control.profiles";
pub const KEY_HISTORY: &str = "control.history";
pub const MAX_SNIPPETS: usize = 100;
pub const MAX_SNIPPET: usize = 4000;
pub const MAX_HISTORY: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlQuickCard")]
pub enum QuickCard {
    Volume,
    Mute,
    Brightness,
    Wifi,
    Bluetooth,
    AudioDevice,
    Battery,
    PowerPlan,
    Media,
    Screenshot,
    Focus,
    Assistant,
    Lock,
}

impl QuickCard {
    pub const ALL: [QuickCard; 13] = [
        QuickCard::Volume,
        QuickCard::Mute,
        QuickCard::Brightness,
        QuickCard::Wifi,
        QuickCard::Bluetooth,
        QuickCard::AudioDevice,
        QuickCard::Battery,
        QuickCard::PowerPlan,
        QuickCard::Media,
        QuickCard::Screenshot,
        QuickCard::Focus,
        QuickCard::Assistant,
        QuickCard::Lock,
    ];
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
#[serde(rename = "CtlPrefs")]
pub struct Prefs {
    /// Quick Controls in the user's order (Control Center and the Island's Controls tab)
    pub quick: Vec<QuickCard>,
    /// keep a bounded history of control actions (kind / result only)
    pub history: bool,
    /// add S-made control events to the Timeline (off by default)
    pub timeline: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            quick: vec![
                QuickCard::Volume,
                QuickCard::Brightness,
                QuickCard::Wifi,
                QuickCard::Bluetooth,
                QuickCard::AudioDevice,
                QuickCard::Battery,
                QuickCard::Media,
                QuickCard::Screenshot,
            ],
            history: true,
            timeline: false,
        }
    }
}

impl Prefs {
    pub fn normalized(mut self) -> Self {
        let mut seen = Vec::new();
        self.quick.retain(|q| {
            let dup = seen.contains(q);
            seen.push(*q);
            !dup
        });
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "CtlSnippet")]
pub struct Snippet {
    pub id: String,
    pub title: String,
    pub text: String,
    pub updated: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlHistoryRow")]
pub struct HistoryRow {
    pub at: f64,
    pub kind: String,
    pub origin: Origin,
    /// i18n key of the result or refusal
    pub result: String,
    pub ok: bool,
}

fn new_id(prefix: &str) -> String {
    format!("{prefix}{}", s_security::confirm::random_hex(6))
}

fn text_ok(s: &str, max: usize) -> bool {
    !s.trim().is_empty()
        && s.len() <= max
        && !s
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\t' && c != '\r')
}

/// Add or update a snippet the user typed / chose to keep. Returns the new list.
pub fn save_snippet(
    mut list: Vec<Snippet>,
    id: Option<&str>,
    title: &str,
    text: &str,
) -> Result<Vec<Snippet>, CtlError> {
    let title = title.trim();
    if !text_ok(title, 80) || title.contains('\n') {
        return Err(CtlError::Invalid("title".into()));
    }
    if !text_ok(text, MAX_SNIPPET) {
        return Err(CtlError::Invalid("text".into()));
    }
    match id {
        Some(id) => {
            let s = list
                .iter_mut()
                .find(|s| s.id == id)
                .ok_or(CtlError::NotFound)?;
            s.title = title.into();
            s.text = text.into();
            s.updated = now_ms();
        }
        None => {
            if list.len() >= MAX_SNIPPETS {
                return Err(CtlError::Failed("ctl.r.tooMany".into()));
            }
            list.push(Snippet {
                id: new_id("sn"),
                title: title.into(),
                text: text.into(),
                updated: now_ms(),
            });
        }
    }
    Ok(list)
}

pub fn save_profile(
    mut list: Vec<Profile>,
    mut p: Profile,
) -> Result<(Vec<Profile>, Profile), CtlError> {
    p.name = p.name.trim().to_string();
    p.validate()?;
    if p.id.is_empty() {
        if list.len() >= MAX_PROFILES {
            return Err(CtlError::Failed("ctl.r.tooMany".into()));
        }
        p.id = new_id("pf");
        list.push(p.clone());
    } else {
        let slot = list
            .iter_mut()
            .find(|x| x.id == p.id)
            .ok_or(CtlError::NotFound)?;
        *slot = p.clone();
    }
    Ok((list, p))
}

pub fn push_history(mut list: Vec<HistoryRow>, row: HistoryRow) -> Vec<HistoryRow> {
    list.push(row);
    let n = list.len();
    if n > MAX_HISTORY {
        list.drain(..n - MAX_HISTORY);
    }
    list
}
