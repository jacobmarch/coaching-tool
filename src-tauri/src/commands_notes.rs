//! Notes and ideas commands. Bodies are plain text end to end.

use coach_core::WireError;
use coach_core::notes::NoteRow;
use coach_core::strategy::{Side, Strategy};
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
pub async fn notes_list(
    db: State<'_, DbWorker>,
    query: Option<String>,
    tag: Option<String>,
) -> Result<Vec<NoteRow>, WireError> {
    db.run(move |s| s.list_notes(query.as_deref(), tag.as_deref()))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn notes_create(
    db: State<'_, DbWorker>,
    kind: String,
    title: String,
    body: String,
    tags: Vec<String>,
) -> Result<NoteRow, WireError> {
    let now = now_ms();
    db.run(move |s| s.create_note(&kind, &title, &body, &tags, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn notes_update(
    db: State<'_, DbWorker>,
    id: String,
    expected_revision: i64,
    title: String,
    body: String,
    tags: Vec<String>,
) -> Result<NoteRow, WireError> {
    let now = now_ms();
    db.run(move |s| s.update_note(&id, expected_revision, &title, &body, &tags, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn notes_link(
    db: State<'_, DbWorker>,
    id: String,
    target_kind: String,
    target_id: String,
) -> Result<NoteRow, WireError> {
    db.run(move |s| s.link_note(&id, &target_kind, &target_id))
        .await
        .map_err(|e| e.to_wire())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromoteInput {
    pub id: String,
    pub map: String,
    pub side: Side,
}

#[tauri::command]
pub async fn notes_promote(
    db: State<'_, DbWorker>,
    input: PromoteInput,
) -> Result<Strategy, WireError> {
    let now = now_ms();
    db.run(move |s| s.promote_idea(&input.id, &input.map, input.side, now))
        .await
        .map_err(|e| e.to_wire())
}
