//! IPC commands that delete one saved record. Each one refuses with a reason when other records
//! depend on it; the screens show the reason instead of a delete.

use coach_core::WireError;
use tauri::State;

use crate::worker::DbWorker;

type CmdResult<T> = Result<T, WireError>;

#[tauri::command]
pub async fn observation_delete(db: State<'_, DbWorker>, id: String) -> CmdResult<()> {
    db.run(move |s| s.delete_observation(&id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn practice_delete_plan(db: State<'_, DbWorker>, plan_id: String) -> CmdResult<()> {
    db.run(move |s| s.delete_practice_plan(&plan_id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn objective_delete(db: State<'_, DbWorker>, id: String) -> CmdResult<()> {
    db.run(move |s| s.delete_objective(&id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn comp_delete(db: State<'_, DbWorker>, id: String) -> CmdResult<()> {
    db.run(move |s| s.delete_composition(&id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn strategy_delete(db: State<'_, DbWorker>, id: String) -> CmdResult<()> {
    db.run(move |s| s.delete_strategy(&id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn attempt_delete(db: State<'_, DbWorker>, id: String) -> CmdResult<()> {
    db.run(move |s| s.delete_attempt(&id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn scoreboard_alias_delete(db: State<'_, DbWorker>, alias_norm: String) -> CmdResult<()> {
    db.run(move |s| s.delete_player_alias(&alias_norm))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn scoreboard_delete_row(
    db: State<'_, DbWorker>,
    map_id: String,
    player_id: String,
) -> CmdResult<()> {
    db.run(move |s| s.delete_scoreboard_row(&map_id, &player_id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn scoreboard_clear_map(db: State<'_, DbWorker>, map_id: String) -> CmdResult<()> {
    db.run(move |s| s.clear_map_scoreboard(&map_id))
        .await
        .map_err(|e| e.to_wire())
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

#[tauri::command]
pub async fn strategy_archive(db: State<'_, DbWorker>, id: String) -> CmdResult<()> {
    let now = now_ms();
    db.run(move |s| s.archive_strategy(&id, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn strategy_restore(db: State<'_, DbWorker>, id: String) -> CmdResult<()> {
    db.run(move |s| s.restore_strategy(&id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn strategy_list_archived(db: State<'_, DbWorker>) -> CmdResult<Vec<(String, String)>> {
    db.run(|s| s.list_archived_strategies())
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn film_marker_observation_count(
    db: State<'_, DbWorker>,
    marker_id: String,
) -> CmdResult<i64> {
    db.run(move |s| s.marker_observation_count(&marker_id))
        .await
        .map_err(|e| e.to_wire())
}
