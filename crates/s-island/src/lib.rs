//! S Desktop Integration core (Phase 13, ADR-0023). Pure and deterministic: everything here is unit-tested on every
//! platform. The shell owns the native windows; `s-desk` owns the Windows services (media session, audio, power,
//! shortcuts, foreground observation). This crate decides *what* the Island shows and *where* it goes.
pub mod arbiter;
pub mod fullscreen;
pub mod keys;
pub mod notify;
pub mod place;
pub mod settings;

#[cfg(test)]
mod tests;
