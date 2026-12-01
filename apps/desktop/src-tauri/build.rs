fn main() {
    // Every app command must be listed here; each becomes an `allow-<command>` permission that a window's
    // capability file has to grant explicitly (ADR-0003: nothing is reachable by default).
    let commands: &[&str] = &[
        "app_get_info",
        "app_get_capabilities",
        "app_take_pending_route",
        "app_close_main",
        "app_quit",
        "settings_get",
        "settings_set",
        "settings_reset",
        "state_get_all",
        "state_set",
        "state_remove",
        "state_clear",
        "window_get_state",
    ];
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(commands)))
        .expect("tauri-build failed");
}
