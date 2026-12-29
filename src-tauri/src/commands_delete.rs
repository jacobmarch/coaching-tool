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
