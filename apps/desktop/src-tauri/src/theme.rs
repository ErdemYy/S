//! Windows theme hints, read-only from the current user's registry hive (no writes, no elevation).
#[cfg(windows)]
fn personalize(value: &str) -> Option<u32> {
    windows_registry::CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .ok()?
        .get_u32(value)
        .ok()
}
#[cfg(not(windows))]
fn personalize(_: &str) -> Option<u32> {
    None
}

/// Taskbar / notification area colour mode (decides the white or black official tray icon).
pub fn taskbar_is_light() -> bool {
    personalize("SystemUsesLightTheme") == Some(1)
}
/// App colour mode (used only for the window background colour before the first paint).
pub fn apps_use_light_theme() -> bool {
    personalize("AppsUseLightTheme").unwrap_or(0) == 1
}
