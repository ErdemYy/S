//! S Desktop Integration services (Phase 13, ADR-0023). Each service runs on its own thread, is event-driven and
//! is started/stopped by the shell according to the user's settings:
//! - `media`: Windows Global System Media Transport Controls (title, artist, album, app, status, timeline,
//!   capabilities, artwork bytes in memory) + transport controls the session itself advertises;
//! - `audio`: default render endpoint volume / mute / name / form factor, endpoint add/remove/default events;
//! - `viz`: opt-in loopback analysis of the *system output* (never a microphone, never recorded or stored);
//! - `power`: battery percentage, AC state, remaining time as Windows reports them;
//! - `msg`: one hidden message window for `RegisterHotKey`, power/display broadcasts and out-of-context foreground
//!   WinEvents (no hook DLL is injected anywhere);
//! - `startup`: S's own value under the per-user Run key (nothing else in the key is read or written).
pub mod dsp;
pub mod model;

#[cfg(windows)]
mod win;

#[cfg(windows)]
pub use win::{Desk, startup, surface};

#[cfg(not(windows))]
pub mod stub;
#[cfg(not(windows))]
pub use stub::{Desk, startup, surface};

pub use model::*;
