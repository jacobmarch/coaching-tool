//! Published strategy versions (T09). Publishing copies the draft and its board into an immutable
//! snapshot. Autosave only changes the draft. Restoring a version copies it back into the draft as
//! a new revision, and leaves every published version as it was.

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};
use crate::ids::{StrategyId, new_opaque_id};
use crate::storage::Store;
use crate::strategy::{Side, StrategyDraft};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionSummary {
    pub id: String,
    pub version_no: i64,
    pub label: String,
    pub published_at_ms: i64,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SnapshotStrategy {
    name: String,
    map: String,
    side: String,
    objective: String,
    note_markdown: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    strategy: SnapshotStrategy,
    /// The board document as stored, or null when the strategy had no board.
    board: Option<String>,
}

impl Store {
    /// Publishes the draft if it is at `expected_revision`. Returns the new version.
    pub fn publish_version(
        &mut self,
        id: &StrategyId,
        expected_revision: i64,
        label: &str,
        now_ms: i64,
    ) -> CoreResult<VersionSummary> {
        let label = label.trim().to_owned();
        if label.chars().count() > 120 {
            return Err(CoreError::Validation {
                field: "label",
                reason: "a version label can be at most 120 characters".into(),
            });
        }
        let tx = self.conn_mut().transaction()?;
        let row = tx
            .query_row(
                "SELECT name, map, side, objective, note_markdown, revision FROM strategy WHERE id = ?1",
                params![id.as_str()],
                |r| {
                    Ok((
                        SnapshotStrategy {
                            name: r.get(0)?,
                            map: r.get(1)?,
                            side: r.get(2)?,
                            objective: r.get(3)?,
                            note_markdown: r.get(4)?,
                        },
                        r.get::<_, i64>(5)?,
                    ))
                },
            )
            .optional()?;
        let (strategy, actual) = row.ok_or(CoreError::NotFound { entity: "strategy" })?;
        if actual != expected_revision {
            return Err(CoreError::StaleRevision {
                expected: expected_revision,
                actual,
            });
        }
        let board: Option<String> = tx
            .query_row(
                "SELECT document_json FROM tactical_document WHERE strategy_id = ?1",
                params![id.as_str()],
                |r| r.get(0),
            )
            .optional()?;
        let snapshot = serde_json::to_string(&Snapshot { strategy, board })
            .map_err(|_| CoreError::Unavailable)?;
        let next_no: i64 = tx.query_row(
            "SELECT COALESCE(MAX(version_no), 0) + 1 FROM strategy_version WHERE strategy_id = ?1",
            params![id.as_str()],
            |r| r.get(0),
        )?;
        let version_id = new_opaque_id("ver");
        tx.execute(
            "INSERT INTO strategy_version (id, strategy_id, version_no, label, snapshot_json, published_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![version_id, id.as_str(), next_no, label, snapshot, now_ms],
        )?;
        tx.commit()?;
        Ok(VersionSummary {
            id: version_id,
            version_no: next_no,
            label,
            published_at_ms: now_ms,
        })
    }

    /// Newest first.
    pub fn list_versions(&self, id: &StrategyId) -> CoreResult<Vec<VersionSummary>> {
        let mut stmt = self.conn().prepare(
            "SELECT id, version_no, label, published_at_ms FROM strategy_version
             WHERE strategy_id = ?1 ORDER BY version_no DESC",
        )?;
        let rows = stmt
            .query_map(params![id.as_str()], |r| {
                Ok(VersionSummary {
                    id: r.get(0)?,
                    version_no: r.get(1)?,
                    label: r.get(2)?,
                    published_at_ms: r.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    /// Copies a published version into the draft as a new revision. The version itself is kept.
    /// The board is replaced by the version's board, or removed when the version had none.
    pub fn restore_version(
        &mut self,
        id: &StrategyId,
        version_id: &str,
        expected_revision: i64,
        now_ms: i64,
    ) -> CoreResult<i64> {
        let tx = self.conn_mut().transaction()?;
        let raw: String = tx
            .query_row(
                "SELECT snapshot_json FROM strategy_version WHERE id = ?1 AND strategy_id = ?2",
                params![version_id, id.as_str()],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(CoreError::NotFound { entity: "version" })?;
        let snapshot: Snapshot = serde_json::from_str(&raw).map_err(|_| CoreError::Unavailable)?;
        let draft = StrategyDraft {
            name: snapshot.strategy.name,
            map: snapshot.strategy.map,
            side: Side::from_db_str(&snapshot.strategy.side).ok_or(CoreError::Unavailable)?,
            objective: snapshot.strategy.objective,
            note_markdown: snapshot.strategy.note_markdown,
        };
        let draft = draft.validated()?;
        let changed = tx.execute(
            "UPDATE strategy SET name = ?3, map = ?4, side = ?5, objective = ?6, note_markdown = ?7,
                revision = revision + 1, updated_at_ms = ?8
             WHERE id = ?1 AND revision = ?2",
            params![
                id.as_str(),
                expected_revision,
                draft.name,
                draft.map,
                draft.side.as_db_str(),
                draft.objective,
                draft.note_markdown,
                now_ms
            ],
        )?;
        if changed == 0 {
            let actual: i64 = tx.query_row(
                "SELECT revision FROM strategy WHERE id = ?1",
                params![id.as_str()],
                |r| r.get(0),
            )?;
            return Err(CoreError::StaleRevision {
                expected: expected_revision,
                actual,
            });
        }
        match snapshot.board {
            Some(document) => {
                tx.execute(
                    "INSERT INTO tactical_document (strategy_id, schema_version, document_json, revision, updated_at_ms)
                     VALUES (?1, 1, ?2, 1, ?3)
                     ON CONFLICT (strategy_id) DO UPDATE SET
                        document_json = excluded.document_json,
                        revision = tactical_document.revision + 1,
                        updated_at_ms = excluded.updated_at_ms",
                    params![id.as_str(), document, now_ms],
                )?;
            }
            None => {
                tx.execute(
                    "DELETE FROM tactical_document WHERE strategy_id = ?1",
                    params![id.as_str()],
                )?;
            }
        }
        let new_revision: i64 = tx.query_row(
            "SELECT revision FROM strategy WHERE id = ?1",
            params![id.as_str()],
            |r| r.get(0),
        )?;
        tx.commit()?;
        Ok(new_revision)
    }
}
