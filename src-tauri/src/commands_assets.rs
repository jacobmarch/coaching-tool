//! Pictures attached to strategies. The file is chosen in a native dialog, so the webview never
//! gets a path or new permissions. Only PNG files up to 8 MB are read, and the core checks the
//! bytes again before anything is written.

use std::path::{Path, PathBuf};

use coach_core::assets::AssetInfo;
use coach_core::{CoreError, StrategyId, WireError};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::worker::DbWorker;

type R<T> = Result<T, WireError>;

const MAX_PICK_BYTES: u64 = 8 * 1024 * 1024;

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

fn parse_id(raw: &str) -> R<StrategyId> {
    StrategyId::parse(raw).ok_or_else(|| {
        CoreError::Validation {
            field: "id",
            reason: "not a valid strategy id".into(),
        }
        .to_wire()
    })
}

pub(crate) fn assets_dir(app: &AppHandle) -> R<PathBuf> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|_| CoreError::Unavailable.to_wire())?
        .join("assets"))
}

fn file_label(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("image.png")
        .to_owned()
}

/// Opens a native picker for a PNG and attaches it. Returns None when the person cancels.
#[tauri::command]
pub async fn strategy_attach_image(
    app: AppHandle,
    db: State<'_, DbWorker>,
    id: String,
) -> R<Option<AssetInfo>> {
    let id = parse_id(&id)?;
    let dialog_app = app.clone();
    let chosen = tauri::async_runtime::spawn_blocking(move || {
        dialog_app
            .dialog()
            .file()
            .add_filter("PNG image", &["png"])
            .blocking_pick_file()
    })
    .await
    .map_err(|_| CoreError::Unavailable.to_wire())?;
    let Some(chosen) = chosen else {
        return Ok(None);
    };
    let path = chosen.into_path().map_err(|_| {
        CoreError::Validation {
            field: "image",
            reason: "that file cannot be read".into(),
        }
        .to_wire()
    })?;
    let unreadable = || {
        CoreError::Validation {
            field: "image",
            reason: "that file could not be opened; choose the PNG again".into(),
        }
        .to_wire()
    };
    let meta = std::fs::metadata(&path).map_err(|_| unreadable())?;
    if meta.len() > MAX_PICK_BYTES {
        return Err(CoreError::Validation {
            field: "image",
            reason: "image is larger than 8 MB".into(),
        }
        .to_wire());
    }
    let bytes = std::fs::read(&path).map_err(|_| unreadable())?;
    let label = file_label(&path);
    let dir = assets_dir(&app)?;
    db.run(move |s| {
        s.attach_image(&dir, &id, &label, &bytes, now_ms())
            .map(Some)
    })
    .await
    .map_err(|e| e.to_wire())
}

/// The picture as a PNG data URL, for drawing on the board. Only pictures attached to this strategy.
#[tauri::command]
pub async fn strategy_image_data(
    app: AppHandle,
    db: State<'_, DbWorker>,
    id: String,
    sha256: String,
) -> R<String> {
    use base64::Engine;
    let id = parse_id(&id)?;
    let dir = assets_dir(&app)?;
    let bytes = db
        .run(move |s| s.read_attached_image(&dir, &id, &sha256))
        .await
        .map_err(|e| e.to_wire())?;
    Ok(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

#[tauri::command]
pub async fn strategy_images(db: State<'_, DbWorker>, id: String) -> R<Vec<AssetInfo>> {
    let id = parse_id(&id)?;
    db.run(move |s| s.list_images(&id))
        .await
        .map_err(|e| e.to_wire())
}
