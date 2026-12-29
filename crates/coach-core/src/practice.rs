//! Practice plans (T22). A plan is a dated session or a reusable template: ordered, timed activities
//! with player assignments, attendance, goals, linked strategies and clips, a debrief and follow-ups.
//! Every save that changes the plan's own fields checks the revision. Completing and reopening keep
//! the debrief and append to the status history, so nothing already recorded is lost.
//!
//! Templates copy their activities and assignments into a new dated plan. Attendance, goals,
//! debrief, completed flags and follow-ups are not copied: they belong to one session.

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};
use crate::ids::new_opaque_id;
use crate::notes::clean_text;
use crate::roster::validate_date;
use crate::storage::Store;

pub const ACTIVITY_KINDS: &[&str] = &["warmup", "drill", "strategy", "review", "scrim", "other"];
pub const ATTENDANCE_STATUSES: &[&str] = &["present", "late", "absent", "excused"];
pub const MAX_ACTIVITIES: usize = 200;
pub const MAX_ACTIVITY_MINUTES: i64 = 1440;
const TITLE_MAX: usize = 200;
const NOTE_MAX: usize = 2000;
const DEBRIEF_MAX: usize = 4000;
const FOLLOWUP_MAX: usize = 500;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanInput {
    pub title: String,
    /// `YYYY-MM-DD`. Must be empty for a template.
    pub played_on: Option<String>,
    pub team_id: Option<String>,
    pub is_template: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityInput {
    pub title: String,
    pub duration_min: i64,
    pub kind: String,
    pub strategy_id: Option<String>,
    pub marker_id: Option<String>,
    pub note: String,
    pub player_ids: Vec<String>,
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityRow {
    pub id: String,
    pub position: i64,
    pub title: String,
    pub duration_min: i64,
    pub kind: String,
    pub strategy_id: Option<String>,
    pub marker_id: Option<String>,
    pub note: String,
    pub done: bool,
    pub player_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Attendance {
    pub player_id: String,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FollowUp {
    pub id: String,
    pub text: String,
    pub done: bool,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanEvent {
    pub status: String,
    pub at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanDetail {
    pub id: String,
    pub title: String,
    pub is_template: bool,
    pub played_on: Option<String>,
    pub team_id: Option<String>,
    pub status: String,
    pub debrief: String,
    pub revision: i64,
    /// Computed from the activities. Never stored, so it cannot drift.
    pub total_minutes: i64,
    pub activities: Vec<ActivityRow>,
    pub attendance: Vec<Attendance>,
    pub objective_ids: Vec<String>,
    pub followups: Vec<FollowUp>,
    pub events: Vec<PlanEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanSummary {
    pub id: String,
    pub title: String,
    pub is_template: bool,
    pub played_on: Option<String>,
    pub status: String,
    pub total_minutes: i64,
    pub activity_count: i64,
}

/// A goal whose due date has arrived, with the player it belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DueGoal {
    pub objective_id: String,
    pub player_id: String,
    pub player_name: String,
    pub title: String,
    pub due_on: String,
}

/// A mistake tag recorded on at least two completed primary attempts, with the attempts it came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepeatedTag {
    pub tag: String,
    pub attempt_ids: Vec<String>,
}

/// Suggestions only. Nothing is added to a plan until the coach chooses it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PracticeSuggestions {
    pub due_goals: Vec<DueGoal>,
    pub repeated_tags: Vec<RepeatedTag>,
}

fn check_revision(expected: i64, actual: i64) -> CoreResult<()> {
    if expected == actual {
        Ok(())
    } else {
        Err(CoreError::StaleRevision { expected, actual })
    }
}

fn validation(field: &'static str, reason: &str) -> CoreError {
    CoreError::Validation {
        field,
        reason: reason.into(),
    }
}

fn required(field: &'static str, raw: &str, max: usize) -> CoreResult<String> {
    let t = clean_text(field, raw, max)?;
    if t.is_empty() {
        return Err(validation(field, "must not be empty"));
    }
    Ok(t)
}

impl Store {
    pub(crate) fn exists(&self, sql: &str, id: &str) -> CoreResult<bool> {
        let wrapped = format!("SELECT EXISTS({sql})");
        let found: bool = self.conn().query_row(&wrapped, params![id], |r| r.get(0))?;
        Ok(found)
    }

    /// Fails with NotFound when an ID is given and no row has it. An empty ID passes.
    fn require_if_set(&self, sql: &str, id: Option<&str>, entity: &'static str) -> CoreResult<()> {
        let Some(id) = id else { return Ok(()) };
        if self.exists(sql, id)? {
            Ok(())
        } else {
            Err(CoreError::NotFound { entity })
        }
    }

    fn plan_revision(&self, id: &str) -> CoreResult<(i64, bool)> {
        self.conn()
            .query_row(
                "SELECT revision, is_template FROM practice_plan WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get::<_, i64>(1)? == 1)),
            )
            .optional()?
            .ok_or(CoreError::NotFound {
                entity: "practice plan",
            })
    }

    fn check_plan_refs(&self, a: &ActivityInput) -> CoreResult<()> {
        self.require_if_set(
            "SELECT 1 FROM strategy WHERE id = ?1",
            a.strategy_id.as_deref(),
            "strategy",
        )?;
        self.require_if_set(
            "SELECT 1 FROM film_marker WHERE id = ?1",
            a.marker_id.as_deref(),
            "clip",
        )?;
        for pid in &a.player_ids {
            if !self.exists("SELECT 1 FROM player WHERE id = ?1", pid)? {
                return Err(CoreError::NotFound { entity: "player" });
            }
        }
        Ok(())
    }

    /// Creates a practice plan or a template with no activities.
    pub fn create_plan(&mut self, input: &PlanInput, now_ms: i64) -> CoreResult<PlanDetail> {
        let title = required("title", &input.title, TITLE_MAX)?;
        let played_on = match (&input.played_on, input.is_template) {
            (Some(d), false) => Some(validate_date("playedOn", d)?),
            (None, false) => return Err(validation("playedOn", "a practice needs a date")),
            (Some(_), true) => return Err(validation("playedOn", "a template has no date")),
            (None, true) => None,
        };
        self.require_if_set(
            "SELECT 1 FROM team WHERE id = ?1",
            input.team_id.as_deref(),
            "team",
        )?;
        let id = new_opaque_id("prc");
        self.conn().execute(
            "INSERT INTO practice_plan (id, title, is_template, played_on, team_id, status, debrief, revision,
                                        created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, 'planned', '', 1, ?6, ?6)",
            params![id, title, i64::from(input.is_template), played_on, input.team_id, now_ms],
        )?;
        self.get_plan(&id)
    }

    /// A new dated plan with the template's activities and assignments, and nothing else.
    pub fn plan_from_template(
        &mut self,
        template_id: &str,
        played_on: &str,
        now_ms: i64,
    ) -> CoreResult<PlanDetail> {
        let played_on = validate_date("playedOn", played_on)?;
        let template = self.get_plan(template_id)?;
        if !template.is_template {
            return Err(validation("templateId", "that is not a template"));
        }
        let created = self.create_plan(
            &PlanInput {
                title: template.title.clone(),
                played_on: Some(played_on),
                team_id: template.team_id.clone(),
                is_template: false,
            },
            now_ms,
        )?;
        let copied: Vec<ActivityInput> = template
            .activities
            .iter()
            .map(|a| ActivityInput {
                title: a.title.clone(),
                duration_min: a.duration_min,
                kind: a.kind.clone(),
                strategy_id: a.strategy_id.clone(),
                marker_id: a.marker_id.clone(),
                note: a.note.clone(),
                player_ids: a.player_ids.clone(),
                done: false,
            })
            .collect();
        self.save_activities(&created.id, created.revision, &copied, now_ms)
    }

    /// Every plan and template, templates first, then newest practice first.
    pub fn list_plans(&self) -> CoreResult<Vec<PlanSummary>> {
        let mut stmt = self.conn().prepare(
            "SELECT p.id, p.title, p.is_template, p.played_on, p.status,
                    COALESCE(SUM(a.duration_min), 0), COUNT(a.id)
             FROM practice_plan p
             LEFT JOIN practice_activity a ON a.plan_id = p.id
             GROUP BY p.id
             ORDER BY p.is_template DESC, p.played_on DESC, p.title, p.id",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(PlanSummary {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    is_template: r.get::<_, i64>(2)? == 1,
                    played_on: r.get(3)?,
                    status: r.get(4)?,
                    total_minutes: r.get(5)?,
                    activity_count: r.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn get_plan(&self, id: &str) -> CoreResult<PlanDetail> {
        let head = self
            .conn()
            .query_row(
                "SELECT id, title, is_template, played_on, team_id, status, debrief, revision
                 FROM practice_plan WHERE id = ?1",
                params![id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)? == 1,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, String>(6)?,
                        r.get::<_, i64>(7)?,
                    ))
                },
            )
            .optional()?
            .ok_or(CoreError::NotFound {
                entity: "practice plan",
            })?;

        let mut activities = Vec::new();
        {
            let mut stmt = self.conn().prepare(
                "SELECT id, position, title, duration_min, kind, strategy_id, marker_id, note, done
                 FROM practice_activity WHERE plan_id = ?1 ORDER BY position",
            )?;
            let rows = stmt.query_map(params![id], |r| {
                Ok(ActivityRow {
                    id: r.get(0)?,
                    position: r.get(1)?,
                    title: r.get(2)?,
                    duration_min: r.get(3)?,
                    kind: r.get(4)?,
                    strategy_id: r.get(5)?,
                    marker_id: r.get(6)?,
                    note: r.get(7)?,
                    done: r.get::<_, i64>(8)? == 1,
                    player_ids: Vec::new(),
                })
            })?;
            for row in rows {
                activities.push(row?);
            }
        }
        for a in &mut activities {
            let mut stmt = self.conn().prepare(
                "SELECT player_id FROM practice_activity_player WHERE activity_id = ?1 ORDER BY player_id",
            )?;
            a.player_ids = stmt
                .query_map(params![a.id], |r| r.get::<_, String>(0))?
                .collect::<Result<_, _>>()?;
        }
        let attendance = {
            let mut stmt = self.conn().prepare(
                "SELECT player_id, status FROM practice_attendance WHERE plan_id = ?1 ORDER BY player_id",
            )?;
            stmt.query_map(params![id], |r| {
                Ok(Attendance {
                    player_id: r.get(0)?,
                    status: r.get(1)?,
                })
            })?
            .collect::<Result<_, _>>()?
        };
        let objective_ids = {
            let mut stmt = self.conn().prepare(
                "SELECT objective_id FROM practice_plan_objective WHERE plan_id = ?1 ORDER BY objective_id",
            )?;
            stmt.query_map(params![id], |r| r.get::<_, String>(0))?
                .collect::<Result<_, _>>()?
        };
        let followups = {
            let mut stmt = self.conn().prepare(
                "SELECT id, text, done, created_at_ms FROM practice_followup
                 WHERE plan_id = ?1 ORDER BY created_at_ms, id",
            )?;
            stmt.query_map(params![id], |r| {
                Ok(FollowUp {
                    id: r.get(0)?,
                    text: r.get(1)?,
                    done: r.get::<_, i64>(2)? == 1,
                    created_at_ms: r.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?
        };
        let events = {
            let mut stmt = self.conn().prepare(
                "SELECT status, at_ms FROM practice_event WHERE plan_id = ?1 ORDER BY seq",
            )?;
            stmt.query_map(params![id], |r| {
                Ok(PlanEvent {
                    status: r.get(0)?,
                    at_ms: r.get(1)?,
                })
            })?
            .collect::<Result<_, _>>()?
        };
        let total_minutes = activities.iter().map(|a| a.duration_min).sum();
        Ok(PlanDetail {
            id: head.0,
            title: head.1,
            is_template: head.2,
            played_on: head.3,
            team_id: head.4,
            status: head.5,
            debrief: head.6,
            revision: head.7,
            total_minutes,
            activities,
            attendance,
            objective_ids,
            followups,
            events,
        })
    }

    /// Changes the plan's title, date or team. The template flag never changes.
    pub fn save_plan(
        &mut self,
        id: &str,
        expected_revision: i64,
        input: &PlanInput,
        now_ms: i64,
    ) -> CoreResult<PlanDetail> {
        let (actual, is_template) = self.plan_revision(id)?;
        check_revision(expected_revision, actual)?;
        if is_template != input.is_template {
            return Err(validation(
                "isTemplate",
                "a plan cannot become a template or the reverse",
            ));
        }
        let title = required("title", &input.title, TITLE_MAX)?;
        let played_on = match (&input.played_on, is_template) {
            (Some(d), false) => Some(validate_date("playedOn", d)?),
            (None, false) => return Err(validation("playedOn", "a practice needs a date")),
            (Some(_), true) => return Err(validation("playedOn", "a template has no date")),
            (None, true) => None,
        };
        self.require_if_set(
            "SELECT 1 FROM team WHERE id = ?1",
            input.team_id.as_deref(),
            "team",
        )?;
        self.conn().execute(
            "UPDATE practice_plan SET title = ?2, played_on = ?3, team_id = ?4,
                 revision = revision + 1, updated_at_ms = ?5
             WHERE id = ?1",
            params![id, title, played_on, input.team_id, now_ms],
        )?;
        self.get_plan(id)
    }

    /// Replaces the whole ordered list of activities in one transaction. Positions become 1..n.
    pub fn save_activities(
        &mut self,
        id: &str,
        expected_revision: i64,
        items: &[ActivityInput],
        now_ms: i64,
    ) -> CoreResult<PlanDetail> {
        let (actual, _) = self.plan_revision(id)?;
        check_revision(expected_revision, actual)?;
        if items.len() > MAX_ACTIVITIES {
            return Err(validation(
                "activities",
                "a plan can hold at most 200 activities",
            ));
        }
        // Validate every item before anything is written, so a bad row leaves the plan as it was.
        let mut clean = Vec::with_capacity(items.len());
        for a in items {
            let title = required("activity title", &a.title, TITLE_MAX)?;
            if !(0..=MAX_ACTIVITY_MINUTES).contains(&a.duration_min) {
                return Err(validation("durationMin", "must be from 0 to 1440 minutes"));
            }
            if !ACTIVITY_KINDS.contains(&a.kind.as_str()) {
                return Err(validation("kind", "unknown activity kind"));
            }
            let note = clean_text("note", &a.note, NOTE_MAX)?;
            self.check_plan_refs(a)?;
            let mut players = a.player_ids.clone();
            players.sort();
            players.dedup();
            clean.push((title, note, players));
        }
        let tx = self.conn_mut().transaction()?;
        tx.execute(
            "DELETE FROM practice_activity WHERE plan_id = ?1",
            params![id],
        )?;
        for (i, (a, (title, note, players))) in items.iter().zip(clean).enumerate() {
            let activity_id = new_opaque_id("pac");
            tx.execute(
                "INSERT INTO practice_activity (id, plan_id, position, title, duration_min, kind,
                                                strategy_id, marker_id, note, done)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    activity_id,
                    id,
                    i64::try_from(i + 1).unwrap_or(i64::MAX),
                    title,
                    a.duration_min,
                    a.kind,
                    a.strategy_id,
                    a.marker_id,
                    note,
                    i64::from(a.done),
                ],
            )?;
            for pid in players {
                tx.execute(
                    "INSERT INTO practice_activity_player (activity_id, player_id) VALUES (?1, ?2)",
                    params![activity_id, pid],
                )?;
            }
        }
        tx.execute(
            "UPDATE practice_plan SET revision = revision + 1, updated_at_ms = ?2 WHERE id = ?1",
            params![id, now_ms],
        )?;
        tx.commit()?;
        self.get_plan(id)
    }

    /// Records attendance for each listed player. Templates have no attendance.
    pub fn set_attendance(
        &mut self,
        id: &str,
        expected_revision: i64,
        rows: &[(String, String)],
        now_ms: i64,
    ) -> CoreResult<PlanDetail> {
        let (actual, is_template) = self.plan_revision(id)?;
        check_revision(expected_revision, actual)?;
        if is_template {
            return Err(validation("attendance", "a template has no attendance"));
        }
        let mut seen = std::collections::BTreeSet::new();
        for (player, status) in rows {
            if !ATTENDANCE_STATUSES.contains(&status.as_str()) {
                return Err(validation(
                    "attendance",
                    "must be present, late, absent or excused",
                ));
            }
            if !seen.insert(player.clone()) {
                return Err(validation("attendance", "a player is listed twice"));
            }
            if !self.exists("SELECT 1 FROM player WHERE id = ?1", player)? {
                return Err(CoreError::NotFound { entity: "player" });
            }
        }
        let tx = self.conn_mut().transaction()?;
        tx.execute(
            "DELETE FROM practice_attendance WHERE plan_id = ?1",
            params![id],
        )?;
        for (player, status) in rows {
            tx.execute(
                "INSERT INTO practice_attendance (plan_id, player_id, status) VALUES (?1, ?2, ?3)",
                params![id, player, status],
            )?;
        }
        tx.execute(
            "UPDATE practice_plan SET revision = revision + 1, updated_at_ms = ?2 WHERE id = ?1",
            params![id, now_ms],
        )?;
        tx.commit()?;
        self.get_plan(id)
    }

    /// Replaces the goals this practice works on.
    pub fn set_plan_objectives(
        &mut self,
        id: &str,
        expected_revision: i64,
        objective_ids: &[String],
        now_ms: i64,
    ) -> CoreResult<PlanDetail> {
        let (actual, is_template) = self.plan_revision(id)?;
        check_revision(expected_revision, actual)?;
        if is_template {
            return Err(validation(
                "objectives",
                "goals are linked to a practice, not a template",
            ));
        }
        let mut unique = objective_ids.to_vec();
        unique.sort();
        unique.dedup();
        for oid in &unique {
            if !self.exists("SELECT 1 FROM objective WHERE id = ?1", oid)? {
                return Err(CoreError::NotFound { entity: "goal" });
            }
        }
        let tx = self.conn_mut().transaction()?;
        tx.execute(
            "DELETE FROM practice_plan_objective WHERE plan_id = ?1",
            params![id],
        )?;
        for oid in &unique {
            tx.execute(
                "INSERT INTO practice_plan_objective (plan_id, objective_id) VALUES (?1, ?2)",
                params![id, oid],
            )?;
        }
        tx.execute(
            "UPDATE practice_plan SET revision = revision + 1, updated_at_ms = ?2 WHERE id = ?1",
            params![id, now_ms],
        )?;
        tx.commit()?;
        self.get_plan(id)
    }

    /// Saves the debrief and the status together. A change of status is added to the history; the
    /// debrief is kept whether the plan is completed or reopened.
    pub fn set_status_and_debrief(
        &mut self,
        id: &str,
        expected_revision: i64,
        status: &str,
        debrief: &str,
        now_ms: i64,
    ) -> CoreResult<PlanDetail> {
        let (actual, is_template) = self.plan_revision(id)?;
        check_revision(expected_revision, actual)?;
        if is_template {
            return Err(validation("status", "a template cannot be completed"));
        }
        if status != "planned" && status != "completed" {
            return Err(validation("status", "must be planned or completed"));
        }
        let debrief = clean_text("debrief", debrief, DEBRIEF_MAX)?;
        let current: String = self.conn().query_row(
            "SELECT status FROM practice_plan WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )?;
        let tx = self.conn_mut().transaction()?;
        tx.execute(
            "UPDATE practice_plan SET status = ?2, debrief = ?3, revision = revision + 1, updated_at_ms = ?4
             WHERE id = ?1",
            params![id, status, debrief, now_ms],
        )?;
        if current != status {
            tx.execute(
                "INSERT INTO practice_event (plan_id, status, at_ms) VALUES (?1, ?2, ?3)",
                params![id, status, now_ms],
            )?;
        }
        tx.commit()?;
        self.get_plan(id)
    }

    /// Adds a follow-up. Follow-ups are their own rows, so they do not need the plan's revision.
    pub fn add_followup(&mut self, plan_id: &str, text: &str, now_ms: i64) -> CoreResult<FollowUp> {
        self.plan_revision(plan_id)?;
        let text = required("followUp", text, FOLLOWUP_MAX)?;
        let id = new_opaque_id("pfu");
        self.conn().execute(
            "INSERT INTO practice_followup (id, plan_id, text, done, created_at_ms) VALUES (?1, ?2, ?3, 0, ?4)",
            params![id, plan_id, text, now_ms],
        )?;
        Ok(FollowUp {
            id,
            text,
            done: false,
            created_at_ms: now_ms,
        })
    }

    pub fn set_followup_done(&mut self, id: &str, done: bool) -> CoreResult<()> {
        let changed = self.conn().execute(
            "UPDATE practice_followup SET done = ?2 WHERE id = ?1",
            params![id, i64::from(done)],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound {
                entity: "follow-up",
            });
        }
        Ok(())
    }

    /// Goals due on or before the date that are still open, and mistake tags repeated on at least
    /// two completed primary attempts. Both are suggestions with their supporting records.
    pub fn practice_suggestions(&self, on_or_before: &str) -> CoreResult<PracticeSuggestions> {
        let on_or_before = validate_date("onOrBefore", on_or_before)?;
        let mut stmt = self.conn().prepare(
            "SELECT o.id, o.player_id, p.display_name, o.title, o.due_on
             FROM objective o JOIN player p ON p.id = o.player_id
             WHERE o.status IN ('active', 'reopened') AND o.due_on IS NOT NULL AND o.due_on <= ?1
             ORDER BY o.due_on, o.id",
        )?;
        let due_goals = stmt
            .query_map(params![on_or_before], |r| {
                Ok(DueGoal {
                    objective_id: r.get(0)?,
                    player_id: r.get(1)?,
                    player_name: r.get(2)?,
                    title: r.get(3)?,
                    due_on: r.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut stmt = self.conn().prepare(
            "SELECT a.id, r.mistake_tags
             FROM strategy_attempt a
             JOIN match_round r ON r.map_id = a.map_id AND r.round_no = a.round_no
             WHERE a.kind = 'primary' AND r.outcome IS NOT NULL AND r.mistake_tags <> ''
             ORDER BY a.id",
        )?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        let mut by_tag: std::collections::BTreeMap<String, Vec<String>> =
            std::collections::BTreeMap::new();
        for (attempt, tags) in rows {
            for tag in tags.split(',').filter(|t| !t.is_empty()) {
                by_tag
                    .entry(tag.to_owned())
                    .or_default()
                    .push(attempt.clone());
            }
        }
        let repeated_tags = by_tag
            .into_iter()
            .filter(|(_, ids)| ids.len() >= 2)
            .map(|(tag, attempt_ids)| RepeatedTag { tag, attempt_ids })
            .collect();
        Ok(PracticeSuggestions {
            due_goals,
            repeated_tags,
        })
    }
}
