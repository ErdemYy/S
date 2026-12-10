//! s-browser — layer 4 (MODULE_CATALOG §1), Phase 24, ADR-0036, docs/BROWSER_ARCHITECTURE.md.
//!
//! The rules of S Browser, free of any web engine: what an address means and whether a navigation may happen, how
//! the address is shown, the tab model, when Memory Saver may put a tab to sleep or discard it, the local store
//! (history, bookmarks, downloads, site permissions, Project Spaces, profiles), the saved session with its crash-loop
//! guard, bookmark HTML import/export and the typed contract between SBrowser.exe and S. The engine host
//! (`apps/browser`) calls these functions; web pages never reach them.
pub mod addr;
pub mod bookmarks_html;
pub mod download;
pub mod gateway;
pub mod memory;
pub mod perm;
pub mod session;
pub mod settings;
pub mod store;
pub mod tabs;
pub mod taskman;

#[cfg(test)]
mod tests;

/// Milliseconds since the Unix epoch (wall clock; only used for display and ordering).
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// Removes control characters and caps the length (titles and names come from web pages).
pub fn clean_text(s: &str, max: usize) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(max)
        .collect::<String>()
        .trim()
        .to_string()
}
