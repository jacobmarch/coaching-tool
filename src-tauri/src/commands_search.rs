//! Global search command (T26). Read-only, bounded by the core's query and result limits.

use coach_core::search::{SearchHit, SearchScope};
use coach_core::{CoreError, WireError};
use tauri::State;

use crate::worker::DbWorker;

#[tauri::command]
pub async fn search_global(
    db: State<'_, DbWorker>,
    query: String,
    scope: String,
    team_id: Option<String>,
) -> Result<Vec<SearchHit>, WireError> {
    let scope = match (scope.as_str(), team_id) {
        ("all", _) => SearchScope::All,
        ("personal", _) => SearchScope::Personal,
        ("team", Some(id)) => SearchScope::Team(id),
        _ => {
            return Err(CoreError::Validation {
                field: "scope",
                reason: "must be all, personal, or team with a team ID".into(),
            }
            .to_wire());
        }
    };
    db.run(move |s| s.global_search(&query, &scope))
        .await
        .map_err(|e| e.to_wire())
}
