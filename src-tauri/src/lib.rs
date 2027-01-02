//! Tauri shell: opens the local workspace database, starts the database worker and
//! registers the narrow command set. Domain logic lives in the `coach-core` crate.

mod commands;
mod commands_analytics;
mod commands_assets;
mod commands_attempts;
mod commands_backup;
mod commands_board;
mod commands_comp;
mod commands_delete;
mod commands_development;
mod commands_export;
mod commands_film;
mod commands_match;
mod commands_notes;
mod commands_observations;
mod commands_practice;
mod commands_replay;
mod commands_roster;
mod commands_scoreboard;
mod commands_scoreboard_ocr;
mod commands_search;
mod commands_settings;
mod commands_startup;
mod ocr_engine;
mod replay_import;
mod worker;

use std::path::PathBuf;

use tauri::Manager;
use worker::DbWorker;

const DB_FILE: &str = "workspace.sqlite3";

fn database_path(app: &tauri::App) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let dir = app.path().app_data_dir()?;
    std::fs::create_dir_all(&dir)?;
    Ok(dir.join(DB_FILE))
}

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let path = database_path(app)?;
            match coach_core::startup::open_for_startup(&path) {
                Ok(store) => {
                    // At most one automatic backup a day, keeping the newest seven.
                    let backups = app.path().app_data_dir()?.join("backups");
                    std::fs::create_dir_all(&backups)?;
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    if let Err(e) = coach_core::backup::automatic_backup(
                        &store,
                        &backups,
                        &app.path().app_data_dir()?.join("assets"),
                        now,
                    ) {
                        tracing::warn!("automatic backup skipped: {e}");
                    }
                    app.manage(DbWorker::spawn(store)?);
                    app.manage(commands_startup::StartupState::ok());
                }
                Err(failure) => {
                    // No worker is managed in this state. The screen offers only the backup list
                    // and restore, which do not need the database.
                    tracing::error!("workspace did not open: {}", failure.message);
                    app.manage(commands_startup::StartupState::failed(failure));
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands_analytics::analytics_summary,
            commands_analytics::analytics_drill,
            commands_analytics::analytics_rate_records,
            commands_practice::practice_list,
            commands_practice::practice_get,
            commands_practice::practice_create,
            commands_practice::practice_from_template,
            commands_practice::practice_save,
            commands_practice::practice_save_activities,
            commands_practice::practice_set_attendance,
            commands_practice::practice_set_objectives,
            commands_practice::practice_set_status,
            commands_practice::practice_add_followup,
            commands_practice::practice_set_followup_done,
            commands_practice::practice_suggestions,
            commands_export::export_strategy_json,
            commands_export::export_strategy_pdf,
            commands_export::export_write_png,
            commands_export::export_save_copy,
            commands_search::search_global,
            commands_settings::app_info,
            commands_export::strategy_import_json,
            commands_development::rubric_info,
            commands_development::player_profile,
            commands_development::assessment_create,
            commands_development::objective_create,
            commands_development::objective_update,
            commands_development::objective_status,
            commands_development::objective_link_clip,
            replay_preview,
            replay_pick_file,
            commands_replay::replay_save,
            commands_replay::replay_load,
            commands_replay::replay_list,
            commands_film::film_videos_list,
            commands_film::film_video_add,
            commands_film::film_video_rename,
            commands_film::film_video_remove,
            commands_film::film_segments_list,
            commands_film::film_segment_add,
            commands_film::film_segment_remove,
            commands_film::film_markers_list,
            commands_film::film_markers_for_player,
            commands_film::film_markers_all,
            commands_film::film_marker_save,
            commands_film::film_marker_delete,
            commands_observations::observation_create,
            commands_observations::observation_update,
            commands_observations::observation_get,
            commands_observations::observation_needing_review,
            commands_observations::observation_reconcile,
            commands_observations::observation_by_tag,
            commands_observations::attempt_clips,
            commands_observations::clip_attempts,
            commands::strategy_list,
            commands::strategy_get,
            commands::strategy_create,
            commands::strategy_save_draft,
            commands::strategy_duplicate,
            commands_assets::strategy_attach_image,
            commands_scoreboard_ocr::scoreboard_read_screenshot,
            commands_assets::strategy_images,
            commands_assets::strategy_image_data,
            commands::strategy_publish,
            commands::strategy_versions,
            commands::strategy_restore_version,
            commands::strategy_set_composition,
            commands::strategy_version_parts,
            commands_delete::observation_delete,
            commands_delete::practice_delete_plan,
            commands_delete::objective_delete,
            commands_delete::comp_delete,
            commands_delete::strategy_delete,
            commands_delete::attempt_delete,
            commands_delete::scoreboard_alias_delete,
            commands_delete::scoreboard_delete_row,
            commands_delete::scoreboard_clear_map,
            commands_delete::strategy_archive,
            commands_delete::strategy_restore,
            commands_delete::strategy_list_archived,
            commands_delete::film_marker_observation_count,
            commands_roster::roster_list_teams,
            commands_roster::roster_create_team,
            commands_roster::roster_list_seasons,
            commands_roster::roster_create_season,
            commands_roster::roster_list_players,
            commands_roster::roster_create_player,
            commands_roster::roster_rename_player,
            commands_roster::roster_add_membership,
            commands_roster::roster_end_membership,
            commands_roster::roster_season_roster,
            commands_roster::roster_player_history,
            commands_roster::roster_player_impact,
            commands_roster::roster_delete_player,
            commands_roster::roster_update_membership,
            commands_roster::roster_delete_membership,
            commands_roster::roster_update_season,
            commands_roster::roster_season_impact,
            commands_roster::roster_delete_season,
            commands_roster::roster_rename_team,
            commands_roster::roster_team_impact,
            commands_roster::roster_delete_team,
            commands_board::board_get,
            commands_board::board_save,
            commands_comp::comp_seed_synthetic,
            commands_comp::comp_catalog,
            commands_comp::comp_list,
            commands_comp::comp_create,
            commands_comp::comp_get,
            commands_comp::comp_set_slot,
            commands_comp::comp_publish,
            commands_comp::comp_copy,
            commands_comp::comp_swap_agent,
            commands_comp::comp_import_agents,
            commands_comp::comp_rename_agent,
            commands_match::match_list_sessions,
            commands_match::match_create_session,
            commands_match::match_add_map,
            commands_match::match_set_overtime,
            commands_match::match_map_state,
            commands_match::match_record_round,
            commands_match::match_correct_round,
            commands_match::match_set_round_detail,
            commands_match::match_set_completed,
            commands_match::match_update_session,
            commands_match::match_session_impact,
            commands_match::match_delete_session,
            commands_match::match_update_map,
            commands_match::match_map_impact,
            commands_match::match_delete_map,
            commands_scoreboard::scoreboard_preview,
            commands_scoreboard::scoreboard_template,
            commands_scoreboard::scoreboard_match,
            commands_scoreboard::scoreboard_alias_add,
            commands_scoreboard::scoreboard_commit,
            commands_scoreboard::scoreboard_undo,
            commands_scoreboard::scoreboard_stats,
            commands_scoreboard::scoreboard_batches,
            commands_scoreboard::scoreboard_totals_check,
            commands_scoreboard::scoreboard_map_result,
            commands_scoreboard::scoreboard_save_manual,
            commands_notes::notes_list,
            commands_notes::notes_create,
            commands_notes::notes_update,
            commands_notes::notes_link,
            commands_notes::notes_promote,
            commands_notes::notes_archive,
            commands_notes::notes_restore,
            commands_notes::notes_backlinks,
            commands_match::match_undo,
            commands_backup::backup_create,
            commands_backup::backup_list,
            commands_backup::backup_stage_restore,
            commands_attempts::attempt_add,
            commands_attempts::attempt_list,
            commands_attempts::attempt_assign_version,
            commands_startup::startup_status,
        ])
        .run(tauri::generate_context!())
        .expect("error while running the coaching workspace");
}

/// Reads a replay file for the import preview. Read-only; the UI saves confirmed rounds separately.
#[tauri::command]
async fn replay_preview(path: String) -> Result<replay_import::ReplayPreviewWire, String> {
    tauri::async_runtime::spawn_blocking(move || {
        replay_import::read_preview(std::path::Path::new(&path))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Opens the system file picker for a replay. Returns the chosen path, or null if cancelled.
#[tauri::command]
async fn replay_pick_file(app: tauri::AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    tauri::async_runtime::spawn_blocking(move || {
        let picked = app
            .dialog()
            .file()
            .add_filter("VALORANT replay", &["vrf"])
            .blocking_pick_file();
        Ok(picked
            .and_then(|f| f.into_path().ok())
            .map(|p| p.to_string_lossy().into_owned()))
    })
    .await
    .map_err(|e| e.to_string())?
}
