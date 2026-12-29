//! IPC commands for the roster and seasons (T07). Thin: validate the shape, call the worker.

use coach_core::{Membership, Player, Role, RosterEntry, Season, WireError};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::worker::DbWorker;

type CmdResult<T> = Result<T, WireError>;

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamRow {
    pub id: String,
    pub name: String,
}

#[tauri::command]
pub async fn roster_list_teams(db: State<'_, DbWorker>) -> CmdResult<Vec<TeamRow>> {
    db.run(|s| s.list_teams())
        .await
        .map(|rows| {
            rows.into_iter()
                .map(|(id, name)| TeamRow { id, name })
                .collect()
        })
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn roster_create_team(db: State<'_, DbWorker>, name: String) -> CmdResult<String> {
    let now = now_ms();
    db.run(move |s| s.create_team(&name, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn roster_list_seasons(
    db: State<'_, DbWorker>,
    team_id: String,
) -> CmdResult<Vec<Season>> {
    db.run(move |s| s.list_seasons(&team_id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn roster_create_season(
    db: State<'_, DbWorker>,
    team_id: String,
    name: String,
    starts_on: String,
) -> CmdResult<Season> {
    db.run(move |s| s.create_season(&team_id, &name, &starts_on))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn roster_list_players(db: State<'_, DbWorker>) -> CmdResult<Vec<Player>> {
    db.run(|s| s.list_players()).await.map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn roster_create_player(
    db: State<'_, DbWorker>,
    display_name: String,
) -> CmdResult<Player> {
    let now = now_ms();
    db.run(move |s| s.create_player(&display_name, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn roster_rename_player(
    db: State<'_, DbWorker>,
    player_id: String,
    display_name: String,
) -> CmdResult<Player> {
    let now = now_ms();
    db.run(move |s| s.rename_player(&player_id, &display_name, now))
        .await
        .map_err(|e| e.to_wire())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddMemberInput {
    pub season_id: String,
    pub player_id: String,
    pub role: Role,
    pub start_on: String,
}

#[tauri::command]
pub async fn roster_add_membership(
    db: State<'_, DbWorker>,
    input: AddMemberInput,
) -> CmdResult<Membership> {
    db.run(move |s| {
        s.add_membership(
            &input.season_id,
            &input.player_id,
            input.role,
            &input.start_on,
        )
    })
    .await
    .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn roster_end_membership(
    db: State<'_, DbWorker>,
    membership_id: String,
    end_on: String,
) -> CmdResult<()> {
    db.run(move |s| s.end_membership(&membership_id, &end_on))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn roster_season_roster(
    db: State<'_, DbWorker>,
    season_id: String,
) -> CmdResult<Vec<RosterEntry>> {
    db.run(move |s| s.season_roster(&season_id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn roster_player_history(
    db: State<'_, DbWorker>,
    player_id: String,
) -> CmdResult<Vec<RosterEntry>> {
    db.run(move |s| s.player_history(&player_id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn roster_player_impact(
    db: State<'_, DbWorker>,
    player_id: String,
) -> CmdResult<coach_core::PlayerImpact> {
    db.run(move |s| s.player_impact(&player_id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn roster_delete_player(db: State<'_, DbWorker>, player_id: String) -> CmdResult<()> {
    db.run(move |s| s.delete_player(&player_id))
        .await
        .map_err(|e| e.to_wire())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMemberInput {
    pub membership_id: String,
    pub role: Role,
    pub start_on: String,
    /// None keeps the place open.
    pub end_on: Option<String>,
}

#[tauri::command]
pub async fn roster_update_membership(
    db: State<'_, DbWorker>,
    input: UpdateMemberInput,
) -> CmdResult<()> {
    db.run(move |s| {
        s.update_membership(
            &input.membership_id,
            input.role,
            &input.start_on,
            input.end_on.as_deref(),
        )
    })
    .await
    .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn roster_delete_membership(
    db: State<'_, DbWorker>,
    membership_id: String,
) -> CmdResult<()> {
    db.run(move |s| s.delete_membership(&membership_id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn roster_update_season(
    db: State<'_, DbWorker>,
    season_id: String,
    name: String,
    starts_on: String,
) -> CmdResult<()> {
    db.run(move |s| s.update_season(&season_id, &name, &starts_on))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn roster_season_impact(
    db: State<'_, DbWorker>,
    season_id: String,
) -> CmdResult<coach_core::SeasonImpact> {
    db.run(move |s| s.season_impact(&season_id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn roster_delete_season(db: State<'_, DbWorker>, season_id: String) -> CmdResult<()> {
    db.run(move |s| s.delete_season(&season_id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn roster_rename_team(
    db: State<'_, DbWorker>,
    team_id: String,
    name: String,
) -> CmdResult<()> {
    db.run(move |s| s.rename_team(&team_id, &name))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn roster_team_impact(
    db: State<'_, DbWorker>,
    team_id: String,
) -> CmdResult<coach_core::TeamImpact> {
    db.run(move |s| s.team_impact(&team_id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn roster_delete_team(db: State<'_, DbWorker>, team_id: String) -> CmdResult<()> {
    db.run(move |s| s.delete_team(&team_id))
        .await
        .map_err(|e| e.to_wire())
}
