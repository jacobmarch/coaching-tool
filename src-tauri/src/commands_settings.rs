//! App information for the Settings screen. Read-only: it reports where the app keeps its data and
//! never changes a setting.

use serde::Serialize;
use tauri::{AppHandle, Manager};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub data_dir: String,
    pub exports_dir: String,
    pub database_file: String,
}

#[tauri::command]
pub fn app_info(app: AppHandle) -> AppInfo {
    let data = app
        .path()
        .app_data_dir()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let exports = std::path::Path::new(&data).join("exports");
    let database = std::path::Path::new(&data).join("workspace.sqlite3");
    AppInfo {
        version: env!("CARGO_PKG_VERSION").into(),
        data_dir: data,
        exports_dir: exports.to_string_lossy().into_owned(),
        database_file: database.to_string_lossy().into_owned(),
    }
}
