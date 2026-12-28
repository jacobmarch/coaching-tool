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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotStrategy {
    pub name: String,
    pub map: String,
    pub side: String,
    pub objective: String,
    pub note_markdown: String,
}

/// The composition a plan was built around, as it was at publish time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotComposition {
    pub id: String,
    pub name: String,
    pub map: String,
    pub kind: String,
    pub patch_label: String,
    pub slots: Vec<SnapshotSlot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotSlot {
    pub slot_no: u8,
    pub agent_id: Option<String>,
    pub agent_name: Option<String>,
    pub agent_role: Option<String>,
    pub player_id: Option<String>,
}

/// An ability definition the composition's agents had in its patch. Ranges stay unknown until a
/// source is recorded.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotAbility {
    pub agent_id: String,
    pub patch_label: String,
    pub slot: String,
    pub name: String,
    pub verified: bool,
    pub range: String,
    pub radius: String,
    pub duration: String,
}

/// Everything a published version freezes. Parts added later are optional: a version published
/// before they existed reads as "not recorded", never as the current draft's value.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub strategy: Option<SnapshotStrategy>,
    /// The board document as stored, or null when the strategy had no board.
    pub board: Option<String>,
    /// Map calibration copied from the board at publish time. Absent in older versions.
    #[serde(default)]
    pub calibration: Option<serde_json::Value>,
    #[serde(default)]
    pub composition: Option<SnapshotComposition>,
    #[serde(default)]
    pub abilities: Option<Vec<SnapshotAbility>>,
}

/// Reads a stored snapshot, treating older layouts as having fewer recorded parts.
pub fn read_snapshot(raw: &str) -> CoreResult<Snapshot> {
    serde_json::from_str(raw).map_err(|_| CoreError::Unavailable)
}

fn composition_snapshot(
    tx: &rusqlite::Transaction,
    composition_id: &str,
) -> CoreResult<(SnapshotComposition, Vec<SnapshotAbility>)> {
    let composition = {
        let mut stmt = tx.prepare(
            "SELECT c.id, c.name, c.map, c.kind, p.label, c.patch_id
             FROM composition c JOIN patch p ON p.id = c.patch_id WHERE c.id = ?1",
        )?;
        stmt.query_row(params![composition_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
            ))
        })
        .optional()?
        .ok_or(CoreError::NotFound {
            entity: "composition",
        })?
    };
    let (id, name, map, kind, patch_label, patch_id) = composition;
    let mut slots = Vec::new();
    {
        let mut stmt = tx.prepare(
            "SELECT cs.slot_no, cs.agent_id, a.name, a.role, cs.player_id
             FROM composition_slot cs LEFT JOIN agent a ON a.id = cs.agent_id
             WHERE cs.composition_id = ?1 ORDER BY cs.slot_no",
        )?;
        let rows = stmt.query_map(params![composition_id], |r| {
            Ok(SnapshotSlot {
                slot_no: r.get::<_, i64>(0)? as u8,
                agent_id: r.get(1)?,
                agent_name: r.get(2)?,
                agent_role: r.get(3)?,
                player_id: r.get(4)?,
            })
        })?;
        for row in rows {
            slots.push(row?);
        }
    }
    let mut abilities = Vec::new();
    {
        let mut stmt = tx.prepare(
            "SELECT a.id, ab.slot, ab.name, ab.verified, ab.range_text, ab.radius_text, ab.duration_text
             FROM ability ab JOIN agent a ON a.id = ab.agent_id
             WHERE ab.patch_id = ?1 AND ab.agent_id IN (SELECT agent_id FROM composition_slot WHERE composition_id = ?2 AND agent_id IS NOT NULL)
             ORDER BY a.id, ab.slot",
        )?;
        let rows = stmt.query_map(params![patch_id, composition_id], |r| {
            Ok(SnapshotAbility {
                agent_id: r.get(0)?,
                patch_label: patch_label.clone(),
                slot: r.get(1)?,
                name: r.get(2)?,
                verified: r.get::<_, i64>(3)? == 1,
                range: r.get(4)?,
                radius: r.get(5)?,
                duration: r.get(6)?,
            })
        })?;
        for row in rows {
            abilities.push(row?);
        }
    }
    Ok((
        SnapshotComposition {
            id,
            name,
            map,
            kind,
            patch_label,
            slots,
        },
        abilities,
    ))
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
        let composition_id: Option<String> = tx.query_row(
            "SELECT composition_id FROM strategy WHERE id = ?1",
            params![id.as_str()],
            |r| r.get(0),
        )?;
        let (composition, abilities) = match composition_id {
            Some(cid) => {
                let (c, a) = composition_snapshot(&tx, &cid)?;
                (Some(c), Some(a))
            }
            None => (None, None),
        };
        let calibration = board
            .as_deref()
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok())
            .and_then(|doc| doc.get("calibration").cloned())
            .filter(|c| !c.is_null());
        let snapshot = serde_json::to_string(&Snapshot {
            strategy: Some(strategy),
            board,
            calibration,
            composition,
            abilities,
        })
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
        let snapshot = read_snapshot(&raw)?;
        let stored = snapshot.strategy.clone().ok_or(CoreError::Unavailable)?;
        let draft = StrategyDraft {
            name: stored.name,
            map: stored.map,
            side: Side::from_db_str(&stored.side).ok_or(CoreError::Unavailable)?,
            objective: stored.objective,
            note_markdown: stored.note_markdown,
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

impl Store {
    /// Links a composition to the draft, or clears the link. The draft revision moves.
    pub fn set_strategy_composition(
        &mut self,
        id: &StrategyId,
        expected_revision: i64,
        composition_id: Option<&str>,
        now_ms: i64,
    ) -> CoreResult<i64> {
        if let Some(cid) = composition_id {
            self.get_composition(cid)?;
        }
        let changed = self.conn().execute(
            "UPDATE strategy SET composition_id = ?3, revision = revision + 1, updated_at_ms = ?4
             WHERE id = ?1 AND revision = ?2",
            params![id.as_str(), expected_revision, composition_id, now_ms],
        )?;
        if changed == 0 {
            let actual: Option<i64> = self
                .conn()
                .query_row(
                    "SELECT revision FROM strategy WHERE id = ?1",
                    params![id.as_str()],
                    |r| r.get(0),
                )
                .optional()?;
            return Err(match actual {
                Some(actual) => CoreError::StaleRevision {
                    expected: expected_revision,
                    actual,
                },
                None => CoreError::NotFound { entity: "strategy" },
            });
        }
        Ok(expected_revision + 1)
    }
}

/// What a published version recorded. A missing part means it was not recorded at publish time.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionParts {
    pub composition_name: Option<String>,
    pub composition_recorded: bool,
    pub calibration_recorded: bool,
    pub ability_count: Option<usize>,
    pub board_recorded: bool,
}

impl Store {
    pub fn version_parts(&self, version_id: &str) -> CoreResult<VersionParts> {
        let raw: String = self
            .conn()
            .query_row(
                "SELECT snapshot_json FROM strategy_version WHERE id = ?1",
                params![version_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(CoreError::NotFound { entity: "version" })?;
        let snap = read_snapshot(&raw)?;
        Ok(VersionParts {
            composition_name: snap.composition.as_ref().map(|c| c.name.clone()),
            composition_recorded: snap.composition.is_some(),
            calibration_recorded: snap.calibration.is_some(),
            ability_count: snap.abilities.as_ref().map(Vec::len),
            board_recorded: snap.board.is_some(),
        })
    }
}
