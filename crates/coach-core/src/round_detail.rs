//! Optional round detail with revision-checked correction. Every field is optional and stays
//! unrecorded (None or empty) until the coach sets it. A correction bumps the round's revision, so
//! a stale screen is refused rather than overwritten.

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};
use crate::storage::Store;

const REASONS: [&str; 6] = [
    "elimination",
    "spike_detonated",
    "spike_defused",
    "time",
    "other",
    "unknown",
];
const ECONOMY: [&str; 5] = ["eco", "semi_eco", "semi_buy", "full_buy", "unknown"];
const PLANT: [&str; 3] = ["planted", "not_planted", "unknown"];
const DEFUSE: [&str; 3] = ["defused", "not_defused", "unknown"];
/// Default mistake tags from the brief. Custom tags are a later addition.
pub const MISTAKE_TAGS: [&str; 14] = [
    "missed_angle",
    "missed_utility",
    "mistiming",
    "failed_trade",
    "unsupported_entry",
    "poor_spacing",
    "overextension",
    "communication",
    "positioning",
    "rotation",
    "target_selection",
    "incorrect_read",
    "design_flaw",
    "opponent_adjustment",
];
const OPENING: [&str; 4] = ["ours", "theirs", "none", "unknown"];
const COMMS: [&str; 4] = ["good", "mixed", "poor", "unknown"];
const EXECUTION: [&str; 3] = ["clean", "mistake", "unknown"];
const HERO: [&str; 3] = ["yes", "no", "unknown"];
const NOTE_MAX: usize = 2_000;

/// What the coach sets for one round. `None` leaves a field unrecorded.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundDetailInput {
    pub side: Option<String>,
    pub reason: Option<String>,
    pub economy_ours: Option<String>,
    pub economy_theirs: Option<String>,
    pub plant: Option<String>,
    pub defuse: Option<String>,
    #[serde(default)]
    pub mistake_tags: Vec<String>,
    pub note: Option<String>,
    /// Who won the opening duel: ours, theirs, none, or unknown.
    pub opening_duel: Option<String>,
    pub communication: Option<String>,
    pub execution: Option<String>,
    pub hero_ours: Option<String>,
    pub hero_theirs: Option<String>,
}

/// A round's stored detail, as the screen reads it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundDetailRow {
    pub round_no: i64,
    pub side: Option<String>,
    pub reason: Option<String>,
    pub economy_ours: Option<String>,
    pub economy_theirs: Option<String>,
    pub plant: Option<String>,
    pub defuse: Option<String>,
    pub mistake_tags: Vec<String>,
    pub note: Option<String>,
    pub revision: i64,
    pub opening_duel: Option<String>,
    pub communication: Option<String>,
    pub execution: Option<String>,
    pub hero_ours: Option<String>,
    pub hero_theirs: Option<String>,
}

fn one_of(field: &'static str, raw: Option<&str>, allowed: &[&str]) -> CoreResult<Option<String>> {
    match raw {
        None => Ok(None),
        Some(v) if allowed.contains(&v) => Ok(Some(v.to_owned())),
        Some(_) => Err(CoreError::Validation {
            field,
            reason: format!("unknown value for {field}"),
        }),
    }
}

/// Validates the input and returns the stored form. Tags are sorted and de-duplicated so the same
/// set always stores the same text.
fn validate(input: &RoundDetailInput) -> CoreResult<Checked> {
    let side = one_of("side", input.side.as_deref(), &["attack", "defense"])?;
    let reason = one_of("reason", input.reason.as_deref(), &REASONS)?;
    let economy_ours = one_of("economyOurs", input.economy_ours.as_deref(), &ECONOMY)?;
    let economy_theirs = one_of("economyTheirs", input.economy_theirs.as_deref(), &ECONOMY)?;
    let plant = one_of("plant", input.plant.as_deref(), &PLANT)?;
    let defuse = one_of("defuse", input.defuse.as_deref(), &DEFUSE)?;
    let mut tags: Vec<String> = Vec::new();
    for t in &input.mistake_tags {
        if !MISTAKE_TAGS.contains(&t.as_str()) {
            return Err(CoreError::Validation {
                field: "mistakeTags",
                reason: format!("unknown mistake tag '{t}'"),
            });
        }
        if !tags.contains(t) {
            tags.push(t.clone());
        }
    }
    tags.sort();
    let opening_duel = one_of("openingDuel", input.opening_duel.as_deref(), &OPENING)?;
    let communication = one_of("communication", input.communication.as_deref(), &COMMS)?;
    let execution = one_of("execution", input.execution.as_deref(), &EXECUTION)?;
    let hero_ours = one_of("heroOurs", input.hero_ours.as_deref(), &HERO)?;
    let hero_theirs = one_of("heroTheirs", input.hero_theirs.as_deref(), &HERO)?;
    let note = match input.note.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(n) if n.chars().count() > NOTE_MAX => {
            return Err(CoreError::Validation {
                field: "note",
                reason: format!("note is longer than {NOTE_MAX} characters"),
            });
        }
        Some(n) => Some(n.to_owned()),
    };
    Ok(Checked {
        side,
        reason,
        economy_ours,
        economy_theirs,
        plant,
        defuse,
        tags: tags.join(","),
        note,
        opening_duel,
        communication,
        execution,
        hero_ours,
        hero_theirs,
    })
}

struct Checked {
    side: Option<String>,
    reason: Option<String>,
    economy_ours: Option<String>,
    economy_theirs: Option<String>,
    plant: Option<String>,
    defuse: Option<String>,
    tags: String,
    note: Option<String>,
    opening_duel: Option<String>,
    communication: Option<String>,
    execution: Option<String>,
    hero_ours: Option<String>,
    hero_theirs: Option<String>,
}

fn row_from(r: &rusqlite::Row<'_>) -> rusqlite::Result<RoundDetailRow> {
    let tags: String = r.get(8)?;
    Ok(RoundDetailRow {
        round_no: r.get(0)?,
        side: r.get(1)?,
        reason: r.get(2)?,
        economy_ours: r.get(3)?,
        economy_theirs: r.get(4)?,
        plant: r.get(5)?,
        defuse: r.get(6)?,
        mistake_tags: tags
            .split(',')
            .filter(|t| !t.is_empty())
            .map(str::to_owned)
            .collect(),
        note: r.get(9)?,
        revision: r.get(7)?,
        opening_duel: r.get(10)?,
        communication: r.get(11)?,
        execution: r.get(12)?,
        hero_ours: r.get(13)?,
        hero_theirs: r.get(14)?,
    })
}

const COLUMNS: &str = "round_no, side, reason, economy_ours, economy_theirs, plant, defuse, revision, mistake_tags, note, opening_duel, communication, execution, hero_ours, hero_theirs";

impl Store {
    /// Every round's detail for a map, in round order.
    pub fn round_details(&self, map_id: &str) -> CoreResult<Vec<RoundDetailRow>> {
        let mut stmt = self.conn().prepare(&format!(
            "SELECT {COLUMNS} FROM match_round WHERE map_id = ?1 ORDER BY round_no"
        ))?;
        let rows = stmt
            .query_map(params![map_id], row_from)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Sets or corrects a round's detail. `expected_revision` must match the round's revision.
    pub fn set_round_detail(
        &mut self,
        map_id: &str,
        round_no: i64,
        expected_revision: i64,
        input: &RoundDetailInput,
        now_ms: i64,
    ) -> CoreResult<RoundDetailRow> {
        let c = validate(input)?;
        let tx = self.conn_mut().transaction()?;
        let changed = tx.execute(
            "UPDATE match_round SET side = ?3, reason = ?4, economy_ours = ?5, economy_theirs = ?6, plant = ?7, defuse = ?8,
                mistake_tags = ?9, note = ?10, opening_duel = ?13, communication = ?14, execution = ?15,
                hero_ours = ?16, hero_theirs = ?17, revision = revision + 1, updated_at_ms = ?11
             WHERE map_id = ?1 AND round_no = ?2 AND revision = ?12",
            params![map_id, round_no, c.side, c.reason, c.economy_ours, c.economy_theirs, c.plant, c.defuse,
                c.tags, c.note, now_ms, expected_revision, c.opening_duel, c.communication, c.execution,
                c.hero_ours, c.hero_theirs],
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
        let row = tx.query_row(
            &format!("SELECT {COLUMNS} FROM match_round WHERE map_id = ?1 AND round_no = ?2"),
            params![map_id, round_no],
            row_from,
        )?;
        tx.commit()?;
        Ok(row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_checked_against_their_lists() {
        assert!(
            validate(&RoundDetailInput {
                side: Some("attack".into()),
                ..Default::default()
            })
            .is_ok()
        );
        assert!(
            validate(&RoundDetailInput {
                side: Some("both".into()),
                ..Default::default()
            })
            .is_err()
        );
        assert!(
            validate(&RoundDetailInput {
                mistake_tags: vec!["lucky".into()],
                ..Default::default()
            })
            .is_err()
        );
        assert!(
            validate(&RoundDetailInput {
                economy_ours: Some("rich".into()),
                ..Default::default()
            })
            .is_err()
        );
    }

    #[test]
    fn tags_are_sorted_and_unique() {
        let c = validate(&RoundDetailInput {
            mistake_tags: vec![
                "poor_spacing".into(),
                "communication".into(),
                "poor_spacing".into(),
            ],
            ..Default::default()
        })
        .unwrap();
        assert_eq!(c.tags, "communication,poor_spacing");
    }
}
