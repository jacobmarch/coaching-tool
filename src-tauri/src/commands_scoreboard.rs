//! Scoreboard preview. Read-only: it parses the pasted text and reports problems. It never writes,
//! so a bad paste can be discarded with nothing changed.

use coach_core::scoreboard::{Preview, preview};

use coach_core::WireError;

#[tauri::command]
pub fn scoreboard_preview(text: String) -> Result<Preview, WireError> {
    preview(&text).map_err(|e| e.to_wire())
}

use coach_core::scoreboard_store::{CommitReport, ResolvedLine};
use serde::Deserialize;
use tauri::State;

use crate::worker::DbWorker;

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

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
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

/// The CSV template to download: the recognized headers and no rows.
#[tauri::command]
pub fn scoreboard_template() -> &'static str {
    coach_core::scoreboard::TEMPLATE_CSV
}
