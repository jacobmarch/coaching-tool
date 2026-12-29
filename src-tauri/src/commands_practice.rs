//! Practice plan commands (T22). Each write checks the plan's revision in the core.

use coach_core::WireError;
use coach_core::practice::{
    ActivityInput, FollowUp, PlanDetail, PlanInput, PlanSummary, PracticeSuggestions,
};
use serde::Deserialize;
use tauri::State;

use crate::worker::DbWorker;

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttendanceRow {
    pub player_id: String,
    pub status: String,
}

#[tauri::command]
pub async fn practice_list(db: State<'_, DbWorker>) -> Result<Vec<PlanSummary>, WireError> {
    db.run(|s| s.list_plans()).await.map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn practice_get(db: State<'_, DbWorker>, id: String) -> Result<PlanDetail, WireError> {
    db.run(move |s| s.get_plan(&id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn practice_create(
    db: State<'_, DbWorker>,
    input: PlanInput,
) -> Result<PlanDetail, WireError> {
    let now = now_ms();
    db.run(move |s| s.create_plan(&input, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn practice_from_template(
    db: State<'_, DbWorker>,
    template_id: String,
    played_on: String,
) -> Result<PlanDetail, WireError> {
    let now = now_ms();
    db.run(move |s| s.plan_from_template(&template_id, &played_on, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn practice_save(
    db: State<'_, DbWorker>,
    id: String,
    expected_revision: i64,
    input: PlanInput,
) -> Result<PlanDetail, WireError> {
    let now = now_ms();
    db.run(move |s| s.save_plan(&id, expected_revision, &input, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn practice_save_activities(
    db: State<'_, DbWorker>,
    id: String,
    expected_revision: i64,
    items: Vec<ActivityInput>,
) -> Result<PlanDetail, WireError> {
    let now = now_ms();
    db.run(move |s| s.save_activities(&id, expected_revision, &items, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn practice_set_attendance(
    db: State<'_, DbWorker>,
    id: String,
    expected_revision: i64,
    rows: Vec<AttendanceRow>,
) -> Result<PlanDetail, WireError> {
    let now = now_ms();
    let pairs: Vec<(String, String)> = rows.into_iter().map(|r| (r.player_id, r.status)).collect();
    db.run(move |s| s.set_attendance(&id, expected_revision, &pairs, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn practice_set_objectives(
    db: State<'_, DbWorker>,
    id: String,
    expected_revision: i64,
    objective_ids: Vec<String>,
) -> Result<PlanDetail, WireError> {
    let now = now_ms();
    db.run(move |s| s.set_plan_objectives(&id, expected_revision, &objective_ids, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn practice_set_status(
    db: State<'_, DbWorker>,
    id: String,
    expected_revision: i64,
    status: String,
    debrief: String,
) -> Result<PlanDetail, WireError> {
    let now = now_ms();
    db.run(move |s| s.set_status_and_debrief(&id, expected_revision, &status, &debrief, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn practice_add_followup(
    db: State<'_, DbWorker>,
    plan_id: String,
    text: String,
) -> Result<FollowUp, WireError> {
    let now = now_ms();
    db.run(move |s| s.add_followup(&plan_id, &text, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn practice_set_followup_done(
    db: State<'_, DbWorker>,
    id: String,
    done: bool,
) -> Result<(), WireError> {
    db.run(move |s| s.set_followup_done(&id, done))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn practice_suggestions(
    db: State<'_, DbWorker>,
    on_or_before: String,
) -> Result<PracticeSuggestions, WireError> {
    db.run(move |s| s.practice_suggestions(&on_or_before))
        .await
        .map_err(|e| e.to_wire())
}
