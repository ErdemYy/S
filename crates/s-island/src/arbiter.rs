//! The deterministic activity arbiter. Several live activities can exist at once (music + Claude working + Focus);
//! the Island shows one *primary* activity and small indicators for the others. Rules, in order:
//! 1. a pending approval always leads (the user must act);
//! 2. an important system alert comes next;
//!    (the user's own voice session, then a running S Vision step, follow: both are short and need to be seen)
//! 3. an activity the user pinned (if it is still live);
//! 4. the user's order of Focus / Automation / AI / Media;
//! 5. nothing live → compact idle.
//!
//! A transient notice is drawn *over* the primary and the Island returns to the same primary when it expires, so
//! a notification never loses the music or Focus view. An activity that ended is simply absent from the input:
//! nothing stale is kept here.
use crate::settings::ActivityKind;
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Arbitration {
    pub primary: Option<ActivityKind>,
    /// the other live activities, in priority order (indicator dots / tabs)
    pub secondary: Vec<ActivityKind>,
    /// the pin still applies (a pinned activity that ended is dropped)
    pub pinned: Option<ActivityKind>,
}

pub fn arbitrate(
    live: &[ActivityKind],
    order: &[ActivityKind],
    pinned: Option<ActivityKind>,
) -> Arbitration {
    let has = |k: ActivityKind| live.contains(&k);
    let mut ranked: Vec<ActivityKind> = Vec::new();
    let push = |k: ActivityKind, v: &mut Vec<ActivityKind>| {
        if has(k) && !v.contains(&k) {
            v.push(k);
        }
    };
    push(ActivityKind::Approval, &mut ranked);
    push(ActivityKind::Alert, &mut ranked);
    push(ActivityKind::Voice, &mut ranked);
    push(ActivityKind::Vision, &mut ranked);
    let pinned = pinned.filter(|p| has(*p) && ActivityKind::ORDERABLE.contains(p));
    if let Some(p) = pinned {
        push(p, &mut ranked);
    }
    for k in order {
        if ActivityKind::ORDERABLE.contains(k) {
            push(*k, &mut ranked);
        }
    }
    // kinds missing from a (normalised) order still appear, in the default order
    for k in ActivityKind::ORDERABLE {
        push(k, &mut ranked);
    }
    let primary = ranked.first().copied();
    Arbitration {
        primary,
        secondary: ranked.into_iter().skip(1).collect(),
        pinned,
    }
}

/// Window state of the Island (one native window, one lifecycle).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Surface {
    /// user hid it or it is disabled — no window
    Hidden,
    /// a fullscreen app/game is in front on the Island's monitor — window hidden, resources paused
    Suppressed,
    Compact,
    /// hover preview: expanded content, no activation, collapses when the pointer leaves
    Preview,
    Expanded,
}

impl Surface {
    pub fn visible(self) -> bool {
        matches!(
            self,
            Surface::Compact | Surface::Preview | Surface::Expanded
        )
    }
    pub fn open(self) -> bool {
        matches!(self, Surface::Preview | Surface::Expanded)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Input {
    Show,
    Hide,
    Toggle,
    Expand,
    Preview,
    Collapse,
    /// pointer left / focus lost / Escape / auto-collapse timer
    Leave,
    FullscreenOn,
    FullscreenOff,
}

/// The fullscreen input for the Island. While the user's own voice session has the microphone open (never the wake word
/// listener) the Island stays visible in its small form even over a fullscreen window, so an open microphone is always
/// shown; it hides again when the microphone closes.
pub fn fullscreen_input(hide: bool, mic: bool) -> Input {
    if hide && !mic {
        Input::FullscreenOn
    } else {
        Input::FullscreenOff
    }
}

/// Pure transition function. A hidden Island stays hidden through fullscreen changes (only a user action shows it).
pub fn step(s: Surface, i: Input) -> Surface {
    use Input as I;
    use Surface as S;
    match (s, i) {
        (S::Hidden, I::Show | I::Toggle) => S::Compact,
        (S::Hidden, _) => S::Hidden,
        (S::Suppressed, I::FullscreenOff) => S::Compact,
        (S::Suppressed, I::Hide) => S::Hidden,
        // a shortcut press while a game is fullscreen does not pop the Island over it
        (S::Suppressed, _) => S::Suppressed,
        (_, I::Hide) => S::Hidden,
        (_, I::FullscreenOn) => S::Suppressed,
        (S::Compact, I::Expand) | (S::Preview, I::Expand) => S::Expanded,
        (S::Compact, I::Toggle) => S::Expanded,
        (S::Expanded, I::Toggle) => S::Compact,
        (S::Preview, I::Toggle) => S::Expanded,
        (S::Compact, I::Preview) => S::Preview,
        (S::Preview, I::Leave | I::Collapse) => S::Compact,
        (S::Expanded, I::Leave | I::Collapse) => S::Compact,
        (s, _) => s,
    }
}
