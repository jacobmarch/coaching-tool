//! Scoreboard preview. Read-only: it parses the pasted text and reports problems. It never writes,
//! so a bad paste can be discarded with nothing changed.

use coach_core::scoreboard::{Preview, preview};

use coach_core::WireError;

#[tauri::command]
pub fn scoreboard_preview(text: String) -> Result<Preview, WireError> {
    preview(&text).map_err(|e| e.to_wire())
}
