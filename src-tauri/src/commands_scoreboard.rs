//! Scoreboard commands. Preview, matching and template are read-only. Commit, alias saving and
//! undo are the only writes, and each runs in one transaction on the database worker.

use coach_core::WireError;
use coach_core::scoreboard::{
    Field, MapResult, PlayerMatch, Preview, map_result, preview_with_mapping, total_mismatch,
};
use coach_core::scoreboard_store::{BatchRow, CommitReport, ResolvedLine, StatView};
use serde::Deserialize;
use tauri::State;

use crate::worker::DbWorker;

type Overrides = Option<Vec<(String, Option<Field>)>>;

#[tauri::command]
pub fn scoreboard_preview(text: String, overrides: Overrides) -> Result<Preview, WireError> {
    preview_with_mapping(&text, &overrides.unwrap_or_default()).map_err(|e| e.to_wire())
}

#[tauri::command]
pub fn scoreboard_template() -> &'static str {
    coach_core::scoreboard::TEMPLATE_CSV
}

#[tauri::command]
pub async fn scoreboard_match(
    db: State<'_, DbWorker>,
    names: Vec<String>,
) -> Result<Vec<PlayerMatch>, WireError> {
    db.run(move |s| {
        let roster: Vec<(String, String)> = s
            .list_players()?
            .into_iter()
            .map(|p| (p.id, p.display_name))
            .collect();
        let aliases = s.list_player_aliases()?;
        Ok(coach_core::scoreboard::match_players(
            &names, &roster, &aliases,
        ))
    })
    .await
    .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn scoreboard_alias_add(
    db: State<'_, DbWorker>,
    alias: String,
    player_id: String,
) -> Result<(), WireError> {
    let now = now_ms();
    db.run(move |s| s.add_player_alias(&alias, &player_id, now))
        .await
        .map_err(|e| e.to_wire())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitInput {
    pub map_id: String,
    pub source: String,
    pub lines: Vec<ResolvedLine>,
    /// Set only after the coach has reviewed the conflicts shown by a first, unaccepted commit.
    pub accept_replacing_manual: bool,
}

/// Commits a reviewed batch in one transaction. Returns conflicts without writing when the batch
/// would replace a hand-corrected value and the coach has not accepted that.
#[tauri::command]
pub async fn scoreboard_commit(
    db: State<'_, DbWorker>,
    input: CommitInput,
) -> Result<CommitReport, WireError> {
    let now = now_ms();
    db.run(move |s| {
        s.commit_scoreboard(
            &input.map_id,
            &input.source,
            &input.lines,
            input.accept_replacing_manual,
            now,
        )
    })
    .await
    .map_err(|e| e.to_wire())
}

/// Undoes one batch. Rows changed since by a later batch or a manual edit are kept.
/// Returns (restored, kept).
#[tauri::command]
pub async fn scoreboard_undo(
    db: State<'_, DbWorker>,
    batch_id: String,
) -> Result<(usize, usize), WireError> {
    let now = now_ms();
    db.run(move |s| s.undo_scoreboard_batch(&batch_id, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn scoreboard_stats(
    db: State<'_, DbWorker>,
    map_id: String,
) -> Result<Vec<StatView>, WireError> {
    db.run(move |s| s.map_stats(&map_id))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn scoreboard_batches(
    db: State<'_, DbWorker>,
    map_id: String,
) -> Result<Vec<BatchRow>, WireError> {
    db.run(move |s| s.live_batches(&map_id))
        .await
        .map_err(|e| e.to_wire())
}

/// Warning text when the imported map score differs from the recorded one, or None (D008).
#[tauri::command]
pub fn scoreboard_totals_check(
    recorded: Option<(i64, i64)>,
    imported: Option<(i64, i64)>,
) -> Option<String> {
    total_mismatch(recorded, imported)
}

/// Result of a map from its round scores (D007).
#[tauri::command]
pub fn scoreboard_map_result(ours: i64, theirs: i64, complete: bool) -> MapResult {
    map_result(ours, theirs, complete)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualInput {
    pub map_id: String,
    pub player_id: String,
    pub line: coach_core::scoreboard::ScoreLine,
}

/// The coach's own correction of one player's totals. A later import shows a conflict instead of
/// replacing it.
#[tauri::command]
pub async fn scoreboard_save_manual(
    db: State<'_, DbWorker>,
    input: ManualInput,
) -> Result<(), WireError> {
    let now = now_ms();
    db.run(move |s| s.save_manual_stats(&input.map_id, &input.player_id, &input.line, now))
        .await
        .map_err(|e| e.to_wire())
}
