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
pub async fn strategy_duplicate(db: State<'_, DbWorker>, id: String) -> CmdResult<Strategy> {
    let id = parse_id(&id)?;
    let now = now_ms();
    db.run(move |s| s.duplicate_strategy(&id, now))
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

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishedVersion {
    pub id: String,
    pub version_no: i64,
    pub label: String,
    pub published_at_ms: i64,
}

impl From<coach_core::versions::VersionSummary> for PublishedVersion {
    fn from(v: coach_core::versions::VersionSummary) -> Self {
        Self {
            id: v.id,
            version_no: v.version_no,
            label: v.label,
            published_at_ms: v.published_at_ms,
        }
    }
}

#[tauri::command]
pub async fn strategy_publish(
    db: State<'_, DbWorker>,
    id: String,
    expected_revision: i64,
    label: String,
) -> CmdResult<PublishedVersion> {
    let id = parse_id(&id)?;
    let now = now_ms();
    db.run(move |s| s.publish_version(&id, expected_revision, &label, now))
        .await
        .map(PublishedVersion::from)
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn strategy_versions(
    db: State<'_, DbWorker>,
    id: String,
) -> CmdResult<Vec<PublishedVersion>> {
    let id = parse_id(&id)?;
    db.run(move |s| s.list_versions(&id))
        .await
        .map(|list| list.into_iter().map(PublishedVersion::from).collect())
        .map_err(|e| e.to_wire())
}

/// Copies a published version into the draft. The version itself is kept.
#[tauri::command]
pub async fn strategy_restore_version(
    db: State<'_, DbWorker>,
    id: String,
    version_id: String,
    expected_revision: i64,
) -> CmdResult<Strategy> {
    let id = parse_id(&id)?;
    let now = now_ms();
    db.run(move |s| {
        s.restore_version(&id, &version_id, expected_revision, now)?;
        s.get_strategy(&id)
    })
    .await
    .map_err(|e| e.to_wire())
}

/// Links a composition to the draft (or clears it). Returns the new draft revision.
#[tauri::command]
pub async fn strategy_set_composition(
    db: State<'_, DbWorker>,
    id: String,
    expected_revision: i64,
    composition_id: Option<String>,
) -> CmdResult<i64> {
    let id = parse_id(&id)?;
    let now = now_ms();
    db.run(move |s| {
        s.set_strategy_composition(&id, expected_revision, composition_id.as_deref(), now)
    })
    .await
    .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn strategy_version_parts(
    db: State<'_, DbWorker>,
    version_id: String,
) -> CmdResult<coach_core::versions::VersionParts> {
    db.run(move |s| s.version_parts(&version_id))
        .await
        .map_err(|e| e.to_wire())
}
