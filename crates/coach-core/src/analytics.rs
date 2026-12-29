//! Analytics over recorded facts (brief section 7).
//!
//! The formulas are pure functions over fact rows, so the golden fixtures can be checked without
//! SQLite. The `Store` loaders at the bottom turn stored rows into facts under an
//! `AnalyticsFilter`. Every ratio keeps its numerator and denominator, and its value is `None`
//! when the denominator is zero, which the UI shows as an em dash. Values stay unrounded until
//! they are displayed, so an average is never built from rounded parts.

use std::collections::BTreeMap;

use rusqlite::{ToSql, named_params, params};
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
    /// The published version the attempt used. None for an unversioned attempt.
    pub version_id: Option<String>,
    /// The map the attempt was on. None for an unassigned attempt.
    pub map_name: Option<String>,
    pub outcome: Option<Outcome>,
    pub hero_ours: Flag,
    pub hero_theirs: Flag,
    pub execution_mistake: bool,
    /// True when the coach recorded any review field for the round.
    pub reviewed: bool,
    pub objective_achieved: Option<bool>,
    /// The team the attempt's match was played for. None when there is no map or no team.
    pub team_id: Option<String>,
    pub team_name: Option<String>,
    /// The composition frozen into the attempt's published version. None when the version had none.
    pub composition_id: Option<String>,
    pub composition_name: Option<String>,
}

impl AttemptFact {
    /// A hero play on either side flags the record. Overlapping flags are counted once.
    pub fn is_flagged(&self) -> bool {
        self.hero_ours == Flag::Yes || self.hero_theirs == Flag::Yes
    }
}

/// Sets of attempts that the drill-down can list. Each figure on the screen names one of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Bucket {
    RawWins,
    RawLosses,
    Flagged,
    Kept,
    FriendlyHeroWins,
    ExecutionMistakes,
    Unfinished,
}

/// Attempt IDs in a bucket, sorted. Each rate on screen can be traced to these records.
pub fn drill(attempts: &[AttemptFact], bucket: Bucket) -> Vec<String> {
    let mut ids: Vec<String> = attempts
        .iter()
        .filter(|a| match (bucket, a.outcome) {
            (Bucket::Unfinished, None) => true,
            (Bucket::Unfinished, Some(_)) => false,
            (_, None) => false,
            (Bucket::RawWins, Some(o)) => o == Outcome::Win,
            (Bucket::RawLosses, Some(o)) => o == Outcome::Loss,
            (Bucket::Flagged, Some(_)) => a.is_flagged(),
            (Bucket::Kept, Some(_)) => !a.is_flagged(),
            (Bucket::FriendlyHeroWins, Some(o)) => o == Outcome::Win && a.hero_ours == Flag::Yes,
            (Bucket::ExecutionMistakes, Some(_)) => a.execution_mistake,
        })
        .map(|a| a.attempt_id.clone())
        .collect();
    ids.sort();
    ids
}

/// The grouping a dashboard row names. Its key is the stored ID, or the map name for maps; an
/// unknown value is the empty key, as in `win_loss_by`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupRef {
    pub dimension: Dimension,
    pub key: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Dimension {
    Version,
    Map,
    Team,
    Composition,
}

impl GroupRef {
    fn matches(&self, a: &AttemptFact) -> bool {
        let value = match self.dimension {
            Dimension::Version => a.version_id.as_deref(),
            Dimension::Map => a.map_name.as_deref(),
            Dimension::Team => a.team_id.as_deref(),
            Dimension::Composition => a.composition_id.as_deref(),
        };
        value.unwrap_or("") == self.key
    }
}

/// Attempt IDs in one group and one bucket. A group figure traces to the same records as the
/// whole-scope figure, restricted to that group.
pub fn drill_group(attempts: &[AttemptFact], group: &GroupRef, bucket: Bucket) -> Vec<String> {
    let inside: Vec<AttemptFact> = attempts
        .iter()
        .filter(|a| group.matches(a))
        .cloned()
        .collect();
    drill(&inside, bucket)
}

/// Win/loss figures for each group, such as each published version or each map name. Attempts with
/// no value for the key are grouped under the empty string, so no attempt is dropped.
pub fn win_loss_by<'a, F>(attempts: &'a [AttemptFact], key: F) -> BTreeMap<String, WinLossReport>
where
    F: Fn(&'a AttemptFact) -> Option<&'a str>,
{
    let mut groups: BTreeMap<String, Vec<AttemptFact>> = BTreeMap::new();
    for a in attempts {
        let k = key(a).unwrap_or("").to_string();
        groups.entry(k).or_default().push(a.clone());
    }
    groups.into_iter().map(|(k, v)| (k, win_loss(&v))).collect()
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

/// One map's inputs for a per-round rate. A raw total is used when it is recorded. A
/// source-reported rate per round is used only when the raw total is missing, and never both
/// for the same map, so no fact is counted twice.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RateFact {
    pub rounds_played: Option<i64>,
    /// Raw total for the map: damage (ADR), combat score (ACS), or rounds with a KAST (KAST).
    pub raw_total: Option<i64>,
    /// Source-reported rate per round for the same map: ADR, ACS, or KAST as a fraction.
    pub reported_rate: Option<f64>,
}

/// Rate inputs for each metric, one entry per map.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MapRates {
    pub adr: Vec<RateFact>,
    pub acs: Vec<RateFact>,
    pub kast: Vec<RateFact>,
}

/// An aggregate over maps. `value` is unrounded. `estimated` is set when any reported rate was
/// combined, because a reported rate is only an approximation of the raw totals it stands in for.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RateReport {
    /// Rounds in the denominator: every map with a round count, known zeros included.
    pub rounds_in_scope: u32,
    /// Rounds on maps that have a raw total or a reported rate.
    pub rounds_with_value: u32,
    pub total: f64,
    pub value: Option<f64>,
    pub coverage: Ratio,
    pub estimated: bool,
    /// Maps that used a source-reported rate instead of a raw total.
    pub reported_maps: u32,
    /// Maps with no round count. They sit outside the denominator and are listed here.
    pub maps_without_rounds: u32,
    /// Maps with a negative round count or total. They are skipped and reported.
    pub maps_invalid: u32,
    /// Maps where both a raw total and a reported rate are present but disagree by more than 1%.
    pub discrepancy_maps: u32,
}

/// Aggregates per-round rates over the maps that have a usable value. Aggregate before rounding.
pub fn rate(maps: &[RateFact]) -> RateReport {
    let mut r = RateReport {
        rounds_in_scope: 0,
        rounds_with_value: 0,
        total: 0.0,
        value: None,
        coverage: Ratio::new(0, 0),
        estimated: false,
        reported_maps: 0,
        maps_without_rounds: 0,
        maps_invalid: 0,
        discrepancy_maps: 0,
    };
    for m in maps {
        let Some(rounds) = m.rounds_played else {
            r.maps_without_rounds += 1;
            continue;
        };
        let invalid = rounds < 0
            || m.raw_total.is_some_and(|t| t < 0)
            || m.reported_rate.is_some_and(|v| !v.is_finite() || v < 0.0);
        if invalid {
            r.maps_invalid += 1;
            continue;
        }
        let rounds_u = u32::try_from(rounds).unwrap_or(u32::MAX);
        r.rounds_in_scope = r.rounds_in_scope.saturating_add(rounds_u);
        match (m.raw_total, m.reported_rate) {
            (Some(total), reported) => {
                if let Some(rep) = reported {
                    let expected = rep * rounds as f64;
                    if (total as f64 - expected).abs() > 0.01 * (total as f64).max(1.0) {
                        r.discrepancy_maps += 1;
                    }
                }
                r.total += total as f64;
                r.rounds_with_value = r.rounds_with_value.saturating_add(rounds_u);
            }
            (None, Some(rep)) => {
                r.total += rep * rounds as f64;
                r.rounds_with_value = r.rounds_with_value.saturating_add(rounds_u);
                r.reported_maps += 1;
                r.estimated = true;
            }
            (None, None) => {}
        }
    }
    r.value = (r.rounds_with_value > 0).then(|| r.total / f64::from(r.rounds_with_value));
    r.coverage = Ratio::new(r.rounds_with_value, r.rounds_in_scope);
    r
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
    /// Stores source-reported rates for one player on one map. They are used only where the raw
    /// totals are missing. Values are checked here: finite, non-negative, and KAST within 0 to 1.
    pub fn set_reported_rates(
        &mut self,
        map_id: &str,
        player_id: &str,
        reported_acs: Option<f64>,
        reported_adr: Option<f64>,
        kast_fraction: Option<f64>,
        now_ms: i64,
    ) -> CoreResult<()> {
        for (field, v) in [("reportedAcs", reported_acs), ("reportedAdr", reported_adr)] {
            if v.is_some_and(|x| !x.is_finite() || x < 0.0) {
                return Err(CoreError::Validation {
                    field,
                    reason: "must be a finite, non-negative number".into(),
                });
            }
        }
        if kast_fraction.is_some_and(|x| !x.is_finite() || !(0.0..=1.0).contains(&x)) {
            return Err(CoreError::Validation {
                field: "kastFraction",
                reason: "must be between 0 and 1".into(),
            });
        }
        let changed = self.conn().execute(
            "UPDATE player_map_stat SET reported_acs = ?3, reported_adr = ?4,
                 kast_fraction = COALESCE(?5, kast_fraction), updated_at_ms = ?6
             WHERE map_id = ?1 AND player_id = ?2",
            params![
                map_id,
                player_id,
                reported_acs,
                reported_adr,
                kast_fraction,
                now_ms
            ],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound {
                entity: "player map stat",
            });
        }
        Ok(())
    }

    /// Primary attempts under the filter, each joined once to its round.
    pub fn attempt_facts(&self, f: &AnalyticsFilter) -> CoreResult<Vec<AttemptFact>> {
        f.validate()?;
        let sql = format!(
            "{SCOPE_CTE}
            SELECT a.id, r.outcome, r.hero_ours, r.hero_theirs, r.execution,
                   r.opening_duel, r.communication, r.mistake_tags, a.objective_achieved,
                   a.version_id, mm.map_name, ms.team_id, t.name,
                   json_extract(sv.snapshot_json, '$.composition.id'),
                   json_extract(sv.snapshot_json, '$.composition.name')
            FROM strategy_attempt a
            LEFT JOIN match_map mm ON mm.id = a.map_id
            LEFT JOIN match_session ms ON ms.id = mm.session_id
            LEFT JOIN team t ON t.id = ms.team_id
            LEFT JOIN strategy_version sv ON sv.id = a.version_id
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
                    version_id: row.get(9)?,
                    map_name: row.get(10)?,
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
                    team_id: row.get(11)?,
                    team_name: row.get(12)?,
                    composition_id: row.get(13)?,
                    composition_name: row.get(14)?,
                })
            },
        )?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    /// Per-map rate inputs for one player, or for every player when `player_id` is unset. Each
    /// metric keeps its own list, so ADR, ACS and KAST never share a denominator by accident.
    pub fn rate_facts(&self, f: &AnalyticsFilter) -> CoreResult<MapRates> {
        f.validate()?;
        let sql = format!(
            "{SCOPE_CTE}
            SELECT p.rounds_played, p.damage, p.reported_adr, p.combat_score, p.reported_acs,
                   p.kast_rounds, p.kast_fraction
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
                let rounds: Option<i64> = row.get(0)?;
                let damage: Option<i64> = row.get(1)?;
                let reported_adr: Option<f64> = row.get(2)?;
                let score: Option<i64> = row.get(3)?;
                let reported_acs: Option<f64> = row.get(4)?;
                let kast_rounds: Option<i64> = row.get(5)?;
                let kast_fraction: Option<f64> = row.get(6)?;
                Ok((
                    rounds,
                    damage,
                    reported_adr,
                    score,
                    reported_acs,
                    kast_rounds,
                    kast_fraction,
                ))
            },
        )?;
        let mut out = MapRates::default();
        for r in rows {
            let (rounds, damage, adr, score, acs, kast_rounds, kast) = r?;
            out.adr.push(RateFact {
                rounds_played: rounds,
                raw_total: damage,
                reported_rate: adr,
            });
            out.acs.push(RateFact {
                rounds_played: rounds,
                raw_total: score,
                reported_rate: acs,
            });
            out.kast.push(RateFact {
                rounds_played: rounds,
                raw_total: kast_rounds,
                reported_rate: kast,
            });
        }
        Ok(out)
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

/// One player's measured per-round rates over the scope. Each rate keeps its own coverage.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerRates {
    pub player_id: String,
    pub display_name: String,
    pub adr: RateReport,
    pub acs: RateReport,
    pub kast: RateReport,
}

/// A player's rates on one map name. Several recorded maps with the same name are one split.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MapSplit {
    pub map_name: String,
    pub adr: RateReport,
    pub acs: RateReport,
    pub kast: RateReport,
}

/// The filter's scope values, bound by name for the scope CTE.
fn scope_binds(f: &AnalyticsFilter) -> Vec<(&'static str, Box<dyn ToSql>)> {
    vec![
        (":map_name", Box::new(f.map_name.clone())),
        (":match_kind", Box::new(f.match_kind.clone())),
        (":played_from", Box::new(f.played_from.clone())),
        (":played_to", Box::new(f.played_to.clone())),
        (":last_maps", Box::new(f.last_maps)),
    ]
}

/// The per-map inputs for one stat row, read the same way for every rate query.
type StatRow = (
    Option<i64>,
    Option<i64>,
    Option<f64>,
    Option<i64>,
    Option<f64>,
    Option<i64>,
    Option<f64>,
);

fn stat_rate_facts(r: &StatRow) -> (RateFact, RateFact, RateFact) {
    let &(rounds, damage, adr, score, acs, kast_rounds, kast) = r;
    (
        RateFact {
            rounds_played: rounds,
            raw_total: damage,
            reported_rate: adr,
        },
        RateFact {
            rounds_played: rounds,
            raw_total: score,
            reported_rate: acs,
        },
        RateFact {
            rounds_played: rounds,
            raw_total: kast_rounds,
            reported_rate: kast,
        },
    )
}

fn read_stat_row(row: &rusqlite::Row<'_>, offset: usize) -> rusqlite::Result<StatRow> {
    Ok((
        row.get(offset)?,
        row.get(offset + 1)?,
        row.get(offset + 2)?,
        row.get(offset + 3)?,
        row.get(offset + 4)?,
        row.get(offset + 5)?,
        row.get(offset + 6)?,
    ))
}

impl Store {
    /// Every player with a stat row in the scope, with that player's own rates.
    pub fn player_rates(&self, f: &AnalyticsFilter) -> CoreResult<Vec<PlayerRates>> {
        f.validate()?;
        let sql = format!(
            "{SCOPE_CTE}
            SELECT DISTINCT p.player_id, pl.display_name
            FROM player_map_stat p
            JOIN scope sc ON sc.map_id = p.map_id
            JOIN player pl ON pl.id = p.player_id
            ORDER BY pl.display_name, p.player_id"
        );
        let binds = scope_binds(f);
        let refs: Vec<(&str, &dyn ToSql)> = binds.iter().map(|(k, v)| (*k, v.as_ref())).collect();
        let mut stmt = self.conn().prepare(&sql)?;
        let players: Vec<(String, String)> = stmt
            .query_map(refs.as_slice(), |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        drop(stmt);
        let mut out = Vec::with_capacity(players.len());
        for (player_id, display_name) in players {
            let one = AnalyticsFilter {
                player_id: Some(player_id.clone()),
                ..f.clone()
            };
            let rates = self.rate_facts(&one)?;
            out.push(PlayerRates {
                player_id,
                display_name,
                adr: rate(&rates.adr),
                acs: rate(&rates.acs),
                kast: rate(&rates.kast),
            });
        }
        Ok(out)
    }

    /// The `mapId:playerId` stat rows behind the scope's per-round rates, so each rate can be
    /// traced to the records it used.
    pub fn rate_record_ids(&self, f: &AnalyticsFilter) -> CoreResult<Vec<String>> {
        f.validate()?;
        let sql = format!(
            "{SCOPE_CTE}
            SELECT p.map_id || ':' || p.player_id
            FROM player_map_stat p
            JOIN scope sc ON sc.map_id = p.map_id
            WHERE (:player IS NULL OR p.player_id = :player)
            ORDER BY p.map_id, p.player_id"
        );
        let mut binds = scope_binds(f);
        binds.push((":player", Box::new(f.player_id.clone())));
        let refs: Vec<(&str, &dyn ToSql)> = binds.iter().map(|(k, v)| (*k, v.as_ref())).collect();
        let mut stmt = self.conn().prepare(&sql)?;
        let ids = stmt
            .query_map(refs.as_slice(), |row| row.get::<_, String>(0))?
            .collect::<Result<_, _>>()?;
        Ok(ids)
    }

    /// One player's rates split by map name, in map name order. The player ID is required.
    pub fn player_map_splits(&self, f: &AnalyticsFilter) -> CoreResult<Vec<MapSplit>> {
        f.validate()?;
        let Some(player) = f.player_id.clone() else {
            return Err(CoreError::Validation {
                field: "playerId",
                reason: "is required for map splits".into(),
            });
        };
        let sql = format!(
            "{SCOPE_CTE}
            SELECT m.map_name, p.rounds_played, p.damage, p.reported_adr, p.combat_score,
                   p.reported_acs, p.kast_rounds, p.kast_fraction
            FROM player_map_stat p
            JOIN scope sc ON sc.map_id = p.map_id
            JOIN match_map m ON m.id = p.map_id
            WHERE p.player_id = :player
            ORDER BY m.map_name, p.map_id"
        );
        let mut binds = scope_binds(f);
        binds.push((":player", Box::new(player)));
        let refs: Vec<(&str, &dyn ToSql)> = binds.iter().map(|(k, v)| (*k, v.as_ref())).collect();
        let mut stmt = self.conn().prepare(&sql)?;
        let rows: Vec<(String, StatRow)> = stmt
            .query_map(refs.as_slice(), |row| {
                Ok((row.get::<_, String>(0)?, read_stat_row(row, 1)?))
            })?
            .collect::<Result<_, _>>()?;
        let mut groups: BTreeMap<String, MapRates> = BTreeMap::new();
        for (name, stat) in &rows {
            let (adr, acs, kast) = stat_rate_facts(stat);
            let g = groups.entry(name.clone()).or_default();
            g.adr.push(adr);
            g.acs.push(acs);
            g.kast.push(kast);
        }
        Ok(groups
            .into_iter()
            .map(|(map_name, g)| MapSplit {
                map_name,
                adr: rate(&g.adr),
                acs: rate(&g.acs),
                kast: rate(&g.kast),
            })
            .collect())
    }
}
