//! Persistence for a strategy's tactical board. The document is versioned JSON, validated here
//! before it is stored. A newer schema is refused, so older builds never overwrite it.

use rusqlite::{OptionalExtension, params};

use crate::error::{CoreError, CoreResult};
use crate::ids::StrategyId;
use crate::storage::Store;

pub const BOARD_SCHEMA_VERSION: i64 = 1;
pub const MAX_MARKERS: usize = 500;
pub const MAX_DOCUMENT_BYTES: usize = 2_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredBoard {
    pub revision: i64,
    pub document_json: String,
}

/// Checks the shape the UI relies on. Coordinates are finite fractions of the map in [0, 1].
pub fn validate_board_json(raw: &str) -> CoreResult<serde_json::Value> {
    if raw.len() > MAX_DOCUMENT_BYTES {
        return Err(invalid("document", "the board is too large to save"));
    }
    let value: serde_json::Value =
        serde_json::from_str(raw).map_err(|_| invalid("document", "not valid JSON"))?;
    let version = value
        .get("schemaVersion")
        .and_then(serde_json::Value::as_i64)
        .ok_or_else(|| invalid("document", "missing schema version"))?;
    if version < 1 {
        return Err(invalid("document", "schema version must be 1 or higher"));
    }
    if version > BOARD_SCHEMA_VERSION {
        return Err(invalid("document", "saved by a newer version of the app"));
    }
    let markers = value
        .get("markers")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| invalid("document", "markers are missing"))?;
    if markers.len() > MAX_MARKERS {
        return Err(invalid("document", "too many markers on one board"));
    }
    for m in markers {
        let x = m.pointer("/position/x").and_then(serde_json::Value::as_f64);
        let y = m.pointer("/position/y").and_then(serde_json::Value::as_f64);
        match (x, y) {
            (Some(x), Some(y)) if (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y) => {}
            _ => return Err(invalid("document", "a marker is outside the map")),
        }
    }
    Ok(value)
}

fn invalid(field: &'static str, reason: &str) -> CoreError {
    CoreError::Validation {
        field,
        reason: reason.to_owned(),
    }
}

impl Store {
    pub fn get_board(&self, strategy: &StrategyId) -> CoreResult<Option<StoredBoard>> {
        Ok(self
            .conn()
            .query_row(
                "SELECT revision, document_json FROM tactical_document WHERE strategy_id = ?1",
                params![strategy.as_str()],
                |r| {
                    Ok(StoredBoard {
                        revision: r.get(0)?,
                        document_json: r.get(1)?,
                    })
                },
            )
            .optional()?)
    }

    /// Creates or updates the board. `expected_revision` is 0 for the first save.
    /// A mismatch returns `StaleRevision` and writes nothing.
    pub fn save_board(
        &mut self,
        strategy: &StrategyId,
        expected_revision: i64,
        document_json: &str,
        now_ms: i64,
    ) -> CoreResult<StoredBoard> {
        let value = validate_board_json(document_json)?;
        let version = value
            .get("schemaVersion")
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(1);
        let tx = self.conn_mut().transaction()?;
        let owner: Option<String> = tx
            .query_row(
                "SELECT id FROM strategy WHERE id = ?1",
                params![strategy.as_str()],
                |r| r.get(0),
            )
            .optional()?;
        if owner.is_none() {
            return Err(CoreError::NotFound { entity: "strategy" });
        }
        let current: Option<i64> = tx
            .query_row(
                "SELECT revision FROM tactical_document WHERE strategy_id = ?1",
                params![strategy.as_str()],
                |r| r.get(0),
            )
            .optional()?;
        let actual = current.unwrap_or(0);
        if actual != expected_revision {
            return Err(CoreError::StaleRevision {
                expected: expected_revision,
                actual,
            });
        }
        let new_revision = actual + 1;
        tx.execute(
            "INSERT INTO tactical_document (strategy_id, schema_version, document_json, revision, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (strategy_id) DO UPDATE SET
                schema_version = excluded.schema_version,
                document_json = excluded.document_json,
                revision = excluded.revision,
                updated_at_ms = excluded.updated_at_ms",
            params![strategy.as_str(), version, document_json, new_revision, now_ms],
        )?;
        tx.commit()?;
        Ok(StoredBoard {
            revision: new_revision,
            document_json: document_json.to_owned(),
        })
    }
}
