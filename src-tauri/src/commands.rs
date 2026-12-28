//! Thin IPC layer. Each command validates its input, hands work to the database worker and
//! returns either a typed value or a `WireError`. No SQL, file or shell access is exposed.

use coach_core::{CoreError, Strategy, StrategyDraft, StrategyId, StrategySummary, WireError};
use tauri::State;

use crate::worker::DbWorker;

type CmdResult<T> = Result<T, WireError>;

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

fn parse_id(raw: &str) -> Result<StrategyId, WireError> {
    StrategyId::parse(raw).ok_or_else(|| {
        CoreError::Validation {
            field: "id",
            reason: "not a valid strategy id".into(),
        }
        .to_wire()
    })
}

#[tauri::command]
pub async fn strategy_list(
    db: State<'_, DbWorker>,
    limit: Option<u32>,
) -> CmdResult<Vec<StrategySummary>> {
    let limit = limit.unwrap_or(200);
    db.run(move |s| s.list_strategies(limit))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn strategy_get(db: State<'_, DbWorker>, id: String) -> CmdResult<Strategy> {
    let id = parse_id(&id)?;
    db.run(move |s| s.get_strategy(&id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn strategy_create(db: State<'_, DbWorker>, draft: StrategyDraft) -> CmdResult<Strategy> {
    let now = now_ms();
    db.run(move |s| s.create_strategy(draft, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn strategy_save_draft(
    db: State<'_, DbWorker>,
    id: String,
    expected_revision: i64,
    draft: StrategyDraft,
) -> CmdResult<Strategy> {
    let id = parse_id(&id)?;
    let now = now_ms();
    db.run(move |s| s.save_draft(&id, expected_revision, draft, now))
        .await
        .map_err(|e| e.to_wire())
}
