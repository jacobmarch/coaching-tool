//! Images attached to strategies: map screenshots and lineup pictures.
//!
//! Files are stored by content hash in the app's assets folder, so the same picture is kept once.
//! Only PNG is accepted, checked by its header and size limits before anything is written.
//! Backups copy every referenced file and list it in their manifest.

use std::path::Path;

use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::error::{CoreError, CoreResult};
use crate::ids::StrategyId;
use crate::ocr::check_png;
use crate::storage::Store;

pub const MAX_DISPLAY_NAME_CHARS: usize = 120;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetInfo {
    pub id: String,
    pub strategy_id: String,
    pub sha256: String,
    pub bytes: u64,
    pub width: u32,
    pub height: u32,
    pub display_name: String,
    pub created_at_ms: i64,
}

/// The file name stored with a picture: the last path part, trimmed and length-limited.
pub fn display_name_for(raw: &str) -> String {
    let last = raw.rsplit(['/', '\\']).next().unwrap_or("").trim();
    let name: String = if last.is_empty() {
        "image.png".into()
    } else {
        last.chars().take(MAX_DISPLAY_NAME_CHARS).collect()
    };
    name
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn file_name_for(sha256: &str) -> String {
    format!("{sha256}.png")
}

fn info_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<AssetInfo> {
    Ok(AssetInfo {
        id: row.get(0)?,
        strategy_id: row.get(1)?,
        sha256: row.get(2)?,
        bytes: row.get::<_, i64>(3)?.max(0) as u64,
        width: row.get::<_, i64>(4)?.max(0) as u32,
        height: row.get::<_, i64>(5)?.max(0) as u32,
        display_name: row.get(6)?,
        created_at_ms: row.get(7)?,
    })
}

const COLUMNS: &str = "id, strategy_id, sha256, bytes, width, height, display_name, created_at_ms";

impl Store {
    /// Stores a PNG under the assets folder and links it to a strategy. Attaching the same picture
    /// to the same strategy again returns the existing link.
    pub fn attach_image(
        &mut self,
        assets_dir: &Path,
        strategy: &StrategyId,
        raw_name: &str,
        bytes: &[u8],
        now_ms: i64,
    ) -> CoreResult<AssetInfo> {
        let (width, height) = check_png(bytes)?;
        let sha = sha256_hex(bytes);
        let name = display_name_for(raw_name);
        if self.get_strategy(strategy).is_err() {
            return Err(CoreError::NotFound { entity: "strategy" });
        }
        write_asset_file(assets_dir, &sha, bytes)?;
        let id = format!("ast_{}_{}", strategy.as_str(), &sha[..20]);
        self.conn().execute(
            "INSERT OR IGNORE INTO strategy_asset (id, strategy_id, sha256, bytes, width, height, display_name, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                id,
                strategy.as_str(),
                sha,
                bytes.len() as i64,
                i64::from(width),
                i64::from(height),
                name,
                now_ms
            ],
        )?;
        let info = self
            .conn()
            .query_row(
                &format!(
                    "SELECT {COLUMNS} FROM strategy_asset WHERE strategy_id = ?1 AND sha256 = ?2"
                ),
                params![strategy.as_str(), sha],
                info_from_row,
            )
            .optional()?;
        info.ok_or(CoreError::Unavailable)
    }

    /// The pictures attached to a strategy, oldest first.
    pub fn list_images(&self, strategy: &StrategyId) -> CoreResult<Vec<AssetInfo>> {
        let mut stmt = self.conn().prepare(&format!(
            "SELECT {COLUMNS} FROM strategy_asset WHERE strategy_id = ?1 ORDER BY created_at_ms, id"
        ))?;
        let rows = stmt.query_map(params![strategy.as_str()], info_from_row)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// The bytes of a picture attached to this strategy. Refuses a picture that is not attached,
    /// so a board cannot read files outside its own strategy.
    pub fn read_attached_image(
        &self,
        assets_dir: &Path,
        strategy: &StrategyId,
        sha256: &str,
    ) -> CoreResult<Vec<u8>> {
        let attached: i64 = self.conn().query_row(
            "SELECT COUNT(*) FROM strategy_asset WHERE strategy_id = ?1 AND sha256 = ?2",
            params![strategy.as_str(), sha256],
            |r| r.get(0),
        )?;
        if attached == 0 || sha256.len() != 64 {
            return Err(CoreError::NotFound { entity: "image" });
        }
        std::fs::read(assets_dir.join(file_name_for(sha256))).map_err(|_| CoreError::Validation {
            field: "image",
            reason: "the picture file is missing from the app's files".into(),
        })
    }

    /// Every distinct file the database refers to, with its size. Backups copy exactly these.
    pub fn referenced_image_files(&self) -> CoreResult<Vec<(String, u64)>> {
        let mut stmt = self.conn().prepare(
            "SELECT sha256, MIN(bytes) FROM strategy_asset GROUP BY sha256 ORDER BY sha256",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?.max(0) as u64))
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }
}

/// Writes the file under its hash name through a temporary file, so a half-written picture never
/// takes the name. An existing file with the same name is already correct and is left alone.
fn write_asset_file(assets_dir: &Path, sha: &str, bytes: &[u8]) -> CoreResult<()> {
    let save_failed = |_| CoreError::Validation {
        field: "image",
        reason: "the image could not be saved".into(),
    };
    std::fs::create_dir_all(assets_dir).map_err(save_failed)?;
    let target = assets_dir.join(file_name_for(sha));
    if target.exists() {
        return Ok(());
    }
    let tmp = assets_dir.join(format!(".{}.partial", file_name_for(sha)));
    std::fs::write(&tmp, bytes).map_err(save_failed)?;
    std::fs::rename(&tmp, &target).map_err(save_failed)?;
    Ok(())
}
