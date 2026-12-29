//! Player development: dated assessments on a role-specific rubric, and objectives with history.
//!
//! A rubric version is fixed in code and stamped on every assessment, so a later rubric change never
//! rewrites an old rating. Coach judgment is stored here and kept apart from measured statistics,
//! which the profile shows from the analytics. An objective is reopened by adding an event, so its
//! earlier reviews, clips and status history stay in place.

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};
use crate::ids::new_opaque_id;
use crate::notes::clean_text;
use crate::storage::Store;

/// Rubric version. Changing a criterion or an anchor needs a new version, and old ratings keep theirs.
pub const RUBRIC_VERSION: &str = "2026.1";

/// Anchor text for each score from 1 to 4. The same anchors apply to every criterion.
pub const ANCHORS: [&str; 4] = [
    "Needs regular help from the team",
    "Inconsistent: good in some rounds, not others",
    "Reliable in most rounds",
    "Consistently strong and sets the standard",
];

pub const ROLES: [&str; 5] = ["duelist", "controller", "initiator", "sentinel", "flex"];

/// Criteria for each role. A flex assessment rates the shared criteria only.
pub fn criteria_for(role: &str) -> Option<&'static [&'static str]> {
    match role {
        "duelist" => Some(&[
            "Entry timing",
            "Trade support",
            "Utility for entries",
            "Post-entry decisions",
        ]),
        "controller" => Some(&[
            "Smoke and wall timing",
            "Lineup execution",
            "Rotation calls",
        ]),
        "initiator" => Some(&["Information gathering", "Flash timing", "Follow-up support"]),
        "sentinel" => Some(&["Anchor discipline", "Early information", "Rotation timing"]),
        "flex" => Some(&["Round awareness", "Communication", "Trade positioning"]),
        _ => None,
    }
}

const OBJECTIVE_STATUSES: [&str; 3] = ["active", "completed", "reopened"];
const RATIONALE_MAX: usize = 2_000;
const TITLE_MAX: usize = 200;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Rating {
    pub criterion: String,
    pub score: i64,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssessmentInput {
    pub role: String,
    pub ratings: Vec<Rating>,
    pub rationale: String,
    /// `YYYY-MM-DD`. The coach reassesses on or after this date.
    pub review_on: String,
    #[serde(default)]
    pub observation_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssessmentRow {
    pub id: String,
    pub player_id: String,
    pub rubric_version: String,
    pub role: String,
    pub ratings: Vec<Rating>,
    pub rationale: String,
    pub review_on: String,
    pub observation_ids: Vec<String>,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ObjectiveInput {
    pub title: String,
    pub baseline: String,
    pub target: String,
    /// How progress is measured, for example "entry deaths per map".
    pub measure: String,
    pub due_on: Option<String>,
    pub drill: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ObjectiveEvent {
    pub status: String,
    pub note: String,
    pub at_ms: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ObjectiveRow {
    pub id: String,
    pub player_id: String,
    pub title: String,
    pub baseline: String,
    pub target: String,
    pub measure: String,
    pub due_on: Option<String>,
    pub drill: String,
    pub status: String,
    pub marker_ids: Vec<String>,
    pub history: Vec<ObjectiveEvent>,
    pub revision: i64,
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

fn check_date(field: &'static str, raw: &str) -> CoreResult<()> {
    if is_date(raw) {
        Ok(())
    } else {
        Err(CoreError::Validation {
            field,
            reason: "must be a date as YYYY-MM-DD".into(),
        })
    }
}

fn required(field: &'static str, raw: &str, max: usize) -> CoreResult<String> {
    let t = clean_text(field, raw, max)?;
    if t.is_empty() {
        return Err(CoreError::Validation {
            field,
            reason: "is required".into(),
        });
    }
    Ok(t)
}

impl Store {
    fn check_player(&self, id: &str) -> CoreResult<()> {
        let ok: bool = self.conn().query_row(
            "SELECT EXISTS(SELECT 1 FROM player WHERE id = ?1)",
            params![id],
            |r| r.get(0),
        )?;
        if ok {
            Ok(())
        } else {
            Err(CoreError::NotFound { entity: "player" })
        }
    }

    /// Saves a dated assessment. Every criterion of the role is rated exactly once, from 1 to 4.
    pub fn create_assessment(
        &mut self,
        player_id: &str,
        input: &AssessmentInput,
        now_ms: i64,
    ) -> CoreResult<AssessmentRow> {
        self.check_player(player_id)?;
        let criteria = criteria_for(&input.role).ok_or(CoreError::Validation {
            field: "role",
            reason: "is not a role in the rubric".into(),
        })?;
        let mut seen: Vec<&str> = Vec::new();
        for r in &input.ratings {
            if !criteria.contains(&r.criterion.as_str()) {
                return Err(CoreError::Validation {
                    field: "criterion",
                    reason: format!("{} is not a criterion for this role", r.criterion),
                });
            }
            if !(1..=4).contains(&r.score) {
                return Err(CoreError::Validation {
                    field: "score",
                    reason: "must be from 1 to 4".into(),
                });
            }
            if seen.contains(&r.criterion.as_str()) {
                return Err(CoreError::Validation {
                    field: "criterion",
                    reason: "each criterion is rated once".into(),
                });
            }
            seen.push(&r.criterion);
        }
        if seen.len() != criteria.len() {
            return Err(CoreError::Validation {
                field: "ratings",
                reason: "rate every criterion for the role".into(),
            });
        }
        check_date("reviewOn", &input.review_on)?;
        let rationale = clean_text("rationale", &input.rationale, RATIONALE_MAX)?;
        let mut obs: Vec<String> = input.observation_ids.clone();
        obs.sort();
        obs.dedup();
        for o in &obs {
            let ok: bool = self.conn().query_row(
                "SELECT EXISTS(SELECT 1 FROM observation WHERE id = ?1)",
                params![o],
                |r| r.get(0),
            )?;
            if !ok {
                return Err(CoreError::NotFound {
                    entity: "observation",
                });
            }
        }
        let id = new_opaque_id("asm");
        let tx = self.conn_mut().transaction()?;
        tx.execute(
            "INSERT INTO player_assessment (id, player_id, rubric_version, role, rationale, review_on, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, player_id, RUBRIC_VERSION, input.role, rationale, input.review_on, now_ms],
        )?;
        for r in &input.ratings {
            tx.execute(
                "INSERT INTO assessment_rating (assessment_id, criterion, score) VALUES (?1, ?2, ?3)",
                params![id, r.criterion, r.score],
            )?;
        }
        for o in &obs {
            tx.execute("INSERT INTO assessment_observation (assessment_id, observation_id) VALUES (?1, ?2)", params![id, o])?;
        }
        tx.commit()?;
        self.assessment_row(&id)
    }

    fn assessment_row(&self, id: &str) -> CoreResult<AssessmentRow> {
        let (player_id, rubric_version, role, rationale, review_on, created): (String, String, String, String, String, i64) = self
            .conn()
            .query_row(
                "SELECT player_id, rubric_version, role, rationale, review_on, created_at_ms FROM player_assessment WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
            )
            .optional()?
            .ok_or(CoreError::NotFound { entity: "assessment" })?;
        let mut stmt = self.conn().prepare("SELECT criterion, score FROM assessment_rating WHERE assessment_id = ?1 ORDER BY criterion")?;
        let ratings = stmt
            .query_map(params![id], |r| {
                Ok(Rating {
                    criterion: r.get(0)?,
                    score: r.get(1)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut stmt = self.conn().prepare("SELECT observation_id FROM assessment_observation WHERE assessment_id = ?1 ORDER BY observation_id")?;
        let observation_ids = stmt
            .query_map(params![id], |r| r.get(0))?
            .collect::<Result<Vec<String>, _>>()?;
        Ok(AssessmentRow {
            id: id.to_owned(),
            player_id,
            rubric_version,
            role,
            ratings,
            rationale,
            review_on,
            observation_ids,
            created_at_ms: created,
        })
    }

    /// Every assessment of a player, newest first. Old rubric versions are listed with their own version.
    pub fn list_assessments(&self, player_id: &str) -> CoreResult<Vec<AssessmentRow>> {
        let mut stmt = self.conn().prepare(
            "SELECT id FROM player_assessment WHERE player_id = ?1 ORDER BY created_at_ms DESC, id",
        )?;
        let ids = stmt
            .query_map(params![player_id], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        ids.iter().map(|id| self.assessment_row(id)).collect()
    }

    /// Opens an objective with its baseline, target, measure and drill. It starts active.
    pub fn create_objective(
        &mut self,
        player_id: &str,
        input: &ObjectiveInput,
        now_ms: i64,
    ) -> CoreResult<ObjectiveRow> {
        self.check_player(player_id)?;
        let title = required("title", &input.title, TITLE_MAX)?;
        let baseline = clean_text("baseline", &input.baseline, RATIONALE_MAX)?;
        let target = required("target", &input.target, RATIONALE_MAX)?;
        let measure = required("measure", &input.measure, RATIONALE_MAX)?;
        let drill = clean_text("drill", &input.drill, RATIONALE_MAX)?;
        if let Some(d) = &input.due_on {
            check_date("dueOn", d)?;
        }
        let id = new_opaque_id("obj");
        let tx = self.conn_mut().transaction()?;
        tx.execute(
            "INSERT INTO objective (id, player_id, title, baseline, target, measure, due_on, drill, status, revision, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'active', 1, ?9, ?9)",
            params![id, player_id, title, baseline, target, measure, input.due_on, drill, now_ms],
        )?;
        tx.execute(
            "INSERT INTO objective_event (objective_id, status, note, at_ms) VALUES (?1, 'active', 'Opened', ?2)",
            params![id, now_ms],
        )?;
        tx.commit()?;
        self.objective_row(&id)
    }

    /// Changes an objective's text under a revision check. Status changes go through `set_objective_status`.
    pub fn update_objective(
        &mut self,
        id: &str,
        expected_revision: i64,
        input: &ObjectiveInput,
        now_ms: i64,
    ) -> CoreResult<ObjectiveRow> {
        let current = self.objective_row(id)?;
        if current.revision != expected_revision {
            return Err(CoreError::StaleRevision {
                expected: expected_revision,
                actual: current.revision,
            });
        }
        let title = required("title", &input.title, TITLE_MAX)?;
        let baseline = clean_text("baseline", &input.baseline, RATIONALE_MAX)?;
        let target = required("target", &input.target, RATIONALE_MAX)?;
        let measure = required("measure", &input.measure, RATIONALE_MAX)?;
        let drill = clean_text("drill", &input.drill, RATIONALE_MAX)?;
        if let Some(d) = &input.due_on {
            check_date("dueOn", d)?;
        }
        self.conn().execute(
            "UPDATE objective SET title = ?2, baseline = ?3, target = ?4, measure = ?5, due_on = ?6, drill = ?7,
                 revision = revision + 1, updated_at_ms = ?8 WHERE id = ?1",
            params![id, title, baseline, target, measure, input.due_on, drill, now_ms],
        )?;
        self.objective_row(id)
    }

    /// Completes, reopens or reactivates an objective. Each change adds a history event and never
    /// removes earlier events, reviews or clips.
    pub fn set_objective_status(
        &mut self,
        id: &str,
        expected_revision: i64,
        status: &str,
        note: &str,
        now_ms: i64,
    ) -> CoreResult<ObjectiveRow> {
        if !OBJECTIVE_STATUSES.contains(&status) {
            return Err(CoreError::Validation {
                field: "status",
                reason: "must be active, completed or reopened".into(),
            });
        }
        let note = clean_text("note", note, RATIONALE_MAX)?;
        let current = self.objective_row(id)?;
        if current.revision != expected_revision {
            return Err(CoreError::StaleRevision {
                expected: expected_revision,
                actual: current.revision,
            });
        }
        let tx = self.conn_mut().transaction()?;
        tx.execute(
            "UPDATE objective SET status = ?2, revision = revision + 1, updated_at_ms = ?3 WHERE id = ?1",
            params![id, status, now_ms],
        )?;
        tx.execute(
            "INSERT INTO objective_event (objective_id, status, note, at_ms) VALUES (?1, ?2, ?3, ?4)",
            params![id, status, note, now_ms],
        )?;
        tx.commit()?;
        self.objective_row(id)
    }

    /// Links a Film Room clip to an objective as evidence. Links are never removed by a status change.
    pub fn link_objective_clip(&mut self, id: &str, marker_id: &str) -> CoreResult<ObjectiveRow> {
        self.objective_row(id)?;
        let ok: bool = self.conn().query_row(
            "SELECT EXISTS(SELECT 1 FROM film_marker WHERE id = ?1)",
            params![marker_id],
            |r| r.get(0),
        )?;
        if !ok {
            return Err(CoreError::NotFound { entity: "marker" });
        }
        self.conn().execute(
            "INSERT OR IGNORE INTO objective_marker (objective_id, marker_id) VALUES (?1, ?2)",
            params![id, marker_id],
        )?;
        self.objective_row(id)
    }

    pub fn list_objectives(&self, player_id: &str) -> CoreResult<Vec<ObjectiveRow>> {
        let mut stmt = self
            .conn()
            .prepare("SELECT id FROM objective WHERE player_id = ?1 ORDER BY created_at_ms, id")?;
        let ids = stmt
            .query_map(params![player_id], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        ids.iter().map(|id| self.objective_row(id)).collect()
    }

    fn objective_row(&self, id: &str) -> CoreResult<ObjectiveRow> {
        let mut row = self
            .conn()
            .query_row(
                "SELECT id, player_id, title, baseline, target, measure, due_on, drill, status, revision FROM objective WHERE id = ?1",
                params![id],
                |r| {
                    Ok(ObjectiveRow {
                        id: r.get(0)?,
                        player_id: r.get(1)?,
                        title: r.get(2)?,
                        baseline: r.get(3)?,
                        target: r.get(4)?,
                        measure: r.get(5)?,
                        due_on: r.get(6)?,
                        drill: r.get(7)?,
                        status: r.get(8)?,
                        revision: r.get(9)?,
                        marker_ids: Vec::new(),
                        history: Vec::new(),
                    })
                },
            )
            .optional()?
            .ok_or(CoreError::NotFound { entity: "objective" })?;
        let mut stmt = self.conn().prepare(
            "SELECT marker_id FROM objective_marker WHERE objective_id = ?1 ORDER BY marker_id",
        )?;
        row.marker_ids = stmt
            .query_map(params![id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        let mut stmt = self.conn().prepare(
            "SELECT status, note, at_ms FROM objective_event WHERE objective_id = ?1 ORDER BY seq",
        )?;
        row.history = stmt
            .query_map(params![id], |r| {
                Ok(ObjectiveEvent {
                    status: r.get(0)?,
                    note: r.get(1)?,
                    at_ms: r.get(2)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(row)
    }
}
