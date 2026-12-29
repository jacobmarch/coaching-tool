//! Film Room commands. The video ID arrives already parsed by the UI, and the core validates it
//! again. Nothing here fetches from the network.

use coach_core::WireError;
use coach_core::film::{MapSegment, Marker, MarkerFields, VideoRow};
use serde::Deserialize;
use tauri::State;

use crate::worker::DbWorker;

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

#[tauri::command]
pub async fn film_videos_list(
    db: State<'_, DbWorker>,
    query: Option<String>,
) -> Result<Vec<VideoRow>, WireError> {
    db.run(move |s| s.list_videos(query.as_deref()))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn film_video_add(
    db: State<'_, DbWorker>,
    youtube_id: String,
    title: String,
) -> Result<VideoRow, WireError> {
    let now = now_ms();
    db.run(move |s| s.add_video(&youtube_id, &title, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn film_video_rename(
    db: State<'_, DbWorker>,
    id: String,
    expected_revision: i64,
    title: String,
) -> Result<VideoRow, WireError> {
    let now = now_ms();
    db.run(move |s| s.update_video_title(&id, expected_revision, &title, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn film_video_remove(db: State<'_, DbWorker>, id: String) -> Result<(), WireError> {
    db.run(move |s| s.remove_video(&id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn film_segments_list(
    db: State<'_, DbWorker>,
    video_id: String,
) -> Result<Vec<MapSegment>, WireError> {
    db.run(move |s| s.list_map_segments(&video_id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn film_segment_add(
    db: State<'_, DbWorker>,
    video_id: String,
    map_name: String,
    start_ms: i64,
    match_map_id: Option<String>,
) -> Result<MapSegment, WireError> {
    db.run(move |s| s.add_map_segment(&video_id, &map_name, start_ms, match_map_id.as_deref()))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn film_segment_remove(db: State<'_, DbWorker>, id: String) -> Result<(), WireError> {
    db.run(move |s| s.remove_map_segment(&id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn film_markers_list(
    db: State<'_, DbWorker>,
    video_id: String,
) -> Result<Vec<Marker>, WireError> {
    db.run(move |s| s.list_markers(&video_id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn film_markers_all(db: State<'_, DbWorker>) -> Result<Vec<Marker>, WireError> {
    db.run(|s| s.list_all_markers())
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn film_markers_for_player(
    db: State<'_, DbWorker>,
    player_id: String,
) -> Result<Vec<Marker>, WireError> {
    db.run(move |s| s.markers_for_player(&player_id))
        .await
        .map_err(|e| e.to_wire())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkerInput {
    pub id: Option<String>,
    pub expected_revision: Option<i64>,
    pub video_id: String,
    pub at_ms: i64,
    pub note: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub strategy_id: Option<String>,
    pub player_id: Option<String>,
}

/// Creates a marker, or updates one when `id` and `expectedRevision` are given.
#[tauri::command]
pub async fn film_marker_save(
    db: State<'_, DbWorker>,
    input: MarkerInput,
) -> Result<Marker, WireError> {
    let now = now_ms();
    db.run(move |s| {
        let fields = MarkerFields {
            at_ms: input.at_ms,
            note: &input.note,
            tags: &input.tags,
            strategy_id: input.strategy_id.as_deref(),
            player_id: input.player_id.as_deref(),
        };
        match (input.id.as_deref(), input.expected_revision) {
            (Some(id), Some(rev)) => s.update_marker(id, rev, &fields, now),
            _ => s.add_marker(&input.video_id, &fields, now),
        }
    })
    .await
    .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn film_marker_delete(db: State<'_, DbWorker>, id: String) -> Result<(), WireError> {
    db.run(move |s| s.delete_marker(&id))
        .await
        .map_err(|e| e.to_wire())
}
