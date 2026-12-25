//! Typed IPC commands (IPC_CONTRACTS). Each command: risk label (table below) + Rust-side input validation +
//! negative tests. Commands are synchronous on purpose: Tauri runs them on the main thread in call order, so
//! successive preference writes can never be applied out of order. Each one is a single small SQLite statement.
use crate::keys;
use crate::lifecycle;
use crate::state::{AppState, DbInfo, LoadStatus, lock};
use crate::tray;
use s_core::{Availability, SError, prefs};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use specta::Type;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Manager, State, WebviewWindow};

pub const IPC_VERSION: u32 = 1;

/// Risk label of every command (SECURITY_MODEL §3). A test checks this list against the main capability.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::enum_variant_names)] // names mirror SECURITY_MODEL §3 (LOW_RISK …)
pub enum Risk {
    ReadOnly,
    LowRisk,
    /// plan → single-use confirmation token → execute (SECURITY_MODEL §3)
    ConfirmationRequired,
}
#[cfg_attr(not(test), allow(dead_code))]
pub const COMMAND_RISK: &[(&str, Risk)] = &[
    ("app_get_info", Risk::ReadOnly),
    ("app_get_capabilities", Risk::ReadOnly),
    ("app_take_pending_route", Risk::ReadOnly),
    // hides S to the tray or quits it — reversible, affects only S itself
    ("app_close_main", Risk::LowRisk),
    ("app_quit", Risk::LowRisk),
    ("settings_get", Risk::ReadOnly),
    // S's own preferences only; reset is confirmed in the UI first
    ("settings_set", Risk::LowRisk),
    ("settings_reset", Risk::LowRisk),
    ("state_get_all", Risk::ReadOnly),
    ("state_set", Risk::LowRisk),
    ("state_remove", Risk::LowRisk),
    ("state_clear", Risk::LowRisk),
    ("window_get_state", Risk::ReadOnly),
    // Phase 03 — system telemetry: every system access is READ_ONLY
    ("system_subscribe", Risk::ReadOnly),
    ("system_unsubscribe", Risk::ReadOnly),
    ("system_refresh", Risk::ReadOnly),
    ("system_get_process", Risk::ReadOnly),
    ("system_get_history", Risk::ReadOnly),
    ("system_get_history_stats", Risk::ReadOnly),
    // deletes S's own downsampled history only (confirmed in the UI first); never touches system state
    ("system_clear_history", Risk::LowRisk),
    ("system_get_status", Risk::ReadOnly),
    ("security_list_sources", Risk::ReadOnly),
    ("security_list_audit", Risk::ReadOnly),
    // Phase 04 — projects: reads stay inside user-granted roots; opening a tool / web page is LOW_RISK (audited)
    ("projects_list", Risk::ReadOnly),
    ("projects_get", Risk::ReadOnly),
    ("projects_list_roots", Risk::ReadOnly),
    ("projects_get_scan_status", Risk::ReadOnly),
    ("projects_start_scan", Risk::ReadOnly),
    ("projects_cancel_scan", Risk::ReadOnly),
    ("projects_get_git", Risk::ReadOnly),
    ("projects_get_runtime", Risk::ReadOnly),
    ("projects_list_tools", Risk::ReadOnly),
    ("projects_list_running", Risk::ReadOnly),
    ("projects_pick_root", Risk::LowRisk),
    ("projects_remove_root", Risk::LowRisk),
    ("projects_update", Risk::LowRisk),
    ("projects_remove", Risk::LowRisk),
    ("projects_set_opened", Risk::LowRisk),
    ("projects_open", Risk::LowRisk),
    ("projects_open_web", Risk::LowRisk),
    // Phase 05 workspaces: reads + plans (no system change), S-record edits, confirmed launch/arrange
    ("workspaces_list", Risk::ReadOnly),
    ("workspaces_get", Risk::ReadOnly),
    ("workspaces_list_templates", Risk::ReadOnly),
    ("workspaces_list_apps", Risk::ReadOnly),
    ("workspaces_get_topology", Risk::ReadOnly),
    ("workspaces_preset_slots", Risk::ReadOnly),
    ("workspaces_list_windows", Risk::ReadOnly),
    ("workspaces_get_status", Risk::ReadOnly),
    ("workspaces_list_snapshots", Risk::ReadOnly),
    ("workspaces_list_history", Risk::ReadOnly),
    ("workspaces_plan_activation", Risk::ReadOnly),
    ("workspaces_plan_restore", Risk::ReadOnly),
    ("workspaces_discard_plan", Risk::ReadOnly),
    ("workspaces_save", Risk::LowRisk),
    ("workspaces_set_flags", Risk::LowRisk),
    ("workspaces_duplicate", Risk::LowRisk),
    ("workspaces_delete", Risk::LowRisk),
    ("workspaces_create_from_template", Risk::LowRisk),
    ("workspaces_snapshot_save", Risk::LowRisk),
    ("workspaces_snapshot_delete", Risk::LowRisk),
    ("workspaces_cancel", Risk::LowRisk),
    ("workspaces_pick_app", Risk::LowRisk),
    ("workspaces_remove_app", Risk::LowRisk),
    ("workspaces_add_app", Risk::ConfirmationRequired),
    ("workspaces_execute", Risk::ConfirmationRequired),
    // Phase 06 storage: metadata-only scans of granted roots; S-record edits; dry-run cleanup behind a token
    ("storage_get_overview", Risk::ReadOnly),
    ("storage_get_status", Risk::ReadOnly),
    ("storage_get_view", Risk::ReadOnly),
    ("storage_list_files", Risk::ReadOnly),
    ("storage_list_extensions", Risk::ReadOnly),
    ("storage_list_candidates", Risk::ReadOnly),
    ("storage_list_projects", Risk::ReadOnly),
    ("storage_get_history", Risk::ReadOnly),
    ("storage_compare", Risk::ReadOnly),
    ("storage_volume_history", Risk::ReadOnly),
    ("storage_start_scan", Risk::ReadOnly),
    ("storage_cancel", Risk::ReadOnly),
    ("storage_plan_cleanup", Risk::ReadOnly),
    ("storage_discard_plan", Risk::ReadOnly),
    ("storage_pick_root", Risk::LowRisk),
    ("storage_add_volume", Risk::LowRisk),
    ("storage_add_project", Risk::LowRisk),
    ("storage_remove_root", Risk::LowRisk),
    ("storage_clear_history", Risk::LowRisk),
    ("storage_reveal", Risk::LowRisk),
    ("storage_execute_cleanup", Risk::ConfirmationRequired),
    // Phase 07 AI: reads; S-record edits; Ollama loopback connect; hook file edits only behind a token
    ("ai_get_overview", Risk::ReadOnly),
    ("ai_refresh", Risk::ReadOnly),
    ("ai_list_events", Risk::ReadOnly),
    ("ai_set_observe", Risk::LowRisk),
    ("ai_set_connect", Risk::LowRisk),
    ("ai_set_department", Risk::LowRisk),
    ("ai_set_testing", Risk::LowRisk),
    ("ai_set_retention", Risk::LowRisk),
    ("ai_clear_history", Risk::LowRisk),
    ("ai_plan_hooks", Risk::ReadOnly),
    ("ai_discard_plan", Risk::ReadOnly),
    ("ai_execute_hooks", Risk::ConfirmationRequired),
    // Phase 08 knowledge: grants only via previewed token; S-own records; local search; validated open/reveal
    ("knowledge_get_overview", Risk::ReadOnly),
    ("knowledge_get_status", Risk::ReadOnly),
    ("knowledge_list_sources", Risk::ReadOnly),
    ("knowledge_search", Risk::ReadOnly),
    ("knowledge_list_documents", Risk::ReadOnly),
    ("knowledge_get_document", Risk::ReadOnly),
    ("knowledge_list_notes", Risk::ReadOnly),
    ("knowledge_get_note", Risk::ReadOnly),
    ("knowledge_list_tags", Risk::ReadOnly),
    ("knowledge_get_graph", Risk::ReadOnly),
    ("knowledge_get_project", Risk::ReadOnly),
    ("knowledge_retrieve", Risk::ReadOnly),
    ("knowledge_plan_project", Risk::ReadOnly),
    ("knowledge_discard_plan", Risk::ReadOnly),
    ("knowledge_cancel", Risk::ReadOnly),
    ("knowledge_pick_folder", Risk::LowRisk),
    ("knowledge_pick_file", Risk::LowRisk),
    ("knowledge_start_index", Risk::LowRisk),
    ("knowledge_remove_source", Risk::LowRisk),
    ("knowledge_clear_index", Risk::LowRisk),
    ("knowledge_create_note", Risk::LowRisk),
    ("knowledge_update_note", Risk::LowRisk),
    ("knowledge_set_favorite", Risk::LowRisk),
    ("knowledge_delete_note", Risk::LowRisk),
    ("knowledge_set_doc_tags", Risk::LowRisk),
    ("knowledge_link", Risk::LowRisk),
    ("knowledge_unlink", Risk::LowRisk),
    ("knowledge_open_document", Risk::LowRisk),
    ("knowledge_reveal_document", Risk::LowRisk),
    ("knowledge_add_source", Risk::ConfirmationRequired),
    // Phase 09 automation: reads / dry-run (no side effects)
    ("automation_get_overview", Risk::ReadOnly),
    ("automation_list", Risk::ReadOnly),
    ("automation_get", Risk::ReadOnly),
    ("automation_get_catalog", Risk::ReadOnly),
    ("automation_list_templates", Risk::ReadOnly),
    ("automation_validate", Risk::ReadOnly),
    ("automation_dry_run", Risk::ReadOnly),
    ("automation_list_runs", Risk::ReadOnly),
    ("automation_get_run", Risk::ReadOnly),
    ("automation_list_revisions", Risk::ReadOnly),
    // S's own workflow records, S-internal effects, starting/cancelling runs (external steps wait for approval)
    ("automation_save", Risk::LowRisk),
    ("automation_set_enabled", Risk::LowRisk),
    ("automation_duplicate", Risk::LowRisk),
    ("automation_delete", Risk::LowRisk),
    ("automation_create_from_template", Risk::LowRisk),
    ("automation_set_paused", Risk::LowRisk),
    ("automation_clear_history", Risk::LowRisk),
    ("automation_run", Risk::LowRisk),
    ("automation_cancel", Risk::LowRisk),
    ("automation_deny", Risk::LowRisk),
    // executes the one pending step bound to an S-issued single-use approval
    ("automation_approve", Risk::ConfirmationRequired),
    // Phase 10 Timeline & Focus (IPC_CONTRACTS §17)
    ("focus_get_status", Risk::ReadOnly),
    ("focus_list_sessions", Risk::ReadOnly),
    ("focus_get_session", Risk::ReadOnly),
    ("focus_list_plans", Risk::ReadOnly),
    ("activity_get_timeline", Risk::ReadOnly),
    ("activity_get_summary", Risk::ReadOnly),
    ("activity_get_settings", Risk::ReadOnly),
    ("activity_plan_app_tracking", Risk::ReadOnly),
    ("activity_plan_clear", Risk::ReadOnly),
    // S's own Focus / plan / settings state only
    ("focus_start_session", Risk::LowRisk),
    ("focus_pause_session", Risk::LowRisk),
    ("focus_resume_session", Risk::LowRisk),
    ("focus_cancel_session", Risk::LowRisk),
    ("focus_complete_session", Risk::LowRisk),
    ("focus_extend_session", Risk::LowRisk),
    ("focus_start_break", Risk::LowRisk),
    ("focus_skip_break", Risk::LowRisk),
    ("focus_set_note", Risk::LowRisk),
    ("focus_set_goal", Risk::LowRisk),
    ("focus_save_plan", Risk::LowRisk),
    ("focus_set_plan_state", Risk::LowRisk),
    ("focus_delete_plan", Risk::LowRisk),
    ("activity_set_settings", Risk::LowRisk),
    ("activity_execute_app_tracking", Risk::ConfirmationRequired),
    ("activity_execute_clear", Risk::ConfirmationRequired),
    // Phase 16 (ADR-0026): S Voice — the microphone opens only on an explicit start; downloads / removals two-step
    // Phase 17 (ADR-0027): Remote Command Center — main window only; pairing approval and scopes are the user's click
    ("remote_get_status", Risk::ReadOnly),
    ("remote_get_pairing", Risk::ReadOnly),
    ("remote_list_devices", Risk::ReadOnly),
    ("remote_list_audit", Risk::ReadOnly),
    ("remote_set_settings", Risk::LowRisk),
    ("remote_cancel_pairing", Risk::LowRisk),
    ("remote_deny_pairing", Risk::LowRisk),
    ("remote_rename_device", Risk::LowRisk),
    ("remote_end_sessions", Risk::LowRisk),
    ("remote_clear_audit", Risk::LowRisk),
    ("remote_start_pairing", Risk::ConfirmationRequired),
    ("remote_approve_pairing", Risk::ConfirmationRequired),
    ("remote_set_scopes", Risk::ConfirmationRequired),
    ("remote_revoke_device", Risk::ConfirmationRequired),
    // Phase 18 (ADR-0028): Personal Intelligence — main window only; clearing is previewed with a single-use token
    ("intel_get_overview", Risk::ReadOnly),
    ("intel_list_memories", Risk::ReadOnly),
    ("intel_list_history", Risk::ReadOnly),
    ("intel_get_briefing", Risk::ReadOnly),
    ("intel_list_continuity", Risk::ReadOnly),
    ("intel_get_continuity", Risk::ReadOnly),
    ("intel_get_analytics", Risk::ReadOnly),
    ("intel_list_recommendations", Risk::ReadOnly),
    ("intel_list_proposals", Risk::ReadOnly),
    ("intel_list_goals", Risk::ReadOnly),
    ("intel_get_privacy", Risk::ReadOnly),
    ("intel_preview_context", Risk::ReadOnly),
    ("intel_export", Risk::ReadOnly),
    ("intel_set_settings", Risk::LowRisk),
    ("intel_set_profile", Risk::LowRisk),
    ("intel_create_memory", Risk::LowRisk),
    ("intel_update_memory", Risk::LowRisk),
    ("intel_approve_memory", Risk::LowRisk),
    ("intel_reject_memory", Risk::LowRisk),
    ("intel_remove_memory", Risk::LowRisk),
    ("intel_refresh_suggestions", Risk::LowRisk),
    ("intel_dismiss", Risk::LowRisk),
    ("intel_create_goal", Risk::LowRisk),
    ("intel_update_goal", Risk::LowRisk),
    ("intel_delete_goal", Risk::LowRisk),
    ("intel_plan_clear", Risk::ConfirmationRequired),
    ("intel_execute_clear", Risk::ConfirmationRequired),
    // Phase 19 Unified Experience: read-only views over the engines; the read mark is S's own record
    // Phase 21: creating writes one new file in the folder the user chose; preparing a restore changes nothing
    // Phase 22 Developer Hub: plans change nothing; a run profile is data until the user confirms the resolved start
    ("developer_list_tools", Risk::ReadOnly),
    ("developer_open_site", Risk::LowRisk),
    ("developer_get_environment", Risk::ReadOnly),
    ("developer_list_dependencies", Risk::ReadOnly),
    ("developer_get_graph", Risk::ReadOnly),
    ("developer_get_prefs", Risk::ReadOnly),
    ("developer_set_prefs", Risk::LowRisk),
    ("developer_git_overview", Risk::ReadOnly),
    ("developer_git_diff", Risk::ReadOnly),
    ("developer_git_commit", Risk::ReadOnly),
    ("developer_plan_git", Risk::ReadOnly),
    ("developer_execute_git", Risk::ConfirmationRequired),
    ("developer_github_state", Risk::ReadOnly),
    ("developer_github_account", Risk::ReadOnly),
    ("developer_github_overview", Risk::ReadOnly),
    ("developer_github_run", Risk::ReadOnly),
    ("developer_open_github", Risk::LowRisk),
    ("developer_list_runs", Risk::ReadOnly),
    ("developer_run_output", Risk::ReadOnly),
    ("developer_save_profile", Risk::LowRisk),
    ("developer_delete_profile", Risk::LowRisk),
    ("developer_plan_run", Risk::ReadOnly),
    ("developer_execute_run", Risk::ConfirmationRequired),
    ("developer_stop_run", Risk::LowRisk),
    ("developer_execute_kill", Risk::ConfirmationRequired),
    ("developer_list_ports", Risk::ReadOnly),
    ("developer_check_port", Risk::ReadOnly),
    ("developer_open_port", Risk::LowRisk),
    ("developer_get_docker", Risk::ReadOnly),
    ("developer_docker_stats", Risk::ReadOnly),
    ("developer_docker_logs", Risk::ReadOnly),
    ("developer_plan_docker", Risk::ReadOnly),
    ("developer_execute_docker", Risk::ConfirmationRequired),
    ("developer_get_wsl", Risk::ReadOnly),
    // Phase 23 S Vision: one frame or file on the user's request, edits in memory; a model request only with the token of a shown plan
    ("vision_get_status", Risk::ReadOnly),
    ("vision_set_settings", Risk::LowRisk),
    ("vision_list_sources", Risk::ReadOnly),
    ("vision_visit", Risk::LowRisk),
    ("vision_capture", Risk::LowRisk),
    ("vision_select_region", Risk::LowRisk),
    ("vision_open_file", Risk::LowRisk),
    ("vision_get_view", Risk::ReadOnly),
    ("vision_edit", Risk::LowRisk),
    ("vision_undo", Risk::LowRisk),
    ("vision_redo", Risk::LowRisk),
    ("vision_get_payload", Risk::ReadOnly),
    ("vision_export", Risk::LowRisk),
    ("vision_discard", Risk::LowRisk),
    ("vision_read_text", Risk::LowRisk),
    ("vision_cancel", Risk::LowRisk),
    ("vision_check_model", Risk::LowRisk),
    ("vision_get_support", Risk::ReadOnly),
    ("vision_plan_analysis", Risk::ReadOnly),
    ("vision_execute_analysis", Risk::ConfirmationRequired),
    ("vision_list_records", Risk::ReadOnly),
    ("vision_get_record_image", Risk::ReadOnly),
    ("vision_delete_record", Risk::LowRisk),
    ("vision_plan_clear", Risk::ReadOnly),
    ("vision_execute_clear", Risk::ConfirmationRequired),
    ("vision_link_record", Risk::LowRisk),
    // Phase 22 S Terminal: the user types into their own shell with their own rights (TERMINAL_SECURITY_MODEL)
    ("terminal_list_shells", Risk::ReadOnly),
    ("terminal_list", Risk::ReadOnly),
    ("terminal_open", Risk::LowRisk),
    ("terminal_show", Risk::LowRisk),
    ("terminal_rename", Risk::LowRisk),
    ("terminal_close", Risk::LowRisk),
    ("terminal_execute_kill", Risk::ConfirmationRequired),
    ("terminal_get_settings", Risk::ReadOnly),
    ("terminal_set_settings", Risk::LowRisk),
    ("terminal_boot", Risk::ReadOnly),
    ("terminal_attach", Risk::LowRisk),
    ("terminal_detach", Risk::LowRisk),
    ("terminal_read", Risk::ReadOnly),
    ("terminal_write", Risk::LowRisk),
    ("terminal_resize", Risk::LowRisk),
    ("terminal_close_window", Risk::LowRisk),
    ("terminal_share", Risk::LowRisk),
    ("terminal_take_share", Risk::LowRisk),
    // Phase 24: S Browser (separate program); launch = fixed typed arguments, no free command line
    ("browser_status", Risk::ReadOnly),
    ("browser_launch", Risk::LowRisk),
    // Phase 25: S Web Intelligence — only `research_run` / `research_ai_run` send anything, each with its own approval
    ("research_get_status", Risk::ReadOnly),
    ("research_list", Risk::ReadOnly),
    ("research_get", Risk::ReadOnly),
    ("research_get_source_text", Risk::ReadOnly),
    ("research_list_collections", Risk::ReadOnly),
    ("research_export", Risk::ReadOnly),
    ("research_set_settings", Risk::LowRisk),
    ("research_set_key", Risk::LowRisk),
    ("research_clear_key", Risk::LowRisk),
    ("research_prepare", Risk::LowRisk),
    ("research_cancel", Risk::LowRisk),
    ("research_mark_source", Risk::LowRisk),
    ("research_add_url", Risk::LowRisk),
    ("research_set_notes", Risk::LowRisk),
    ("research_set_collection", Risk::LowRisk),
    ("research_build_report", Risk::LowRisk),
    ("research_edit_report", Risk::LowRisk),
    ("research_save_collection", Risk::LowRisk),
    ("research_save_to_knowledge", Risk::LowRisk),
    ("research_run", Risk::ConfirmationRequired),
    ("research_ai_plan", Risk::ReadOnly),
    ("research_ai_run", Risk::ConfirmationRequired),
    ("research_ai_drop", Risk::LowRisk),
    ("research_plan_delete", Risk::ReadOnly),
    ("research_execute_delete", Risk::ConfirmationRequired),
    ("research_plan_clear_texts", Risk::ReadOnly),
    ("research_execute_clear_texts", Risk::ConfirmationRequired),
    ("research_plan_delete_collection", Risk::ReadOnly),
    (
        "research_execute_delete_collection",
        Risk::ConfirmationRequired,
    ),
    // Phase 26: S Session Studio — only `session_restore` (an approved plan) and `session_run_step` (one approved step) start anything
    ("session_get_status", Risk::ReadOnly),
    ("session_list", Risk::ReadOnly),
    ("session_get", Risk::ReadOnly),
    ("session_get_revisions", Risk::ReadOnly),
    ("session_get_history", Risk::ReadOnly),
    ("session_get_run", Risk::ReadOnly),
    ("session_compare", Risk::ReadOnly),
    ("session_list_sources", Risk::ReadOnly),
    ("session_list_templates", Risk::ReadOnly),
    ("session_save", Risk::LowRisk),
    ("session_set_flags", Risk::LowRisk),
    ("session_duplicate", Risk::LowRisk),
    ("session_snapshot", Risk::LowRisk),
    ("session_revert", Risk::LowRisk),
    ("session_set_settings", Risk::LowRisk),
    ("session_prepare_restore", Risk::LowRisk),
    ("session_drop_restore", Risk::LowRisk),
    ("session_restore", Risk::ConfirmationRequired),
    ("session_cancel_restore", Risk::LowRisk),
    ("session_prepare_step", Risk::LowRisk),
    ("session_run_step", Risk::ConfirmationRequired),
    ("session_skip_step", Risk::LowRisk),
    ("session_dismiss_run", Risk::LowRisk),
    ("session_plan_delete", Risk::ReadOnly),
    ("session_execute_delete", Risk::ConfirmationRequired),
    // Phase 27: S Note Studio — only an approved import, export, permanent deletion or model request reaches outside S's records
    ("notes_get_status", Risk::ReadOnly),
    ("notes_list", Risk::ReadOnly),
    ("notes_get", Risk::ReadOnly),
    ("notes_titles", Risk::ReadOnly),
    ("notes_render", Risk::ReadOnly),
    ("notes_get_revisions", Risk::ReadOnly),
    ("notes_get_text", Risk::ReadOnly),
    ("notes_compare", Risk::ReadOnly),
    ("notes_list_templates", Risk::ReadOnly),
    ("notes_fill_template", Risk::ReadOnly),
    ("notes_daily_month", Risk::ReadOnly),
    ("notes_get_graph", Risk::ReadOnly),
    ("notes_get_picture", Risk::ReadOnly),
    ("notes_create", Risk::LowRisk),
    ("notes_save", Risk::LowRisk),
    ("notes_change", Risk::LowRisk),
    ("notes_bind_link", Risk::LowRisk),
    ("notes_open_daily", Risk::LowRisk),
    ("notes_save_template", Risk::LowRisk),
    ("notes_remove_template", Risk::LowRisk),
    ("notes_save_space", Risk::LowRisk),
    ("notes_remove_space", Risk::LowRisk),
    ("notes_save_folder", Risk::LowRisk),
    ("notes_remove_folder", Risk::LowRisk),
    ("notes_trash", Risk::LowRisk),
    ("notes_restore", Risk::LowRisk),
    ("notes_label_revision", Risk::LowRisk),
    ("notes_revert", Risk::LowRisk),
    ("notes_set_settings", Risk::LowRisk),
    ("notes_attach_file", Risk::LowRisk),
    ("notes_detach", Risk::LowRisk),
    ("notes_attach_vision", Risk::LowRisk),
    ("notes_from_session", Risk::LowRisk),
    ("notes_pick_import", Risk::LowRisk),
    ("notes_run_import", Risk::ConfirmationRequired),
    ("notes_cancel", Risk::LowRisk),
    ("notes_plan_export", Risk::ReadOnly),
    ("notes_run_export", Risk::ConfirmationRequired),
    ("notes_plan_purge", Risk::ReadOnly),
    ("notes_execute_purge", Risk::ConfirmationRequired),
    ("notes_ai_plan", Risk::ReadOnly),
    ("notes_ai_run", Risk::ConfirmationRequired),
    ("notes_ai_drop", Risk::LowRisk),
    ("backup_get_status", Risk::ReadOnly),
    ("backup_list", Risk::ReadOnly),
    ("backup_get_history", Risk::ReadOnly),
    ("backup_estimate", Risk::ReadOnly),
    ("backup_plan_remove", Risk::ReadOnly),
    ("backup_pick_target", Risk::LowRisk),
    ("backup_add_file", Risk::LowRisk),
    ("backup_set_settings", Risk::LowRisk),
    ("backup_create", Risk::LowRisk),
    ("backup_cancel", Risk::LowRisk),
    ("backup_verify", Risk::LowRisk),
    ("backup_reveal", Risk::LowRisk),
    ("backup_prepare_restore", Risk::LowRisk),
    ("backup_discard_restore", Risk::LowRisk),
    ("backup_execute_remove", Risk::ConfirmationRequired),
    ("backup_execute_restore", Risk::ConfirmationRequired),
    ("backup_execute_restart", Risk::ConfirmationRequired),
    ("modules_list", Risk::ReadOnly),
    ("modules_set_enabled", Risk::LowRisk),
    ("unified_get_context", Risk::ReadOnly),
    ("unified_list_activity", Risk::ReadOnly),
    ("unified_mark_activity_seen", Risk::LowRisk),
    ("unified_list_approvals", Risk::ReadOnly),
    ("unified_get_privacy", Risk::ReadOnly),
    ("unified_search_personal", Risk::ReadOnly),
    ("unified_island_personal", Risk::ReadOnly),
    ("desktop_island_session_get", Risk::ReadOnly),
    ("desktop_island_session_set", Risk::LowRisk),
    ("voice_get_status", Risk::ReadOnly),
    ("voice_list_devices", Risk::ReadOnly),
    ("voice_list_voices", Risk::ReadOnly),
    ("voice_list_models", Risk::ReadOnly),
    ("voice_take_transcript", Risk::ReadOnly),
    ("voice_set_settings", Risk::LowRisk),
    ("voice_start", Risk::LowRisk),
    ("voice_stop", Risk::LowRisk),
    ("voice_cancel", Risk::LowRisk),
    ("voice_submitted", Risk::LowRisk),
    ("voice_progress", Risk::LowRisk),
    ("voice_speak", Risk::LowRisk),
    ("voice_test_voice", Risk::LowRisk),
    ("voice_stop_speaking", Risk::LowRisk),
    ("voice_replay", Risk::LowRisk),
    ("voice_cancel_install", Risk::LowRisk),
    ("voice_plan_install", Risk::ReadOnly),
    ("voice_execute_install", Risk::ConfirmationRequired),
    ("voice_plan_cloud", Risk::ReadOnly),
    ("voice_execute_cloud", Risk::ConfirmationRequired),
    ("voice_plan_remove", Risk::ReadOnly),
    ("voice_execute_remove", Risk::ConfirmationRequired),
    ("assistant_get_settings", Risk::ReadOnly),
    ("assistant_list_tools", Risk::ReadOnly),
    ("assistant_list_conversations", Risk::ReadOnly),
    ("assistant_get_conversation", Risk::ReadOnly),
    ("assistant_get_status", Risk::ReadOnly),
    ("assistant_set_settings", Risk::LowRisk),
    ("assistant_set_key", Risk::LowRisk),
    ("assistant_delete_key", Risk::LowRisk),
    ("assistant_check_provider", Risk::LowRisk),
    ("assistant_send", Risk::LowRisk),
    ("assistant_stop", Risk::LowRisk),
    ("assistant_retry", Risk::LowRisk),
    ("assistant_reject", Risk::LowRisk),
    ("assistant_delete_conversation", Risk::LowRisk),
    ("assistant_plan_clear", Risk::LowRisk),
    ("assistant_confirm_send", Risk::ConfirmationRequired),
    ("assistant_approve", Risk::ConfirmationRequired),
    ("assistant_execute_clear", Risk::ConfirmationRequired),
    ("atlas_get_graph", Risk::ReadOnly),
    ("atlas_get_node", Risk::ReadOnly),
    // Phase 13: S Island / Dock / desktop integration (every command also checks the calling window label)
    ("desktop_get_status", Risk::ReadOnly),
    ("desktop_get_view", Risk::ReadOnly),
    ("desktop_get_dock", Risk::ReadOnly),
    ("desktop_media_art", Risk::ReadOnly),
    ("desktop_set_settings", Risk::LowRisk),
    ("desktop_reset_settings", Risk::LowRisk),
    ("desktop_island_input", Risk::LowRisk),
    ("desktop_island_pin", Risk::LowRisk),
    ("desktop_notice_dismiss", Risk::LowRisk),
    ("desktop_open", Risk::LowRisk),
    ("desktop_media_control", Risk::LowRisk),
    ("desktop_media_select", Risk::LowRisk),
    ("desktop_set_volume", Risk::LowRisk),
    ("desktop_set_mute", Risk::LowRisk),
    ("desktop_focus", Risk::LowRisk),
    ("desktop_automation_cancel", Risk::LowRisk),
    ("desktop_dock_launch", Risk::LowRisk),
    // Phase 14: Windows Control Engine (ADR-0024). The engine classifies every action itself; these labels are
    // the IPC surface: reads, direct reversible gestures, and token redemption (plan → single-use token → execute).
    ("control_get_capabilities", Risk::ReadOnly),
    ("control_get_audio", Risk::ReadOnly),
    ("control_get_displays", Risk::ReadOnly),
    ("control_get_network", Risk::ReadOnly),
    ("control_get_devices", Risk::ReadOnly),
    ("control_get_status", Risk::ReadOnly),
    ("control_list_windows", Risk::ReadOnly),
    ("control_list_roots", Risk::ReadOnly),
    ("control_list_items", Risk::ReadOnly),
    ("control_search_files", Risk::ReadOnly),
    ("control_clipboard_read", Risk::ReadOnly),
    ("control_direct", Risk::LowRisk),
    ("control_plan", Risk::LowRisk),
    ("control_execute", Risk::ConfirmationRequired),
    ("control_reject", Risk::LowRisk),
    ("control_get_prefs", Risk::ReadOnly),
    ("control_set_prefs", Risk::LowRisk),
    ("control_get_history", Risk::ReadOnly),
    ("control_clear_history", Risk::LowRisk),
    ("control_list_snippets", Risk::ReadOnly),
    ("control_save_snippet", Risk::LowRisk),
    ("control_remove_snippet", Risk::LowRisk),
    ("control_copy_snippet", Risk::LowRisk),
    ("control_list_profiles", Risk::ReadOnly),
    ("control_save_profile", Risk::LowRisk),
    ("control_remove_profile", Risk::LowRisk),
    ("control_plan_profile", Risk::LowRisk),
    ("control_apply_profile", Risk::ConfirmationRequired),
    // Phase 15: AI task orchestration (ADR-0025). Drafts, agents and teams are S's own records; a provider process
    // starts only from a redeemed plan token (exact prompt, provider, folder, scope, executable bound to it).
    ("orch_get_overview", Risk::ReadOnly),
    ("orch_get_briefs", Risk::ReadOnly),
    ("orch_get_task", Risk::ReadOnly),
    ("orch_get_review", Risk::ReadOnly),
    ("orch_get_diff", Risk::ReadOnly),
    ("orch_list_registry", Risk::ReadOnly),
    ("orch_set_draft", Risk::LowRisk),
    ("orch_delete_task", Risk::LowRisk),
    ("orch_create_copy", Risk::LowRisk),
    ("orch_set_agent", Risk::LowRisk),
    ("orch_delete_agent", Risk::LowRisk),
    ("orch_set_team", Risk::LowRisk),
    ("orch_delete_team", Risk::LowRisk),
    ("orch_create_team_drafts", Risk::LowRisk),
    ("orch_set_review", Risk::LowRisk),
    ("orch_start_gated", Risk::LowRisk),
    ("orch_set_settings", Risk::LowRisk),
    ("orch_resume_provider", Risk::LowRisk),
    ("orch_cancel_task", Risk::LowRisk),
    ("orch_open_file", Risk::LowRisk),
    ("orch_plan_tasks", Risk::LowRisk),
    ("orch_execute_tasks", Risk::ConfirmationRequired),
    ("orch_reject_plan", Risk::LowRisk),
    ("orch_plan_workspace", Risk::LowRisk),
    ("orch_execute_workspace", Risk::ConfirmationRequired),
    ("orch_plan_stop", Risk::LowRisk),
    ("orch_execute_stop", Risk::ConfirmationRequired),
    ("orch_plan_clear", Risk::LowRisk),
    ("orch_execute_clear", Risk::ConfirmationRequired),
];

// ── types ──
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub ipc_version: u32,
    pub tauri_version: String,
    pub webview_version: Option<String>,
    pub build: String,
    pub os: String,
    pub arch: String,
    /// milliseconds since the S process started handling setup
    pub uptime_ms: f64,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SettingsSnapshot {
    /// validated preference document (the frontend's `State`); `unknown` in TS — the UI re-validates it
    #[specta(type = specta_typescript::Unknown)]
    pub document: Value,
    pub schema: u32,
    pub status: LoadStatus,
    pub repaired: Vec<String>,
    /// false when persistence is unavailable (changes live only until S exits)
    pub persisted: bool,
}

/// Preference document submitted by the frontend. Untrusted: rebuilt field by field in `s_core::prefs`.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(transparent)]
pub struct PrefsDocument(#[specta(type = specta_typescript::Unknown)] pub Value);

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PersistenceInfo {
    pub engine: String,
    pub schema_version: u32,
    /// redacted location (`%APPDATA%\…`)
    pub location: String,
    pub created_this_launch: bool,
    pub migrated_from: u32,
    pub backup_taken: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ProviderMode {
    /// real data from this computer
    Native,
    /// cannot be provided right now
    Unavailable,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProviderStatus {
    pub id: String,
    pub mode: ProviderMode,
    /// roadmap phase that brings the native implementation
    pub native_phase: u32,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeCapabilities {
    pub native: bool,
    pub platform: String,
    pub persistence: Availability<PersistenceInfo>,
    pub tray: bool,
    pub single_instance: bool,
    pub providers: Vec<ProviderStatus>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum StateScope {
    User,
    Demo,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StateEntry {
    pub key: String,
    pub scope: StateScope,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ClearScope {
    User,
    Demo,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum CloseChoice {
    Tray,
    Quit,
    /// the frontend received the close request and is asking the user (keeps Rust from deciding on its own)
    Handling,
    /// the user cancelled the close dialog
    Cancel,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WindowState {
    pub maximized: bool,
    pub minimized: bool,
    pub visible: bool,
    pub focused: bool,
    pub scale_factor: f64,
    pub restored_from_saved: bool,
}

fn to_scope(s: s_persistence::Scope) -> StateScope {
    match s {
        s_persistence::Scope::User => StateScope::User,
        s_persistence::Scope::Demo => StateScope::Demo,
    }
}
fn store_err(_: s_persistence::PersistError) -> SError {
    SError::internal("errors.persistence.write_failed")
}

// ── pure service functions (unit-tested without a window) ──
pub fn snapshot(st: &AppState) -> SettingsSnapshot {
    let (status, repaired) = lock(&st.load).clone();
    SettingsSnapshot {
        document: lock(&st.prefs).clone(),
        schema: prefs::SCHEMA,
        status,
        repaired,
        persisted: st.db.is_some(),
    }
}

/// Validate and store a full preference document. Returns the stored (validated) document.
pub fn apply_settings(st: &AppState, document: &Value) -> Result<(SettingsSnapshot, bool), SError> {
    let size = serde_json::to_vec(document)
        .map(|v| v.len())
        .unwrap_or(usize::MAX);
    if size > prefs::MAX_DOC_BYTES {
        return Err(SError::invalid("errors.input.too_long", "document")
            .with("max", &prefs::MAX_DOC_BYTES.to_string()));
    }
    if !document.is_object() {
        return Err(SError::invalid("errors.settings.not_object", "document"));
    }
    let v = prefs::validate_state(document);
    if let Some(db) = &st.db {
        let text = serde_json::to_string(&v.state)
            .map_err(|_| SError::internal("errors.settings.serialize"))?;
        db.prefs_put(prefs::SCHEMA as i64, &text)
            .map_err(store_err)?;
    }
    st.system.configure(prefs::system(&v.state));
    let lang_changed = {
        let mut cur = lock(&st.prefs);
        let changed = prefs::lang(&cur) != prefs::lang(&v.state);
        *cur = v.state;
        changed
    };
    *lock(&st.load) = (
        if v.repaired.is_empty() {
            LoadStatus::Ok
        } else {
            LoadStatus::Repaired
        },
        v.repaired,
    );
    Ok((snapshot(st), lang_changed))
}

pub fn reset_settings(st: &AppState) -> Result<SettingsSnapshot, SError> {
    if let Some(db) = &st.db {
        db.prefs_delete().map_err(store_err)?;
    }
    *lock(&st.prefs) = prefs::default_state();
    st.system.configure(prefs::system(&prefs::default_state()));
    st.audit
        .record("settings_reset", "Preferences", "defaults restored");
    *lock(&st.load) = (LoadStatus::Fresh, vec![]);
    Ok(snapshot(st))
}

pub fn set_state(st: &AppState, key: &str, value: &str) -> Result<(), SError> {
    let scope = keys::scope_for(key)?;
    keys::check_value(value)?;
    match &st.db {
        Some(db) => db.state_set(key, scope, value).map_err(store_err),
        None => Err(SError::unavailable("errors.persistence.unavailable")),
    }
}

pub fn set_close_action(st: &AppState, choice: CloseChoice) -> Result<(), SError> {
    let mut doc = lock(&st.prefs).clone();
    doc["prefs"]["app"]["closeAction"] = Value::from(match choice {
        CloseChoice::Tray => "tray",
        CloseChoice::Quit => "quit",
        CloseChoice::Handling | CloseChoice::Cancel => return Ok(()),
    });
    apply_settings(st, &doc).map(|_| ())
}

pub fn providers(native_prefs: bool) -> Vec<ProviderStatus> {
    // NATIVE_HANDOFF §4. Every data source of the desktop app is native since its phase (03–12); demo data exists
    // only in the browser prototype, which has no Rust side. Phase 12 reality audit: this list is what Settings →
    // About shows, so it must not call a live source "demo".
    let p = |id: &str, mode, native_phase| ProviderStatus {
        id: id.to_owned(),
        mode,
        native_phase,
    };
    vec![
        p(
            "preferences",
            if native_prefs {
                ProviderMode::Native
            } else {
                ProviderMode::Unavailable
            },
            2,
        ),
        p("system", ProviderMode::Native, 3),
        p("project", ProviderMode::Native, 4),
        p("workspace", ProviderMode::Native, 5),
        p("storage", ProviderMode::Native, 6),
        p("ai", ProviderMode::Native, 7),
        p("knowledge", ProviderMode::Native, 8),
        p("automation", ProviderMode::Native, 9),
        p("activity", ProviderMode::Native, 10),
        p("assistant", ProviderMode::Native, 11),
        p("atlas", ProviderMode::Native, 12),
    ]
}

// ── commands ──
#[tauri::command]
#[specta::specta]
pub fn app_get_info(app: AppHandle, state: State<'_, AppState>) -> Result<AppInfo, SError> {
    let pi = app.package_info();
    Ok(AppInfo {
        name: pi.name.clone(),
        version: pi.version.to_string(),
        ipc_version: IPC_VERSION,
        tauri_version: tauri::VERSION.to_owned(),
        webview_version: tauri::webview_version().ok(),
        build: if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
        .to_owned(),
        os: std::env::consts::OS.to_owned(),
        arch: std::env::consts::ARCH.to_owned(),
        uptime_ms: state.started.elapsed().as_secs_f64() * 1000.0,
    })
}

#[tauri::command]
#[specta::specta]
pub fn app_get_capabilities(state: State<'_, AppState>) -> Result<RuntimeCapabilities, SError> {
    let persistence = match (&state.db, &state.db_info) {
        (Some(db), DbInfo::Ready(rep)) => Availability::available(PersistenceInfo {
            engine: "SQLite (rusqlite, bundled)".to_owned(),
            schema_version: db.schema_version().unwrap_or(0) as u32,
            location: format!("{}\\s.db", state.data_dir_display),
            created_this_launch: rep.created,
            migrated_from: rep.from_version as u32,
            backup_taken: rep.backup.is_some(),
        }),
        (_, DbInfo::Unavailable(reason)) => Availability::unavailable(reason),
        _ => Availability::unavailable("errors.persistence.unavailable"),
    };
    Ok(RuntimeCapabilities {
        native: true,
        platform: std::env::consts::OS.to_owned(),
        persistence,
        tray: true,
        single_instance: true,
        providers: providers(state.db.is_some()),
    })
}

#[tauri::command]
#[specta::specta]
pub fn app_take_pending_route(state: State<'_, AppState>) -> Result<Option<String>, SError> {
    Ok(lock(&state.pending_route).take())
}

#[tauri::command]
#[specta::specta]
pub fn app_close_main(
    app: AppHandle,
    state: State<'_, AppState>,
    action: CloseChoice,
    remember: bool,
) -> Result<(), SError> {
    if remember {
        set_close_action(&state, action)?;
    }
    *lock(&state.close_pending) = None;
    let h = app.clone();
    // run after this IPC reply has been sent (the window that called us is about to be destroyed)
    let _ = app.run_on_main_thread(move || match action {
        CloseChoice::Tray => lifecycle::hide_main(&h),
        CloseChoice::Quit => lifecycle::quit(&h),
        CloseChoice::Handling | CloseChoice::Cancel => {}
    });
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn app_quit(app: AppHandle) -> Result<(), SError> {
    let h = app.clone();
    let _ = app.run_on_main_thread(move || lifecycle::quit(&h));
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn settings_get(state: State<'_, AppState>) -> Result<SettingsSnapshot, SError> {
    Ok(snapshot(&state))
}

#[tauri::command]
#[specta::specta]
pub fn settings_set(
    app: AppHandle,
    state: State<'_, AppState>,
    document: PrefsDocument,
) -> Result<SettingsSnapshot, SError> {
    let (snap, lang_changed) = apply_settings(&state, &document.0)?;
    // an open terminal window follows theme and language
    let _ = tauri::Emitter::emit_to(
        &app,
        crate::terminal_cmd::TERMINAL,
        crate::terminal_cmd::EV_CHANGED,
        (),
    );
    if lang_changed {
        tray::refresh(&app);
    }
    Ok(snap)
}

#[tauri::command]
#[specta::specta]
pub fn settings_reset(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SettingsSnapshot, SError> {
    let snap = reset_settings(&state)?;
    tray::refresh(&app);
    Ok(snap)
}

#[tauri::command]
#[specta::specta]
pub fn state_get_all(state: State<'_, AppState>) -> Result<Vec<StateEntry>, SError> {
    let Some(db) = &state.db else {
        return Ok(vec![]);
    };
    let rows = db
        .state_all()
        .map_err(|_| SError::internal("errors.persistence.read_failed"))?;
    Ok(rows
        .into_iter()
        .map(|(key, scope, value)| StateEntry {
            key,
            scope: to_scope(scope),
            value,
        })
        .collect())
}

#[tauri::command]
#[specta::specta]
pub fn state_set(state: State<'_, AppState>, key: String, value: String) -> Result<(), SError> {
    set_state(&state, &key, &value)
}

#[tauri::command]
#[specta::specta]
pub fn state_remove(state: State<'_, AppState>, key: String) -> Result<(), SError> {
    keys::scope_for(&key)?;
    match &state.db {
        Some(db) => db.state_remove(&key).map_err(store_err),
        None => Ok(()),
    }
}

#[tauri::command]
#[specta::specta]
pub fn state_clear(state: State<'_, AppState>, scope: ClearScope) -> Result<u32, SError> {
    let Some(db) = &state.db else { return Ok(0) };
    let s = match scope {
        ClearScope::User => Some(s_persistence::Scope::User),
        ClearScope::Demo => Some(s_persistence::Scope::Demo),
        ClearScope::All => None,
    };
    db.state_clear(s).map(|n| n as u32).map_err(store_err)
}

#[tauri::command]
#[specta::specta]
pub fn window_get_state(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<WindowState, SError> {
    Ok(WindowState {
        maximized: window.is_maximized().unwrap_or(false),
        minimized: window.is_minimized().unwrap_or(false),
        visible: window.is_visible().unwrap_or(false),
        focused: window.is_focused().unwrap_or(false),
        scale_factor: window.scale_factor().unwrap_or(1.0),
        restored_from_saved: state.restored_from_saved.load(Ordering::Relaxed),
    })
}

/// Silence the unused-import lint when `Manager` is only needed by some cfgs.
#[allow(dead_code)]
fn _uses_manager(app: &AppHandle) -> bool {
    app.get_webview_window("main").is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use s_persistence::Db;
    use serde_json::json;
    use std::sync::Mutex;
    use std::sync::atomic::AtomicBool;
    use std::time::Instant;

    struct NoAtlas;
    impl s_atlas::AtlasSource for NoAtlas {
        fn collect(&self, _b: &mut s_atlas::Builder) {}
    }

    fn st(with_db: bool) -> AppState {
        let db = if with_db {
            Some(std::sync::Arc::new(Db::open_in_memory("test").unwrap()))
        } else {
            None
        };
        let mut sp = prefs::system(&prefs::default_state());
        sp.history = false;
        sp.alerts = false;
        let audit = s_security::audit::Audit::new(db.clone());
        let projects = std::sync::Arc::new(s_projects::engine::Engine::new(db.clone()));
        let knowledge = std::sync::Arc::new(s_knowledge::Engine::new(
            db.clone(),
            &std::env::temp_dir(),
        ));
        AppState {
            workspaces: std::sync::Arc::new(s_workspaces::engine::Engine::new(
                db.clone(),
                projects.clone(),
                audit.clone(),
            )),
            storage: std::sync::Arc::new(s_storage::engine::Engine::new(db.clone())),
            ai: std::sync::Arc::new(s_ai::Engine::new(db.clone(), std::env::temp_dir(), None)),
            automation: s_automation::Engine::new(None, Box::new(s_automation::sched::Utc)),
            activity: s_activity::Activity::new(
                db.clone(),
                std::sync::Arc::new(s_activity::clock::SystemClock::new()),
                Box::new(|| None),
            ),
            knowledge: knowledge.clone(),
            assistant: s_assistant::Assistant::new(
                db.clone(),
                Box::new(s_assistant::cred::Memory::default()),
                std::sync::Arc::new(s_assistant::net::WinHttp::new()),
                1,
            ),
            atlas: std::sync::Arc::new(s_atlas::Atlas::new(std::sync::Arc::new(NoAtlas))),
            desktop: crate::desktop_cmd::Hub::inert(),
            control: crate::control_cmd::Control::inert(),
            orch: crate::orchestrator_cmd::inert(),
            voice: crate::voice_cmd::inert(),
            remote: crate::remote_gw::inert(),
            intel: None,
            backup: None,
            developer: std::sync::Arc::new(s_developer::engine::Developer::new(
                db.clone(),
                projects.clone(),
                audit.clone(),
                Some(r"\\.\pipe\s-test-none".into()),
                std::sync::Arc::new(|_| {}),
            )),
            terminal: crate::terminal_cmd::Term::inert(),
            vision: crate::vision_cmd::inert(),
            research: crate::research_cmd::inert(),
            session: crate::session_cmd::inert(),
            notes: crate::notes_cmd::inert(knowledge),
            browser: Default::default(),
            modules: std::sync::Arc::new(crate::modules_cmd::Modules::new(&[])),
            projects,
            system: s_system::sampler::Engine::start(sp, db.clone(), audit.clone()),
            audit,
            db,
            db_info: DbInfo::Unavailable("test"),
            prefs: Mutex::new(prefs::default_state()),
            load: Mutex::new((LoadStatus::Fresh, vec![])),
            pending_route: Mutex::new(None),
            quitting: AtomicBool::new(false),
            normal_geom: Mutex::new(None),
            restored_from_saved: AtomicBool::new(false),
            close_pending: Mutex::new(None),
            data_dir_display: "%APPDATA%\\app.s.desktop".into(),
            webview_dir: None,
            started: Instant::now(),
        }
    }

    #[test]
    fn every_command_has_a_risk_label_and_a_capability_grant() {
        let grants = |raw: &str| -> Vec<String> {
            let cap: Value = serde_json::from_str(raw).unwrap();
            cap["permissions"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|p| p.as_str())
                .filter_map(|p| p.strip_prefix("allow-"))
                .map(|p| p.replace('-', "_"))
                .collect()
        };
        let mut granted = grants(include_str!("../capabilities/main.json"));
        granted.extend(grants(include_str!("../capabilities/island.json")));
        granted.extend(grants(include_str!("../capabilities/dock.json")));
        granted.extend(grants(include_str!("../capabilities/terminal.json")));
        let labelled: Vec<&str> = COMMAND_RISK.iter().map(|(n, _)| *n).collect();
        for g in &granted {
            assert!(
                labelled.contains(&g.as_str()),
                "granted without risk label: {g}"
            );
        }
        for l in &labelled {
            assert!(
                granted.iter().any(|g| g == l),
                "labelled but not granted: {l}"
            );
        }
        // no generic plugin permission may ever be granted (ADR-0003)
        for raw in [
            include_str!("../capabilities/main.json"),
            include_str!("../capabilities/island.json"),
            include_str!("../capabilities/dock.json"),
            include_str!("../capabilities/terminal.json"),
        ] {
            for banned in ["shell:", "fs:", "sql:", "http:", "opener:", "process:"] {
                assert!(!raw.contains(banned), "{banned} must not be granted");
            }
        }
    }

    /// Phase 13: the Island and the Dock get an explicit, minimal set — never a copy of the main window's.
    #[test]
    fn island_and_dock_capabilities_are_minimal_and_window_bound() {
        let load = |raw: &str| -> (Vec<String>, Vec<String>) {
            let cap: Value = serde_json::from_str(raw).unwrap();
            let list = |k: &str| {
                cap[k]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(|x| x.as_str().map(str::to_owned))
                    .collect::<Vec<_>>()
            };
            (list("windows"), list("permissions"))
        };
        let (w, p) = load(include_str!("../capabilities/island.json"));
        assert_eq!(w, vec!["island"]);
        let mut expect = vec![
            "core:event:allow-listen",
            "core:event:allow-unlisten",
            "allow-desktop-get-view",
            "allow-desktop-media-art",
            "allow-desktop-island-input",
            "allow-desktop-island-pin",
            "allow-desktop-notice-dismiss",
            "allow-desktop-open",
            "allow-desktop-media-control",
            "allow-desktop-media-select",
            "allow-desktop-set-volume",
            "allow-desktop-set-mute",
            "allow-desktop-focus",
            "allow-desktop-automation-cancel",
            "allow-assistant-send",
            "allow-assistant-reject",
            "allow-assistant-approve",
            // Phase 14 (ADR-0024): quick controls — state reads and typed actions only
            "allow-control-get-audio",
            "allow-control-get-displays",
            "allow-control-get-network",
            "allow-control-get-status",
            "allow-control-direct",
            "allow-control-plan",
            "allow-control-execute",
            "allow-control-reject",
            "allow-control-get-prefs",
            // Phase 15 (ADR-0025): AI task states (no titles / prompts / results) and the safe graceful cancel
            "allow-orch-get-briefs",
            "allow-orch-cancel-task",
            // Phase 16 (ADR-0026): start / finish / cancel the user's voice session, stop a spoken reply
            "allow-voice-start",
            "allow-voice-stop",
            "allow-voice-cancel",
            "allow-voice-stop-speaking",
            // Phase 19 (ADR-0029): the user-enabled personal summary (counts only) and the in-memory Assistant
            // draft / conversation hand-off (never written to disk)
            "allow-unified-island-personal",
            // Phase 23 (ADR-0034): the visible selector and cancel only
            "allow-vision-cancel",
            "allow-vision-select-region",
            "allow-desktop-island-session-get",
            "allow-desktop-island-session-set",
        ];
        let mut got: Vec<&str> = p.iter().map(String::as_str).collect();
        got.sort();
        expect.sort();
        assert_eq!(
            got, expect,
            "island capability changed: review ADR-0023 / ADR-0024 first"
        );
        // never on the Island: files, clipboard read, window list, profiles, snippets, history, capability registry
        for c in [
            "allow-control-list-items",
            "allow-control-list-roots",
            "allow-control-search-files",
            "allow-control-clipboard-read",
            "allow-control-list-windows",
            "allow-control-save-profile",
            "allow-control-apply-profile",
            "allow-control-save-snippet",
            "allow-control-set-prefs",
            "allow-control-get-capabilities",
            "allow-orch-execute-tasks",
            "allow-orch-plan-tasks",
            "allow-orch-get-task",
            "allow-orch-execute-stop",
            "allow-orch-get-diff",
            // Phase 19: no memory content, search, context or approval index on the Island
            "allow-intel-list-memories",
            "allow-intel-get-briefing",
            "allow-intel-preview-context",
            "allow-unified-search-personal",
            "allow-unified-get-context",
            "allow-unified-list-approvals",
            "allow-unified-list-activity",
        ] {
            assert!(
                !p.iter().any(|x| x == c),
                "{c} must not be granted to the Island"
            );
        }
        let (w, p) = load(include_str!("../capabilities/dock.json"));
        assert_eq!(w, vec!["dock"]);
        let mut got: Vec<&str> = p.iter().map(String::as_str).collect();
        got.sort();
        assert_eq!(
            got,
            vec![
                "allow-desktop-dock-launch",
                "allow-desktop-get-dock",
                "allow-desktop-open",
                "core:event:allow-listen",
                "core:event:allow-unlisten"
            ]
        );
        // the main window's capability is bound to the main window only
        let (w, p) = load(include_str!("../capabilities/main.json"));
        assert_eq!(w, vec!["main"]);
        for not_main in [
            "allow-desktop-get-dock",
            "allow-desktop-dock-launch",
            "allow-desktop-media-control",
        ] {
            assert!(
                !p.iter().any(|x| x == not_main),
                "{not_main} is not a main-window command"
            );
        }
    }

    /// Phase 22: terminal input has exactly one window, and that window has nothing else.
    #[test]
    fn terminal_input_is_granted_to_the_terminal_window_only() {
        let t = include_str!("../capabilities/terminal.json");
        let cap: Value = serde_json::from_str(t).unwrap();
        assert_eq!(cap["windows"], json!(["terminal"]));
        for p in cap["permissions"].as_array().unwrap() {
            let p = p.as_str().unwrap();
            assert!(
                p.starts_with("allow-terminal-") || p.starts_with("core:event:"),
                "{p} does not belong to the terminal window"
            );
        }
        for c in ["attach", "read", "write", "resize", "detach", "share"] {
            let c = format!("\"allow-terminal-{c}\"");
            assert!(t.contains(&c), "{c}");
            for other in [
                include_str!("../capabilities/main.json"),
                include_str!("../capabilities/island.json"),
                include_str!("../capabilities/dock.json"),
            ] {
                assert!(!other.contains(&c), "{c} outside the terminal window");
            }
        }
        for other in [
            include_str!("../capabilities/island.json"),
            include_str!("../capabilities/dock.json"),
        ] {
            assert!(!other.contains("allow-terminal-") && !other.contains("allow-developer-"));
        }
        // Phase 23: the Island may open the visible selector and cancel; it never gets a picture, text or an approval
        let island = include_str!("../capabilities/island.json");
        assert_eq!(island.matches("allow-vision-").count(), 2);
        assert!(
            island.contains("allow-vision-select-region") && island.contains("allow-vision-cancel")
        );
        for other in [include_str!("../capabilities/dock.json"), t] {
            assert!(!other.contains("allow-vision-"));
        }
    }

    #[test]
    fn settings_set_validates_and_persists() {
        let s = st(true);
        let mut doc = prefs::default_state();
        doc["theme"] = json!("light");
        doc["prefs"]["focus"]["breakMin"] = json!(-5);
        let (snap, _) = apply_settings(&s, &doc).unwrap();
        assert_eq!(snap.document["theme"], "light");
        assert_eq!(snap.document["prefs"]["focus"]["breakMin"], 1);
        assert_eq!(snap.status, LoadStatus::Repaired);
        let (_, text) = s.db.as_ref().unwrap().prefs_get().unwrap().unwrap();
        assert!(text.contains("\"light\""));
    }

    #[test]
    fn settings_set_rejects_non_objects_and_oversized_documents() {
        let s = st(true);
        assert_eq!(
            apply_settings(&s, &json!([1, 2])).unwrap_err().code,
            s_core::ErrorCode::InvalidInput
        );
        assert_eq!(
            apply_settings(&s, &json!("x")).unwrap_err().code,
            s_core::ErrorCode::InvalidInput
        );
        let big = json!({ "favorites": ["x".repeat(70_000)] });
        assert_eq!(
            apply_settings(&s, &big).unwrap_err().code,
            s_core::ErrorCode::InvalidInput
        );
        assert!(
            s.db.as_ref().unwrap().prefs_get().unwrap().is_none(),
            "nothing stored after a rejected call"
        );
    }

    #[test]
    fn reset_restores_defaults() {
        let s = st(true);
        let mut doc = prefs::default_state();
        doc["lang"] = json!("en");
        apply_settings(&s, &doc).unwrap();
        let snap = reset_settings(&s).unwrap();
        assert_eq!(snap.document, prefs::default_state());
        assert_eq!(snap.status, LoadStatus::Fresh);
        assert!(s.db.as_ref().unwrap().prefs_get().unwrap().is_none());
    }

    #[test]
    fn state_set_enforces_key_policy() {
        let s = st(true);
        assert!(set_state(&s, "s-focus-run-v1", "{\"a\":1}").is_ok());
        assert_eq!(
            set_state(&s, "s-experience-v1", "{}").unwrap_err().code,
            s_core::ErrorCode::InvalidInput
        );
        assert_eq!(
            set_state(&s, "api_key", "sk-1").unwrap_err().code,
            s_core::ErrorCode::InvalidInput
        );
        assert_eq!(
            set_state(&s, "s-exp-note-x", "a\u{0001}").unwrap_err().code,
            s_core::ErrorCode::InvalidInput
        );
        let rows = s.db.as_ref().unwrap().state_all().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].1, s_persistence::Scope::User);
    }

    #[test]
    fn without_persistence_state_writes_report_unavailable() {
        let s = st(false);
        assert_eq!(
            set_state(&s, "s-focus-run-v1", "{}").unwrap_err().code,
            s_core::ErrorCode::Unavailable
        );
        let (snap, _) = apply_settings(&s, &prefs::default_state()).unwrap();
        assert!(!snap.persisted);
    }

    #[test]
    fn close_choice_is_remembered() {
        let s = st(true);
        set_close_action(&s, CloseChoice::Cancel).unwrap();
        assert_eq!(
            prefs::close_action(&lock(&s.prefs)),
            prefs::CloseAction::Ask,
            "cancel is never remembered"
        );
        set_close_action(&s, CloseChoice::Tray).unwrap();
        assert_eq!(
            prefs::close_action(&lock(&s.prefs)),
            prefs::CloseAction::Tray
        );
    }

    #[test]
    fn input_enums_are_strict() {
        assert!(serde_json::from_value::<CloseChoice>(json!("tray")).is_ok());
        assert!(serde_json::from_value::<CloseChoice>(json!("background")).is_err());
        assert!(serde_json::from_value::<ClearScope>(json!("everything")).is_err());
    }

    #[test]
    fn every_desktop_source_is_native_phase_12() {
        let p = providers(true);
        assert_eq!(p.len(), 11);
        assert!(p.iter().all(|x| matches!(x.mode, ProviderMode::Native)));
        assert_eq!(
            p.last().map(|x| (x.id.as_str(), x.native_phase)),
            Some(("atlas", 12))
        );
        assert!(matches!(
            providers(false)[0].mode,
            ProviderMode::Unavailable
        ));
    }
}
