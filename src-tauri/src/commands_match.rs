//! IPC commands for match sessions and quick round entry (T14, T15).

use coach_core::matches::{MapState, Outcome, SessionKind};
use coach_core::{CoreError, WireError};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::worker::DbWorker;

type R<T> = Result<T, WireError>;

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// Everything the entry screen needs in one reply, so one round trip shows the true state.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MapReply {
    pub state: MapState,
    pub newest_seq: Option<i64>,
    pub revisions: Vec<(i64, i64)>,
    pub details: Vec<coach_core::round_detail::RoundDetailRow>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewSession {
    pub name: String,
    pub opponent: String,
    pub kind: SessionKind,
    pub played_on: String,
}

#[tauri::command]
pub async fn match_list_sessions(db: State<'_, DbWorker>) -> R<Vec<coach_core::SessionRow>> {
    db.run(|s| s.list_sessions()).await.map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn match_create_session(db: State<'_, DbWorker>, input: NewSession) -> R<String> {
    let now = now_ms();
    db.run(move |s| {
        s.create_session(
            &input.name,
            &input.opponent,
            input.kind,
            &input.played_on,
            None,
            now,
        )
    })
    .await
    .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn match_add_map(
    db: State<'_, DbWorker>,
    session_id: String,
    map_name: String,
) -> R<String> {
    db.run(move |s| s.add_map(&session_id, &map_name))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn match_set_overtime(
    db: State<'_, DbWorker>,
    map_id: String,
    overtime: bool,
    expected_revision: i64,
) -> R<i64> {
    let now = now_ms();
    db.run(move |s| s.set_overtime(&map_id, overtime, expected_revision, now))
        .await
        .map_err(|e| e.to_wire())
}

fn reply(s: &coach_core::Store, map_id: &str) -> Result<MapReply, CoreError> {
    Ok(MapReply {
        state: s.map_state(map_id)?,
        newest_seq: s.newest_live_seq(map_id)?,
        revisions: s.round_revisions(map_id)?,
        details: s.round_details(map_id)?,
    })
}

#[tauri::command]
pub async fn match_map_state(db: State<'_, DbWorker>, map_id: String) -> R<MapReply> {
    db.run(move |s| reply(s, &map_id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn match_record_round(
    db: State<'_, DbWorker>,
    map_id: String,
    op_id: String,
    round_no: i64,
    outcome: Outcome,
) -> R<MapReply> {
    let now = now_ms();
    db.run(move |s| {
        s.record_round(&map_id, &op_id, round_no, outcome, now)?;
        reply(s, &map_id)
    })
    .await
    .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn match_correct_round(
    db: State<'_, DbWorker>,
    map_id: String,
    op_id: String,
    round_no: i64,
    outcome: Outcome,
    expected_revision: i64,
) -> R<MapReply> {
    let now = now_ms();
    db.run(move |s| {
        s.correct_round(&map_id, &op_id, round_no, outcome, expected_revision, now)?;
        reply(s, &map_id)
    })
    .await
    .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn match_set_round_detail(
    db: State<'_, DbWorker>,
    map_id: String,
    round_no: i64,
    expected_revision: i64,
    input: coach_core::round_detail::RoundDetailInput,
) -> R<coach_core::round_detail::RoundDetailRow> {
    let now = now_ms();
    db.run(move |s| s.set_round_detail(&map_id, round_no, expected_revision, &input, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn match_set_completed(
    db: State<'_, DbWorker>,
    map_id: String,
    completed: bool,
) -> R<()> {
    db.run(move |s| s.set_map_completed(&map_id, completed))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn match_undo(db: State<'_, DbWorker>, map_id: String, seq: i64) -> R<MapReply> {
    db.run(move |s| {
        s.undo_round(&map_id, seq)?;
        reply(s, &map_id)
    })
    .await
    .map_err(|e| e.to_wire())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditSession {
    pub session_id: String,
    pub name: String,
    pub opponent: String,
    pub kind: SessionKind,
    pub played_on: String,
}

#[tauri::command]
pub async fn match_update_session(db: State<'_, DbWorker>, input: EditSession) -> R<()> {
    db.run(move |s| {
        s.update_session(
            &input.session_id,
            &input.name,
            &input.opponent,
            input.kind,
            &input.played_on,
        )
    })
    .await
    .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn match_session_impact(
    db: State<'_, DbWorker>,
    session_id: String,
) -> R<coach_core::SessionImpact> {
    db.run(move |s| s.session_impact(&session_id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn match_delete_session(db: State<'_, DbWorker>, session_id: String) -> R<()> {
    db.run(move |s| s.delete_session(&session_id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn match_update_map(db: State<'_, DbWorker>, map_id: String, map_name: String) -> R<()> {
    db.run(move |s| s.update_map(&map_id, &map_name))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn match_map_impact(db: State<'_, DbWorker>, map_id: String) -> R<coach_core::MapImpact> {
    db.run(move |s| s.map_impact(&map_id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn match_delete_map(db: State<'_, DbWorker>, map_id: String) -> R<()> {
    db.run(move |s| s.delete_map(&map_id))
        .await
        .map_err(|e| e.to_wire())
}
