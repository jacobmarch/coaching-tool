//! Analytics over recorded facts (brief section 7).
//!
//! The formulas are pure functions over fact rows, so the golden fixtures can be checked without
//! SQLite. The `Store` loaders at the bottom turn stored rows into facts under an
//! `AnalyticsFilter`. Every ratio keeps its numerator and denominator, and its value is `None`
//! when the denominator is zero, which the UI shows as an em dash. Values stay unrounded until
//! they are displayed, so an average is never built from rounded parts.

use std::collections::BTreeMap;

use rusqlite::named_params;
use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};
use crate::matches::Outcome;
use crate::storage::Store;

/// A count over a count. The value is `None` when nothing is eligible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ratio {
    pub numerator: u32,
    pub denominator: u32,
}

impl Ratio {
    pub fn new(numerator: u32, denominator: u32) -> Self {
        Self {
            numerator,
            denominator,
        }
    }

    pub fn value(self) -> Option<f64> {
        (self.denominator > 0).then(|| f64::from(self.numerator) / f64::from(self.denominator))
    }
}

/// A recorded review flag. `Unknown` and an unrecorded field both mean the coach has not decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flag {
    Yes,
    No,
    Unknown,
}

impl Flag {
    pub fn from_db(raw: Option<&str>) -> Self {
        match raw {
            Some("yes") => Self::Yes,
            Some("no") => Self::No,
            _ => Self::Unknown,
        }
    }
}

/// One primary attempt joined to its round. `outcome` is `None` until the round is recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttemptFact {
    pub attempt_id: String,
    pub outcome: Option<Outcome>,
    pub hero_ours: Flag,
    pub hero_theirs: Flag,
    pub execution_mistake: bool,
    /// True when the coach recorded any review field for the round.
    pub reviewed: bool,
    pub objective_achieved: Option<bool>,
}

impl AttemptFact {
    /// A hero play on either side flags the record. Overlapping flags are counted once.
    pub fn is_flagged(&self) -> bool {
        self.hero_ours == Flag::Yes || self.hero_theirs == Flag::Yes
    }
}

/// Raw W/L, a parallel view that excludes flagged records, and mistake counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WinLossReport {
    /// Primary attempts whose round has a recorded outcome.
    pub completed: u32,
    /// Primary attempts whose round has no outcome yet. These are in no rate.
    pub unfinished: u32,
    pub wins: u32,
    pub losses: u32,
    /// All valid outcomes, unchanged by any tag, secondary call or note.
    pub raw_win_rate: Ratio,
    /// Completed attempts with a hero flag. Counted once each.
    pub flagged: u32,
    /// The parallel view: completed attempts without any hero flag.
    pub kept_win_rate: Ratio,
    pub flagged_wins: u32,
    pub flagged_losses: u32,
    /// Share of wins that were friendly hero plays.
    pub friendly_hero_share_of_wins: Ratio,
    pub execution_mistakes: u32,
    pub execution_mistakes_in_losses: u32,
    /// Completed attempts with no review recorded.
    pub unreviewed: u32,
    pub objective_success: Ratio,
}

pub fn win_loss(attempts: &[AttemptFact]) -> WinLossReport {
    let mut r = WinLossReport {
        completed: 0,
        unfinished: 0,
        wins: 0,
        losses: 0,
        raw_win_rate: Ratio::new(0, 0),
        flagged: 0,
        kept_win_rate: Ratio::new(0, 0),
        flagged_wins: 0,
        flagged_losses: 0,
        friendly_hero_share_of_wins: Ratio::new(0, 0),
        execution_mistakes: 0,
        execution_mistakes_in_losses: 0,
        unreviewed: 0,
        objective_success: Ratio::new(0, 0),
    };
    let mut kept_wins = 0_u32;
    let mut kept_total = 0_u32;
    let mut friendly_wins = 0_u32;
    let mut objective_yes = 0_u32;
    let mut objective_known = 0_u32;

    for a in attempts {
        let Some(outcome) = a.outcome else {
            r.unfinished += 1;
            continue;
        };
        r.completed += 1;
        let won = outcome == Outcome::Win;
        if won {
            r.wins += 1;
        } else {
            r.losses += 1;
        }
        let flagged = a.is_flagged();
        if flagged {
            r.flagged += 1;
            if won {
                r.flagged_wins += 1;
            } else {
                r.flagged_losses += 1;
            }
        } else {
            kept_total += 1;
            if won {
                kept_wins += 1;
            }
        }
        if won && a.hero_ours == Flag::Yes {
            friendly_wins += 1;
        }
        if a.execution_mistake {
            r.execution_mistakes += 1;
            if !won {
                r.execution_mistakes_in_losses += 1;
            }
        }
        if !a.reviewed {
            r.unreviewed += 1;
        }
        if let Some(done) = a.objective_achieved {
            objective_known += 1;
            if done {
                objective_yes += 1;
            }
        }
    }

    r.raw_win_rate = Ratio::new(r.wins, r.completed);
    r.kept_win_rate = Ratio::new(kept_wins, kept_total);
    r.friendly_hero_share_of_wins = Ratio::new(friendly_wins, r.wins);
    r.objective_success = Ratio::new(objective_yes, objective_known);
    r
}

/// One map's damage for ADR. `damage` is the raw total; `rounds_played` is the map's round count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DamageFact {
    pub rounds_played: Option<i64>,
    pub damage: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdrReport {
    /// Rounds in the denominator: every map with a round count, known zeros included.
    pub rounds_in_scope: u32,
    /// Rounds on maps whose damage is recorded.
    pub rounds_with_damage: u32,
    pub total_damage: i64,
    /// Damage over rounds with damage recorded. Unrounded.
    pub adr: Option<f64>,
    pub coverage: Ratio,
    /// Maps with no round count. They are outside the denominator and listed separately.
    pub maps_without_rounds: u32,
    /// Maps with a negative round count or damage. They are skipped and reported.
    pub maps_invalid: u32,
}

pub fn adr(maps: &[DamageFact]) -> AdrReport {
    let mut rounds_in_scope = 0_u32;
    let mut rounds_with_damage = 0_u32;
    let mut total_damage = 0_i64;
    let mut maps_without_rounds = 0_u32;
    let mut maps_invalid = 0_u32;

    for m in maps {
        let Some(rounds) = m.rounds_played else {
            maps_without_rounds += 1;
            continue;
        };
        if rounds < 0 || m.damage.is_some_and(|d| d < 0) {
            maps_invalid += 1;
            continue;
        }
        let rounds = u32::try_from(rounds).unwrap_or(u32::MAX);
        rounds_in_scope = rounds_in_scope.saturating_add(rounds);
        if let Some(damage) = m.damage {
            rounds_with_damage = rounds_with_damage.saturating_add(rounds);
            total_damage = total_damage.saturating_add(damage);
        }
    }

    AdrReport {
        rounds_in_scope,
        rounds_with_damage,
        total_damage,
        adr: (rounds_with_damage > 0).then(|| total_damage as f64 / f64::from(rounds_with_damage)),
        coverage: Ratio::new(rounds_with_damage, rounds_in_scope),
        maps_without_rounds,
        maps_invalid,
    }
}

/// Kills per death. `None` with no deaths, shown as an em dash.
pub fn kd(kills: i64, deaths: i64) -> Option<f64> {
    if deaths > 0 {
        Some(kills as f64 / deaths as f64)
    } else {
        None
    }
}

/// (kills + assists) / deaths. `None` with no deaths, and `None` when assists are not recorded:
/// an unknown assist count is never treated as zero.
pub fn kda(kills: i64, assists: Option<i64>, deaths: i64) -> Option<f64> {
    let assists = assists?;
    (deaths > 0).then(|| (kills + assists) as f64 / deaths as f64)
}

/// FK / (FK + FD). `None` when there were no opening duels.
pub fn opening_success(first_kills: i64, first_deaths: i64) -> Option<f64> {
    let total = first_kills + first_deaths;
    if total > 0 {
        Some(first_kills as f64 / total as f64)
    } else {
        None
    }
}

/// Sample standard deviation (n - 1). Needs at least two values.
pub fn sample_std_dev(values: &[f64]) -> Option<f64> {
    if values.len() < 2 {
        return None;
    }
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0);
    Some(variance.sqrt())
}

/// Filters from the analytics screen. Dates are `YYYY-MM-DD`. `last_maps` is a rolling window over
/// the maps that match the map, kind and date filters, newest first with a stable tie-breaker.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsFilter {
    pub strategy_id: Option<String>,
    /// `Some` restricts to one published version. `None` combines every version.
    pub version_id: Option<String>,
    pub map_name: Option<String>,
    pub match_kind: Option<String>,
    pub played_from: Option<String>,
    pub played_to: Option<String>,
    pub last_maps: Option<i64>,
    pub player_id: Option<String>,
}

impl AnalyticsFilter {
    pub fn validate(&self) -> CoreResult<()> {
        let kind_ok = |k: &str| matches!(k, "official" | "scrim" | "ranked" | "other");
        if self.match_kind.as_deref().is_some_and(|k| !kind_ok(k)) {
            return Err(CoreError::Validation {
                field: "matchKind",
                reason: "must be official, scrim, ranked or other".into(),
            });
        }
        for (field, value) in [
            ("playedFrom", &self.played_from),
            ("playedTo", &self.played_to),
        ] {
            if value.as_deref().is_some_and(|d| !is_date(d)) {
                return Err(CoreError::Validation {
                    field,
                    reason: "must be a date as YYYY-MM-DD".into(),
                });
            }
        }
        if self.last_maps.is_some_and(|n| !(1..=500).contains(&n)) {
            return Err(CoreError::Validation {
                field: "lastMaps",
                reason: "must be between 1 and 500".into(),
            });
        }
        Ok(())
    }
}

fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

/// The rolling window CTE. Dates compare as text, which is exact for `YYYY-MM-DD`.
const SCOPE_CTE: &str = "
WITH scope AS (
    SELECT m.id AS map_id
    FROM match_map m
    JOIN match_session s ON s.id = m.session_id
    WHERE (:map_name IS NULL OR m.map_name = :map_name)
      AND (:match_kind IS NULL OR s.kind = :match_kind)
      AND (:played_from IS NULL OR s.played_on >= :played_from)
      AND (:played_to IS NULL OR s.played_on <= :played_to)
    ORDER BY s.played_on DESC, s.id DESC, m.map_no DESC
    LIMIT CASE WHEN :last_maps IS NULL THEN -1 ELSE :last_maps END
)";

impl Store {
    /// Primary attempts under the filter, each joined once to its round.
    pub fn attempt_facts(&self, f: &AnalyticsFilter) -> CoreResult<Vec<AttemptFact>> {
        f.validate()?;
        let sql = format!(
            "{SCOPE_CTE}
            SELECT a.id, r.outcome, r.hero_ours, r.hero_theirs, r.execution,
                   r.opening_duel, r.communication, r.mistake_tags, a.objective_achieved
            FROM strategy_attempt a
            LEFT JOIN scope sc ON sc.map_id = a.map_id
            LEFT JOIN match_round r ON r.map_id = a.map_id AND r.round_no = a.round_no
            WHERE a.kind = 'primary'
              AND (:strategy IS NULL OR a.strategy_id = :strategy)
              AND (:version IS NULL OR a.version_id = :version)
              -- An unassigned attempt has no map, so it is kept only when no map filter applies.
              AND (sc.map_id IS NOT NULL OR (a.map_id IS NULL AND :unscoped = 1))
            ORDER BY a.id"
        );
        let unscoped = f.map_name.is_none()
            && f.match_kind.is_none()
            && f.played_from.is_none()
            && f.played_to.is_none()
            && f.last_maps.is_none();
        let mut stmt = self.conn().prepare(&sql)?;
        let rows = stmt.query_map(
            named_params! {
                ":map_name": f.map_name,
                ":match_kind": f.match_kind,
                ":played_from": f.played_from,
                ":played_to": f.played_to,
                ":last_maps": f.last_maps,
                ":strategy": f.strategy_id,
                ":version": f.version_id,
                ":unscoped": i64::from(unscoped),
            },
            |row| {
                let outcome: Option<String> = row.get(1)?;
                let hero_ours: Option<String> = row.get(2)?;
                let hero_theirs: Option<String> = row.get(3)?;
                let execution: Option<String> = row.get(4)?;
                let objective: Option<i64> = row.get(8)?;
                // A review is any recorded review field. Unknown and empty mean not reviewed.
                let mut reviewed = false;
                for i in [2_usize, 3, 4, 5, 6] {
                    let v: Option<String> = row.get(i)?;
                    reviewed |= v.is_some_and(|v| v != "unknown");
                }
                let tags: Option<String> = row.get(7)?;
                reviewed |= tags.is_some_and(|t| !t.is_empty());
                Ok(AttemptFact {
                    attempt_id: row.get(0)?,
                    outcome: match outcome.as_deref() {
                        Some("win") => Some(Outcome::Win),
                        Some("loss") => Some(Outcome::Loss),
                        _ => None,
                    },
                    hero_ours: Flag::from_db(hero_ours.as_deref()),
                    hero_theirs: Flag::from_db(hero_theirs.as_deref()),
                    execution_mistake: execution.as_deref() == Some("mistake"),
                    reviewed,
                    objective_achieved: objective.map(|v| v == 1),
                })
            },
        )?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    /// Per-map damage and rounds for one player, or for every player when `player_id` is unset.
    pub fn damage_facts(&self, f: &AnalyticsFilter) -> CoreResult<Vec<DamageFact>> {
        f.validate()?;
        let sql = format!(
            "{SCOPE_CTE}
            SELECT p.rounds_played, p.damage
            FROM player_map_stat p
            JOIN scope sc ON sc.map_id = p.map_id
            WHERE (:player IS NULL OR p.player_id = :player)"
        );
        let mut stmt = self.conn().prepare(&sql)?;
        let rows = stmt.query_map(
            named_params! {
                ":map_name": f.map_name,
                ":match_kind": f.match_kind,
                ":played_from": f.played_from,
                ":played_to": f.played_to,
                ":last_maps": f.last_maps,
                ":player": f.player_id,
            },
            |row| {
                Ok(DamageFact {
                    rounds_played: row.get(0)?,
                    damage: row.get(1)?,
                })
            },
        )?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    /// Counts of completed primary attempts per recorded mistake tag, each attempt counted once.
    pub fn mistake_tag_counts(&self, f: &AnalyticsFilter) -> CoreResult<BTreeMap<String, u32>> {
        f.validate()?;
        let sql = format!(
            "{SCOPE_CTE}
            SELECT a.id, r.mistake_tags
            FROM strategy_attempt a
            JOIN scope sc ON sc.map_id = a.map_id
            JOIN match_round r ON r.map_id = a.map_id AND r.round_no = a.round_no
            WHERE a.kind = 'primary' AND r.outcome IS NOT NULL
              AND (:strategy IS NULL OR a.strategy_id = :strategy)
              AND (:version IS NULL OR a.version_id = :version)
              AND r.mistake_tags <> ''"
        );
        let mut stmt = self.conn().prepare(&sql)?;
        let rows = stmt.query_map(
            named_params! {
                ":map_name": f.map_name,
                ":match_kind": f.match_kind,
                ":played_from": f.played_from,
                ":played_to": f.played_to,
                ":last_maps": f.last_maps,
                ":strategy": f.strategy_id,
                ":version": f.version_id,
            },
            |row| row.get::<_, String>(1),
        )?;
        let mut counts = BTreeMap::new();
        for tags in rows {
            for tag in tags?.split(',').filter(|t| !t.is_empty()) {
                *counts.entry(tag.to_string()).or_insert(0) += 1;
            }
        }
        Ok(counts)
    }
}
