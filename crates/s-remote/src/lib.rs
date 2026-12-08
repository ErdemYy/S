//! S Remote Command Center (Phase 17, ADR-0027).
//!
//! Boundaries:
//! - off by default; while off there is no listener, thread, stream or system subscription;
//! - the listener binds 127.0.0.1 only — remote phones arrive through the user's own HTTPS reverse proxy
//!   (Tailscale Serve); being on a VPN is never authentication;
//! - pairing is one-time (QR fragment), short-lived, rate limited and needs the desktop user's approval;
//! - device credentials and sessions are HttpOnly cookies; only digests are stored; rotated credentials that come
//!   back revoke the device;
//! - every endpoint's scope lives in one server-side table; actions need an idempotency key; side effects with a
//!   native plan need a remote approval bound to device, session, action, parameters and target;
//! - engines are reached only through the shell's typed `Gateway`; there is no shell, file, proxy or SQL API.
pub mod api;
pub mod core;
pub mod crypto;
pub mod gateway;
pub mod model;
pub mod qr;
pub mod server;

pub use crate::core::Remote;

#[cfg(test)]
mod tests;
