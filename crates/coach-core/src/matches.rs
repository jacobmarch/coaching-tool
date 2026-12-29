//! Match sessions, maps and rounds (T14) and quick round entry with undo, correction and
//! idempotent submissions (T15). Only win or loss from our side is required for a round.

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};

pub const MAX_ROUNDS_PER_MAP: i64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionKind {
    Official,
    Scrim,
    Ranked,
    Other,
}

impl SessionKind {
    pub fn as_db_str(self) -> &'static str {
        match self {
            Self::Official => "official",
            Self::Scrim => "scrim",
            Self::Ranked => "ranked",
            Self::Other => "other",
        }
    }
    pub fn from_db_str(raw: &str) -> Option<Self> {
        match raw {
            "official" => Some(Self::Official),
            "scrim" => Some(Self::Scrim),
            "ranked" => Some(Self::Ranked),
            "other" => Some(Self::Other),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Win,
    Loss,
}

impl Outcome {
    pub fn as_db_str(self) -> &'static str {
        match self {
            Self::Win => "win",
            Self::Loss => "loss",
        }
    }
    pub fn from_db_str(raw: &str) -> Option<Self> {
        match raw {
            "win" => Some(Self::Win),
            "loss" => Some(Self::Loss),
            _ => None,
        }
    }
}

/// Client-made ID for one submission. Retries with the same ID change nothing.
pub fn validate_op_id(raw: &str) -> CoreResult<()> {
    let ok = (8..=64).contains(&raw.len())
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if ok {
        Ok(())
    } else {
        Err(CoreError::Validation {
            field: "opId",
            reason: "a submission id is required".into(),
        })
    }
}

pub fn validate_round_no(n: i64) -> CoreResult<()> {
    if (1..=MAX_ROUNDS_PER_MAP).contains(&n) {
        Ok(())
    } else {
        Err(CoreError::Validation {
            field: "roundNo",
            reason: "rounds run from 1 to 60".into(),
        })
    }
}

/// Score from our side. Unknown rounds are not counted and are reported separately.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MapState {
    pub map_id: String,
    pub map_no: i64,
    pub map_name: String,
    pub overtime: bool,
    /// Revision the overtime flag is corrected against.
    pub overtime_revision: i64,
    /// Whether the coach marked the map finished (a tie is a draw only then).
    pub completed: bool,
    pub wins: i64,
    pub losses: i64,
    /// Lowest round number with no recorded outcome, counting from 1.
    pub next_round: i64,
    /// Round numbers with a recorded outcome, in order, with the outcome.
    pub rounds: Vec<(i64, Outcome)>,
    /// Whether an undo is available.
    pub can_undo: bool,
}

pub fn next_unrecorded(rounds: &[(i64, Outcome)]) -> i64 {
    let mut n = 1;
    while rounds.iter().any(|(r, _)| *r == n) {
        n += 1;
    }
    n
}
