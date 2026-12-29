//! Strategy attempts (T14). An attempt is one tactical call made in a round, linked to the
//! published version that was actually run. An attempt can be unassigned or labelled freely for a
//! spontaneous play, and linked to a version later.

use rusqlite::{OptionalExtension, params};

use crate::error::{CoreError, CoreResult};
use crate::ids::{StrategyId, new_opaque_id};
use crate::storage::Store;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttemptInput {
    pub strategy_id: StrategyId,
    pub version_id: Option<String>,
    pub free_label: Option<String>,
    /// Both or neither: the round this attempt was made in.
    pub round: Option<(String, i64)>,
    pub call_order: i64,
    pub kind: String,
    pub stage_reached: Option<String>,
    pub execution_outcome: Option<String>,
    pub objective_achieved: Option<bool>,
    pub site_taken: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttemptRow {
    pub id: String,
    pub version_id: Option<String>,
    pub free_label: Option<String>,
    pub call_order: i64,
    pub kind: String,
    pub stage_reached: Option<String>,
    pub execution_outcome: Option<String>,
    pub objective_achieved: Option<bool>,
    pub site_taken: Option<bool>,
    /// The map and round the attempt was made in, when it is linked to one.
    pub map_id: Option<String>,
    pub round_no: Option<i64>,
}

/// Which attempts a list shows. Version-specific results are the default; combining is explicit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionScope {
    Version(String),
    Unassigned,
    All,
}

fn invalid(field: &'static str, reason: &str) -> CoreError {
    CoreError::Validation {
        field,
        reason: reason.to_owned(),
    }
}

fn check_input(input: &AttemptInput) -> CoreResult<()> {
    if input.call_order < 1 {
        return Err(invalid("callOrder", "the call order starts at 1"));
    }
    if !["primary", "secondary", "aborted", "repeat"].contains(&input.kind.as_str()) {
        return Err(invalid(
            "kind",
            "kind must be primary, secondary, aborted or repeat",
        ));
    }
    if input
        .free_label
        .as_ref()
        .is_some_and(|l| l.trim().is_empty() || l.chars().count() > 120)
    {
        return Err(invalid("label", "a free label is 1 to 120 characters"));
    }
    if input
        .execution_outcome
        .as_ref()
        .is_some_and(|o| !["executed", "partial", "failed", "unknown"].contains(&o.as_str()))
    {
        return Err(invalid("executionOutcome", "unknown execution outcome"));
    }
    if input
        .stage_reached
        .as_ref()
        .is_some_and(|st| st.chars().count() > 64)
    {
        return Err(invalid(
            "stageReached",
            "a stage name is at most 64 characters",
        ));
    }
    Ok(())
}

impl Store {
    /// Records an attempt. A version must belong to the same strategy. A second primary attempt
    /// for the same round is refused, and the other kinds are stored side by side.
    pub fn add_attempt(&mut self, input: &AttemptInput, now_ms: i64) -> CoreResult<String> {
        check_input(input)?;
        if let Some(version) = &input.version_id {
            let owner: Option<String> = self
                .conn()
                .query_row(
                    "SELECT strategy_id FROM strategy_version WHERE id = ?1",
                    params![version],
                    |r| r.get(0),
                )
                .optional()?;
            match owner {
                Some(s) if s == input.strategy_id.as_str() => {}
                _ => return Err(CoreError::NotFound { entity: "version" }),
            }
        }
        let (map_id, round_no) = match &input.round {
            Some((m, r)) => (Some(m.clone()), Some(*r)),
            None => (None, None),
        };
        let id = new_opaque_id("att");
        let result = self.conn().execute(
            "INSERT INTO strategy_attempt (id, strategy_id, version_id, free_label, map_id, round_no, call_order, kind,
                stage_reached, execution_outcome, objective_achieved, site_taken, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                id,
                input.strategy_id.as_str(),
                input.version_id,
                input.free_label,
                map_id,
                round_no,
                input.call_order,
                input.kind,
                input.stage_reached,
                input.execution_outcome,
                input.objective_achieved.map(i64::from),
                input.site_taken.map(i64::from),
                now_ms,
            ],
        );
        match result {
            Ok(_) => Ok(id),
            Err(rusqlite::Error::SqliteFailure(_, Some(msg)))
                if msg.contains("strategy_attempt_one_primary_idx") || msg.contains("UNIQUE") =>
            {
                Err(invalid("kind", "this round already has a primary attempt"))
            }
            Err(e) => Err(e.into()),
        }
    }

    /// Lists attempts for a strategy in the chosen scope, ordered by round then call order.
    pub fn list_attempts(
        &self,
        strategy: &StrategyId,
        scope: &VersionScope,
    ) -> CoreResult<Vec<AttemptRow>> {
        let (clause, bind): (&str, Option<String>) = match scope {
            VersionScope::Version(v) => ("AND version_id = ?2", Some(v.clone())),
            VersionScope::Unassigned => ("AND version_id IS NULL", None),
            VersionScope::All => ("", None),
        };
        let sql = format!(
            "SELECT id, version_id, free_label, call_order, kind, stage_reached, execution_outcome, objective_achieved, site_taken, map_id, round_no
             FROM strategy_attempt WHERE strategy_id = ?1 {clause} ORDER BY map_id, round_no, call_order"
        );
        let mut stmt = self.conn().prepare(&sql)?;
        let map = |r: &rusqlite::Row| -> rusqlite::Result<AttemptRow> {
            Ok(AttemptRow {
                id: r.get(0)?,
                version_id: r.get(1)?,
                free_label: r.get(2)?,
                call_order: r.get(3)?,
                kind: r.get(4)?,
                stage_reached: r.get(5)?,
                execution_outcome: r.get(6)?,
                objective_achieved: r.get::<_, Option<i64>>(7)?.map(|v| v == 1),
                site_taken: r.get::<_, Option<i64>>(8)?.map(|v| v == 1),
                map_id: r.get(9)?,
                round_no: r.get(10)?,
            })
        };
        let rows = match bind {
            Some(v) => stmt
                .query_map(params![strategy.as_str(), v], map)?
                .collect::<Result<_, _>>()?,
            None => stmt
                .query_map(params![strategy.as_str()], map)?
                .collect::<Result<_, _>>()?,
        };
        Ok(rows)
    }

    /// Links an unassigned attempt to the version that was actually run. Existing links are kept.
    pub fn assign_attempt_version(&mut self, attempt_id: &str, version_id: &str) -> CoreResult<()> {
        let strategy: Option<String> = self
            .conn()
            .query_row(
                "SELECT strategy_id FROM strategy_attempt WHERE id = ?1",
                params![attempt_id],
                |r| r.get(0),
            )
            .optional()?;
        let strategy = strategy.ok_or(CoreError::NotFound { entity: "attempt" })?;
        let owner: Option<String> = self
            .conn()
            .query_row(
                "SELECT strategy_id FROM strategy_version WHERE id = ?1",
                params![version_id],
                |r| r.get(0),
            )
            .optional()?;
        if owner.as_deref() != Some(strategy.as_str()) {
            return Err(CoreError::NotFound { entity: "version" });
        }
        let changed = self.conn().execute(
            "UPDATE strategy_attempt SET version_id = ?2 WHERE id = ?1 AND version_id IS NULL",
            params![attempt_id, version_id],
        )?;
        if changed == 0 {
            return Err(invalid(
                "version",
                "this attempt is already linked to a version",
            ));
        }
        Ok(())
    }
}
