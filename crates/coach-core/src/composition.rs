//! Compositions and the patch-versioned agent catalog (T09). A composition has five slots.
//! Drafts may be incomplete; warnings report missing and conflicting assignments without blocking saves.
//! Published versions are immutable snapshots. Swapping an agent reports the abilities it changes.

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};

pub const SLOTS: u8 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CompositionKind {
    Primary,
    Alternate,
}

impl CompositionKind {
    pub fn as_db_str(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Alternate => "alternate",
        }
    }
    pub fn from_db_str(raw: &str) -> Option<Self> {
        match raw {
            "primary" => Some(Self::Primary),
            "alternate" => Some(Self::Alternate),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Slot {
    pub slot_no: u8,
    pub player_id: Option<String>,
    pub agent_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Composition {
    pub id: String,
    pub name: String,
    pub map: String,
    pub kind: CompositionKind,
    pub patch_id: String,
    pub source_id: Option<String>,
    pub revision: i64,
    pub slots: Vec<Slot>,
}

/// Something to look at before publishing. Never blocks a save.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "code",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Warning {
    MissingAgent { slot_no: u8 },
    MissingPlayer { slot_no: u8 },
    DuplicateAgent { agent_id: String, slots: Vec<u8> },
    DuplicatePlayer { player_id: String, slots: Vec<u8> },
    AgentNotInPatch { slot_no: u8, agent_id: String },
}

/// What changes when an agent is swapped: abilities of the old agent that disappear and the new
/// agent's abilities that appear, both within the composition's patch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AbilityChange {
    pub removed: Vec<String>,
    pub added: Vec<String>,
}

pub fn validate_slot_no(n: u8) -> CoreResult<()> {
    if (1..=SLOTS).contains(&n) {
        Ok(())
    } else {
        Err(CoreError::Validation {
            field: "slotNo",
            reason: "slots run from 1 to 5".into(),
        })
    }
}

pub fn validate_map(raw: &str) -> CoreResult<String> {
    let m = raw.trim().to_owned();
    if m.is_empty() || m.chars().count() > 64 {
        return Err(CoreError::Validation {
            field: "map",
            reason: "a map name is required (64 characters or fewer)".into(),
        });
    }
    Ok(m)
}

/// Warnings for a set of slots. Empty slots count as missing only when the composition is meant to be complete.
pub fn warnings_for(slots: &[Slot], patch_agents: &dyn Fn(&str) -> bool) -> Vec<Warning> {
    let mut out = Vec::new();
    for s in slots {
        if s.agent_id.is_none() {
            out.push(Warning::MissingAgent { slot_no: s.slot_no });
        }
        if s.player_id.is_none() {
            out.push(Warning::MissingPlayer { slot_no: s.slot_no });
        }
        if let Some(agent) = s.agent_id.as_ref().filter(|a| !patch_agents(a)) {
            out.push(Warning::AgentNotInPatch {
                slot_no: s.slot_no,
                agent_id: agent.clone(),
            });
        }
    }
    for (agent, slots_used) in duplicates(slots, |s| s.agent_id.as_ref()) {
        out.push(Warning::DuplicateAgent {
            agent_id: agent,
            slots: slots_used,
        });
    }
    for (player, slots_used) in duplicates(slots, |s| s.player_id.as_ref()) {
        out.push(Warning::DuplicatePlayer {
            player_id: player,
            slots: slots_used,
        });
    }
    out
}

/// IDs that appear in more than one slot, with the slots they appear in.
fn duplicates<'a>(
    slots: &'a [Slot],
    pick: impl Fn(&'a Slot) -> Option<&'a String>,
) -> Vec<(String, Vec<u8>)> {
    let mut seen: Vec<(String, Vec<u8>)> = Vec::new();
    for s in slots {
        if let Some(id) = pick(s) {
            match seen.iter_mut().find(|(k, _)| k == id) {
                Some((_, v)) => v.push(s.slot_no),
                None => seen.push((id.clone(), vec![s.slot_no])),
            }
        }
    }
    seen.into_iter().filter(|(_, v)| v.len() > 1).collect()
}
