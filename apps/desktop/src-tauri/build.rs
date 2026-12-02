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
        "system_subscribe",
        "system_unsubscribe",
        "system_refresh",
        "system_get_process",
        "system_get_history",
        "system_get_history_stats",
        "system_clear_history",
        "system_get_status",
        "security_list_sources",
        "security_list_audit",
        "projects_list",
        "projects_get",
        "projects_list_roots",
        "projects_get_scan_status",
        "projects_start_scan",
        "projects_cancel_scan",
        "projects_get_git",
        "projects_get_runtime",
        "projects_list_tools",
        "projects_list_running",
        "projects_pick_root",
        "projects_remove_root",
        "projects_update",
        "projects_remove",
        "projects_set_opened",
        "projects_open",
        "projects_open_web",
    ];
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(commands)),
    )
    .expect("tauri-build failed");
}
