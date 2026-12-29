//! Player development commands: assessments, objectives and the profile. Measured statistics come
//! from the analytics and are returned beside, never mixed into, the coach's own ratings.

use coach_core::WireError;
use coach_core::analytics::{AnalyticsFilter, MapSplit, RateReport, rate};
use coach_core::development::{
    ANCHORS, AssessmentInput, AssessmentRow, ObjectiveInput, ObjectiveRow, ROLES, criteria_for,
};
use coach_core::observations::ObservationRow;
use serde::Serialize;
use tauri::State;

use crate::worker::DbWorker;

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleRubric {
    pub role: String,
    pub criteria: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RubricInfo {
    pub version: String,
    pub anchors: Vec<String>,
    pub roles: Vec<RoleRubric>,
}

#[tauri::command]
pub fn rubric_info() -> RubricInfo {
    RubricInfo {
        version: coach_core::development::RUBRIC_VERSION.into(),
        anchors: ANCHORS.iter().map(|a| (*a).to_string()).collect(),
        roles: ROLES
            .iter()
            .filter_map(|r| {
                criteria_for(r).map(|c| RoleRubric {
                    role: (*r).into(),
                    criteria: c.iter().map(|x| (*x).to_string()).collect(),
                })
            })
            .collect(),
    }
}

/// A player's view: measured rates, observations, assessments and objectives. Each is kept separate.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerProfile {
    pub adr: RateReport,
    pub acs: RateReport,
    pub kast: RateReport,
    /// The same rates split by map name. Empty when the player has no recorded map stats.
    pub map_splits: Vec<MapSplit>,
    pub observations: Vec<ObservationRow>,
    pub assessments: Vec<AssessmentRow>,
    pub objectives: Vec<ObjectiveRow>,
}

#[tauri::command]
pub async fn player_profile(
    db: State<'_, DbWorker>,
    player_id: String,
) -> Result<PlayerProfile, WireError> {
    db.run(move |s| {
        let filter = AnalyticsFilter {
            player_id: Some(player_id.clone()),
            ..Default::default()
        };
        let rates = s.rate_facts(&filter)?;
        let map_splits = s.player_map_splits(&filter)?;
        Ok(PlayerProfile {
            adr: rate(&rates.adr),
            acs: rate(&rates.acs),
            kast: rate(&rates.kast),
            map_splits,
            observations: s.observations_for_player(&player_id)?,
            assessments: s.list_assessments(&player_id)?,
            objectives: s.list_objectives(&player_id)?,
        })
    })
    .await
    .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn assessment_create(
    db: State<'_, DbWorker>,
    player_id: String,
    input: AssessmentInput,
) -> Result<AssessmentRow, WireError> {
    let now = now_ms();
    db.run(move |s| s.create_assessment(&player_id, &input, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn objective_create(
    db: State<'_, DbWorker>,
    player_id: String,
    input: ObjectiveInput,
) -> Result<ObjectiveRow, WireError> {
    let now = now_ms();
    db.run(move |s| s.create_objective(&player_id, &input, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn objective_update(
    db: State<'_, DbWorker>,
    id: String,
    expected_revision: i64,
    input: ObjectiveInput,
) -> Result<ObjectiveRow, WireError> {
    let now = now_ms();
    db.run(move |s| s.update_objective(&id, expected_revision, &input, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn objective_status(
    db: State<'_, DbWorker>,
    id: String,
    expected_revision: i64,
    status: String,
    note: String,
) -> Result<ObjectiveRow, WireError> {
    let now = now_ms();
    db.run(move |s| s.set_objective_status(&id, expected_revision, &status, &note, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn objective_link_clip(
    db: State<'_, DbWorker>,
    id: String,
    marker_id: String,
) -> Result<ObjectiveRow, WireError> {
    db.run(move |s| s.link_objective_clip(&id, &marker_id))
        .await
        .map_err(|e| e.to_wire())
}
