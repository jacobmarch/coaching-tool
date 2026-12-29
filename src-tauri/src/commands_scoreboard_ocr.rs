//! Screenshot reading for the scoreboard import. The PNG is chosen in a native dialog, read by the
//! local OCR engine and returned as preview text. Nothing is saved here: the coach checks the text
//! in the import preview and commits it with the usual paste rules.

use coach_core::ocr::{MAX_IMAGE_BYTES, OcrImport, read_scoreboard_png};
use coach_core::{CoreError, WireError};
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

use crate::ocr_engine::WindowsOcr;

type R<T> = Result<T, WireError>;

#[tauri::command]
pub async fn scoreboard_read_screenshot(app: AppHandle) -> R<Option<OcrImport>> {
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
    if meta.len() > MAX_IMAGE_BYTES as u64 {
        return Err(CoreError::Validation {
            field: "image",
            reason: "image is larger than 8 MB".into(),
        }
        .to_wire());
    }
    let bytes = std::fs::read(&path).map_err(|_| unreadable())?;
    let result =
        tauri::async_runtime::spawn_blocking(move || read_scoreboard_png(&WindowsOcr, &bytes))
            .await
            .map_err(|_| CoreError::Unavailable.to_wire())?;
    result.map(Some).map_err(|e| e.to_wire())
}
