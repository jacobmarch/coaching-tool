//! Observation commands. Each write is one transaction in the core and is checked against the
//! observation's revision.

use coach_core::WireError;
use coach_core::film::Marker;
use coach_core::observations::{ObservationInput, ObservationRow};
use tauri::State;

use crate::worker::DbWorker;

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

#[tauri::command]
pub async fn observation_create(
    db: State<'_, DbWorker>,
    input: ObservationInput,
) -> Result<ObservationRow, WireError> {
    let now = now_ms();
    db.run(move |s| s.create_observation(&input, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn observation_update(
    db: State<'_, DbWorker>,
    id: String,
    expected_revision: i64,
    input: ObservationInput,
) -> Result<ObservationRow, WireError> {
    let now = now_ms();
    db.run(move |s| s.update_observation(&id, expected_revision, &input, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn observation_get(
    db: State<'_, DbWorker>,
    id: String,
) -> Result<ObservationRow, WireError> {
    db.run(move |s| s.get_observation(&id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn observation_by_tag(
    db: State<'_, DbWorker>,
    tag: String,
) -> Result<Vec<ObservationRow>, WireError> {
    db.run(move |s| s.observations_with_tag(&tag))
        .await
        .map_err(|e| e.to_wire())
}

/// The clips (markers) attached to an attempt, in time order.
#[tauri::command]
pub async fn attempt_clips(
    db: State<'_, DbWorker>,
    attempt_id: String,
) -> Result<Vec<Marker>, WireError> {
    db.run(move |s| s.clips_for_attempt(&attempt_id))
        .await
        .map_err(|e| e.to_wire())
}

/// The attempts that point at a clip. This is the step back from the clip.
#[tauri::command]
pub async fn clip_attempts(
    db: State<'_, DbWorker>,
    marker_id: String,
) -> Result<Vec<String>, WireError> {
    db.run(move |s| s.attempts_for_clip(&marker_id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn observation_needing_review(
    db: State<'_, DbWorker>,
) -> Result<Vec<ObservationRow>, WireError> {
    db.run(move |s| s.observations_needing_review())
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn observation_reconcile(
    db: State<'_, DbWorker>,
    id: String,
    expected_revision: i64,
) -> Result<ObservationRow, WireError> {
    let now = now_ms();
    db.run(move |s| s.reconcile_observation(&id, expected_revision, now))
        .await
        .map_err(|e| e.to_wire())
}
