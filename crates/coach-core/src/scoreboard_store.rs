//! Scoreboard commit, slice 3. One transaction per paste: either every change lands with its batch
//! record, or nothing does. Identical content is refused as already imported. A value the coach
//! corrected by hand is never replaced silently; the conflict is returned and nothing is written
//! unless the caller accepts the replacement.

use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use crate::error::{CoreError, CoreResult};
use crate::ids::new_opaque_id;
use crate::scoreboard::ScoreLine;
use crate::storage::Store;

/// A validated line with the roster player it was matched to.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedLine {
    pub player_id: String,
    pub line: ScoreLine,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Stats {
    kills: Option<i64>,
    deaths: Option<i64>,
    assists: Option<i64>,
    rounds_played: Option<i64>,
    damage: Option<i64>,
    combat_score: Option<i64>,
    kast_rounds: Option<i64>,
    first_kills: Option<i64>,
    first_deaths: Option<i64>,
    kast_fraction: Option<f64>,
}

const FIELD_NAMES: [&str; 10] = [
    "kills",
    "deaths",
    "assists",
    "roundsPlayed",
    "damage",
    "combatScore",
    "kastRounds",
    "firstKills",
    "firstDeaths",
    "kastPercent",
];

impl Stats {
    const EMPTY: Stats = Stats {
        kills: None,
        deaths: None,
        assists: None,
        rounds_played: None,
        damage: None,
        combat_score: None,
        kast_rounds: None,
        first_kills: None,
        first_deaths: None,
        kast_fraction: None,
    };

    fn of(l: &ScoreLine) -> Self {
        Self {
            kills: l.kills,
            deaths: l.deaths,
            assists: l.assists,
            rounds_played: l.rounds_played,
            damage: l.damage,
            combat_score: l.combat_score,
            kast_rounds: l.kast_rounds,
            first_kills: l.first_kills,
            first_deaths: l.first_deaths,
            kast_fraction: l.kast_fraction,
        }
    }

    fn values(&self) -> [Option<String>; 10] {
        [
            self.kills.map(|v| v.to_string()),
            self.deaths.map(|v| v.to_string()),
            self.assists.map(|v| v.to_string()),
            self.rounds_played.map(|v| v.to_string()),
            self.damage.map(|v| v.to_string()),
            self.combat_score.map(|v| v.to_string()),
            self.kast_rounds.map(|v| v.to_string()),
            self.first_kills.map(|v| v.to_string()),
            self.first_deaths.map(|v| v.to_string()),
            self.kast_fraction.map(|v| format!("{:.2}%", v * 100.0)),
        ]
    }

    /// Incoming values that are known, and differ from the current row. Unknown incoming values
    /// never overwrite a known value.
    fn changed_by(&self, incoming: &Stats) -> Vec<usize> {
        let mut out = Vec::new();
        let cmp_i = |cur: Option<i64>, inc: Option<i64>| inc.is_some() && inc != cur;
        if cmp_i(self.kills, incoming.kills) {
            out.push(0);
        }
        if cmp_i(self.deaths, incoming.deaths) {
            out.push(1);
        }
        if cmp_i(self.assists, incoming.assists) {
            out.push(2);
        }
        if cmp_i(self.rounds_played, incoming.rounds_played) {
            out.push(3);
        }
        if cmp_i(self.damage, incoming.damage) {
            out.push(4);
        }
        if cmp_i(self.combat_score, incoming.combat_score) {
            out.push(5);
        }
        if cmp_i(self.kast_rounds, incoming.kast_rounds) {
            out.push(6);
        }
        if cmp_i(self.first_kills, incoming.first_kills) {
            out.push(7);
        }
        if cmp_i(self.first_deaths, incoming.first_deaths) {
            out.push(8);
        }
        if incoming.kast_fraction.is_some() && incoming.kast_fraction != self.kast_fraction {
            out.push(9);
        }
        out
    }

    /// Applies only the known incoming values.
    fn merged_with(&self, incoming: &Stats) -> Stats {
        Stats {
            kills: incoming.kills.or(self.kills),
            deaths: incoming.deaths.or(self.deaths),
            assists: incoming.assists.or(self.assists),
            rounds_played: incoming.rounds_played.or(self.rounds_played),
            damage: incoming.damage.or(self.damage),
            combat_score: incoming.combat_score.or(self.combat_score),
            kast_rounds: incoming.kast_rounds.or(self.kast_rounds),
            first_kills: incoming.first_kills.or(self.first_kills),
            first_deaths: incoming.first_deaths.or(self.first_deaths),
            kast_fraction: incoming.kast_fraction.or(self.kast_fraction),
        }
    }
}

/// A value the coach corrected by hand that this paste would change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    pub player_id: String,
    pub field: String,
    pub current: Option<String>,
    pub incoming: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitReport {
    /// None when nothing was written: already imported, nothing changed, or conflicts to review.
    pub batch_id: Option<String>,
    pub already_imported: bool,
    pub added: usize,
    pub updated: usize,
    pub unchanged: usize,
    pub conflicts: Vec<Conflict>,
}

/// FNV-1a, 64 bit. Stable across runs and builds, so the same paste always gets the same hash.
fn fnv1a(text: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Canonical content of a batch: players in id order, each field written out, unknowns as "-".
fn content_hash(lines: &[ResolvedLine]) -> String {
    let mut rows: Vec<String> = lines
        .iter()
        .map(|r| {
            let s = Stats::of(&r.line);
            let vals: Vec<String> = s
                .values()
                .iter()
                .map(|v| v.clone().unwrap_or_else(|| "-".into()))
                .collect();
            format!("{}|{}", r.player_id, vals.join("|"))
        })
        .collect();
    rows.sort();
    fnv1a(&rows.join("\n"))
}

fn read_stats(row: &rusqlite::Row<'_>, offset: usize) -> rusqlite::Result<Stats> {
    Ok(Stats {
        kills: row.get(offset)?,
        deaths: row.get(offset + 1)?,
        assists: row.get(offset + 2)?,
        rounds_played: row.get(offset + 3)?,
        damage: row.get(offset + 4)?,
        combat_score: row.get(offset + 5)?,
        kast_rounds: row.get(offset + 6)?,
        first_kills: row.get(offset + 7)?,
        first_deaths: row.get(offset + 8)?,
        kast_fraction: row.get(offset + 9)?,
    })
}

/// Kills, deaths and whether a coach corrected the row by hand.
pub type StatRow = (Option<i64>, Option<i64>, bool);

impl Store {
    /// Commits a validated paste for one map, atomically. See the module notes for the rules.
    pub fn commit_scoreboard(
        &mut self,
        map_id: &str,
        source: &str,
        lines: &[ResolvedLine],
        accept_replacing_manual: bool,
        now_ms: i64,
    ) -> CoreResult<CommitReport> {
        if source.is_empty() || source.len() > 64 {
            return Err(CoreError::Validation {
                field: "source",
                reason: "source must be 1 to 64 characters".into(),
            });
        }
        if lines.is_empty() {
            return Err(CoreError::Validation {
                field: "lines",
                reason: "nothing to import".into(),
            });
        }
        let mut seen = std::collections::HashSet::new();
        for l in lines {
            if !seen.insert(l.player_id.as_str()) {
                return Err(CoreError::Validation {
                    field: "lines",
                    reason: "a player appears twice in this batch".into(),
                });
            }
        }
        let hash = content_hash(lines);
        let tx = self.conn_mut().transaction()?;

        let exists: bool = tx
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
        let already: bool = tx
            .query_row(
                "SELECT 1 FROM scoreboard_batch WHERE map_id = ?1 AND content_hash = ?2 AND undone_at_ms IS NULL",
                params![map_id, hash],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if already {
            return Ok(CommitReport {
                batch_id: None,
                already_imported: true,
                added: 0,
                updated: 0,
                unchanged: lines.len(),
                conflicts: vec![],
            });
        }

        let mut plan: Vec<(String, Option<Stats>, Stats, bool)> = Vec::new(); // (player, current, incoming, is_new)
        let mut conflicts = Vec::new();
        let (mut added, mut updated, mut unchanged) = (0usize, 0usize, 0usize);
        for l in lines {
            let player_ok: bool = tx
                .query_row(
                    "SELECT 1 FROM player WHERE id = ?1",
                    params![l.player_id],
                    |_| Ok(()),
                )
                .optional()?
                .is_some();
            if !player_ok {
                return Err(CoreError::NotFound { entity: "player" });
            }
            let incoming = Stats::of(&l.line);
            let current = tx
                .query_row(
                    "SELECT kills, deaths, assists, rounds_played, damage, combat_score, kast_rounds, first_kills, first_deaths, kast_fraction, manual
                     FROM player_map_stat WHERE map_id = ?1 AND player_id = ?2",
                    params![map_id, l.player_id],
                    |r| Ok((read_stats(r, 0)?, r.get::<_, i64>(10)?)),
                )
                .optional()?;
            match current {
                None => {
                    added += 1;
                    plan.push((l.player_id.clone(), None, incoming, true));
                }
                Some((cur, manual)) => {
                    let changed = cur.changed_by(&incoming);
                    if changed.is_empty() {
                        unchanged += 1;
                        continue;
                    }
                    if manual == 1 {
                        for idx in &changed {
                            conflicts.push(Conflict {
                                player_id: l.player_id.clone(),
                                field: FIELD_NAMES[*idx].into(),
                                current: cur.values()[*idx].clone(),
                                incoming: incoming.values()[*idx].clone().unwrap_or_default(),
                            });
                        }
                    }
                    updated += 1;
                    plan.push((l.player_id.clone(), Some(cur), incoming, false));
                }
            }
        }

        if !conflicts.is_empty() && !accept_replacing_manual {
            // Nothing is written. The coach reviews the conflicts and commits again with consent.
            return Ok(CommitReport {
                batch_id: None,
                already_imported: false,
                added: 0,
                updated: 0,
                unchanged,
                conflicts,
            });
        }
        if added + updated == 0 {
            return Ok(CommitReport {
                batch_id: None,
                already_imported: false,
                added: 0,
                updated: 0,
                unchanged,
                conflicts: vec![],
            });
        }

        let batch_id = new_opaque_id("sbb");
        tx.execute(
            "INSERT INTO scoreboard_batch (id, map_id, source, content_hash, imported_at_ms) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![batch_id, map_id, source, hash, now_ms],
        )?;
        for (player_id, cur, incoming, is_new) in plan {
            let merged = match cur {
                Some(c) => c.merged_with(&incoming),
                None => incoming,
            };
            let prior = tx
                .query_row(
                    "SELECT source, batch_id, manual, revision FROM player_map_stat WHERE map_id = ?1 AND player_id = ?2",
                    params![map_id, player_id],
                    |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?)),
                )
                .optional()?;
            let before = cur.unwrap_or(Stats::EMPTY);
            tx.execute(
                "INSERT INTO scoreboard_change (batch_id, map_id, player_id, was_new,
                    prior_kills, prior_deaths, prior_assists, prior_rounds_played, prior_damage, prior_combat_score,
                    prior_kast_rounds, prior_first_kills, prior_first_deaths, prior_kast_fraction,
                    prior_source, prior_batch_id, prior_manual, prior_revision, written_revision)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)",
                params![batch_id, map_id, player_id, i64::from(is_new),
                    before.kills, before.deaths, before.assists, before.rounds_played, before.damage, before.combat_score,
                    before.kast_rounds, before.first_kills, before.first_deaths, before.kast_fraction,
                    prior.as_ref().map(|p| p.0.clone()), prior.as_ref().and_then(|p| p.1.clone()),
                    prior.as_ref().map(|p| p.2), prior.as_ref().map(|p| p.3),
                    if is_new { 1 } else { (prior.as_ref().map(|p| p.3).unwrap_or(0)) + 1 }],
            )?;
            if is_new {
                tx.execute(
                    "INSERT INTO player_map_stat (map_id, player_id, kills, deaths, assists, rounds_played, damage, combat_score,
                        kast_rounds, first_kills, first_deaths, kast_fraction, source, batch_id, manual, revision, updated_at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, 0, 1, ?15)",
                    params![map_id, player_id, merged.kills, merged.deaths, merged.assists, merged.rounds_played, merged.damage,
                        merged.combat_score, merged.kast_rounds, merged.first_kills, merged.first_deaths, merged.kast_fraction,
                        source, batch_id, now_ms],
                )?;
            } else {
                // Replacing a hand-corrected value here is only reached with the coach's consent.
                tx.execute(
                    "UPDATE player_map_stat SET kills = ?3, deaths = ?4, assists = ?5, rounds_played = ?6, damage = ?7, combat_score = ?8,
                        kast_rounds = ?9, first_kills = ?10, first_deaths = ?11, kast_fraction = ?12, source = ?13, batch_id = ?14,
                        manual = 0, revision = revision + 1, updated_at_ms = ?15
                     WHERE map_id = ?1 AND player_id = ?2",
                    params![map_id, player_id, merged.kills, merged.deaths, merged.assists, merged.rounds_played, merged.damage,
                        merged.combat_score, merged.kast_rounds, merged.first_kills, merged.first_deaths, merged.kast_fraction,
                        source, batch_id, now_ms],
                )?;
            }
        }
        tx.commit()?;
        Ok(CommitReport {
            batch_id: Some(batch_id),
            already_imported: false,
            added,
            updated,
            unchanged,
            conflicts,
        })
    }

    /// The coach's own correction for one player on one map. It is kept as manual, so a later
    /// import shows a conflict instead of replacing it.
    pub fn save_manual_stats(
        &mut self,
        map_id: &str,
        player_id: &str,
        line: &ScoreLine,
        now_ms: i64,
    ) -> CoreResult<()> {
        let s = Stats::of(line);
        let changed = self.conn().execute(
            "INSERT INTO player_map_stat (map_id, player_id, kills, deaths, assists, rounds_played, damage, combat_score,
                kast_rounds, first_kills, first_deaths, kast_fraction, source, batch_id, manual, revision, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 'manual', NULL, 1, 1, ?13)
             ON CONFLICT(map_id, player_id) DO UPDATE SET kills = excluded.kills, deaths = excluded.deaths,
                assists = excluded.assists, rounds_played = excluded.rounds_played, damage = excluded.damage,
                combat_score = excluded.combat_score, kast_rounds = excluded.kast_rounds, first_kills = excluded.first_kills,
                first_deaths = excluded.first_deaths, kast_fraction = excluded.kast_fraction, source = 'manual',
                batch_id = NULL, manual = 1, revision = player_map_stat.revision + 1, updated_at_ms = excluded.updated_at_ms",
            params![map_id, player_id, s.kills, s.deaths, s.assists, s.rounds_played, s.damage, s.combat_score,
                s.kast_rounds, s.first_kills, s.first_deaths, s.kast_fraction, now_ms],
        )?;
        debug_assert!(changed > 0);
        Ok(())
    }

    /// The stored stat row for one player on one map, for checks and display: (kills, deaths, manual).
    pub fn stat_row(&self, map_id: &str, player_id: &str) -> CoreResult<Option<StatRow>> {
        Ok(self
            .conn()
            .query_row(
                "SELECT kills, deaths, manual FROM player_map_stat WHERE map_id = ?1 AND player_id = ?2",
                params![map_id, player_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? == 1)),
            )
            .optional()?)
    }

    /// Undoes a batch. A row still exactly as this batch left it is restored to its prior state, or
    /// removed if the batch created it. A row changed since, by a later batch or a manual edit, is
    /// left alone and counted as kept, so later work is never destroyed. Returns (restored, kept).
    pub fn undo_scoreboard_batch(
        &mut self,
        batch_id: &str,
        now_ms: i64,
    ) -> CoreResult<(usize, usize)> {
        let tx = self.conn_mut().transaction()?;
        let undone: Option<Option<i64>> = tx
            .query_row(
                "SELECT undone_at_ms FROM scoreboard_batch WHERE id = ?1",
                params![batch_id],
                |r| r.get(0),
            )
            .optional()?;
        match undone {
            None => return Err(CoreError::NotFound { entity: "batch" }),
            Some(Some(_)) => {
                return Err(CoreError::Validation {
                    field: "batch",
                    reason: "this batch was already undone".into(),
                });
            }
            Some(None) => {}
        }
        let changes: Vec<ChangeRow> = {
            let mut stmt = tx.prepare(
                "SELECT map_id, player_id, was_new, written_revision,
                    prior_kills, prior_deaths, prior_assists, prior_rounds_played, prior_damage, prior_combat_score,
                    prior_kast_rounds, prior_first_kills, prior_first_deaths, prior_kast_fraction,
                    prior_source, prior_batch_id, prior_manual, prior_revision
                 FROM scoreboard_change WHERE batch_id = ?1",
            )?;
            stmt.query_map(params![batch_id], |r| {
                Ok(ChangeRow {
                    map_id: r.get(0)?,
                    player_id: r.get(1)?,
                    was_new: r.get::<_, i64>(2)? == 1,
                    written_revision: r.get(3)?,
                    prior: Stats {
                        kills: r.get(4)?,
                        deaths: r.get(5)?,
                        assists: r.get(6)?,
                        rounds_played: r.get(7)?,
                        damage: r.get(8)?,
                        combat_score: r.get(9)?,
                        kast_rounds: r.get(10)?,
                        first_kills: r.get(11)?,
                        first_deaths: r.get(12)?,
                        kast_fraction: r.get(13)?,
                    },
                    prior_source: r.get(14)?,
                    prior_batch_id: r.get(15)?,
                    prior_manual: r.get::<_, Option<i64>>(16)?.unwrap_or(0),
                    prior_revision: r.get::<_, Option<i64>>(17)?.unwrap_or(1),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?
        };
        let (mut restored, mut kept) = (0usize, 0usize);
        for c in changes {
            let current: Option<(i64, Option<String>)> = tx
                .query_row(
                    "SELECT revision, batch_id FROM player_map_stat WHERE map_id = ?1 AND player_id = ?2",
                    params![c.map_id, c.player_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let untouched = matches!(&current, Some((rev, b)) if *rev == c.written_revision && b.as_deref() == Some(batch_id));
            if !untouched {
                kept += 1;
                continue;
            }
            if c.was_new {
                tx.execute(
                    "DELETE FROM player_map_stat WHERE map_id = ?1 AND player_id = ?2",
                    params![c.map_id, c.player_id],
                )?;
            } else {
                let p = c.prior;
                tx.execute(
                    "UPDATE player_map_stat SET kills = ?3, deaths = ?4, assists = ?5, rounds_played = ?6, damage = ?7, combat_score = ?8,
                        kast_rounds = ?9, first_kills = ?10, first_deaths = ?11, kast_fraction = ?12, source = ?13, batch_id = ?14,
                        manual = ?15, revision = ?16, updated_at_ms = ?17
                     WHERE map_id = ?1 AND player_id = ?2",
                    params![
                        c.map_id, c.player_id, p.kills, p.deaths, p.assists, p.rounds_played, p.damage, p.combat_score,
                        p.kast_rounds, p.first_kills, p.first_deaths, p.kast_fraction,
                        c.prior_source, c.prior_batch_id, c.prior_manual, c.prior_revision + 1, now_ms
                    ],
                )?;
            }
            restored += 1;
        }
        tx.execute(
            "UPDATE scoreboard_batch SET undone_at_ms = ?2 WHERE id = ?1",
            params![batch_id, now_ms],
        )?;
        tx.commit()?;
        Ok((restored, kept))
    }
}

/// One row of a batch's change log, as the batch left it and as it was before.
struct ChangeRow {
    map_id: String,
    player_id: String,
    was_new: bool,
    written_revision: i64,
    prior: Stats,
    prior_source: Option<String>,
    prior_batch_id: Option<String>,
    prior_manual: i64,
    prior_revision: i64,
}

/// One stored player line for a map, for display.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatView {
    pub player_id: String,
    pub player: String,
    pub kills: Option<i64>,
    pub deaths: Option<i64>,
    pub assists: Option<i64>,
    pub rounds_played: Option<i64>,
    pub damage: Option<i64>,
    pub combat_score: Option<i64>,
    pub kast_fraction: Option<f64>,
    pub source: String,
    pub manual: bool,
}

/// A live (not undone) batch for a map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchRow {
    pub id: String,
    pub source: String,
    pub imported_at_ms: i64,
}

impl Store {
    pub fn map_stats(&self, map_id: &str) -> CoreResult<Vec<StatView>> {
        let mut stmt = self.conn().prepare(
            "SELECT s.player_id, p.display_name, s.kills, s.deaths, s.assists, s.rounds_played, s.damage, s.combat_score,
                s.kast_fraction, s.source, s.manual
             FROM player_map_stat s JOIN player p ON p.id = s.player_id
             WHERE s.map_id = ?1 ORDER BY p.display_name",
        )?;
        let rows = stmt
            .query_map(params![map_id], |r| {
                Ok(StatView {
                    player_id: r.get(0)?,
                    player: r.get(1)?,
                    kills: r.get(2)?,
                    deaths: r.get(3)?,
                    assists: r.get(4)?,
                    rounds_played: r.get(5)?,
                    damage: r.get(6)?,
                    combat_score: r.get(7)?,
                    kast_fraction: r.get(8)?,
                    source: r.get(9)?,
                    manual: r.get::<_, i64>(10)? == 1,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn live_batches(&self, map_id: &str) -> CoreResult<Vec<BatchRow>> {
        let mut stmt = self.conn().prepare(
            "SELECT id, source, imported_at_ms FROM scoreboard_batch WHERE map_id = ?1 AND undone_at_ms IS NULL ORDER BY imported_at_ms DESC, id",
        )?;
        let rows = stmt
            .query_map(params![map_id], |r| {
                Ok(BatchRow {
                    id: r.get(0)?,
                    source: r.get(1)?,
                    imported_at_ms: r.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }
}

/// Removes every scoreboard row, import batch and change record for one map. Called inside the
/// caller's transaction. Used by a whole-map clear and by deleting the map itself.
pub(crate) fn clear_scoreboard_rows(
    tx: &rusqlite::Transaction<'_>,
    map_id: &str,
) -> CoreResult<()> {
    tx.execute(
        "DELETE FROM scoreboard_change WHERE map_id = ?1",
        rusqlite::params![map_id],
    )?;
    tx.execute(
        "DELETE FROM player_map_stat WHERE map_id = ?1",
        rusqlite::params![map_id],
    )?;
    tx.execute(
        "DELETE FROM scoreboard_batch WHERE map_id = ?1",
        rusqlite::params![map_id],
    )?;
    Ok(())
}

impl Store {
    /// Deletes one player's row for one map. The player and their other maps stay. Undoing an
    /// earlier import can still restore this row, as undo always restores what it replaced.
    pub fn delete_scoreboard_row(&mut self, map_id: &str, player_id: &str) -> CoreResult<()> {
        let changed = self.conn().execute(
            "DELETE FROM player_map_stat WHERE map_id = ?1 AND player_id = ?2",
            rusqlite::params![map_id, player_id],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound {
                entity: "scoreboard row",
            });
        }
        Ok(())
    }

    /// Clears one map's whole scoreboard, so it can be imported again from scratch. The map,
    /// its rounds and its overtime history stay.
    pub fn clear_map_scoreboard(&mut self, map_id: &str) -> CoreResult<()> {
        let tx = self.conn_mut().transaction()?;
        clear_scoreboard_rows(&tx, map_id)?;
        tx.commit()?;
        Ok(())
    }
}
