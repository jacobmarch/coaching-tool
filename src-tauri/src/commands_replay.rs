//! IPC commands for saved replay playback (migration 29). The reader is in `replay_import`.

use coach_core::WireError;
use coach_core::replay::{ReplayData, ReplayListRow, ReplayPlayer, SavedReplay};
use serde::Deserialize;
use tauri::State;

use crate::worker::DbWorker;

type R<T> = Result<T, WireError>;

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplaySaveInput {
    pub data: ReplayData,
    pub players: Vec<ReplayPlayer>,
}

/// Saves the playback and the picked players for one match map. Replaces an earlier save for it.
#[tauri::command]
pub async fn replay_save(db: State<'_, DbWorker>, map_id: String, input: ReplaySaveInput) -> R<()> {
    let now = now_ms();
    db.run(move |s| s.save_replay(&map_id, &input.data, &input.players, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn replay_load(db: State<'_, DbWorker>, map_id: String) -> R<Option<SavedReplay>> {
    db.run(move |s| s.replay_for_map(&map_id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn replay_list(db: State<'_, DbWorker>) -> R<Vec<ReplayListRow>> {
    db.run(|s| s.list_replays()).await.map_err(|e| e.to_wire())
}
