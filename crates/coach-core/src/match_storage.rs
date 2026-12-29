//! Storage for match sessions, maps and quick round entry (T14, T15).

use rusqlite::{OptionalExtension, params};

use crate::error::{CoreError, CoreResult};
use crate::ids::new_opaque_id;
use crate::matches::{
    MapState, Outcome, SessionKind, next_unrecorded, validate_op_id, validate_round_no,
};
use crate::roster::{validate_date, validate_name};
use crate::storage::Store;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRow {
    pub id: String,
    pub name: String,
    pub opponent: String,
    pub kind: SessionKind,
    pub played_on: String,
    pub maps: Vec<(String, i64, String)>,
    /// Rounds won and lost across all maps of the session. Unknown rounds are not counted.
    pub rounds_won: i64,
    pub rounds_lost: i64,
}

impl Store {
    pub fn create_session(
        &mut self,
        name: &str,
        opponent: &str,
        kind: SessionKind,
        played_on: &str,
        team_id: Option<&str>,
        now_ms: i64,
    ) -> CoreResult<String> {
        let name = validate_name("name", name)?;
        let opponent = opponent.trim().to_owned();
        let played_on = validate_date("playedOn", played_on)?;
        let id = new_opaque_id("mse");
        self.conn().execute(
            "INSERT INTO match_session (id, name, opponent, kind, played_on, team_id, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, name, opponent, kind.as_db_str(), played_on, team_id, now_ms],
        )?;
        Ok(id)
    }

    /// Adds the next map of a session. Map numbers are unique within a session.
    pub fn add_map(&mut self, session_id: &str, map_name: &str) -> CoreResult<String> {
        let map_name = validate_name("mapName", map_name)?;
        let tx = self.conn_mut().transaction()?;
        let exists: bool = tx
            .query_row(
                "SELECT 1 FROM match_session WHERE id = ?1",
                params![session_id],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if !exists {
            return Err(CoreError::NotFound {
                entity: "match session",
            });
        }
        let next_no: i64 = tx.query_row(
            "SELECT COALESCE(MAX(map_no), 0) + 1 FROM match_map WHERE session_id = ?1",
            params![session_id],
            |r| r.get(0),
        )?;
        let id = new_opaque_id("mmp");
        tx.execute(
            "INSERT INTO match_map (id, session_id, map_no, map_name, overtime) VALUES (?1, ?2, ?3, ?4, 0)",
            params![id, session_id, next_no, map_name],
        )?;
        tx.commit()?;
        Ok(id)
    }

    /// Corrects a map's overtime flag. The map revision must match, so a stale screen is refused
    /// instead of silently overwriting. Every change is kept in the overtime log.
    pub fn set_overtime(
        &mut self,
        map_id: &str,
        overtime: bool,
        expected_revision: i64,
        now_ms: i64,
    ) -> CoreResult<i64> {
        let tx = self.conn_mut().transaction()?;
        let current: Option<(i64, i64)> = tx
            .query_row(
                "SELECT overtime, overtime_revision FROM match_map WHERE id = ?1",
                params![map_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let (prior, actual) = current.ok_or(CoreError::NotFound { entity: "map" })?;
        if actual != expected_revision {
            return Err(CoreError::StaleRevision {
                expected: expected_revision,
                actual,
            });
        }
        let next = actual + 1;
        tx.execute(
            "UPDATE match_map SET overtime = ?2, overtime_revision = ?3 WHERE id = ?1",
            params![map_id, i64::from(overtime), next],
        )?;
        tx.execute(
            "INSERT INTO match_overtime_log (map_id, overtime, prior_overtime, changed_at_ms) VALUES (?1, ?2, ?3, ?4)",
            params![map_id, i64::from(overtime), prior, now_ms],
        )?;
        tx.commit()?;
        Ok(next)
    }

    /// Overtime changes for a map, oldest first: (overtime, prior, changed_at_ms).
    pub fn overtime_history(&self, map_id: &str) -> CoreResult<Vec<(bool, bool, i64)>> {
        let mut stmt = self.conn().prepare(
            "SELECT overtime, prior_overtime, changed_at_ms FROM match_overtime_log WHERE map_id = ?1 ORDER BY seq",
        )?;
        let rows = stmt
            .query_map(params![map_id], |r| {
                Ok((
                    r.get::<_, i64>(0)? == 1,
                    r.get::<_, i64>(1)? == 1,
                    r.get(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Marks a map finished or unfinished. Equal scores only count as a draw on a finished map.
    pub fn set_map_completed(&mut self, map_id: &str, completed: bool) -> CoreResult<()> {
        let changed = self.conn().execute(
            "UPDATE match_map SET completed = ?2 WHERE id = ?1",
            params![map_id, i64::from(completed)],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound { entity: "map" });
        }
        Ok(())
    }

    pub fn list_sessions(&self) -> CoreResult<Vec<SessionRow>> {
        let mut stmt = self.conn().prepare(
            "SELECT id, name, opponent, kind, played_on FROM match_session ORDER BY played_on DESC, id",
        )?;
        let heads = stmt
            .query_map([], |r| {
                let kind_raw: String = r.get(3)?;
                let kind = SessionKind::from_db_str(&kind_raw).ok_or_else(|| {
                    rusqlite::Error::FromSqlConversionFailure(
                        3,
                        rusqlite::types::Type::Text,
                        Box::new(std::io::Error::other("bad kind")),
                    )
                })?;
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    kind,
                    r.get::<_, String>(4)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut maps_stmt = self.conn().prepare(
            "SELECT id, map_no, map_name FROM match_map WHERE session_id = ?1 ORDER BY map_no",
        )?;
        let mut totals_stmt = self.conn().prepare(
            "SELECT m.session_id, \
                    SUM(CASE WHEN r.outcome = 'win' THEN 1 ELSE 0 END), \
                    SUM(CASE WHEN r.outcome = 'loss' THEN 1 ELSE 0 END) \
             FROM match_round r JOIN match_map m ON m.id = r.map_id \
             GROUP BY m.session_id",
        )?;
        let totals: std::collections::HashMap<String, (i64, i64)> = totals_stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    (r.get::<_, i64>(1)?, r.get::<_, i64>(2)?),
                ))
            })?
            .collect::<Result<_, _>>()?;
        let mut out = Vec::with_capacity(heads.len());
        for (id, name, opponent, kind, played_on) in heads {
            let (rounds_won, rounds_lost) = totals.get(&id).copied().unwrap_or((0, 0));
            let maps = maps_stmt
                .query_map(params![id], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            out.push(SessionRow {
                id,
                name,
                opponent,
                kind,
                played_on,
                maps,
                rounds_won,
                rounds_lost,
            });
        }
        Ok(out)
    }

    /// Score and rounds for one map. Reading this is how a session resumes after a restart.
    pub fn map_state(&self, map_id: &str) -> CoreResult<MapState> {
        let (map_no, map_name, overtime, overtime_revision, completed): (i64, String, i64, i64, i64) = self
            .conn()
            .query_row(
                "SELECT map_no, map_name, overtime, overtime_revision, completed FROM match_map WHERE id = ?1",
                params![map_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?
            .ok_or(CoreError::NotFound { entity: "map" })?;
        let mut stmt = self.conn().prepare(
            "SELECT round_no, outcome FROM match_round WHERE map_id = ?1 ORDER BY round_no",
        )?;
        let rounds = stmt
            .query_map(params![map_id], |r| {
                let raw: String = r.get(1)?;
                let outcome = Outcome::from_db_str(&raw).ok_or_else(|| {
                    rusqlite::Error::FromSqlConversionFailure(
                        1,
                        rusqlite::types::Type::Text,
                        Box::new(std::io::Error::other("bad outcome")),
                    )
                })?;
                Ok((r.get::<_, i64>(0)?, outcome))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let wins = rounds.iter().filter(|(_, o)| *o == Outcome::Win).count() as i64;
        let losses = rounds.len() as i64 - wins;
        let can_undo: bool = self
            .conn()
            .query_row(
                "SELECT 1 FROM match_round_log WHERE map_id = ?1 AND undone = 0 LIMIT 1",
                params![map_id],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        Ok(MapState {
            map_id: map_id.to_owned(),
            map_no,
            map_name,
            overtime: overtime == 1,
            overtime_revision,
            completed: completed == 1,
            wins,
            losses,
            next_round: next_unrecorded(&rounds),
            rounds,
            can_undo,
        })
    }

    /// Records the outcome of the next round. Repeating the same `op_id` changes nothing.
    /// Recording a round that already has an outcome is refused: use `correct_round` instead.
    pub fn record_round(
        &mut self,
        map_id: &str,
        op_id: &str,
        round_no: i64,
        outcome: Outcome,
        now_ms: i64,
    ) -> CoreResult<MapState> {
        validate_op_id(op_id)?;
        validate_round_no(round_no)?;
        {
            let tx = self.conn_mut().transaction()?;
            if tx
                .query_row(
                    "SELECT 1 FROM match_round_log WHERE op_id = ?1",
                    params![op_id],
                    |_| Ok(()),
                )
                .optional()?
                .is_some()
            {
                tx.commit()?;
                return self.map_state(map_id);
            }
            let existing: Option<String> = tx
                .query_row(
                    "SELECT outcome FROM match_round WHERE map_id = ?1 AND round_no = ?2",
                    params![map_id, round_no],
                    |r| r.get(0),
                )
                .optional()?;
            if existing.is_some() {
                return Err(CoreError::Validation {
                    field: "roundNo",
                    reason: "this round already has a result; correct it instead".into(),
                });
            }
            tx.execute(
                "INSERT INTO match_round (map_id, round_no, outcome, revision, updated_at_ms) VALUES (?1, ?2, ?3, 1, ?4)",
                params![map_id, round_no, outcome.as_db_str(), now_ms],
            )?;
            tx.execute(
                "INSERT INTO match_round_log (op_id, map_id, round_no, prev_outcome, new_outcome, at_ms)
                 VALUES (?1, ?2, ?3, NULL, ?4, ?5)",
                params![op_id, map_id, round_no, outcome.as_db_str(), now_ms],
            )?;
            tx.commit()?;
        }
        self.map_state(map_id)
    }

    /// Changes a recorded round's outcome. Needs the round's current revision.
    pub fn correct_round(
        &mut self,
        map_id: &str,
        op_id: &str,
        round_no: i64,
        outcome: Outcome,
        expected_revision: i64,
        now_ms: i64,
    ) -> CoreResult<MapState> {
        validate_op_id(op_id)?;
        validate_round_no(round_no)?;
        {
            let tx = self.conn_mut().transaction()?;
            if tx
                .query_row(
                    "SELECT 1 FROM match_round_log WHERE op_id = ?1",
                    params![op_id],
                    |_| Ok(()),
                )
                .optional()?
                .is_some()
            {
                tx.commit()?;
                return self.map_state(map_id);
            }
            let (prev_raw, actual): (String, i64) = tx
                .query_row(
                    "SELECT outcome, revision FROM match_round WHERE map_id = ?1 AND round_no = ?2",
                    params![map_id, round_no],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?
                .ok_or(CoreError::NotFound { entity: "round" })?;
            if actual != expected_revision {
                return Err(CoreError::StaleRevision {
                    expected: expected_revision,
                    actual,
                });
            }
            tx.execute(
                "UPDATE match_round SET outcome = ?3, revision = revision + 1, updated_at_ms = ?4
                 WHERE map_id = ?1 AND round_no = ?2",
                params![map_id, round_no, outcome.as_db_str(), now_ms],
            )?;
            tx.execute(
                "INSERT INTO match_round_log (op_id, map_id, round_no, prev_outcome, new_outcome, at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![op_id, map_id, round_no, prev_raw, outcome.as_db_str(), now_ms],
            )?;
            tx.commit()?;
        }
        self.map_state(map_id)
    }

    /// Undoes the newest live change on the map. `seq` names the entry the client expects to undo,
    /// so a double press cannot undo two steps: a second press finds that entry already undone.
    pub fn undo_round(&mut self, map_id: &str, seq: i64) -> CoreResult<MapState> {
        {
            let tx = self.conn_mut().transaction()?;
            let entry: Option<(i64, i64, Option<String>, i64)> = tx
                .query_row(
                    "SELECT seq, round_no, prev_outcome, undone FROM match_round_log WHERE seq = ?1 AND map_id = ?2",
                    params![seq, map_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .optional()?;
            let Some((seq, round_no, prev, undone)) = entry else {
                return Err(CoreError::NotFound { entity: "change" });
            };
            if undone == 1 {
                tx.commit()?;
                return self.map_state(map_id);
            }
            let newest_live: i64 = tx.query_row(
                "SELECT COALESCE(MAX(seq), 0) FROM match_round_log WHERE map_id = ?1 AND undone = 0",
                params![map_id],
                |r| r.get(0),
            )?;
            if newest_live != seq {
                return Err(CoreError::Validation {
                    field: "seq",
                    reason: "only the most recent change can be undone".into(),
                });
            }
            match prev {
                None => {
                    tx.execute(
                        "DELETE FROM match_round WHERE map_id = ?1 AND round_no = ?2",
                        params![map_id, round_no],
                    )?;
                }
                Some(prev_outcome) => {
                    tx.execute(
                        "UPDATE match_round SET outcome = ?3, revision = revision + 1 WHERE map_id = ?1 AND round_no = ?2",
                        params![map_id, round_no, prev_outcome],
                    )?;
                }
            }
            tx.execute(
                "UPDATE match_round_log SET undone = 1 WHERE seq = ?1",
                params![seq],
            )?;
            tx.commit()?;
        }
        self.map_state(map_id)
    }

    /// Seq of the newest live change, for the client's undo button.
    pub fn newest_live_seq(&self, map_id: &str) -> CoreResult<Option<i64>> {
        Ok(self
            .conn()
            .query_row(
                "SELECT seq FROM match_round_log WHERE map_id = ?1 AND undone = 0 ORDER BY seq DESC LIMIT 1",
                params![map_id],
                |r| r.get(0),
            )
            .optional()?)
    }
}

impl Store {
    /// Revision of every recorded round on a map, for corrections.
    pub fn round_revisions(&self, map_id: &str) -> CoreResult<Vec<(i64, i64)>> {
        let mut stmt = self.conn().prepare(
            "SELECT round_no, revision FROM match_round WHERE map_id = ?1 ORDER BY round_no",
        )?;
        let rows = stmt.query_map(params![map_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

/// What deleting a map would remove. Shown to the coach before they confirm.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MapImpact {
    /// Recorded round outcomes, with their detail and history.
    pub rounds: i64,
    /// Scoreboard rows (imported or entered) for the map.
    pub scoreboard_rows: i64,
    /// Strategy attempts recorded in the map's rounds. They are removed with the rounds.
    pub attempts: i64,
}

/// What deleting a match session would remove: its maps and everything under them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionImpact {
    pub maps: i64,
    pub rounds: i64,
    pub scoreboard_rows: i64,
    pub attempts: i64,
    /// Film Room clips linked to these maps. The clips stay; their map link is cleared.
    pub film_links: i64,
}

/// Removes a map's scoreboard data and overtime history. Those rows point at the map without
/// a cascade, so they must go first. Called inside the same transaction as the map delete.
fn clear_map_scoreboard(tx: &rusqlite::Transaction<'_>, map_id: &str) -> CoreResult<()> {
    tx.execute(
        "DELETE FROM scoreboard_change WHERE map_id = ?1",
        params![map_id],
    )?;
    tx.execute(
        "DELETE FROM player_map_stat WHERE map_id = ?1",
        params![map_id],
    )?;
    tx.execute(
        "DELETE FROM scoreboard_batch WHERE map_id = ?1",
        params![map_id],
    )?;
    tx.execute(
        "DELETE FROM match_overtime_log WHERE map_id = ?1",
        params![map_id],
    )?;
    Ok(())
}

/// Ids from one query. The statement is dropped before the caller writes again.
fn ids_where<P: rusqlite::Params>(
    conn: &rusqlite::Connection,
    sql: &str,
    p: P,
) -> CoreResult<Vec<String>> {
    let mut stmt = conn.prepare(sql)?;
    let ids = stmt
        .query_map(p, |r| r.get(0))?
        .collect::<Result<Vec<String>, _>>()?;
    Ok(ids)
}

impl Store {
    fn map_ids_of(&self, session_id: &str) -> CoreResult<Vec<String>> {
        let mut stmt = self
            .conn()
            .prepare("SELECT id FROM match_map WHERE session_id = ?1 ORDER BY map_no")?;
        let ids = stmt
            .query_map(params![session_id], |r| r.get(0))?
            .collect::<Result<Vec<String>, _>>()?;
        Ok(ids)
    }

    pub fn map_impact(&self, map_id: &str) -> CoreResult<MapImpact> {
        let exists: bool = self
            .conn()
            .query_row(
                "SELECT 1 FROM match_map WHERE id = ?1",
                params![map_id],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if !exists {
            return Err(CoreError::NotFound { entity: "map" });
        }
        Ok(MapImpact {
            rounds: self.conn().query_row(
                "SELECT COUNT(*) FROM match_round WHERE map_id = ?1",
                params![map_id],
                |r| r.get(0),
            )?,
            scoreboard_rows: self.conn().query_row(
                "SELECT COUNT(*) FROM player_map_stat WHERE map_id = ?1",
                params![map_id],
                |r| r.get(0),
            )?,
            attempts: self.conn().query_row(
                "SELECT COUNT(*) FROM strategy_attempt WHERE map_id = ?1",
                params![map_id],
                |r| r.get(0),
            )?,
        })
    }

    pub fn session_impact(&self, session_id: &str) -> CoreResult<SessionImpact> {
        let exists: bool = self
            .conn()
            .query_row(
                "SELECT 1 FROM match_session WHERE id = ?1",
                params![session_id],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if !exists {
            return Err(CoreError::NotFound {
                entity: "match session",
            });
        }
        let mut impact = SessionImpact {
            maps: 0,
            rounds: 0,
            scoreboard_rows: 0,
            attempts: 0,
            film_links: 0,
        };
        for map_id in self.map_ids_of(session_id)? {
            let m = self.map_impact(&map_id)?;
            impact.maps += 1;
            impact.rounds += m.rounds;
            impact.scoreboard_rows += m.scoreboard_rows;
            impact.attempts += m.attempts;
            impact.film_links += self.conn().query_row(
                "SELECT COUNT(*) FROM film_map WHERE match_map_id = ?1",
                params![map_id],
                |r| r.get::<_, i64>(0),
            )?;
        }
        Ok(impact)
    }

    /// Edits a session's name, opponent, kind and date. The team tag is not changed here.
    pub fn update_session(
        &mut self,
        session_id: &str,
        name: &str,
        opponent: &str,
        kind: SessionKind,
        played_on: &str,
    ) -> CoreResult<()> {
        let name = validate_name("name", name)?;
        let opponent = opponent.trim().to_owned();
        let played_on = validate_date("playedOn", played_on)?;
        let changed = self.conn().execute(
            "UPDATE match_session SET name = ?2, opponent = ?3, kind = ?4, played_on = ?5 WHERE id = ?1",
            params![session_id, name, opponent, kind.as_db_str(), played_on],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound {
                entity: "match session",
            });
        }
        Ok(())
    }

    /// Deletes a session with its maps, rounds, round history and strategy attempts. The
    /// caller shows `session_impact` first; scoreboard rows are removed with the maps.
    pub fn delete_session(&mut self, session_id: &str) -> CoreResult<()> {
        self.session_impact(session_id)?;
        let tx = self.conn_mut().transaction()?;
        let maps = ids_where(
            &tx,
            "SELECT id FROM match_map WHERE session_id = ?1",
            params![session_id],
        )?;
        for map_id in &maps {
            clear_map_scoreboard(&tx, map_id)?;
        }
        tx.execute(
            "DELETE FROM match_session WHERE id = ?1",
            params![session_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Renames a map (for example a map name typed wrong).
    pub fn update_map(&mut self, map_id: &str, map_name: &str) -> CoreResult<()> {
        let map_name = validate_name("mapName", map_name)?;
        let changed = self.conn().execute(
            "UPDATE match_map SET map_name = ?2 WHERE id = ?1",
            params![map_id, map_name],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound { entity: "map" });
        }
        Ok(())
    }

    /// Deletes one map with its rounds, history and scoreboard, then closes the gap in map
    /// numbers so the remaining maps stay 1, 2, 3.
    pub fn delete_map(&mut self, map_id: &str) -> CoreResult<()> {
        self.map_impact(map_id)?;
        let tx = self.conn_mut().transaction()?;
        let (session_id, map_no): (String, i64) = tx.query_row(
            "SELECT session_id, map_no FROM match_map WHERE id = ?1",
            params![map_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        clear_map_scoreboard(&tx, map_id)?;
        tx.execute("DELETE FROM match_map WHERE id = ?1", params![map_id])?;
        let later = ids_where(
            &tx,
            "SELECT id FROM match_map WHERE session_id = ?1 AND map_no > ?2 ORDER BY map_no",
            params![session_id, map_no],
        )?;
        // Ascending order, one step each: every target number is free when it is written.
        for id in &later {
            tx.execute(
                "UPDATE match_map SET map_no = map_no - 1 WHERE id = ?1",
                params![id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}
