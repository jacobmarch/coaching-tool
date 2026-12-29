//! Portable strategy files (T13). A strategy exports as versioned JSON with a dependency manifest,
//! and that file imports back as a new strategy. Private material is left out unless the coach
//! asks for it: private notes are off by default, and players and observations are never included.
//! Import refuses unknown formats and newer versions instead of guessing.

use base64::Engine;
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

    /// Like `export_strategy`, and also carries the strategy's attached pictures as base64 with
    /// their checksums, so an import on another profile can rebuild the board's pictures.
    pub fn export_strategy_with_pictures(
        &self,
        assets_dir: &std::path::Path,
        id: &StrategyId,
        opts: ExportOptions,
        now_ms: i64,
    ) -> CoreResult<Value> {
        let mut value = self.export_strategy(id, opts, now_ms)?;
        let mut pictures = Vec::new();
        for info in self.list_images(id)? {
            let bytes = self.read_attached_image(assets_dir, id, &info.sha256)?;
            pictures.push(json!({
                "sha256": info.sha256,
                "displayName": info.display_name,
                "width": info.width,
                "height": info.height,
                "dataBase64": base64::engine::general_purpose::STANDARD.encode(bytes),
            }));
        }
        value["pictures"] = Value::Array(pictures);
        Ok(value)
    }

    /// Reads an export and stores it as a new strategy named "... (imported)". The board is
    /// validated like any saved board. Nothing is linked to the catalog or to existing records.
    /// An export with pictures needs `import_strategy_with_pictures`.
    pub fn import_strategy(&mut self, raw: &str, now_ms: i64) -> CoreResult<ImportSummary> {
        self.import_inner(None, raw, now_ms)
    }

    /// Like `import_strategy`, and stores the export's pictures in `assets_dir`. Every picture is
    /// checked (checksum, PNG header and size) and every picture the board uses must be present,
    /// before anything is created.
    pub fn import_strategy_with_pictures(
        &mut self,
        assets_dir: &std::path::Path,
        raw: &str,
        now_ms: i64,
    ) -> CoreResult<ImportSummary> {
        self.import_inner(Some(assets_dir), raw, now_ms)
    }

    fn import_inner(
        &mut self,
        assets_dir: Option<&std::path::Path>,
        raw: &str,
        now_ms: i64,
    ) -> CoreResult<ImportSummary> {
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
        // Check the board and the pictures before anything is stored, so a refused file leaves no
        // strategy behind.
        let board_text = match value.get("board").filter(|b| !b.is_null()) {
            Some(board) => {
                let raw_board = serde_json::to_string(board).map_err(|_| CoreError::Unavailable)?;
                validate_board_json(&raw_board)?;
                Some((raw_board, board_abilities(board).len()))
            }
            None => None,
        };
        let pictures = decode_pictures(value.get("pictures"))?;
        if !pictures.is_empty() && assets_dir.is_none() {
            return Err(validation("pictures", "this import cannot store pictures"));
        }
        if let Some(board) = value.get("board").filter(|b| !b.is_null()) {
            for sha in board_picture_hashes(board) {
                if !pictures.iter().any(|(_, _, s)| *s == sha) {
                    return Err(validation(
                        "pictures",
                        "a picture the board uses is missing from the file",
                    ));
                }
            }
        }
        let strategy = self.create_strategy(draft, now_ms)?;
        let id = strategy.summary.id.clone();
        if let Some(dir) = assets_dir {
            for (name, bytes, _) in &pictures {
                self.attach_image(dir, &id, name, bytes, now_ms)?;
            }
        }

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

/// Decodes and checks the pictures in an export: base64, size, checksum, and PNG header.
fn decode_pictures(raw: Option<&Value>) -> CoreResult<Vec<(String, Vec<u8>, String)>> {
    use base64::Engine;
    let Some(list) = raw.filter(|v| !v.is_null()) else {
        return Ok(Vec::new());
    };
    let list = list
        .as_array()
        .ok_or_else(|| validation("pictures", "the pictures list is malformed"))?;
    let mut out = Vec::new();
    for item in list {
        let sha = item
            .get("sha256")
            .and_then(Value::as_str)
            .ok_or_else(|| validation("pictures", "a picture has no checksum"))?;
        let name = item
            .get("displayName")
            .and_then(Value::as_str)
            .unwrap_or("image.png")
            .to_owned();
        let encoded = item
            .get("dataBase64")
            .and_then(Value::as_str)
            .ok_or_else(|| validation("pictures", "a picture has no data"))?;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .map_err(|_| validation("pictures", "a picture is not valid base64"))?;
        if crate::assets::sha256_hex(&bytes) != sha {
            return Err(validation(
                "pictures",
                "a picture does not match its checksum",
            ));
        }
        crate::ocr::check_png(&bytes)?;
        out.push((name, bytes, sha.to_owned()));
    }
    Ok(out)
}

/// The picture hashes a board uses: its background and its lineup pictures.
fn board_picture_hashes(board: &Value) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(sha) = board
        .pointer("/background/assetSha256")
        .and_then(Value::as_str)
    {
        out.push(sha.to_owned());
    }
    if let Some(list) = board.get("pictures").and_then(Value::as_array) {
        for p in list {
            if let Some(sha) = p.get("assetSha256").and_then(Value::as_str) {
                out.push(sha.to_owned());
            }
        }
    }
    out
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
    /// The map picture and lineup pictures of a board, decoded for the sheet. A picture that cannot
    /// be read fails the export: a sheet must never leave a picture out without saying so.
    fn sheet_pictures(
        &self,
        id: &StrategyId,
        board: Option<&Value>,
        assets_dir: &std::path::Path,
    ) -> CoreResult<Vec<crate::export_pdf::PlacedImage>> {
        let Some(board) = board else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        let mut decoded: std::collections::HashMap<String, crate::picture::RasterImage> =
            std::collections::HashMap::new();
        let mut place = |store: &Store, sha: &str, x: f64, y: f64, w: f64| -> CoreResult<()> {
            if !decoded.contains_key(sha) {
                let bytes = store.read_attached_image(assets_dir, id, sha)?;
                decoded.insert(sha.to_owned(), crate::picture::decode_png(&bytes)?);
            }
            let raster = decoded[sha].clone();
            out.push(crate::export_pdf::PlacedImage { raster, x, y, w });
            Ok(())
        };
        if let Some(sha) = board
            .get("background")
            .and_then(|bg| bg.get("assetSha256"))
            .and_then(Value::as_str)
        {
            place(self, sha, 0.0, 0.0, 1.0)?;
        }
        for pic in board
            .get("pictures")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(sha) = pic.get("assetSha256").and_then(Value::as_str) else {
                continue;
            };
            let x = pic
                .pointer("/position/x")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let y = pic
                .pointer("/position/y")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let w = pic.get("width").and_then(Value::as_f64).unwrap_or(0.0);
            if !(x.is_finite() && y.is_finite() && w.is_finite()) {
                continue;
            }
            place(self, sha, x, y, w)?;
        }
        Ok(out)
    }

    /// A one-page PDF sheet for a strategy's current draft and board. Notes appear only when asked.
    pub fn export_strategy_pdf(
        &self,
        id: &StrategyId,
        opts: ExportOptions,
        assets_dir: &std::path::Path,
    ) -> CoreResult<Vec<u8>> {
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
        let images = self.sheet_pictures(id, board.as_ref(), assets_dir)?;
        let board_aspect = board
            .as_ref()
            .and_then(|b| b.get("background"))
            .and_then(|bg| Some(bg.get("widthPx")?.as_f64()? / bg.get("heightPx")?.as_f64()?))
            .filter(|a| a.is_finite() && *a > 0.0)
            .unwrap_or(16.0 / 9.0);
        let content = crate::export_pdf::SheetContent {
            board_aspect,
            images: &images,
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
