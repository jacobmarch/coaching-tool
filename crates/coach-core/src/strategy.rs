use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};
use crate::ids::StrategyId;

pub const MAX_NAME_CHARS: usize = 120;
pub const MAX_MAP_CHARS: usize = 64;
pub const MAX_OBJECTIVE_CHARS: usize = 240;
pub const MAX_NOTE_BYTES: usize = 200_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Attack,
    Defense,
}

impl Side {
    pub fn as_db_str(self) -> &'static str {
        match self {
            Self::Attack => "attack",
            Self::Defense => "defense",
        }
    }

    pub fn from_db_str(raw: &str) -> Option<Self> {
        match raw {
            "attack" => Some(Self::Attack),
            "defense" => Some(Self::Defense),
            _ => None,
        }
    }
}

/// The editable content of a strategy. Saved as a draft; never changes a published version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StrategyDraft {
    pub name: String,
    pub map: String,
    pub side: Side,
    pub objective: String,
    pub note_markdown: String,
}

impl StrategyDraft {
    /// Trims text fields and enforces length limits. Rejects the draft instead of truncating it.
    pub fn validated(mut self) -> CoreResult<Self> {
        self.name = self.name.trim().to_owned();
        self.map = self.map.trim().to_owned();
        self.objective = self.objective.trim().to_owned();

        if self.name.is_empty() {
            return invalid("name", "a strategy needs a name");
        }
        if self.name.chars().count() > MAX_NAME_CHARS {
            return invalid("name", "must be 120 characters or fewer");
        }
        if self.map.chars().count() > MAX_MAP_CHARS {
            return invalid("map", "must be 64 characters or fewer");
        }
        if self.objective.chars().count() > MAX_OBJECTIVE_CHARS {
            return invalid("objective", "must be 240 characters or fewer");
        }
        if self.note_markdown.len() > MAX_NOTE_BYTES {
            return invalid("noteMarkdown", "the note is larger than 200 KB");
        }
        Ok(self)
    }
}

fn invalid<T>(field: &'static str, reason: &str) -> CoreResult<T> {
    Err(CoreError::Validation {
        field,
        reason: reason.to_owned(),
    })
}

/// A strategy as shown in lists. No note body, so lists stay small.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StrategySummary {
    pub id: StrategyId,
    pub name: String,
    pub map: String,
    pub side: Side,
    /// Increments on every committed draft save. Clients send it back as `expectedRevision`.
    pub revision: i64,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Strategy {
    #[serde(flatten)]
    pub summary: StrategySummary,
    pub objective: String,
    pub note_markdown: String,
    /// The composition this plan is built around, if one has been linked.
    pub composition_id: Option<String>,
    /// The strategy this one was duplicated from, if any.
    pub copied_from_id: Option<String>,
    /// The source's revision at the time of the copy.
    pub copied_from_revision: Option<i64>,
}
