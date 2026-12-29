//! Coaching observations: what happened, which players and clips it concerns, and two independent
//! quality assessments. Design and execution are rated separately, and neither is inferred from
//! the round result. Evidence links point at attempts and at Film Room markers (clips), in both
//! directions. Tags are free text, normalized like note tags; the defaults come from the brief.

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};
use crate::film::Marker;
use crate::ids::new_opaque_id;
use crate::notes::{clean_tags, clean_text};
use crate::storage::Store;

/// Default tags from the brief. Coaches can add their own beside them.
pub const DEFAULT_TAGS: [&str; 14] = [
    "missed-angle",
    "missed-utility",
    "mistiming",
    "failed-trade",
    "unsupported-entry",
    "poor-spacing",
    "overextension",
    "communication",
    "positioning",
    "rotation",
    "target-selection",
    "incorrect-read",
    "design-flaw",
    "opponent-adjustment",
];

const CATEGORIES: [&str; 8] = [
    "strategy_design",
    "execution",
    "communication",
    "utility",
    "spacing_trades",
    "individual_mistake",
    "opponent_adaptation",
    "exceptional_play",
];
const AXES: [&str; 2] = ["design", "execution"];
const RATINGS: [&str; 4] = ["good", "mixed", "poor", "unknown"];
const HEROES: [&str; 3] = ["yes", "no", "unknown"];
const TITLE_MAX: usize = 200;
const DETAIL_MAX: usize = 2_000;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct QualityInput {
    pub axis: String,
    pub rating: String,
    #[serde(default)]
    pub rationale: String,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ObservationInput {
    pub title: String,
    pub category: String,
    #[serde(default)]
    pub detail: String,
    pub execution_stage: Option<String>,
    #[serde(default)]
    pub follow_up: String,
    #[serde(default)]
    pub player_ids: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Both teams' hero flags. None means not recorded.
    pub hero_ours: Option<String>,
    pub hero_theirs: Option<String>,
    #[serde(default)]
    pub attempt_ids: Vec<String>,
    #[serde(default)]
    pub marker_ids: Vec<String>,
    #[serde(default)]
    pub quality: Vec<QualityInput>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ObservationRow {
    pub id: String,
    pub title: String,
    pub category: String,
    pub detail: String,
    pub execution_stage: Option<String>,
    pub follow_up: String,
    pub hero_ours: Option<String>,
    pub hero_theirs: Option<String>,
    pub player_ids: Vec<String>,
    pub tags: Vec<String>,
    pub attempt_ids: Vec<String>,
    pub marker_ids: Vec<String>,
    pub quality: Vec<QualityInput>,
    /// True when evidence changed after the last review of this observation.
    pub needs_review: bool,
    pub reconciled_at_ms: Option<i64>,
    pub revision: i64,
    pub updated_at_ms: i64,
}

fn one_of(field: &'static str, raw: Option<&str>, allowed: &[&str]) -> CoreResult<Option<String>> {
    match raw {
        None => Ok(None),
        Some(v) if allowed.contains(&v) => Ok(Some(v.to_owned())),
        Some(_) => Err(CoreError::Validation {
            field,
            reason: format!("must be one of {}", allowed.join(", ")),
        }),
    }
}

impl Store {
    /// Called before a marker changes or is removed: its observations need a review afterwards.
    pub(crate) fn flag_observations_for_marker(&self, marker_id: &str) -> CoreResult<()> {
        self.conn().execute(
            "UPDATE observation SET needs_review = 1 WHERE id IN
                 (SELECT observation_id FROM observation_marker WHERE marker_id = ?1)",
            params![marker_id],
        )?;
        Ok(())
    }

    /// Observations whose evidence changed since they were last reviewed, newest change first.
    pub fn observations_needing_review(&self) -> CoreResult<Vec<ObservationRow>> {
        let mut stmt = self.conn().prepare(
            "SELECT id FROM observation WHERE needs_review = 1 ORDER BY updated_at_ms DESC, id",
        )?;
        let ids: Vec<String> = stmt
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        ids.iter().map(|id| self.observation_row(id)).collect()
    }

    /// The coach has checked the links and the ratings against the current evidence. The content is
    /// unchanged, but the revision moves so an older open screen is refused rather than overwritten.
    pub fn reconcile_observation(
        &mut self,
        id: &str,
        expected_revision: i64,
        now_ms: i64,
    ) -> CoreResult<ObservationRow> {
        let current = self.observation_row(id)?;
        if current.revision != expected_revision {
            return Err(CoreError::StaleRevision {
                expected: expected_revision,
                actual: current.revision,
            });
        }
        self.conn().execute(
            "UPDATE observation SET needs_review = 0, reconciled_at_ms = ?2, revision = revision + 1 WHERE id = ?1",
            params![id, now_ms],
        )?;
        self.observation_row(id)
    }

    fn ensure_exists(&self, sql: &str, id: &str, entity: &'static str) -> CoreResult<()> {
        let ok: bool = self.conn().query_row(sql, params![id], |r| r.get(0))?;
        if ok {
            Ok(())
        } else {
            Err(CoreError::NotFound { entity })
        }
    }

    fn observation_row(&self, id: &str) -> CoreResult<ObservationRow> {
        let base = self
            .conn()
            .query_row(
                "SELECT id, title, category, detail, execution_stage, follow_up, hero_ours, hero_theirs,
                        revision, updated_at_ms, needs_review, reconciled_at_ms FROM observation WHERE id = ?1",
                params![id],
                |r| {
                    Ok(ObservationRow {
                        id: r.get(0)?,
                        title: r.get(1)?,
                        category: r.get(2)?,
                        detail: r.get(3)?,
                        execution_stage: r.get(4)?,
                        follow_up: r.get(5)?,
                        hero_ours: r.get(6)?,
                        hero_theirs: r.get(7)?,
                        revision: r.get(8)?,
                        updated_at_ms: r.get(9)?,
                        needs_review: r.get::<_, i64>(10)? == 1,
                        reconciled_at_ms: r.get(11)?,
                        player_ids: Vec::new(),
                        tags: Vec::new(),
                        attempt_ids: Vec::new(),
                        marker_ids: Vec::new(),
                        quality: Vec::new(),
                    })
                },
            )
            .optional()?
            .ok_or(CoreError::NotFound { entity: "observation" })?;
        let column = |sql: &str| -> CoreResult<Vec<String>> {
            let mut stmt = self.conn().prepare(sql)?;
            let rows = stmt.query_map(params![id], |r| r.get::<_, String>(0))?;
            rows.collect::<Result<_, _>>().map_err(Into::into)
        };
        let mut row = base;
        row.player_ids = column(
            "SELECT player_id FROM observation_player WHERE observation_id = ?1 ORDER BY player_id",
        )?;
        row.tags =
            column("SELECT tag FROM observation_tag WHERE observation_id = ?1 ORDER BY tag")?;
        row.attempt_ids = column(
            "SELECT attempt_id FROM observation_attempt WHERE observation_id = ?1 ORDER BY attempt_id",
        )?;
        row.marker_ids = column(
            "SELECT marker_id FROM observation_marker WHERE observation_id = ?1 ORDER BY marker_id",
        )?;
        let mut stmt = self.conn().prepare(
            "SELECT axis, rating, rationale FROM observation_quality WHERE observation_id = ?1 ORDER BY axis",
        )?;
        row.quality = stmt
            .query_map(params![id], |r| {
                Ok(QualityInput {
                    axis: r.get(0)?,
                    rating: r.get(1)?,
                    rationale: r.get(2)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(row)
    }

    /// Checks every field and every link before anything is written.
    fn check_observation(&self, input: &ObservationInput) -> CoreResult<Checked> {
        let title = clean_text("title", &input.title, TITLE_MAX)?;
        if title.is_empty() {
            return Err(CoreError::Validation {
                field: "title",
                reason: "is required".into(),
            });
        }
        let category =
            one_of("category", Some(input.category.as_str()), &CATEGORIES)?.unwrap_or_default();
        let stage = match &input.execution_stage {
            Some(s) => Some(clean_text("executionStage", s, 64)?).filter(|s| !s.is_empty()),
            None => None,
        };
        let mut players = input.player_ids.clone();
        players.sort();
        players.dedup();
        for p in &players {
            self.ensure_exists(
                "SELECT EXISTS(SELECT 1 FROM player WHERE id = ?1)",
                p,
                "player",
            )?;
        }
        let mut attempts = input.attempt_ids.clone();
        attempts.sort();
        attempts.dedup();
        for a in &attempts {
            self.ensure_exists(
                "SELECT EXISTS(SELECT 1 FROM strategy_attempt WHERE id = ?1)",
                a,
                "attempt",
            )?;
        }
        let mut markers = input.marker_ids.clone();
        markers.sort();
        markers.dedup();
        for m in &markers {
            self.ensure_exists(
                "SELECT EXISTS(SELECT 1 FROM film_marker WHERE id = ?1)",
                m,
                "marker",
            )?;
        }
        let mut quality: Vec<QualityInput> = Vec::new();
        for q in &input.quality {
            let axis = one_of("qualityAxis", Some(q.axis.as_str()), &AXES)?.unwrap_or_default();
            let rating =
                one_of("qualityRating", Some(q.rating.as_str()), &RATINGS)?.unwrap_or_default();
            if quality.iter().any(|x| x.axis == axis) {
                return Err(CoreError::Validation {
                    field: "quality",
                    reason: "each axis is rated once".into(),
                });
            }
            let rationale = clean_text("rationale", &q.rationale, DETAIL_MAX)?;
            quality.push(QualityInput {
                axis,
                rating,
                rationale,
            });
        }
        quality.sort_by(|a, b| a.axis.cmp(&b.axis));
        Ok(Checked {
            title,
            category,
            detail: clean_text("detail", &input.detail, DETAIL_MAX)?,
            stage,
            follow_up: clean_text("followUp", &input.follow_up, DETAIL_MAX)?,
            hero_ours: one_of("heroOurs", input.hero_ours.as_deref(), &HEROES)?,
            hero_theirs: one_of("heroTheirs", input.hero_theirs.as_deref(), &HEROES)?,
            players,
            tags: clean_tags(&input.tags)?,
            attempts,
            markers,
            quality,
        })
    }

    pub fn create_observation(
        &mut self,
        input: &ObservationInput,
        now_ms: i64,
    ) -> CoreResult<ObservationRow> {
        let c = self.check_observation(input)?;
        let id = new_opaque_id("obs");
        let tx = self.conn_mut().transaction()?;
        tx.execute(
            "INSERT INTO observation (id, title, category, detail, execution_stage, follow_up, hero_ours, hero_theirs, revision, updated_at_ms, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1, ?9, ?9)",
            params![id, c.title, c.category, c.detail, c.stage, c.follow_up, c.hero_ours, c.hero_theirs, now_ms],
        )?;
        write_links(&tx, &id, &c)?;
        tx.commit()?;
        self.observation_row(&id)
    }

    /// Replaces an observation's fields and links under a revision check.
    pub fn update_observation(
        &mut self,
        id: &str,
        expected_revision: i64,
        input: &ObservationInput,
        now_ms: i64,
    ) -> CoreResult<ObservationRow> {
        let c = self.check_observation(input)?;
        let current = self.observation_row(id)?;
        if current.revision != expected_revision {
            return Err(CoreError::StaleRevision {
                expected: expected_revision,
                actual: current.revision,
            });
        }
        let tx = self.conn_mut().transaction()?;
        tx.execute(
            "UPDATE observation SET title = ?2, category = ?3, detail = ?4, execution_stage = ?5, follow_up = ?6,
                 hero_ours = ?7, hero_theirs = ?8, revision = revision + 1, updated_at_ms = ?9 WHERE id = ?1",
            params![id, c.title, c.category, c.detail, c.stage, c.follow_up, c.hero_ours, c.hero_theirs, now_ms],
        )?;
        for table in [
            "observation_player",
            "observation_tag",
            "observation_attempt",
            "observation_marker",
            "observation_quality",
        ] {
            tx.execute(
                &format!("DELETE FROM {table} WHERE observation_id = ?1"),
                params![id],
            )?;
        }
        write_links(&tx, id, &c)?;
        tx.commit()?;
        self.observation_row(id)
    }

    pub fn get_observation(&self, id: &str) -> CoreResult<ObservationRow> {
        self.observation_row(id)
    }

    /// Observations that carry a tag, newest first. Each observation appears once.
    pub fn observations_with_tag(&self, tag: &str) -> CoreResult<Vec<ObservationRow>> {
        let mut stmt = self.conn().prepare(
            "SELECT DISTINCT o.id FROM observation o JOIN observation_tag t ON t.observation_id = o.id
             WHERE t.tag = ?1 ORDER BY o.updated_at_ms DESC, o.id",
        )?;
        let ids: Vec<String> = stmt
            .query_map(params![tag.to_lowercase()], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        ids.iter().map(|id| self.observation_row(id)).collect()
    }

    /// Observations that name a player, newest first.
    pub fn observations_for_player(&self, player_id: &str) -> CoreResult<Vec<ObservationRow>> {
        let mut stmt = self.conn().prepare(
            "SELECT o.id FROM observation o JOIN observation_player p ON p.observation_id = o.id
             WHERE p.player_id = ?1 ORDER BY o.updated_at_ms DESC, o.id",
        )?;
        let ids: Vec<String> = stmt
            .query_map(params![player_id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        ids.iter().map(|id| self.observation_row(id)).collect()
    }

    /// Clips (markers) attached to an attempt. This is the step from an attempt to its evidence.
    pub fn clips_for_attempt(&self, attempt_id: &str) -> CoreResult<Vec<Marker>> {
        let mut stmt = self.conn().prepare(
            "SELECT DISTINCT m.marker_id FROM observation_marker m JOIN observation_attempt a ON a.observation_id = m.observation_id
             WHERE a.attempt_id = ?1 ORDER BY m.marker_id",
        )?;
        let ids: Vec<String> = stmt
            .query_map(params![attempt_id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        let mut markers = Vec::new();
        for id in ids {
            markers.push(self.marker_row(&id)?);
        }
        markers.sort_by(|a, b| {
            (a.video_id.as_str(), a.at_ms, a.id.as_str()).cmp(&(
                b.video_id.as_str(),
                b.at_ms,
                b.id.as_str(),
            ))
        });
        Ok(markers)
    }

    /// Attempts that an observation with this clip points at. This is the step back.
    pub fn attempts_for_clip(&self, marker_id: &str) -> CoreResult<Vec<String>> {
        let mut stmt = self.conn().prepare(
            "SELECT DISTINCT a.attempt_id FROM observation_attempt a
             JOIN observation_marker m ON m.observation_id = a.observation_id
             WHERE m.marker_id = ?1 ORDER BY a.attempt_id",
        )?;
        let rows = stmt.query_map(params![marker_id], |r| r.get(0))?;
        rows.collect::<Result<_, _>>().map_err(Into::into)
    }
}

struct Checked {
    title: String,
    category: String,
    detail: String,
    stage: Option<String>,
    follow_up: String,
    hero_ours: Option<String>,
    hero_theirs: Option<String>,
    players: Vec<String>,
    tags: Vec<String>,
    attempts: Vec<String>,
    markers: Vec<String>,
    quality: Vec<QualityInput>,
}

fn write_links(tx: &rusqlite::Transaction<'_>, id: &str, c: &Checked) -> CoreResult<()> {
    for p in &c.players {
        tx.execute(
            "INSERT INTO observation_player (observation_id, player_id) VALUES (?1, ?2)",
            params![id, p],
        )?;
    }
    for t in &c.tags {
        tx.execute(
            "INSERT INTO observation_tag (observation_id, tag) VALUES (?1, ?2)",
            params![id, t],
        )?;
    }
    for a in &c.attempts {
        tx.execute(
            "INSERT INTO observation_attempt (observation_id, attempt_id) VALUES (?1, ?2)",
            params![id, a],
        )?;
    }
    for m in &c.markers {
        tx.execute(
            "INSERT INTO observation_marker (observation_id, marker_id) VALUES (?1, ?2)",
            params![id, m],
        )?;
    }
    for q in &c.quality {
        tx.execute(
            "INSERT INTO observation_quality (observation_id, axis, rating, rationale) VALUES (?1, ?2, ?3, ?4)",
            params![id, q.axis, q.rating, q.rationale],
        )?;
    }
    Ok(())
}
