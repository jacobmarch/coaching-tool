//! IPC commands for strategy attempts (T14). Every write carries a timestamp from this process.

use coach_core::attempts::{AttemptInput, AttemptRow, VersionScope};
use coach_core::ids::StrategyId;
use coach_core::{CoreError, WireError};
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

fn parse_strategy(raw: &str) -> R<StrategyId> {
    StrategyId::parse(raw).ok_or_else(|| CoreError::NotFound { entity: "strategy" }.to_wire())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewAttempt {
    pub strategy_id: String,
    pub version_id: Option<String>,
    pub free_label: Option<String>,
    pub map_id: Option<String>,
    pub round_no: Option<i64>,
    pub call_order: i64,
    pub kind: String,
    pub stage_reached: Option<String>,
    pub execution_outcome: Option<String>,
    pub objective_achieved: Option<bool>,
    pub site_taken: Option<bool>,
}

#[tauri::command]
pub async fn attempt_add(input: NewAttempt, db: State<'_, DbWorker>) -> R<String> {
    let strategy_id = parse_strategy(&input.strategy_id)?;
    let round = match (input.map_id, input.round_no) {
        (Some(m), Some(r)) => Some((m, r)),
        (None, None) => None,
        _ => {
            return Err(CoreError::Validation {
                field: "round",
                reason: "a round link needs both the map and the round number".into(),
            }
            .to_wire());
        }
    };
    let attempt = AttemptInput {
        strategy_id,
        version_id: input.version_id,
        free_label: input.free_label,
        round,
        call_order: input.call_order,
        kind: input.kind,
        stage_reached: input.stage_reached,
        execution_outcome: input.execution_outcome,
        objective_achieved: input.objective_achieved,
        site_taken: input.site_taken,
    };
    let now = now_ms();
    db.run(move |s| s.add_attempt(&attempt, now))
        .await
        .map_err(|e| e.to_wire())
}

/// `scope` is "version" (with `version_id`), "unassigned", or "all".
#[tauri::command]
pub async fn attempt_list(
    strategy_id: String,
    scope: String,
    version_id: Option<String>,
    db: State<'_, DbWorker>,
) -> R<Vec<AttemptRow>> {
    let strategy = parse_strategy(&strategy_id)?;
    let scope = match (scope.as_str(), version_id) {
        ("version", Some(v)) => VersionScope::Version(v),
        ("unassigned", _) => VersionScope::Unassigned,
        ("all", _) => VersionScope::All,
        _ => {
            return Err(CoreError::Validation {
                field: "scope",
                reason: "scope must be version, unassigned or all".into(),
            }
            .to_wire());
        }
    };
    db.run(move |s| s.list_attempts(&strategy, &scope))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn attempt_assign_version(
    attempt_id: String,
    version_id: String,
    db: State<'_, DbWorker>,
) -> R<()> {
    db.run(move |s| s.assign_attempt_version(&attempt_id, &version_id))
        .await
        .map_err(|e| e.to_wire())
}
