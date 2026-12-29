//! IPC commands for a strategy's tactical board. The document is validated in `coach-core`.

use coach_core::{CoreError, WireError};
use serde::Serialize;
use tauri::State;

use crate::worker::DbWorker;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardReply {
    pub revision: i64,
    /// `null` when the strategy has no board yet. The client then starts from an empty board.
    pub document: Option<serde_json::Value>,
}

fn parse_id(raw: &str) -> Result<coach_core::StrategyId, WireError> {
    coach_core::StrategyId::parse(raw).ok_or_else(|| {
        CoreError::Validation {
            field: "id",
            reason: "not a valid strategy id".into(),
        }
        .to_wire()
    })
}

#[tauri::command]
pub async fn board_get(
    db: State<'_, DbWorker>,
    strategy_id: String,
) -> Result<BoardReply, WireError> {
    let id = parse_id(&strategy_id)?;
    let stored = db
        .run(move |s| s.get_board(&id))
        .await
        .map_err(|e| e.to_wire())?;
    match stored {
        None => Ok(BoardReply {
            revision: 0,
            document: None,
        }),
        Some(b) => {
            let document = serde_json::from_str(&b.document_json).map_err(|_| {
                CoreError::Validation {
                    field: "document",
                    reason: "stored board is unreadable".into(),
                }
                .to_wire()
            })?;
            Ok(BoardReply {
                revision: b.revision,
                document: Some(document),
            })
        }
    }
}

#[tauri::command]
pub async fn board_save(
    db: State<'_, DbWorker>,
    strategy_id: String,
    expected_revision: i64,
    document_json: String,
) -> Result<BoardReply, WireError> {
    let id = parse_id(&strategy_id)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0);
    let saved = db
        .run(move |s| s.save_board(&id, expected_revision, &document_json, now))
        .await
        .map_err(|e| e.to_wire())?;
    let document = serde_json::from_str(&saved.document_json).ok();
    Ok(BoardReply {
        revision: saved.revision,
        document,
    })
}
