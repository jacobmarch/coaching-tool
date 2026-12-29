//! Film Room library: videos, the maps each video covers, and timestamped markers.
//!
//! A video is one YouTube source, stored by its validated 11-character ID only. A map segment says
//! which map a video covers from a start offset, and several segments may point at one match map,
//! which is how a map can have several recordings. A marker is a time in one video, in
//! milliseconds from the start of that video. It is separate from round and tactical clocks.
//! Metadata is saved locally and never needs the network.

use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use crate::error::{CoreError, CoreResult};
use crate::ids::new_opaque_id;
use crate::notes::{clean_tags, clean_text};
use crate::storage::Store;

const TITLE_MAX: usize = 200;
const MAP_NAME_MAX: usize = 64;
const NOTE_MAX: usize = 2_000;
/// Ten hours. Longer offsets are almost certainly typing errors.
const MAX_OFFSET_MS: i64 = 10 * 60 * 60 * 1_000;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct VideoRow {
    pub id: String,
    pub youtube_id: String,
    pub title: String,
    pub revision: i64,
    pub map_count: i64,
    pub marker_count: i64,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MapSegment {
    pub id: String,
    pub video_id: String,
    pub map_name: String,
    /// Set when the segment is linked to a recorded map. Several segments may share one map.
    pub match_map_id: Option<String>,
    pub start_ms: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Marker {
    pub id: String,
    pub video_id: String,
    pub youtube_id: String,
    pub at_ms: i64,
    pub note: String,
    pub tags: Vec<String>,
    pub strategy_id: Option<String>,
    pub player_id: Option<String>,
    pub revision: i64,
    pub updated_at_ms: i64,
}

/// The fields of a marker that a coach types. Links are optional and checked before saving.
#[derive(Debug, Clone, Copy)]
pub struct MarkerFields<'a> {
    pub at_ms: i64,
    pub note: &'a str,
    pub tags: &'a [String],
    pub strategy_id: Option<&'a str>,
    pub player_id: Option<&'a str>,
}

/// A video is valid only as an 11-character ID from the set YouTube uses.
pub fn validate_youtube_id(raw: &str) -> CoreResult<()> {
    let ok = raw.len() == 11
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if ok {
        Ok(())
    } else {
        Err(CoreError::Validation {
            field: "youtubeId",
            reason: "must be the 11-character video ID".into(),
        })
    }
}

fn validate_offset(field: &'static str, ms: i64) -> CoreResult<()> {
    if (0..=MAX_OFFSET_MS).contains(&ms) {
        Ok(())
    } else {
        Err(CoreError::Validation {
            field,
            reason: "must be between 0 and 10 hours".into(),
        })
    }
}

impl Store {
    fn video_row(&self, id: &str) -> CoreResult<VideoRow> {
        self.conn()
            .query_row(
                "SELECT v.id, v.youtube_id, v.title, v.revision, v.updated_at_ms,
                        (SELECT COUNT(*) FROM film_map m WHERE m.video_id = v.id),
                        (SELECT COUNT(*) FROM film_marker k WHERE k.video_id = v.id)
                 FROM film_video v WHERE v.id = ?1",
                params![id],
                |r| {
                    Ok(VideoRow {
                        id: r.get(0)?,
                        youtube_id: r.get(1)?,
                        title: r.get(2)?,
                        revision: r.get(3)?,
                        updated_at_ms: r.get(4)?,
                        map_count: r.get(5)?,
                        marker_count: r.get(6)?,
                    })
                },
            )
            .optional()?
            .ok_or(CoreError::NotFound { entity: "video" })
    }

    /// Adds a video by its ID. The same ID cannot be added twice.
    pub fn add_video(
        &mut self,
        youtube_id: &str,
        title: &str,
        now_ms: i64,
    ) -> CoreResult<VideoRow> {
        validate_youtube_id(youtube_id)?;
        let title = clean_text("title", title, TITLE_MAX)?;
        if title.is_empty() {
            return Err(CoreError::Validation {
                field: "title",
                reason: "is required".into(),
            });
        }
        let exists: bool = self.conn().query_row(
            "SELECT EXISTS(SELECT 1 FROM film_video WHERE youtube_id = ?1)",
            params![youtube_id],
            |r| r.get(0),
        )?;
        if exists {
            return Err(CoreError::Validation {
                field: "youtubeId",
                reason: "this video is already in the library".into(),
            });
        }
        let id = new_opaque_id("vid");
        self.conn().execute(
            "INSERT INTO film_video (id, youtube_id, title, revision, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, 1, ?4, ?4)",
            params![id, youtube_id, title, now_ms],
        )?;
        self.video_row(&id)
    }

    /// Renames a video under a revision check. Stale screens are refused rather than overwritten.
    pub fn update_video_title(
        &mut self,
        id: &str,
        expected_revision: i64,
        title: &str,
        now_ms: i64,
    ) -> CoreResult<VideoRow> {
        let title = clean_text("title", title, TITLE_MAX)?;
        if title.is_empty() {
            return Err(CoreError::Validation {
                field: "title",
                reason: "is required".into(),
            });
        }
        let current = self.video_row(id)?;
        if current.revision != expected_revision {
            return Err(CoreError::StaleRevision {
                expected: expected_revision,
                actual: current.revision,
            });
        }
        self.conn().execute(
            "UPDATE film_video SET title = ?2, revision = revision + 1, updated_at_ms = ?3 WHERE id = ?1",
            params![id, title, now_ms],
        )?;
        self.video_row(id)
    }

    /// Removes a video with its map segments and markers. The UI must confirm first.
    pub fn remove_video(&mut self, id: &str) -> CoreResult<()> {
        self.video_row(id)?;
        self.conn()
            .execute("DELETE FROM film_video WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn list_videos(&self, query: Option<&str>) -> CoreResult<Vec<VideoRow>> {
        let pattern = format!("%{}%", query.unwrap_or("").trim().to_lowercase());
        let mut stmt = self.conn().prepare(
            "SELECT id FROM film_video
             WHERE lower(title) LIKE ?1 OR youtube_id = ?2
             ORDER BY updated_at_ms DESC, id",
        )?;
        let ids: Vec<String> = stmt
            .query_map(params![pattern, query.unwrap_or("").trim()], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        ids.iter().map(|id| self.video_row(id)).collect()
    }

    pub fn add_map_segment(
        &mut self,
        video_id: &str,
        map_name: &str,
        start_ms: i64,
        match_map_id: Option<&str>,
    ) -> CoreResult<MapSegment> {
        self.video_row(video_id)?;
        validate_offset("startMs", start_ms)?;
        let map_name = clean_text("mapName", map_name, MAP_NAME_MAX)?;
        if map_name.is_empty() {
            return Err(CoreError::Validation {
                field: "mapName",
                reason: "is required".into(),
            });
        }
        if let Some(map) = match_map_id {
            let found: bool = self.conn().query_row(
                "SELECT EXISTS(SELECT 1 FROM match_map WHERE id = ?1)",
                params![map],
                |r| r.get(0),
            )?;
            if !found {
                return Err(CoreError::NotFound { entity: "map" });
            }
        }
        let id = new_opaque_id("fmap");
        self.conn().execute(
            "INSERT INTO film_map (id, video_id, map_name, match_map_id, start_ms)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, video_id, map_name, match_map_id, start_ms],
        )?;
        Ok(MapSegment {
            id,
            video_id: video_id.to_owned(),
            map_name,
            match_map_id: match_map_id.map(str::to_owned),
            start_ms,
        })
    }

    pub fn list_map_segments(&self, video_id: &str) -> CoreResult<Vec<MapSegment>> {
        let mut stmt = self.conn().prepare(
            "SELECT id, video_id, map_name, match_map_id, start_ms FROM film_map
             WHERE video_id = ?1 ORDER BY start_ms, id",
        )?;
        let rows = stmt.query_map(params![video_id], |r| {
            Ok(MapSegment {
                id: r.get(0)?,
                video_id: r.get(1)?,
                map_name: r.get(2)?,
                match_map_id: r.get(3)?,
                start_ms: r.get(4)?,
            })
        })?;
        rows.collect::<Result<_, _>>().map_err(Into::into)
    }

    pub fn remove_map_segment(&mut self, id: &str) -> CoreResult<()> {
        let n = self
            .conn()
            .execute("DELETE FROM film_map WHERE id = ?1", params![id])?;
        if n == 0 {
            return Err(CoreError::NotFound {
                entity: "map segment",
            });
        }
        Ok(())
    }

    pub(crate) fn marker_row(&self, id: &str) -> CoreResult<Marker> {
        self.conn()
            .query_row(
                "SELECT k.id, k.video_id, v.youtube_id, k.at_ms, k.note, k.tags, k.strategy_id,
                        k.player_id, k.revision, k.updated_at_ms
                 FROM film_marker k JOIN film_video v ON v.id = k.video_id WHERE k.id = ?1",
                params![id],
                marker_from_row,
            )
            .optional()?
            .ok_or(CoreError::NotFound { entity: "marker" })
    }

    fn check_links(&self, strategy_id: Option<&str>, player_id: Option<&str>) -> CoreResult<()> {
        if let Some(s) = strategy_id {
            let ok: bool = self.conn().query_row(
                "SELECT EXISTS(SELECT 1 FROM strategy WHERE id = ?1)",
                params![s],
                |r| r.get(0),
            )?;
            if !ok {
                return Err(CoreError::NotFound { entity: "strategy" });
            }
        }
        if let Some(p) = player_id {
            let ok: bool = self.conn().query_row(
                "SELECT EXISTS(SELECT 1 FROM player WHERE id = ?1)",
                params![p],
                |r| r.get(0),
            )?;
            if !ok {
                return Err(CoreError::NotFound { entity: "player" });
            }
        }
        Ok(())
    }

    /// Saves a timestamped marker. Tags are normalized the same way as notes.
    pub fn add_marker(
        &mut self,
        video_id: &str,
        fields: &MarkerFields<'_>,
        now_ms: i64,
    ) -> CoreResult<Marker> {
        self.video_row(video_id)?;
        validate_offset("atMs", fields.at_ms)?;
        let note = clean_text("note", fields.note, NOTE_MAX)?;
        let tags = clean_tags(fields.tags)?;
        self.check_links(fields.strategy_id, fields.player_id)?;
        let id = new_opaque_id("mark");
        self.conn().execute(
            "INSERT INTO film_marker (id, video_id, at_ms, note, tags, strategy_id, player_id, revision, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8, ?8)",
            params![id, video_id, fields.at_ms, note, tags.join(","), fields.strategy_id, fields.player_id, now_ms],
        )?;
        self.marker_row(&id)
    }

    /// Edits a marker under a revision check. The text is never lost on a refused save.
    pub fn update_marker(
        &mut self,
        id: &str,
        expected_revision: i64,
        fields: &MarkerFields<'_>,
        now_ms: i64,
    ) -> CoreResult<Marker> {
        validate_offset("atMs", fields.at_ms)?;
        let note = clean_text("note", fields.note, NOTE_MAX)?;
        let tags = clean_tags(fields.tags)?;
        self.check_links(fields.strategy_id, fields.player_id)?;
        let current = self.marker_row(id)?;
        if current.revision != expected_revision {
            return Err(CoreError::StaleRevision {
                expected: expected_revision,
                actual: current.revision,
            });
        }
        if current.at_ms != fields.at_ms {
            self.flag_observations_for_marker(id)?;
        }
        self.conn().execute(
            "UPDATE film_marker SET at_ms = ?2, note = ?3, tags = ?4, strategy_id = ?5, player_id = ?6,
                 revision = revision + 1, updated_at_ms = ?7 WHERE id = ?1",
            params![id, fields.at_ms, note, tags.join(","), fields.strategy_id, fields.player_id, now_ms],
        )?;
        self.marker_row(id)
    }

    pub fn delete_marker(&mut self, id: &str) -> CoreResult<()> {
        self.marker_row(id)?;
        self.flag_observations_for_marker(id)?;
        self.conn()
            .execute("DELETE FROM film_marker WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Markers of one video in time order. Ties are broken by ID so the order is stable.
    pub fn list_markers(&self, video_id: &str) -> CoreResult<Vec<Marker>> {
        let mut stmt = self.conn().prepare(
            "SELECT k.id FROM film_marker k WHERE k.video_id = ?1 ORDER BY k.at_ms, k.id",
        )?;
        let ids: Vec<String> = stmt
            .query_map(params![video_id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        ids.iter().map(|id| self.marker_row(id)).collect()
    }

    /// Every marker in the library, grouped by video and in time order. Used to pick a clip to link.
    pub fn list_all_markers(&self) -> CoreResult<Vec<Marker>> {
        let mut stmt = self.conn().prepare(
            "SELECT k.id FROM film_marker k JOIN film_video v ON v.id = k.video_id
             ORDER BY v.title, k.video_id, k.at_ms, k.id LIMIT 2000",
        )?;
        let ids: Vec<String> = stmt
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        ids.iter().map(|id| self.marker_row(id)).collect()
    }

    /// Every marker that links to a player, across videos. Used to seek from a player profile.
    pub fn markers_for_player(&self, player_id: &str) -> CoreResult<Vec<Marker>> {
        let mut stmt = self.conn().prepare(
            "SELECT k.id FROM film_marker k WHERE k.player_id = ?1 ORDER BY k.video_id, k.at_ms, k.id",
        )?;
        let ids: Vec<String> = stmt
            .query_map(params![player_id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        ids.iter().map(|id| self.marker_row(id)).collect()
    }
}

fn marker_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Marker> {
    let tags: String = r.get(5)?;
    Ok(Marker {
        id: r.get(0)?,
        video_id: r.get(1)?,
        youtube_id: r.get(2)?,
        at_ms: r.get(3)?,
        note: r.get(4)?,
        tags: tags
            .split(',')
            .filter(|t| !t.is_empty())
            .map(str::to_owned)
            .collect(),
        strategy_id: r.get(6)?,
        player_id: r.get(7)?,
        revision: r.get(8)?,
        updated_at_ms: r.get(9)?,
    })
}
