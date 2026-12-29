//! Portable strategy files (T13). A strategy exports as versioned JSON with a dependency manifest,
//! and that file imports back as a new strategy. Private material is left out unless the coach
//! asks for it: private notes are off by default, and players and observations are never included.
//! Import refuses unknown formats and newer versions instead of guessing.

use serde::Serialize;
use serde_json::{Value, json};

use crate::composition::CompositionKind;
use crate::error::{CoreError, CoreResult};
use crate::ids::StrategyId;
use crate::storage::Store;
use crate::strategy::StrategyDraft;
use crate::tactical::validate_board_json;

pub const EXPORT_FORMAT: &str = "coaching-strategy";
pub const EXPORT_VERSION: i64 = 1;
/// Longest JSON file the importer will read, in bytes. Boards are capped at the same size.
pub const MAX_IMPORT_BYTES: usize = 4_000_000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExportOptions {
    /// Adds the strategy's note. Off by default because notes are private coaching material.
    pub include_private_notes: bool,
}

/// What a file leaves out, listed inside the file so a reader knows what is missing.
const ALWAYS_OMITTED: &[&str] = &["players", "observations", "film links", "round results"];

/// The result of an import: the new strategy and the parts that were recorded as text only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub strategy_id: String,
    pub name: String,
    pub board_imported: bool,
    /// Abilities named on the board. They stay text: no catalog link is made on import.
    pub abilities: usize,
}

impl Store {
    /// The portable JSON for one strategy's current draft and board, with its dependency manifest.
    pub fn export_strategy(
        &self,
        id: &StrategyId,
        opts: ExportOptions,
        now_ms: i64,
    ) -> CoreResult<Value> {
        let strategy = self.get_strategy(id)?;
        let board: Option<Value> = match self.get_board(id)? {
            Some(stored) => Some(
                serde_json::from_str(&stored.document_json).map_err(|_| CoreError::Unavailable)?,
            ),
            None => None,
        };
        let abilities = board.as_ref().map(board_abilities).unwrap_or_default();
        let composition = match strategy.composition_id.as_deref() {
            Some(cid) => Some(self.composition_manifest(cid)?),
            None => None,
        };
        let mut strategy_json = json!({
            "name": strategy.summary.name,
            "map": strategy.summary.map,
            "side": strategy.summary.side.as_db_str(),
            "objective": strategy.objective,
        });
        let mut omitted: Vec<&str> = ALWAYS_OMITTED.to_vec();
        if opts.include_private_notes {
            strategy_json["noteMarkdown"] = Value::String(strategy.note_markdown.clone());
        } else {
            omitted.push("private notes");
        }
        Ok(json!({
            "format": EXPORT_FORMAT,
            "formatVersion": EXPORT_VERSION,
            "exportedAtMs": now_ms,
            "strategy": strategy_json,
            "board": board,
            "dependencies": {
                "abilities": abilities,
                "composition": composition,
            },
            "omitted": omitted,
        }))
    }

    /// Reads an export and stores it as a new strategy named "... (imported)". The board is
    /// validated like any saved board. Nothing is linked to the catalog or to existing records.
    pub fn import_strategy(&mut self, raw: &str, now_ms: i64) -> CoreResult<ImportSummary> {
        if raw.len() > MAX_IMPORT_BYTES {
            return Err(validation("file", "the file is too large to import"));
        }
        let value: Value =
            serde_json::from_str(raw).map_err(|_| validation("file", "not valid JSON"))?;
        if value.get("format").and_then(Value::as_str) != Some(EXPORT_FORMAT) {
            return Err(validation("file", "not a strategy export"));
        }
        match value.get("formatVersion").and_then(Value::as_i64) {
            Some(EXPORT_VERSION) => {}
            Some(v) if v > EXPORT_VERSION => {
                return Err(validation("file", "made by a newer version of the app"));
            }
            _ => return Err(validation("file", "unsupported export version")),
        }
        let s = value
            .get("strategy")
            .ok_or_else(|| validation("strategy", "the strategy section is missing"))?;
        let text = |key: &str| -> CoreResult<String> {
            s.get(key)
                .and_then(Value::as_str)
                .map(str::to_owned)
                .ok_or_else(|| validation("strategy", "a strategy field is missing"))
        };
        let name = format!("{} (imported)", text("name")?.trim());
        let side = crate::strategy::Side::from_db_str(&text("side")?)
            .ok_or_else(|| validation("side", "must be attack or defense"))?;
        let draft = StrategyDraft {
            name: name.chars().take(120).collect(),
            map: text("map")?,
            side,
            objective: text("objective")?,
            note_markdown: s
                .get("noteMarkdown")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        };
        // Check the board before anything is stored, so a refused file leaves no strategy behind.
        let board_text = match value.get("board").filter(|b| !b.is_null()) {
            Some(board) => {
                let raw_board = serde_json::to_string(board).map_err(|_| CoreError::Unavailable)?;
                validate_board_json(&raw_board)?;
                Some((raw_board, board_abilities(board).len()))
            }
            None => None,
        };
        let strategy = self.create_strategy(draft, now_ms)?;
        let id = strategy.summary.id.clone();

        let mut board_imported = false;
        let mut abilities = 0;
        if let Some((raw_board, count)) = board_text {
            self.save_board(&id, 0, &raw_board, now_ms)?;
            board_imported = true;
            abilities = count;
        }
        Ok(ImportSummary {
            strategy_id: id.as_str().to_owned(),
            name: strategy.summary.name,
            board_imported,
            abilities,
        })
    }

    /// The composition as the file describes it: names and agents only. Players are never exported.
    fn composition_manifest(&self, composition_id: &str) -> CoreResult<Value> {
        let c = self.get_composition(composition_id)?;
        let patch_label: String = self.conn().query_row(
            "SELECT label FROM patch WHERE id = ?1",
            [c.patch_id.as_str()],
            |r| r.get(0),
        )?;
        let mut agents = Vec::new();
        for slot in &c.slots {
            let name: Option<String> = match slot.agent_id.as_deref() {
                Some(aid) => self
                    .conn()
                    .query_row("SELECT name FROM agent WHERE id = ?1", [aid], |r| r.get(0))
                    .ok(),
                None => None,
            };
            agents.push(name.map_or(Value::Null, Value::String));
        }
        Ok(json!({
            "name": c.name,
            "map": c.map,
            "kind": match c.kind { CompositionKind::Primary => "primary", CompositionKind::Alternate => "alternate" },
            "patchLabel": patch_label,
            "agents": agents,
        }))
    }
}

fn validation(field: &'static str, reason: &str) -> CoreError {
    CoreError::Validation {
        field,
        reason: reason.into(),
    }
}

/// Ability placements on a board, as the manifest lists them. Missing values stay null.
fn board_abilities(board: &Value) -> Vec<Value> {
    board
        .get("areas")
        .and_then(Value::as_array)
        .map(|areas| {
            areas
                .iter()
                .filter_map(|a| a.get("ability"))
                .map(|ab| {
                    json!({
                        "agentName": ab.get("agentName"),
                        "patchLabel": ab.get("patchLabel"),
                        "slot": ab.get("slot"),
                        "abilityName": ab.get("abilityName"),
                        "estimate": ab.get("estimate"),
                        "verified": ab.get("verified"),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

impl Store {
    /// A one-page PDF sheet for a strategy's current draft and board. Notes appear only when asked.
    pub fn export_strategy_pdf(&self, id: &StrategyId, opts: ExportOptions) -> CoreResult<Vec<u8>> {
        let strategy = self.get_strategy(id)?;
        let board: Option<Value> = match self.get_board(id)? {
            Some(stored) => Some(
                serde_json::from_str(&stored.document_json).map_err(|_| CoreError::Unavailable)?,
            ),
            None => None,
        };
        let mut omitted: Vec<&str> = ALWAYS_OMITTED.to_vec();
        if !opts.include_private_notes {
            omitted.push("private notes");
        }
        let note = opts
            .include_private_notes
            .then_some(strategy.note_markdown.as_str())
            .filter(|n| !n.trim().is_empty());
        let side = strategy.summary.side.as_db_str();
        let content = crate::export_pdf::SheetContent {
            title: &strategy.summary.name,
            map: &strategy.summary.map,
            side,
            objective: &strategy.objective,
            note,
            board: board.as_ref(),
            omitted: &omitted,
        };
        Ok(crate::export_pdf::strategy_sheet(&content))
    }
}
