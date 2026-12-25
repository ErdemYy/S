//! S desktop shell (ARCHITECTURE §4): window, tray, lifecycle and typed IPC. No business logic here —
//! preference rules live in `s-core`, storage in `s-persistence`.
mod activity_cmd;
mod ai_cmd;
mod assistant_cmd;
mod atlas_cmd;
mod automation_cmd;
mod backup_cmd;
mod browser_cmd;
mod commands;
mod control_assistant;
mod control_cmd;
mod datadir;
mod desktop_cmd;
mod dev_assistant;
mod developer_cmd;
mod geometry;
mod intel_assistant;
mod intel_cmd;
mod keys;
mod knowledge_cmd;
mod lifecycle;
mod modules_cmd;
mod navguard;
mod orch_assistant;
mod orchestrator_cmd;
mod picker;
mod projects_cmd;
mod remote_cmd;
mod remote_gw;
mod research_cmd;
mod notes_cmd;
mod session_cmd;
mod state;
mod storage_cmd;
mod system_cmd;
mod terminal_cmd;
mod theme;
mod tray;
mod unified_cmd;
mod vision_cmd;
mod voice_cmd;
mod workspaces_cmd;

use s_persistence::{Db, PersistError};
use state::{AppState, DbInfo, LoadStatus};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{Manager, RunEvent};

pub fn specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new()
        .commands(tauri_specta::collect_commands![
            commands::app_get_info,
            commands::app_get_capabilities,
            commands::app_take_pending_route,
            commands::app_close_main,
            commands::app_quit,
            commands::settings_get,
            commands::settings_set,
            commands::settings_reset,
            commands::state_get_all,
            commands::state_set,
            commands::state_remove,
            commands::state_clear,
            commands::window_get_state,
            system_cmd::system_subscribe,
            system_cmd::system_unsubscribe,
            system_cmd::system_refresh,
            system_cmd::system_get_process,
            system_cmd::system_get_history,
            system_cmd::system_get_history_stats,
            system_cmd::system_clear_history,
            system_cmd::system_get_status,
            system_cmd::security_list_sources,
            system_cmd::security_list_audit,
            projects_cmd::projects_list,
            projects_cmd::projects_get,
            projects_cmd::projects_list_roots,
            projects_cmd::projects_get_scan_status,
            projects_cmd::projects_start_scan,
            projects_cmd::projects_cancel_scan,
            projects_cmd::projects_get_git,
            projects_cmd::projects_get_runtime,
            projects_cmd::projects_list_tools,
            projects_cmd::projects_list_running,
            projects_cmd::projects_pick_root,
            projects_cmd::projects_remove_root,
            projects_cmd::projects_update,
            projects_cmd::projects_remove,
            projects_cmd::projects_set_opened,
            projects_cmd::projects_open,
            projects_cmd::projects_open_web,
            workspaces_cmd::workspaces_list,
            workspaces_cmd::workspaces_get,
            workspaces_cmd::workspaces_list_templates,
            workspaces_cmd::workspaces_list_apps,
            workspaces_cmd::workspaces_get_topology,
            workspaces_cmd::workspaces_preset_slots,
            workspaces_cmd::workspaces_list_windows,
            workspaces_cmd::workspaces_get_status,
            workspaces_cmd::workspaces_list_snapshots,
            workspaces_cmd::workspaces_list_history,
            workspaces_cmd::workspaces_plan_activation,
            workspaces_cmd::workspaces_plan_restore,
            workspaces_cmd::workspaces_discard_plan,
            workspaces_cmd::workspaces_save,
            workspaces_cmd::workspaces_set_flags,
            workspaces_cmd::workspaces_duplicate,
            workspaces_cmd::workspaces_delete,
            workspaces_cmd::workspaces_create_from_template,
            workspaces_cmd::workspaces_snapshot_save,
            workspaces_cmd::workspaces_snapshot_delete,
            workspaces_cmd::workspaces_cancel,
            workspaces_cmd::workspaces_pick_app,
            workspaces_cmd::workspaces_remove_app,
            workspaces_cmd::workspaces_add_app,
            workspaces_cmd::workspaces_execute,
            storage_cmd::storage_get_overview,
            storage_cmd::storage_get_status,
            storage_cmd::storage_get_view,
            storage_cmd::storage_list_files,
            storage_cmd::storage_list_extensions,
            storage_cmd::storage_list_candidates,
            storage_cmd::storage_list_projects,
            storage_cmd::storage_get_history,
            storage_cmd::storage_compare,
            storage_cmd::storage_volume_history,
            storage_cmd::storage_start_scan,
            storage_cmd::storage_cancel,
            storage_cmd::storage_plan_cleanup,
            storage_cmd::storage_discard_plan,
            storage_cmd::storage_pick_root,
            storage_cmd::storage_add_volume,
            storage_cmd::storage_add_project,
            storage_cmd::storage_remove_root,
            storage_cmd::storage_clear_history,
            storage_cmd::storage_reveal,
            storage_cmd::storage_execute_cleanup,
            ai_cmd::ai_get_overview,
            ai_cmd::ai_refresh,
            ai_cmd::ai_list_events,
            ai_cmd::ai_set_observe,
            ai_cmd::ai_set_connect,
            ai_cmd::ai_set_department,
            ai_cmd::ai_set_testing,
            ai_cmd::ai_set_retention,
            ai_cmd::ai_clear_history,
            ai_cmd::ai_plan_hooks,
            ai_cmd::ai_discard_plan,
            ai_cmd::ai_execute_hooks,
            knowledge_cmd::knowledge_get_overview,
            knowledge_cmd::knowledge_get_status,
            knowledge_cmd::knowledge_list_sources,
            knowledge_cmd::knowledge_search,
            knowledge_cmd::knowledge_list_documents,
            knowledge_cmd::knowledge_get_document,
            knowledge_cmd::knowledge_list_notes,
            knowledge_cmd::knowledge_get_note,
            knowledge_cmd::knowledge_list_tags,
            knowledge_cmd::knowledge_get_graph,
            knowledge_cmd::knowledge_get_project,
            knowledge_cmd::knowledge_retrieve,
            knowledge_cmd::knowledge_plan_project,
            knowledge_cmd::knowledge_discard_plan,
            knowledge_cmd::knowledge_cancel,
            knowledge_cmd::knowledge_pick_folder,
            knowledge_cmd::knowledge_pick_file,
            knowledge_cmd::knowledge_start_index,
            knowledge_cmd::knowledge_remove_source,
            knowledge_cmd::knowledge_clear_index,
            knowledge_cmd::knowledge_create_note,
            knowledge_cmd::knowledge_update_note,
            knowledge_cmd::knowledge_set_favorite,
            knowledge_cmd::knowledge_delete_note,
            knowledge_cmd::knowledge_set_doc_tags,
            knowledge_cmd::knowledge_link,
            knowledge_cmd::knowledge_unlink,
            knowledge_cmd::knowledge_open_document,
            knowledge_cmd::knowledge_reveal_document,
            knowledge_cmd::knowledge_add_source,
            automation_cmd::automation_get_overview,
            automation_cmd::automation_list,
            automation_cmd::automation_get,
            automation_cmd::automation_get_catalog,
            automation_cmd::automation_list_templates,
            automation_cmd::automation_validate,
            automation_cmd::automation_dry_run,
            automation_cmd::automation_list_runs,
            automation_cmd::automation_get_run,
            automation_cmd::automation_list_revisions,
            automation_cmd::automation_save,
            automation_cmd::automation_set_enabled,
            automation_cmd::automation_duplicate,
            automation_cmd::automation_delete,
            automation_cmd::automation_create_from_template,
            automation_cmd::automation_set_paused,
            automation_cmd::automation_clear_history,
            automation_cmd::automation_run,
            automation_cmd::automation_cancel,
            automation_cmd::automation_deny,
            automation_cmd::automation_approve,
            activity_cmd::focus_get_status,
            activity_cmd::focus_list_sessions,
            activity_cmd::focus_get_session,
            activity_cmd::focus_list_plans,
            activity_cmd::activity_get_timeline,
            activity_cmd::activity_get_summary,
            activity_cmd::activity_get_settings,
            activity_cmd::activity_plan_app_tracking,
            activity_cmd::activity_plan_clear,
            activity_cmd::focus_start_session,
            activity_cmd::focus_pause_session,
            activity_cmd::focus_resume_session,
            activity_cmd::focus_cancel_session,
            activity_cmd::focus_complete_session,
            activity_cmd::focus_extend_session,
            activity_cmd::focus_start_break,
            activity_cmd::focus_skip_break,
            activity_cmd::focus_set_note,
            activity_cmd::focus_set_goal,
            activity_cmd::focus_save_plan,
            activity_cmd::focus_set_plan_state,
            activity_cmd::focus_delete_plan,
            activity_cmd::activity_set_settings,
            activity_cmd::activity_execute_app_tracking,
            activity_cmd::activity_execute_clear,
            assistant_cmd::assistant_get_settings,
            assistant_cmd::assistant_list_tools,
            assistant_cmd::assistant_list_conversations,
            assistant_cmd::assistant_get_conversation,
            assistant_cmd::assistant_get_status,
            assistant_cmd::assistant_set_settings,
            assistant_cmd::assistant_set_key,
            assistant_cmd::assistant_delete_key,
            assistant_cmd::assistant_check_provider,
            assistant_cmd::assistant_send,
            assistant_cmd::assistant_stop,
            assistant_cmd::assistant_retry,
            assistant_cmd::assistant_reject,
            assistant_cmd::assistant_delete_conversation,
            assistant_cmd::assistant_plan_clear,
            assistant_cmd::assistant_confirm_send,
            assistant_cmd::assistant_approve,
            assistant_cmd::assistant_execute_clear,
            remote_cmd::remote_get_status,
            remote_cmd::remote_get_pairing,
            remote_cmd::remote_list_devices,
            remote_cmd::remote_list_audit,
            remote_cmd::remote_set_settings,
            remote_cmd::remote_cancel_pairing,
            remote_cmd::remote_deny_pairing,
            remote_cmd::remote_rename_device,
            remote_cmd::remote_end_sessions,
            remote_cmd::remote_clear_audit,
            remote_cmd::remote_start_pairing,
            remote_cmd::remote_approve_pairing,
            remote_cmd::remote_set_scopes,
            remote_cmd::remote_revoke_device,
            intel_cmd::intel_get_overview,
            intel_cmd::intel_list_memories,
            intel_cmd::intel_list_history,
            intel_cmd::intel_get_briefing,
            intel_cmd::intel_list_continuity,
            intel_cmd::intel_get_continuity,
            intel_cmd::intel_get_analytics,
            intel_cmd::intel_list_recommendations,
            intel_cmd::intel_list_proposals,
            intel_cmd::intel_list_goals,
            intel_cmd::intel_get_privacy,
            intel_cmd::intel_preview_context,
            intel_cmd::intel_export,
            intel_cmd::intel_set_settings,
            intel_cmd::intel_set_profile,
            intel_cmd::intel_create_memory,
            intel_cmd::intel_update_memory,
            intel_cmd::intel_approve_memory,
            intel_cmd::intel_reject_memory,
            intel_cmd::intel_remove_memory,
            intel_cmd::intel_refresh_suggestions,
            intel_cmd::intel_dismiss,
            intel_cmd::intel_create_goal,
            intel_cmd::intel_update_goal,
            intel_cmd::intel_delete_goal,
            intel_cmd::intel_plan_clear,
            intel_cmd::intel_execute_clear,
            developer_cmd::developer_list_tools,
            developer_cmd::developer_open_site,
            developer_cmd::developer_get_environment,
            developer_cmd::developer_list_dependencies,
            developer_cmd::developer_get_graph,
            developer_cmd::developer_get_prefs,
            developer_cmd::developer_set_prefs,
            developer_cmd::developer_git_overview,
            developer_cmd::developer_git_diff,
            developer_cmd::developer_git_commit,
            developer_cmd::developer_plan_git,
            developer_cmd::developer_execute_git,
            developer_cmd::developer_github_state,
            developer_cmd::developer_github_account,
            developer_cmd::developer_github_overview,
            developer_cmd::developer_github_run,
            developer_cmd::developer_open_github,
            developer_cmd::developer_list_runs,
            developer_cmd::developer_run_output,
            developer_cmd::developer_save_profile,
            developer_cmd::developer_delete_profile,
            developer_cmd::developer_plan_run,
            developer_cmd::developer_execute_run,
            developer_cmd::developer_stop_run,
            developer_cmd::developer_execute_kill,
            developer_cmd::developer_list_ports,
            developer_cmd::developer_check_port,
            developer_cmd::developer_open_port,
            developer_cmd::developer_get_docker,
            developer_cmd::developer_docker_stats,
            developer_cmd::developer_docker_logs,
            developer_cmd::developer_plan_docker,
            developer_cmd::developer_execute_docker,
            developer_cmd::developer_get_wsl,
            vision_cmd::vision_get_status,
            vision_cmd::vision_set_settings,
            vision_cmd::vision_list_sources,
            vision_cmd::vision_visit,
            vision_cmd::vision_capture,
            vision_cmd::vision_select_region,
            vision_cmd::vision_open_file,
            vision_cmd::vision_get_view,
            vision_cmd::vision_edit,
            vision_cmd::vision_undo,
            vision_cmd::vision_redo,
            vision_cmd::vision_get_payload,
            vision_cmd::vision_export,
            vision_cmd::vision_discard,
            vision_cmd::vision_read_text,
            vision_cmd::vision_cancel,
            vision_cmd::vision_check_model,
            vision_cmd::vision_get_support,
            vision_cmd::vision_plan_analysis,
            vision_cmd::vision_execute_analysis,
            vision_cmd::vision_list_records,
            vision_cmd::vision_get_record_image,
            vision_cmd::vision_delete_record,
            vision_cmd::vision_plan_clear,
            vision_cmd::vision_execute_clear,
            vision_cmd::vision_link_record,
            terminal_cmd::terminal_list_shells,
            terminal_cmd::terminal_list,
            terminal_cmd::terminal_open,
            terminal_cmd::terminal_show,
            terminal_cmd::terminal_rename,
            terminal_cmd::terminal_close,
            terminal_cmd::terminal_execute_kill,
            terminal_cmd::terminal_get_settings,
            terminal_cmd::terminal_set_settings,
            terminal_cmd::terminal_boot,
            terminal_cmd::terminal_attach,
            terminal_cmd::terminal_detach,
            terminal_cmd::terminal_read,
            terminal_cmd::terminal_write,
            terminal_cmd::terminal_resize,
            terminal_cmd::terminal_close_window,
            terminal_cmd::terminal_share,
            browser_cmd::browser_status,
            browser_cmd::browser_launch,
            research_cmd::research_get_status,
            research_cmd::research_list,
            research_cmd::research_get,
            research_cmd::research_get_source_text,
            research_cmd::research_list_collections,
            research_cmd::research_export,
            research_cmd::research_set_settings,
            research_cmd::research_set_key,
            research_cmd::research_clear_key,
            research_cmd::research_prepare,
            research_cmd::research_cancel,
            research_cmd::research_mark_source,
            research_cmd::research_add_url,
            research_cmd::research_set_notes,
            research_cmd::research_set_collection,
            research_cmd::research_build_report,
            research_cmd::research_edit_report,
            research_cmd::research_save_collection,
            research_cmd::research_save_to_knowledge,
            research_cmd::research_run,
            research_cmd::research_ai_plan,
            research_cmd::research_ai_run,
            research_cmd::research_ai_drop,
            research_cmd::research_plan_delete,
            research_cmd::research_execute_delete,
            research_cmd::research_plan_clear_texts,
            research_cmd::research_execute_clear_texts,
            research_cmd::research_plan_delete_collection,
            research_cmd::research_execute_delete_collection,
            session_cmd::session_get_status,
            session_cmd::session_list,
            session_cmd::session_get,
            session_cmd::session_get_revisions,
            session_cmd::session_get_history,
            session_cmd::session_get_run,
            session_cmd::session_compare,
            session_cmd::session_list_sources,
            session_cmd::session_list_templates,
            session_cmd::session_save,
            session_cmd::session_set_flags,
            session_cmd::session_duplicate,
            session_cmd::session_snapshot,
            session_cmd::session_revert,
            session_cmd::session_set_settings,
            session_cmd::session_prepare_restore,
            session_cmd::session_drop_restore,
            session_cmd::session_restore,
            session_cmd::session_cancel_restore,
            session_cmd::session_prepare_step,
            session_cmd::session_run_step,
            session_cmd::session_skip_step,
            session_cmd::session_dismiss_run,
            session_cmd::session_plan_delete,
            session_cmd::session_execute_delete,
            notes_cmd::notes_get_status,
            notes_cmd::notes_list,
            notes_cmd::notes_get,
            notes_cmd::notes_titles,
            notes_cmd::notes_render,
            notes_cmd::notes_get_revisions,
            notes_cmd::notes_get_text,
            notes_cmd::notes_compare,
            notes_cmd::notes_list_templates,
            notes_cmd::notes_fill_template,
            notes_cmd::notes_daily_month,
            notes_cmd::notes_get_graph,
            notes_cmd::notes_get_picture,
            notes_cmd::notes_create,
            notes_cmd::notes_save,
            notes_cmd::notes_change,
            notes_cmd::notes_bind_link,
            notes_cmd::notes_open_daily,
            notes_cmd::notes_save_template,
            notes_cmd::notes_remove_template,
            notes_cmd::notes_save_space,
            notes_cmd::notes_remove_space,
            notes_cmd::notes_save_folder,
            notes_cmd::notes_remove_folder,
            notes_cmd::notes_trash,
            notes_cmd::notes_restore,
            notes_cmd::notes_label_revision,
            notes_cmd::notes_revert,
            notes_cmd::notes_set_settings,
            notes_cmd::notes_attach_file,
            notes_cmd::notes_detach,
            notes_cmd::notes_attach_vision,
            notes_cmd::notes_from_session,
            notes_cmd::notes_pick_import,
            notes_cmd::notes_run_import,
            notes_cmd::notes_cancel,
            notes_cmd::notes_plan_export,
            notes_cmd::notes_run_export,
            notes_cmd::notes_plan_purge,
            notes_cmd::notes_execute_purge,
            notes_cmd::notes_ai_plan,
            notes_cmd::notes_ai_run,
            notes_cmd::notes_ai_drop,
            terminal_cmd::terminal_take_share,
            backup_cmd::backup_get_status,
            backup_cmd::backup_list,
            backup_cmd::backup_get_history,
            backup_cmd::backup_estimate,
            backup_cmd::backup_plan_remove,
            backup_cmd::backup_pick_target,
            backup_cmd::backup_add_file,
            backup_cmd::backup_set_settings,
            backup_cmd::backup_create,
            backup_cmd::backup_cancel,
            backup_cmd::backup_verify,
            backup_cmd::backup_reveal,
            backup_cmd::backup_prepare_restore,
            backup_cmd::backup_discard_restore,
            backup_cmd::backup_execute_remove,
            backup_cmd::backup_execute_restore,
            backup_cmd::backup_execute_restart,
            modules_cmd::modules_list,
            modules_cmd::modules_set_enabled,
            unified_cmd::unified_get_context,
            unified_cmd::unified_list_activity,
            unified_cmd::unified_mark_activity_seen,
            unified_cmd::unified_list_approvals,
            unified_cmd::unified_get_privacy,
            unified_cmd::unified_search_personal,
            unified_cmd::unified_island_personal,
            desktop_cmd::desktop_island_session_get,
            desktop_cmd::desktop_island_session_set,
            voice_cmd::voice_get_status,
            voice_cmd::voice_list_devices,
            voice_cmd::voice_list_voices,
            voice_cmd::voice_list_models,
            voice_cmd::voice_take_transcript,
            voice_cmd::voice_set_settings,
            voice_cmd::voice_start,
            voice_cmd::voice_stop,
            voice_cmd::voice_cancel,
            voice_cmd::voice_submitted,
            voice_cmd::voice_progress,
            voice_cmd::voice_speak,
            voice_cmd::voice_test_voice,
            voice_cmd::voice_stop_speaking,
            voice_cmd::voice_replay,
            voice_cmd::voice_cancel_install,
            voice_cmd::voice_plan_install,
            voice_cmd::voice_plan_cloud,
            voice_cmd::voice_execute_cloud,
            voice_cmd::voice_execute_install,
            voice_cmd::voice_plan_remove,
            voice_cmd::voice_execute_remove,
            atlas_cmd::atlas_get_graph,
            atlas_cmd::atlas_get_node,
            desktop_cmd::desktop_get_status,
            desktop_cmd::desktop_get_view,
            desktop_cmd::desktop_get_dock,
            desktop_cmd::desktop_media_art,
            desktop_cmd::desktop_set_settings,
            desktop_cmd::desktop_reset_settings,
            desktop_cmd::desktop_island_input,
            desktop_cmd::desktop_island_pin,
            desktop_cmd::desktop_notice_dismiss,
            desktop_cmd::desktop_open,
            desktop_cmd::desktop_media_control,
            desktop_cmd::desktop_media_select,
            desktop_cmd::desktop_set_volume,
            desktop_cmd::desktop_set_mute,
            desktop_cmd::desktop_focus,
            desktop_cmd::desktop_automation_cancel,
            desktop_cmd::desktop_dock_launch,
            control_cmd::control_get_capabilities,
            control_cmd::control_get_audio,
            control_cmd::control_get_displays,
            control_cmd::control_get_network,
            control_cmd::control_get_devices,
            control_cmd::control_get_status,
            control_cmd::control_list_windows,
            control_cmd::control_list_roots,
            control_cmd::control_list_items,
            control_cmd::control_search_files,
            control_cmd::control_clipboard_read,
            control_cmd::control_direct,
            control_cmd::control_plan,
            control_cmd::control_execute,
            control_cmd::control_reject,
            control_cmd::control_get_prefs,
            control_cmd::control_set_prefs,
            control_cmd::control_get_history,
            control_cmd::control_clear_history,
            control_cmd::control_list_snippets,
            control_cmd::control_save_snippet,
            control_cmd::control_remove_snippet,
            control_cmd::control_copy_snippet,
            control_cmd::control_list_profiles,
            control_cmd::control_save_profile,
            control_cmd::control_remove_profile,
            control_cmd::control_plan_profile,
            control_cmd::control_apply_profile,
            orchestrator_cmd::orch_get_overview,
            orchestrator_cmd::orch_get_briefs,
            orchestrator_cmd::orch_get_task,
            orchestrator_cmd::orch_get_review,
            orchestrator_cmd::orch_get_diff,
            orchestrator_cmd::orch_list_registry,
            orchestrator_cmd::orch_set_draft,
            orchestrator_cmd::orch_delete_task,
            orchestrator_cmd::orch_create_copy,
            orchestrator_cmd::orch_set_agent,
            orchestrator_cmd::orch_delete_agent,
            orchestrator_cmd::orch_set_team,
            orchestrator_cmd::orch_delete_team,
            orchestrator_cmd::orch_create_team_drafts,
            orchestrator_cmd::orch_set_review,
            orchestrator_cmd::orch_start_gated,
            orchestrator_cmd::orch_set_settings,
            orchestrator_cmd::orch_resume_provider,
            orchestrator_cmd::orch_cancel_task,
            orchestrator_cmd::orch_open_file,
            orchestrator_cmd::orch_plan_tasks,
            orchestrator_cmd::orch_execute_tasks,
            orchestrator_cmd::orch_reject_plan,
            orchestrator_cmd::orch_plan_workspace,
            orchestrator_cmd::orch_execute_workspace,
            orchestrator_cmd::orch_plan_stop,
            orchestrator_cmd::orch_execute_stop,
            orchestrator_cmd::orch_plan_clear,
            orchestrator_cmd::orch_execute_clear,
        ])
        // payload of `assistant://event` (not returned by a command, exported for the frontend)
        .typ::<s_assistant::model::AssistantEvent>()
        // payloads of `desktop://island`, `desktop://dock`, `desktop://viz` (Phase 13)
        .typ::<desktop_cmd::IslandView>()
        .typ::<s_control::Event>()
        // payload of `orch://event` (Phase 15)
        .typ::<s_orchestrator::engine::Event>()
        .typ::<desktop_cmd::DockView>()
        .typ::<s_desk::VizFrame>()
}

/// `%APPDATA%\…` instead of the user's real path (SECURITY_MODEL §10: paths are shortened in UI/logs).
fn redact(path: &std::path::Path) -> String {
    let p = path.to_string_lossy().to_string();
    match std::env::var("APPDATA") {
        Ok(base) if !base.is_empty() && p.to_lowercase().starts_with(&base.to_lowercase()) => {
            format!("%APPDATA%{}", &p[base.len()..])
        }
        _ => "<app data>".to_owned(),
    }
}

fn reason(e: &PersistError) -> &'static str {
    match e {
        PersistError::Open(_) => "errors.persistence.open_failed",
        PersistError::NewerSchema { .. } => "errors.persistence.newer_schema",
        PersistError::Migration { .. } => "errors.persistence.migration_failed",
        PersistError::Backup(_) => "errors.persistence.backup_failed",
        PersistError::Sqlite(_) => "errors.persistence.sqlite",
    }
}

fn setup(app: &mut tauri::App, started: Instant) -> Result<(), Box<dyn std::error::Error>> {
    let version = app.package_info().version.to_string();
    // tests (S_TEST_DATA_DIR, validated) never touch the user's real data directory
    let test_dir = datadir::test_data_dir();
    let dir = match &test_dir {
        Some(d) => d.clone(),
        None => app.path().app_data_dir()?,
    };
    std::fs::create_dir_all(&dir)?;
    // Phase 21: a confirmed restore is applied here, before anything opens the database; an interrupted operation is
    // settled. Without a journal file this is one failed file open.
    let boot = s_backup::boot(&dir, &version, s_persistence::now_ms() as f64);
    let (db, db_info) = match Db::open(&dir.join("s.db"), &version) {
        Ok((db, rep)) => (Some(Arc::new(db)), DbInfo::Ready(rep)),
        Err(e) => {
            // the file is left exactly as it was; S runs with defaults and says so in Settings
            let r = reason(&e);
            eprintln!("[S] persistence unavailable: {r}");
            (None, DbInfo::Unavailable(r))
        }
    };
    let (doc, status, repaired) = state::load_prefs(db.as_deref());
    if let Some(db) = &db {
        let n = db
            .meta_get("launch_count")
            .ok()
            .flatten()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0)
            + 1;
        let _ = db.meta_set("launch_count", &n.to_string());
        let _ = db.meta_set("last_launch", &s_persistence::now_ms().to_string());
        let _ = db.meta_set("app_version", &version);
        if db.meta_get("first_launch").ok().flatten().is_none() {
            let _ = db.meta_set("first_launch", &s_persistence::now_ms().to_string());
        }
    }
    if status == LoadStatus::Corrupt {
        eprintln!("[S] stored preferences were unusable; defaults in use (raw record kept)");
    }
    // Phase 03: the sampler idles unless a subscriber or the history baseline needs data
    let audit = s_security::audit::Audit::new(db.clone());
    let system =
        s_system::sampler::Engine::start(s_core::prefs::system(&doc), db.clone(), audit.clone());
    let projects = Arc::new(s_projects::engine::Engine::new(db.clone()));
    let workspaces = Arc::new(s_workspaces::engine::Engine::new(
        db.clone(),
        projects.clone(),
        audit.clone(),
    ));
    let storage = Arc::new(s_storage::engine::Engine::new(db.clone()));
    // Phase 07: hook files live in the user's profile; tests use a synthetic profile inside the test data dir
    let home = match &test_dir {
        Some(d) => d.join("home"),
        None => std::env::var_os("USERPROFILE")
            .map(std::path::PathBuf::from)
            .unwrap_or_default(),
    };
    let helper = s_ai::pipe::sibling(s_ai::hooks::HELPER_EXE);
    let ai = Arc::new(s_ai::Engine::new(db.clone(), home, helper.clone()));
    ai.on_change(ai_cmd::notifier(app.handle().clone()));
    // Phase 09: workflows load lazily; the coordinator starts after the state is managed (below)
    let automation = s_automation::Engine::new(db.clone(), s_automation::sched::system_zone());
    {
        let auto = automation.clone();
        let synthetic_mode = test_dir.is_some();
        ai.on_signal(Box::new(move |sig| {
            use s_ai::wire::EventKind as K;
            let event = match sig.event {
                K::Stop => s_automation::model::AiEventKind::Completed,
                K::Failure => s_automation::model::AiEventKind::Failed,
                K::Permission => s_automation::model::AiEventKind::WaitingForApproval,
                _ => return,
            };
            let provider = match sig.provider {
                s_ai::model::ProviderId::Codex => s_automation::model::AiProvider::Codex,
                _ => s_automation::model::AiProvider::Claude,
            };
            auto.event(s_automation::model::Event::Ai {
                event,
                provider,
                project_id: sig.project_id.clone(),
                // QA runs and sessions the user marked "testing" never start workflows
                synthetic: synthetic_mode || sig.testing,
            });
        }));
    }
    start_bridge(ai.clone(), test_dir.is_some(), helper);
    // Phase 08: nothing is read here; the derived index file is attached on first use
    let knowledge = Arc::new(s_knowledge::Engine::new(db.clone(), &dir));
    if test_dir.is_some() {
        // automated QA picks synthetic `s-test-*` folders directly in temp (which lies inside AppData)
        knowledge.allow_test_roots_in(Some(std::env::temp_dir()));
    }
    // Phase 10: the native Focus engine closes a session a crash left open (as interrupted); nothing is scanned
    let test_mode = test_dir.is_some();
    let activity = s_activity::Activity::new(
        db.clone(),
        Arc::new(s_activity::clock::SystemClock::new()),
        Box::new(move || app_source(test_mode)),
    );
    let automation_host = Arc::new(automation_cmd::ShellHost::new(
        app.handle().clone(),
        test_dir.is_some(),
    ));
    // Phase 11: nothing is contacted at startup (no provider check, no model list); keys stay in Credential Manager
    let assistant = assistant_cmd::build(app.handle(), db.clone(), test_mode);
    // Phase 12: the Atlas only reads what the engines already hold (no collector of its own, nothing at startup)
    let atlas = atlas_cmd::build(app.handle());
    // Phase 13: desktop services start from the stored settings (nothing is shown before `desktop_cmd::start`)
    let desktop = desktop_cmd::build(app.handle(), db.as_deref());
    // Phase 16: settings only; no microphone, helper or model until the user starts a session
    let voice = voice_cmd::build(app.handle(), db.as_deref(), &dir, test_dir.as_deref());
    // Phase 17: settings only; no listener, thread or subscription unless the user left remote access on
    let remote = remote_gw::build(app.handle(), db.clone());
    // Phase 21: the verification lock is back. A normal run can never open the listener, whatever the settings, the
    // stored record, the environment or an IPC call say; only the isolated remote QA run lifts the lock.
    if remote_cmd::may_unlock(
        test_mode,
        std::env::var(remote_cmd::UNLOCK_ENV).ok().as_deref(),
    ) {
        remote.unlock_for_verification();
    }
    // Phase 21: a small JSON file; no thread, no database access, no backup at start-up
    let backup = backup_cmd::build(app.handle(), &dir, &version, test_mode);
    let modules = Arc::new(modules_cmd::Modules::load(db.as_deref()));
    // Phase 22: both are empty objects until the user opens the Developer Hub or a terminal
    let developer = developer_cmd::build(
        app.handle(),
        db.clone(),
        projects.clone(),
        audit.clone(),
        test_mode,
    );
    let terminal = terminal_cmd::build(app.handle(), db.as_deref());
    // Phase 23: one small JSON file; no recogniser, capture session or helper until the user asks
    let vision = vision_cmd::build(&dir, test_mode);
    // Phase 25: settings only; no thread, connection or model until a user-approved research plan runs
    let research = research_cmd::build(app.handle(), db.clone(), test_mode);
    // Phase 26: one settings row and the restore journal; no thread, no window or process read until the user asks
    let session = session_cmd::build(app.handle(), db.clone(), audit.clone());
    // Phase 27: no thread, index work or file access until a Note Studio view asks
    let notes = notes_cmd::build(db.clone(), knowledge.clone(), test_mode);
    app.manage(AppState {
        vision,
        research,
        session,
        notes,
        browser: Default::default(),
        developer,
        terminal,
        backup: Some(backup),
        modules,
        desktop,
        voice,
        remote,
        // Phase 18: records only; nothing is derived, read or polled until a screen or the Assistant asks
        intel: intel_cmd::build(app.handle(), db.clone()),
        control: control_cmd::build(app.handle(), test_mode),
        // Phase 15: nothing is started or checked at startup; unfinished tasks of a previous run are marked
        orch: orchestrator_cmd::build(app.handle(), db.clone(), &dir, test_mode),
        assistant,
        atlas,
        automation: automation.clone(),
        activity: activity.clone(),
        projects,
        workspaces,
        storage,
        ai,
        knowledge,
        system,
        audit,
        db,
        db_info,
        prefs: Mutex::new(doc),
        load: Mutex::new((status, repaired)),
        pending_route: Mutex::new(None),
        quitting: AtomicBool::new(false),
        normal_geom: Mutex::new(None),
        restored_from_saved: AtomicBool::new(false),
        close_pending: Mutex::new(None),
        data_dir_display: if test_dir.is_some() {
            "<test data>".to_owned()
        } else {
            redact(&dir)
        },
        webview_dir: test_dir.map(|d| d.join("EBWebView")),
        started,
    });
    modules_cmd::apply(&app.state::<AppState>());
    // Phase 24: an idle link listener only (no browser process); only if SBrowser.exe is next to S
    browser_cmd::start(app.handle(), test_mode);
    automation.set_host(automation_host);
    automation.start();
    {
        // native Focus signals → automation trigger events (start / complete / cancel only) + UI refresh
        let auto = automation.clone();
        let h = app.handle().clone();
        activity.on_focus(Box::new(move |sig| {
            if let Some(event) = automation_cmd::focus_event(sig.kind) {
                auto.event(s_automation::model::Event::Focus { event });
            }
            activity_cmd::notify_focus(&h);
        }));
        let h = app.handle().clone();
        activity.set_alert_source(Box::new(move || {
            h.try_state::<AppState>()
                .and_then(|st| st.system.cached_vitals().alerts)
        }));
    }
    activity.start();
    tray::build(app.handle())?;
    desktop_cmd::listen(app.handle());
    // `--autostart` (S's own Run value, opt-in): start hidden in the tray when the user chose so
    let autostart = std::env::args().any(|a| a == "--autostart");
    let ds = app.state::<AppState>().desktop.settings();
    let hidden = autostart && ds.startup.enabled && ds.startup.hidden;
    if !hidden {
        lifecycle::create_main(app.handle())?;
    } else {
        app.state::<AppState>()
            .system
            .set_visibility(s_system::sampler::Visibility::Hidden);
    }
    desktop_cmd::start(app.handle(), !autostart || ds.startup.island);
    app.state::<AppState>().remote.boot();
    backup_cmd::start(app.handle(), boot);
    Ok(())
}

/// Start the accept-only AI event bridge (user-only named pipe; see `s_ai::pipe`). Without the helper next to S
/// or the user's SID the bridge stays off and the AI Center says why.
/// Phase 10 opt-in app observer source: synthetic in tests (the real desktop is never sampled by QA).
fn app_source(test: bool) -> Option<Box<dyn s_activity::apps::SampleSource>> {
    if test {
        return Some(Box::new(s_activity::apps::Synthetic));
    }
    #[cfg(windows)]
    {
        Some(Box::new(s_activity::apps::Desktop))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

fn start_bridge(ai: Arc<s_ai::Engine>, test: bool, helper: Option<std::path::PathBuf>) {
    #[cfg(windows)]
    {
        let Some(sid) = s_ai::pipe::win::user_sid() else {
            ai.set_bridge(
                s_ai::model::AiBridgeState::Unavailable,
                Some("ai.reason.bridgeAcl"),
            );
            return;
        };
        let Some(helper) = helper else {
            ai.set_bridge(
                s_ai::model::AiBridgeState::Unavailable,
                Some("ai.reason.bridgeFailed"),
            );
            return;
        };
        // the helper derives the same name from its own environment (test runs pass S_TEST_DATA_DIR to both)
        let test_key = if test {
            std::env::var(datadir::ENV).ok()
        } else {
            None
        };
        let name = s_ai::pipe::pipe_name(&sid, test_key.as_deref());
        tauri::async_runtime::spawn(s_ai::bridge::serve(ai, name, sid, helper));
    }
    #[cfg(not(windows))]
    {
        let _ = (test, helper);
        ai.set_bridge(
            s_ai::model::AiBridgeState::Unavailable,
            Some("ai.reason.bridgeFailed"),
        );
    }
}

pub fn run() {
    let started = Instant::now();
    let builder = specta_builder();
    let handler = builder.invoke_handler();
    let app = tauri::Builder::default()
        // must be the first plugin: a second launch only focuses the running S and exits (argv is ignored)
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            lifecycle::show_main(app, None)
        }))
        // Phase 21: a command of a module that is off never reaches its engine
        .invoke_handler(move |invoke| {
            let off = invoke
                .message
                .webview_ref()
                .try_state::<AppState>()
                .is_some_and(|st| st.modules.blocked(invoke.message.command()));
            if off {
                invoke.resolver.reject(modules_cmd::off_error());
                return true;
            }
            handler(invoke)
        })
        .setup(move |app| {
            builder.mount_events(app);
            setup(app, started)
        })
        .on_window_event(lifecycle::on_window_event)
        .build(tauri::generate_context!())
        .expect("S could not start");
    app.run(|app, ev| {
        if let RunEvent::Exit = ev {
            // every exit path (tray, session end, app_quit): background threads stop delivering to the UI
            app.state::<AppState>()
                .quitting
                .store(true, Ordering::SeqCst);
            // a running restore stops; a session whose user allowed it takes over S's own open terminals and services
            app.state::<AppState>().session.stop();
            app.state::<AppState>().notes.stop();
            session_cmd::on_exit(&app.state::<AppState>());
            // terminals and runs S started end with S (asked before, see terminal_cmd::may_quit)
            app.state::<AppState>().terminal.sessions.shutdown();
            app.state::<AppState>().developer.shutdown();
            // the selector, recognition and a running request end; the picture is freed
            app.state::<AppState>().vision.stop();
            // a running research and a model request stop; their threads end on the next check
            app.state::<AppState>().research.stop();
            // Island / Dock windows, shortcuts, WinEvent hooks, media / audio / visualizer threads end here
            app.state::<AppState>().desktop.shutdown();
            // the microphone stream, the speech helper and any spoken reply end here
            app.state::<AppState>().voice.svc.shutdown();
            app.state::<AppState>().remote.shutdown();
            // stop sampler threads and flush the open history buckets
            app.state::<AppState>().system.shutdown();
            // a running backup is cancelled and removes its unfinished file
            if let Some(b) = &app.state::<AppState>().backup {
                b.shutdown();
            }
            // open automation runs are recorded as interrupted (never resumed after a restart)
            app.state::<AppState>().automation.shutdown();
            // an open Focus work block ends as interrupted; S's coverage row is closed
            app.state::<AppState>().activity.shutdown();
            // a display change not yet kept is reverted; S's own sleep countdown is cancelled
            app.state::<AppState>().control.engine.shutdown();
            // S-started AI task processes end with S (their Job Objects close); records become Interrupted
            app.state::<AppState>().orch.shutdown();
        }
        // closing/destroying the last window keeps S in the tray; only an explicit quit (code set) exits
        if let RunEvent::ExitRequested {
            code: None, api, ..
        } = ev
            && !app.state::<AppState>().quitting.load(Ordering::SeqCst)
        {
            api.prevent_exit();
        }
    });
}

#[cfg(test)]
mod tests {
    /// Regenerates `apps/desktop/src/ipc/bindings.ts` (never edit it by hand):
    /// `cargo test -p s-desktop export_bindings`
    #[test]
    fn export_bindings() {
        let out = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/ipc/bindings.ts");
        super::specta_builder()
            .export(
                specta_typescript::Typescript::default()
                    .header("// @generated by tauri-specta from apps/desktop/src-tauri — DO NOT EDIT.\n// Regenerate: cargo test -p s-desktop export_bindings\n/* eslint-disable */"),
                out,
            )
            .expect("bindings export");
    }

    #[test]
    fn redact_hides_user_path() {
        let base = std::env::var("APPDATA").unwrap_or_default();
        if !base.is_empty() {
            let p = std::path::Path::new(&base).join("app.s.desktop");
            assert_eq!(super::redact(&p), "%APPDATA%\\app.s.desktop");
        }
        assert_eq!(
            super::redact(std::path::Path::new("Z:\\elsewhere")),
            "<app data>"
        );
    }
}
