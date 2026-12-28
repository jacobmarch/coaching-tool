//! Optional round detail: our side and the outcome reason, with correction. Detail is optional and
//! stays NULL until recorded. A correction updates the round's revision, and the match log keeps
//! the history separately, so nothing is silently overwritten.

use rusqlite::{OptionalExtension, params};

use crate::error::{CoreError, CoreResult};
use crate::storage::Store;

/// Round number, side, reason and revision. Side and reason are None until recorded.
pub type DetailRow = (i64, Option<String>, Option<String>, i64);

const REASONS: [&str; 6] = [
    "elimination",
    "spike_detonated",
    "spike_defused",
    "time",
    "other",
    "unknown",
];

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundDetail {
    pub side: Option<String>,
    pub reason: Option<String>,
    pub revision: i64,
}

fn validate_side(raw: Option<&str>) -> CoreResult<Option<&'static str>> {
    match raw {
        None => Ok(None),
        Some("attack") => Ok(Some("attack")),
        Some("defense") => Ok(Some("defense")),
        Some(_) => Err(CoreError::Validation {
            field: "side",
            reason: "side must be attack or defense".into(),
        }),
    }
}

fn validate_reason(raw: Option<&str>) -> CoreResult<Option<&str>> {
    match raw {
        None => Ok(None),
        Some(r) if REASONS.contains(&r) => Ok(Some(r)),
        Some(_) => Err(CoreError::Validation {
            field: "reason",
            reason: "unknown outcome reason".into(),
        }),
    }
}

impl Store {
    /// Side and reason for each round of a map, in round order. Unrecorded values are None.
    pub fn round_details(&self, map_id: &str) -> CoreResult<Vec<DetailRow>> {
        let mut stmt = self.conn().prepare(
            "SELECT round_no, side, reason, revision FROM match_round WHERE map_id = ?1 ORDER BY round_no",
        )?;
        let rows = stmt
            .query_map(params![map_id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Sets or corrects a round's side and reason. `expected_revision` is the round's revision.
    pub fn set_round_detail(
        &mut self,
        map_id: &str,
        round_no: i64,
        expected_revision: i64,
        side: Option<&str>,
        reason: Option<&str>,
        now_ms: i64,
    ) -> CoreResult<RoundDetail> {
        let side = validate_side(side)?;
        let reason = validate_reason(reason)?;
        let tx = self.conn_mut().transaction()?;
        let changed = tx.execute(
            "UPDATE match_round SET side = ?3, reason = ?4, revision = revision + 1, updated_at_ms = ?5
             WHERE map_id = ?1 AND round_no = ?2 AND revision = ?6",
            params![map_id, round_no, side, reason, now_ms, expected_revision],
        )?;
        if changed == 0 {
            let actual: Option<i64> = tx
                .query_row(
                    "SELECT revision FROM match_round WHERE map_id = ?1 AND round_no = ?2",
                    params![map_id, round_no],
                    |r| r.get(0),
                )
                .optional()?;
            return Err(match actual {
                Some(actual) => CoreError::StaleRevision {
                    expected: expected_revision,
                    actual,
                },
                None => CoreError::NotFound { entity: "round" },
            });
        }
        let detail = tx.query_row(
            "SELECT side, reason, revision FROM match_round WHERE map_id = ?1 AND round_no = ?2",
            params![map_id, round_no],
            |r| {
                Ok(RoundDetail {
                    side: r.get(0)?,
                    reason: r.get(1)?,
                    revision: r.get(2)?,
                })
            },
        )?;
        tx.commit()?;
        Ok(detail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn side_and_reason_are_validated() {
        assert!(validate_side(Some("attack")).is_ok());
        assert!(validate_side(Some("both")).is_err());
        assert!(validate_reason(Some("spike_defused")).is_ok());
        assert!(validate_reason(Some("tim")).is_err());
    }
}
