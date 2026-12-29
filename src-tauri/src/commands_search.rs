//! Global search command (T26). Read-only, bounded by the core's query and result limits.

use coach_core::WireError;
use coach_core::search::SearchHit;
use tauri::State;

use crate::worker::DbWorker;

#[tauri::command]
pub async fn search_global(
    db: State<'_, DbWorker>,
    query: String,
) -> Result<Vec<SearchHit>, WireError> {
    db.run(move |s| s.global_search(&query))
        .await
        .map_err(|e| e.to_wire())
}
