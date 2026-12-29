//! Export and import commands (T13). Files are written into the workspace's `exports` folder, never
//! to a path the UI names, and the reply gives the path so the coach can find it. The strategy's
//! private note is left out unless the request asks for it.

use std::path::PathBuf;
use tauri_plugin_dialog::DialogExt;

use coach_core::export::{ExportOptions, ImportSummary, MAX_IMPORT_BYTES};
use coach_core::{CoreError, StrategyId, WireError};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::worker::DbWorker;

type R<T> = Result<T, WireError>;

/// Largest PNG the app will write, in bytes. A 4K board is well below this.
const MAX_PNG_BYTES: usize = 30_000_000;
const EXPORT_DIR: &str = "exports";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportedFile {
    pub path: String,
    pub bytes: usize,
}

fn export_dir(app: &AppHandle) -> R<PathBuf> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|_| CoreError::Unavailable.to_wire())?
        .join(EXPORT_DIR);
    std::fs::create_dir_all(&dir).map_err(|_| CoreError::Unavailable.to_wire())?;
    Ok(dir)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// A file name from the strategy name: ASCII letters, digits and dashes only, plus the time.
fn file_name(stem: &str, ext: &str) -> String {
    let mut slug: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    while slug.contains("--") {
        slug = slug.replace("--", "-");
    }
    let slug = slug.trim_matches('-');
    let slug: String = slug.chars().take(60).collect();
    let slug = if slug.is_empty() {
        "strategy".to_owned()
    } else {
        slug
    };
    format!("{slug}-{}.{ext}", now_ms())
}

fn parse_id(raw: &str) -> R<StrategyId> {
    StrategyId::parse(raw).ok_or_else(|| {
        CoreError::Validation {
            field: "strategyId",
            reason: "not a valid strategy id".into(),
        }
        .to_wire()
    })
}

fn write_export(app: &AppHandle, name: &str, bytes: &[u8]) -> R<ExportedFile> {
    let path = export_dir(app)?.join(name);
    std::fs::write(&path, bytes).map_err(|_| CoreError::Unavailable.to_wire())?;
    Ok(ExportedFile {
        path: path.to_string_lossy().into_owned(),
        bytes: bytes.len(),
    })
}

#[tauri::command]
pub async fn export_strategy_json(
    app: AppHandle,
    db: State<'_, DbWorker>,
    strategy_id: String,
    include_private_notes: bool,
) -> R<ExportedFile> {
    let id = parse_id(&strategy_id)?;
    let now = now_ms();
    let assets = app
        .path()
        .app_data_dir()
        .map_err(|_| CoreError::Unavailable.to_wire())?
        .join("assets");
    let opts = ExportOptions {
        include_private_notes,
    };
    let (stem, text) = db
        .run(move |s| {
            let value = s.export_strategy_with_pictures(&assets, &id, opts, now)?;
            let stem = value["strategy"]["name"]
                .as_str()
                .unwrap_or("strategy")
                .to_owned();
            Ok((
                stem,
                serde_json::to_string_pretty(&value).map_err(|_| CoreError::Unavailable)?,
            ))
        })
        .await
        .map_err(|e| e.to_wire())?;
    write_export(&app, &file_name(&stem, "json"), text.as_bytes())
}

#[tauri::command]
pub async fn export_strategy_pdf(
    app: AppHandle,
    db: State<'_, DbWorker>,
    strategy_id: String,
    include_private_notes: bool,
) -> R<ExportedFile> {
    let id = parse_id(&strategy_id)?;
    let opts = ExportOptions {
        include_private_notes,
    };
    let assets = crate::commands_assets::assets_dir(&app)?;
    let (stem, bytes) = db
        .run(move |s| {
            let name = s.get_strategy(&id)?.summary.name;
            Ok((name, s.export_strategy_pdf(&id, opts, &assets)?))
        })
        .await
        .map_err(|e| e.to_wire())?;
    write_export(&app, &file_name(&stem, "pdf"), &bytes)
}

/// Writes a PNG that the screen rendered. Only PNG files are accepted, checked by their signature.
#[tauri::command]
pub async fn export_write_png(app: AppHandle, stem: String, bytes: Vec<u8>) -> R<ExportedFile> {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    if bytes.len() > MAX_PNG_BYTES || !bytes.starts_with(&SIGNATURE) {
        return Err(CoreError::Validation {
            field: "image",
            reason: "not a PNG image within the size limit".into(),
        }
        .to_wire());
    }
    write_export(&app, &file_name(&stem, "png"), &bytes)
}

#[tauri::command]
pub async fn strategy_import_json(
    app: AppHandle,
    db: State<'_, DbWorker>,
    text: String,
) -> R<ImportSummary> {
    if text.len() > MAX_IMPORT_BYTES {
        return Err(CoreError::Validation {
            field: "file",
            reason: "the file is too large to import".into(),
        }
        .to_wire());
    }
    let now = now_ms();
    let assets = app
        .path()
        .app_data_dir()
        .map_err(|_| CoreError::Unavailable.to_wire())?
        .join("assets");
    db.run(move |s| s.import_strategy_with_pictures(&assets, &text, now))
        .await
        .map_err(|e| e.to_wire())
}

/// Copies an export the app wrote into its exports folder to a location the coach picks in a native
/// save dialog. The dialog runs here, so the webview never chooses a path. Only files inside the
/// exports folder with a png, pdf or json extension can be copied. Cancelling returns `None`.
#[tauri::command]
pub async fn export_save_copy(app: AppHandle, path: String) -> R<Option<ExportedFile>> {
    let dir = export_dir(&app)?;
    let invalid = || {
        CoreError::Validation {
            field: "path",
            reason: "only a file from the exports folder can be saved".into(),
        }
        .to_wire()
    };
    let source = std::fs::canonicalize(&path).map_err(|_| invalid())?;
    let dir = std::fs::canonicalize(&dir).map_err(|_| CoreError::Unavailable.to_wire())?;
    if !source.starts_with(&dir) {
        return Err(invalid());
    }
    let (label, ext) = match source
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("png") => ("PNG image", "png"),
        Some("pdf") => ("PDF document", "pdf"),
        Some("json") => ("JSON file", "json"),
        _ => return Err(invalid()),
    };
    let suggested = source
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("export")
        .to_owned();
    let dialog_app = app.clone();
    let chosen = tauri::async_runtime::spawn_blocking(move || {
        dialog_app
            .dialog()
            .file()
            .set_file_name(&suggested)
            .add_filter(label, &[ext])
            .blocking_save_file()
    })
    .await
    .map_err(|_| CoreError::Unavailable.to_wire())?;
    let Some(chosen) = chosen else {
        return Ok(None);
    };
    let target = chosen
        .into_path()
        .map_err(|_| CoreError::Unavailable.to_wire())?;
    std::fs::copy(&source, &target).map_err(|_| CoreError::Unavailable.to_wire())?;
    let bytes = std::fs::metadata(&target)
        .map(|m| usize::try_from(m.len()).unwrap_or(usize::MAX))
        .unwrap_or(0);
    Ok(Some(ExportedFile {
        path: target.to_string_lossy().into_owned(),
        bytes,
    }))
}
