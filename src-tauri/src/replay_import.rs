//! Reads a VALORANT replay (.vrf) into a preview for import. Read-only: nothing is written to disk.
//! The reader can panic on a malformed file, so each read runs under `catch_unwind` and a panic
//! becomes an ordinary error.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use serde::Serialize;
use vrfkit::ReplayEvent;
use vrfkit::gameplay::{GameplayKind, native_event};

/// One movement sample per character every 250 ms is enough for map playback.
const SAMPLE_MS: u32 = 250;

#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PreviewPlayer {
    /// Account subject. Not in the reader's output yet, so always null here.
    pub subject: Option<String>,
    pub character_guid: u32,
    pub name: Option<String>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PreviewDeath {
    pub time_ms: u32,
    pub killer_guid: u32,
    pub victim_guid: u32,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PreviewSample {
    pub time_ms: u32,
    pub x: f32,
    pub y: f32,
    pub yaw: f32,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReplayPreviewWire {
    pub source_name: String,
    pub replay_build: Option<String>,
    pub map_name: Option<String>,
    pub duration_ms: u32,
    pub players: Vec<PreviewPlayer>,
    pub round_starts_ms: Vec<u32>,
    pub deaths: Vec<PreviewDeath>,
    pub plants_ms: Vec<u32>,
    pub tracks: BTreeMap<String, Vec<PreviewSample>>,
}

#[derive(Default)]
struct Collected {
    replay_build: Option<String>,
    map_name: Option<String>,
    round_starts_ms: Vec<u32>,
    deaths: Vec<PreviewDeath>,
    plants_ms: Vec<u32>,
    tracks: BTreeMap<u32, Vec<PreviewSample>>,
    last_bucket: BTreeMap<u32, u32>,
    first_ms: BTreeMap<u32, u32>,
    first_movement_ms: Option<u32>,
    last_ms: u32,
}

pub fn read_preview(path: &Path) -> Result<ReplayPreviewWire, String> {
    let source_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let collected = match catch_unwind(AssertUnwindSafe(|| collect(path))) {
        Ok(result) => result?,
        Err(_) => {
            return Err("The replay reader could not read this file. It may be corrupt or from an unsupported build.".into());
        }
    };
    // The real players are the characters with movement from the start of the replay. Characters that
    // first move later are other pawns. On the one sample checked, all 10 real players (matched to the
    // CLI manifest) start at the first movement sample, and the other 10 start 55 s to 372 s later.
    let start = collected.first_movement_ms.unwrap_or(0);
    let real: std::collections::BTreeSet<u32> = collected
        .first_ms
        .iter()
        .filter(|(_, first)| **first <= start.saturating_add(1000))
        .map(|(guid, _)| *guid)
        .collect();
    let mut players: Vec<PreviewPlayer> = real
        .iter()
        .map(|guid| PreviewPlayer {
            subject: None,
            character_guid: *guid,
            name: None,
        })
        .collect();
    players.sort_by_key(|p| p.character_guid);
    Ok(ReplayPreviewWire {
        source_name,
        replay_build: collected.replay_build,
        map_name: collected.map_name,
        duration_ms: collected.last_ms,
        players,
        round_starts_ms: collected.round_starts_ms,
        deaths: collected.deaths,
        plants_ms: collected.plants_ms,
        tracks: collected
            .tracks
            .into_iter()
            .filter(|(guid, _)| real.contains(guid))
            .map(|(guid, samples)| (guid.to_string(), samples))
            .collect(),
    })
}

fn collect(path: &Path) -> Result<Collected, String> {
    let mut out = Collected::default();
    vrfkit::ReplayReader::new()
        .read_path(path, |event| match event {
            ReplayEvent::Metadata(preamble) => {
                let header = &preamble.header;
                out.replay_build = Some(header.replay_version.branch.clone());
                // The first level is the playable map, e.g. "/Game/Maps/Ascent/Ascent".
                out.map_name = header
                    .level_names_and_times
                    .first()
                    .and_then(|(name, _)| name.rsplit('/').next())
                    .filter(|n| !n.is_empty())
                    .map(str::to_string);
                Ok(())
            }
            ReplayEvent::Records(batch) => {
                for m in batch.movement {
                    out.last_ms = out.last_ms.max(m.time_ms);
                    out.first_movement_ms = Some(
                        out.first_movement_ms
                            .map_or(m.time_ms, |t| t.min(m.time_ms)),
                    );
                    out.first_ms
                        .entry(m.character_net_guid)
                        .or_insert(m.time_ms);
                    let bucket = m.time_ms / SAMPLE_MS;
                    if out.last_bucket.get(&m.character_net_guid) == Some(&bucket) {
                        continue;
                    }
                    out.last_bucket.insert(m.character_net_guid, bucket);
                    out.tracks
                        .entry(m.character_net_guid)
                        .or_default()
                        .push(PreviewSample {
                            time_ms: m.time_ms,
                            x: m.pos_x,
                            y: m.pos_y,
                            yaw: m.yaw,
                        });
                }
                Ok::<(), vrfkit::gameplay::GameplayError>(())
            }
            ReplayEvent::ContainerEvent(raw) => {
                if let Some(ev) = native_event(&raw)? {
                    let time_ms = ev.time_ms();
                    match ev.kind {
                        GameplayKind::RoundStarted { .. } => out.round_starts_ms.push(time_ms),
                        GameplayKind::CharacterDeath { killer, victim } => {
                            out.deaths.push(PreviewDeath {
                                time_ms,
                                killer_guid: killer.net_guid,
                                victim_guid: victim.net_guid,
                            })
                        }
                        GameplayKind::SpikePlanted => out.plants_ms.push(time_ms),
                        _ => {}
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        })
        .map_err(|e| format!("Could not read the replay: {e}"))?;
    Ok(out)
}

#[cfg(test)]
mod sample_tests {
    use super::*;

    /// Runs the app's own reader on a replay named by REPLAY_SAMPLE. Skipped when it is unset, so
    /// no replay file is needed in the repository.
    #[test]
    fn sample_replay_counts() {
        let Some(path) = std::env::var_os("REPLAY_SAMPLE") else {
            return;
        };
        let preview = read_preview(std::path::Path::new(&path)).expect("read sample");
        eprintln!(
            "SAMPLE players={} rounds={:?} deaths={} plants={:?} duration_ms={} tracks={}",
            preview.players.len(),
            preview.round_starts_ms,
            preview.deaths.len(),
            preview.plants_ms,
            preview.duration_ms,
            preview.tracks.len()
        );
        let guids: Vec<u32> = preview.players.iter().map(|p| p.character_guid).collect();
        eprintln!("SAMPLE real_guids={guids:?}");
        // Size of what gets saved with the match, for the storage estimate.
        let saved = coach_core::replay::ReplayData {
            source_name: preview.source_name.clone(),
            replay_build: preview.replay_build.clone(),
            duration_ms: preview.duration_ms,
            round_starts_ms: preview.round_starts_ms.clone(),
            deaths: preview
                .deaths
                .iter()
                .map(|d| coach_core::replay::ReplayDeath {
                    time_ms: d.time_ms,
                    killer_guid: d.killer_guid,
                    victim_guid: d.victim_guid,
                })
                .collect(),
            plants_ms: preview.plants_ms.clone(),
            tracks: preview
                .tracks
                .iter()
                .map(|(guid, samples)| {
                    (
                        guid.parse::<u32>().unwrap(),
                        samples
                            .iter()
                            .map(|s| coach_core::replay::ReplaySample {
                                time_ms: s.time_ms,
                                x: s.x,
                                y: s.y,
                                yaw: s.yaw,
                            })
                            .collect(),
                    )
                })
                .collect(),
        };
        let bytes = serde_json::to_string(&saved).unwrap().len();
        let samples: usize = saved.tracks.values().map(Vec::len).sum();
        eprintln!(
            "SAMPLE saved_bytes={bytes} samples={samples} duration_ms={} bytes_per_replay_second={:.1}",
            saved.duration_ms,
            bytes as f64 / (saved.duration_ms as f64 / 1000.0)
        );
        let kills: u32 = preview.deaths.len() as u32;
        eprintln!(
            "SAMPLE death_events={kills} map={:?} build={:?}",
            preview.map_name, preview.replay_build
        );
    }
}
