//! s-modules — layer 1 (ADR-0031). The contract every S module (today: the built-in ones; later: Phases 22–32)
//! registers with. A manifest only *describes* a module. It grants nothing: which capabilities exist, how risky they
//! are and which IPC commands belong to a module is decided by the host in Rust ([`Catalog`], [`Binding`]), and a
//! manifest that claims something else is refused. Nothing is loaded, downloaded or executed here, and only code
//! compiled into S can register.
mod manifest;
mod registry;

pub use manifest::*;
pub use registry::*;

#[cfg(test)]
mod tests;
