//! Saved replay playback for a match map (migration 29). The import reader's output is stored in the
//! database, so a saved match plays back after its .vrf file is moved or deleted. The reader itself
//! lives in the Tauri shell; this module only stores and checks what it hands over.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};
use crate::storage::Store;

/// Longest track kept for one character. At one sample per 250 ms this is about 83 minutes.
pub const MAX_TRACK_SAMPLES: usize = 20_000;
/// Most characters with a track. A match has 10 real players; the limit leaves room for odd replays.
pub const MAX_TRACKS: usize = 32;
/// Longest replay kept. Well above any real match, so it only refuses corrupt input.
pub const MAX_DURATION_MS: u32 = 4 * 60 * 60 * 1000;
const MAX_NAME_CHARS: usize = 64;
const MAX_AGENT_CHARS: usize = 40;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplaySample {
    pub time_ms: u32,
    pub x: f32,
    pub y: f32,
    pub yaw: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayDeath {
    pub time_ms: u32,
    pub killer_guid: u32,
    pub victim_guid: u32,
}

/// Everything the playback screen draws, except the people picked for each character.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayData {
    pub source_name: String,
    pub replay_build: Option<String>,
    pub duration_ms: u32,
    pub round_starts_ms: Vec<u32>,
    pub deaths: Vec<ReplayDeath>,
    pub plants_ms: Vec<u32>,
    /// Position samples per character GUID, in time order.
    pub tracks: BTreeMap<u32, Vec<ReplaySample>>,
}

/// One person picked for a replay character. Team is "A", "B" or nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayPlayer {
    pub character_guid: u32,
    pub name: Option<String>,
    pub agent: Option<String>,
    pub team: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedReplay {
    pub map_id: String,
    pub data: ReplayData,
    pub players: Vec<ReplayPlayer>,
}

/// One saved replay, for the list that opens a saved match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayListRow {
    pub map_id: String,
    pub session_name: String,
    pub opponent: String,
    pub played_on: String,
    pub map_name: String,
    pub source_name: String,
}

fn invalid(field: &'static str, reason: impl Into<String>) -> CoreError {
    CoreError::Validation {
        field,
        reason: reason.into(),
    }
}

/// Trims, turns an empty text into nothing, and refuses text longer than `max` characters.
fn optional_text(field: &'static str, raw: Option<&str>, max: usize) -> CoreResult<Option<String>> {
    match raw.map(str::trim).filter(|t| !t.is_empty()) {
        None => Ok(None),
        Some(text) if text.chars().count() > max => {
            Err(invalid(field, format!("must be {max} characters or fewer")))
        }
        Some(text) => Ok(Some(text.to_owned())),
    }
}

fn check_data(data: &ReplayData) -> CoreResult<()> {
    if data.source_name.trim().is_empty() {
        return Err(invalid("sourceName", "a file name is required"));
    }
    if data.duration_ms > MAX_DURATION_MS {
        return Err(invalid("durationMs", "the replay is longer than 4 hours"));
    }
    if data.tracks.len() > MAX_TRACKS {
        return Err(invalid(
            "tracks",
            format!("at most {MAX_TRACKS} characters"),
        ));
    }
    if data.tracks.values().any(|t| t.len() > MAX_TRACK_SAMPLES) {
        return Err(invalid(
            "tracks",
            format!("at most {MAX_TRACK_SAMPLES} samples per character"),
        ));
    }
    Ok(())
}

fn check_players(players: &[ReplayPlayer]) -> CoreResult<Vec<ReplayPlayer>> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(players.len());
    for p in players {
        if !seen.insert(p.character_guid) {
            return Err(invalid("players", "a character is listed twice"));
        }
        let team = match p.team.as_deref().map(str::trim) {
            None | Some("") => None,
            Some("A") => Some("A".to_owned()),
            Some("B") => Some("B".to_owned()),
            Some(_) => return Err(invalid("team", "use Team A, Team B or nothing")),
        };
        out.push(ReplayPlayer {
            character_guid: p.character_guid,
            name: optional_text("name", p.name.as_deref(), MAX_NAME_CHARS)?,
            agent: optional_text("agent", p.agent.as_deref(), MAX_AGENT_CHARS)?,
            team,
        });
    }
    Ok(out)
}

impl Store {
    /// Saves the playback and the picked players for one map, replacing any earlier save for it.
    /// Rounds and map are not touched. Runs in one transaction.
    pub fn save_replay(
        &mut self,
        map_id: &str,
        data: &ReplayData,
        players: &[ReplayPlayer],
        now_ms: i64,
    ) -> CoreResult<()> {
        check_data(data)?;
        let players = check_players(players)?;
        let payload =
            serde_json::to_string(data).map_err(|_| invalid("replay", "could not be stored"))?;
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
        tx.execute(
            "INSERT INTO replay_import (map_id, source_name, replay_build, duration_ms, payload_json, saved_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (map_id) DO UPDATE SET
                 source_name = excluded.source_name,
                 replay_build = excluded.replay_build,
                 duration_ms = excluded.duration_ms,
                 payload_json = excluded.payload_json,
                 saved_at_ms = excluded.saved_at_ms",
            params![
                map_id,
                data.source_name.trim(),
                data.replay_build,
                i64::from(data.duration_ms),
                payload,
                now_ms
            ],
        )?;
        tx.execute(
            "DELETE FROM replay_player WHERE map_id = ?1",
            params![map_id],
        )?;
        for p in &players {
            tx.execute(
                "INSERT INTO replay_player (map_id, character_guid, name, agent, team)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![map_id, p.character_guid, p.name, p.agent, p.team],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// The saved playback for a map, or None when the map has no replay.
    pub fn replay_for_map(&self, map_id: &str) -> CoreResult<Option<SavedReplay>> {
        let payload: Option<String> = self
            .conn()
            .query_row(
                "SELECT payload_json FROM replay_import WHERE map_id = ?1",
                params![map_id],
                |r| r.get(0),
            )
            .optional()?;
        let Some(payload) = payload else {
            return Ok(None);
        };
        let data: ReplayData = serde_json::from_str(&payload)
            .map_err(|_| invalid("replay", "the saved playback could not be read"))?;
        let mut stmt = self.conn().prepare(
            "SELECT character_guid, name, agent, team FROM replay_player
             WHERE map_id = ?1 ORDER BY character_guid",
        )?;
        let players = stmt
            .query_map(params![map_id], |r| {
                Ok(ReplayPlayer {
                    character_guid: r.get(0)?,
                    name: r.get(1)?,
                    agent: r.get(2)?,
                    team: r.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Some(SavedReplay {
            map_id: map_id.to_owned(),
            data,
            players,
        }))
    }

    /// Every saved replay, newest match first.
    pub fn list_replays(&self) -> CoreResult<Vec<ReplayListRow>> {
        let mut stmt = self.conn().prepare(
            "SELECT r.map_id, s.name, s.opponent, s.played_on, m.map_name, r.source_name
             FROM replay_import r
             JOIN match_map m ON m.id = r.map_id
             JOIN match_session s ON s.id = m.session_id
             ORDER BY s.played_on DESC, s.id, m.map_no",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(ReplayListRow {
                    map_id: r.get(0)?,
                    session_name: r.get(1)?,
                    opponent: r.get(2)?,
                    played_on: r.get(3)?,
                    map_name: r.get(4)?,
                    source_name: r.get(5)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }
}
