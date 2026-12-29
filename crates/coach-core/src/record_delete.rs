//! Delete for coaching records that had none: observations, practice plans, objectives,
//! compositions, strategies and strategy attempts, plus saved scoreboard names. Each refuses
//! while another record depends on it, and says which one, so the coach knows what to remove.

use rusqlite::params;

use crate::error::{CoreError, CoreResult};
use crate::storage::Store;

fn refuse(field: &'static str, reason: String) -> CoreError {
    CoreError::Validation { field, reason }
}

fn plural(n: i64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

impl Store {
    fn count_by(&self, sql: &str, key: &str) -> CoreResult<i64> {
        Ok(self.conn().query_row(sql, params![key], |r| r.get(0))?)
    }

    fn exists_in(&self, table: &'static str, id: &str) -> CoreResult<()> {
        let found: bool = self
            .conn()
            .query_row(
                &format!("SELECT 1 FROM {table} WHERE id = ?1"),
                params![id],
                |_| Ok(()),
            )
            .map(|_| true)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(false),
                other => Err(other),
            })?;
        if found {
            Ok(())
        } else {
            Err(CoreError::NotFound { entity: table })
        }
    }

    /// Observations linked to the attempt, markers and assessments. Links go with the
    /// observation; an assessment that uses the observation blocks the delete.
    pub fn delete_observation(&mut self, id: &str) -> CoreResult<()> {
        self.exists_in("observation", id)?;
        let assessments = self.count_by(
            "SELECT COUNT(*) FROM assessment_observation WHERE observation_id = ?1",
            id,
        )?;
        if assessments > 0 {
            return Err(refuse(
                "observationId",
                format!(
                    "{} use this observation. Remove it from those assessments first, then delete it.",
                    plural(assessments, "player assessment", "player assessments")
                ),
            ));
        }
        self.conn()
            .execute("DELETE FROM observation WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// A practice plan with its activities, attendance, follow-ups and objective links. None of
    /// those is kept on its own, so the caller shows the counts before confirming.
    pub fn delete_practice_plan(&mut self, id: &str) -> CoreResult<()> {
        self.exists_in("practice_plan", id)?;
        self.conn()
            .execute("DELETE FROM practice_plan WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// An objective can be deleted only while no practice plan uses it.
    pub fn delete_objective(&mut self, id: &str) -> CoreResult<()> {
        self.exists_in("objective", id)?;
        let plans = self.count_by(
            "SELECT COUNT(*) FROM practice_plan_objective WHERE objective_id = ?1",
            id,
        )?;
        if plans > 0 {
            return Err(refuse(
                "objectiveId",
                format!(
                    "{} use this objective. Take it off those plans first, then delete it.",
                    plural(plans, "practice plan", "practice plans")
                ),
            ));
        }
        self.conn()
            .execute("DELETE FROM objective WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// A composition can be deleted while no strategy is built on it and no other composition
    /// was copied from it.
    pub fn delete_composition(&mut self, id: &str) -> CoreResult<()> {
        self.exists_in("composition", id)?;
        let strategies = self.count_by(
            "SELECT COUNT(*) FROM strategy WHERE composition_id = ?1",
            id,
        )?;
        let copies = self.count_by("SELECT COUNT(*) FROM composition WHERE source_id = ?1", id)?;
        if strategies > 0 || copies > 0 {
            return Err(refuse(
                "compositionId",
                format!(
                    "{} linked to this composition ({} strategies, {} copies). Unlink or delete those first.",
                    strategies + copies,
                    strategies,
                    copies
                ),
            ));
        }
        self.conn()
            .execute("DELETE FROM composition WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// A strategy can be deleted only while it has never been published and nothing was
    /// logged against it. Published versions are immutable by design and are never removed.
    pub fn delete_strategy(&mut self, id: &str) -> CoreResult<()> {
        self.exists_in("strategy", id)?;
        let versions = self.count_by(
            "SELECT COUNT(*) FROM strategy_version WHERE strategy_id = ?1",
            id,
        )?;
        if versions > 0 {
            return Err(refuse(
                "strategyId",
                format!(
                    "This strategy has {}, which are kept permanently so past attempts still read correctly. Archive the strategy instead: it leaves the lists, and its versions stay.",
                    plural(versions, "published version", "published versions")
                ),
            ));
        }
        let attempts = self.count_by(
            "SELECT COUNT(*) FROM strategy_attempt WHERE strategy_id = ?1",
            id,
        )?;
        if attempts > 0 {
            return Err(refuse(
                "strategyId",
                format!(
                    "{} were logged against this strategy. Delete those attempts first, then the strategy.",
                    plural(attempts, "attempt", "attempts")
                ),
            ));
        }
        let practice = self.count_by(
            "SELECT COUNT(*) FROM practice_activity WHERE strategy_id = ?1",
            id,
        )?;
        if practice > 0 {
            return Err(refuse(
                "strategyId",
                format!(
                    "{} practice activities use this strategy. Remove it from those first.",
                    plural(practice, "practice activity", "practice activities")
                ),
            ));
        }
        let promoted = self.count_by(
            "SELECT COUNT(*) FROM note WHERE promoted_strategy_id = ?1",
            id,
        )?;
        if promoted > 0 {
            return Err(refuse(
                "strategyId",
                format!(
                    "{} came from a note. Archive or unlink the note first.",
                    plural(promoted, "note", "notes")
                ),
            ));
        }
        let tx = self.conn_mut().transaction()?;
        tx.execute(
            "DELETE FROM tactical_document WHERE strategy_id = ?1",
            params![id],
        )?;
        tx.execute(
            "DELETE FROM strategy_asset WHERE strategy_id = ?1",
            params![id],
        )?;
        tx.execute("DELETE FROM strategy WHERE id = ?1", params![id])?;
        tx.commit()?;
        Ok(())
    }

    /// One logged attempt. Observation links to it are removed; the observation stays.
    pub fn delete_attempt(&mut self, id: &str) -> CoreResult<()> {
        self.exists_in("strategy_attempt", id)?;
        self.conn()
            .execute("DELETE FROM strategy_attempt WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Removes one saved scoreboard name. The player and their stats stay.
    pub fn delete_player_alias(&mut self, alias_norm: &str) -> CoreResult<()> {
        let changed = self.conn().execute(
            "DELETE FROM player_alias WHERE alias_norm = ?1",
            params![alias_norm],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound { entity: "alias" });
        }
        Ok(())
    }

    /// Hides a strategy from the lists. Nothing is removed: versions, attempts and the draft stay,
    /// and `restore_strategy` brings it back.
    pub fn archive_strategy(&mut self, id: &str, now_ms: i64) -> CoreResult<()> {
        self.exists_in("strategy", id)?;
        self.conn().execute(
            "UPDATE strategy SET archived_at_ms = ?2 WHERE id = ?1",
            params![id, now_ms],
        )?;
        Ok(())
    }

    pub fn restore_strategy(&mut self, id: &str) -> CoreResult<()> {
        self.exists_in("strategy", id)?;
        self.conn().execute(
            "UPDATE strategy SET archived_at_ms = NULL WHERE id = ?1",
            params![id],
        )?;
        Ok(())
    }

    /// Archived strategies, most recently archived first, as (id, name).
    pub fn list_archived_strategies(&self) -> CoreResult<Vec<(String, String)>> {
        let mut stmt = self.conn().prepare(
            "SELECT id, name FROM strategy WHERE archived_at_ms IS NOT NULL ORDER BY archived_at_ms DESC, id",
        )?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }
}

impl Store {
    /// Observations linked to a marker. They stay on their players when the marker is deleted,
    /// flagged for review, with their clip link gone.
    pub fn marker_observation_count(&self, marker_id: &str) -> CoreResult<i64> {
        Ok(self.conn().query_row(
            "SELECT COUNT(*) FROM observation_marker WHERE marker_id = ?1",
            params![marker_id],
            |r| r.get(0),
        )?)
    }
}
