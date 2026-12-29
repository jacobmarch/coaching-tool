//! Personal library of players, teams, seasons and memberships (T07).
//! Players have stable IDs; names can change without rewriting history, because history
//! references IDs and never names.

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};

pub const MAX_NAME_CHARS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Starter,
    Substitute,
    Benched,
}

impl Role {
    pub fn as_db_str(self) -> &'static str {
        match self {
            Self::Starter => "starter",
            Self::Substitute => "substitute",
            Self::Benched => "benched",
        }
    }

    pub fn from_db_str(raw: &str) -> Option<Self> {
        match raw {
            "starter" => Some(Self::Starter),
            "substitute" => Some(Self::Substitute),
            "benched" => Some(Self::Benched),
            _ => None,
        }
    }
}

/// Dates are ISO `YYYY-MM-DD` strings, validated here, compared lexically.
pub fn validate_date(field: &'static str, raw: &str) -> CoreResult<String> {
    let b = raw.as_bytes();
    let shape_ok = b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit());
    if !shape_ok {
        return Err(CoreError::Validation {
            field,
            reason: "use the date form YYYY-MM-DD".into(),
        });
    }
    let month: u32 = raw[5..7].parse().unwrap_or(0);
    let day: u32 = raw[8..10].parse().unwrap_or(0);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return Err(CoreError::Validation {
            field,
            reason: "that date does not exist".into(),
        });
    }
    Ok(raw.to_owned())
}

pub fn validate_name(field: &'static str, raw: &str) -> CoreResult<String> {
    let name = raw.trim().to_owned();
    if name.is_empty() {
        return Err(CoreError::Validation {
            field,
            reason: "a name is required".into(),
        });
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(CoreError::Validation {
            field,
            reason: "must be 64 characters or fewer".into(),
        });
    }
    Ok(name)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub id: String,
    pub display_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Season {
    pub id: String,
    pub team_id: String,
    pub name: String,
    pub starts_on: String,
    pub ends_on: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Membership {
    pub id: String,
    pub season_id: String,
    pub player_id: String,
    pub role: Role,
    pub start_on: String,
    pub end_on: Option<String>,
}

/// One row of a roster or history listing. The name is the player's current name, resolved by ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RosterEntry {
    pub membership: Membership,
    pub player_name: String,
}

/// What deleting a player would remove. Shown to the coach before they confirm.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerImpact {
    /// Roster places in any season. They are removed with the player.
    pub places: i64,
    /// Scoreboard names saved for the player. They are removed with the player.
    pub aliases: i64,
    /// Coaching or match records that use the player. A player with any of these is kept.
    /// This is the sum of the counts below.
    pub linked_records: i64,
    pub observations: i64,
    pub assessments: i64,
    pub objectives: i64,
    pub compositions: i64,
    pub practice: i64,
    pub scoreboard_rows: i64,
}

/// What deleting a season would remove.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeasonImpact {
    /// Roster places in the season. They are removed with it. Players stay in the library.
    pub places: i64,
}

/// What deleting a team would remove.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamImpact {
    pub seasons: i64,
    pub places: i64,
    /// Match sessions tagged with this team. A team with any is kept.
    pub sessions: i64,
    /// Practice plans for this team. A team with any is kept.
    pub practice_plans: i64,
}
