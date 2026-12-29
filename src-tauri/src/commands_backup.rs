//! IPC commands for local backup and restore (T25). Backups live in one fixed folder inside the
//! app data directory. The UI can only name a file from that folder, never a path.

use std::path::PathBuf;
use std::time::UNIX_EPOCH;

use coach_core::backup::{BackupInfo, is_backup_name, stage_restore, write_backup_with_assets};
use coach_core::{CoreError, WireError};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::worker::DbWorker;

type R<T> = Result<T, WireError>;

const BACKUP_DIR: &str = "backups";
const LIVE_DB: &str = "workspace.sqlite3";

fn app_dir(app: &AppHandle) -> R<PathBuf> {
    app.path()
        .app_data_dir()
        .map_err(|_| CoreError::Unavailable.to_wire())
}

fn backup_dir(app: &AppHandle) -> R<PathBuf> {
    let dir = app_dir(app)?.join(BACKUP_DIR);
    std::fs::create_dir_all(&dir).map_err(|_| CoreError::Unavailable.to_wire())?;
    Ok(dir)
}

fn unix_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupCreated {
    pub name: String,
    pub info: BackupInfo,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupEntry {
    pub name: String,
    pub bytes: u64,
    pub modified_unix: u64,
}

#[tauri::command]
pub async fn backup_create(app: AppHandle, db: State<'_, DbWorker>) -> R<BackupCreated> {
    let dir = backup_dir(&app)?;
    let name = format!("coach-{}.sqlite3", unix_seconds());
    let dest = dir.join(&name);
    let assets = app_dir(&app)?.join("assets");
    let info = db
        .run(move |s| write_backup_with_assets(s, &dest, Some(&assets)))
        .await
        .map_err(|e| e.to_wire())?;
    Ok(BackupCreated { name, info })
}

#[tauri::command]
pub async fn backup_list(app: AppHandle) -> R<Vec<BackupEntry>> {
    let dir = backup_dir(&app)?;
    let mut out: Vec<BackupEntry> = std::fs::read_dir(&dir)
        .map_err(|_| CoreError::Unavailable.to_wire())?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            if !is_backup_name(&name) {
                return None;
            }
            let meta = entry.metadata().ok()?;
            let modified_unix = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            Some(BackupEntry {
                name,
                bytes: meta.len(),
                modified_unix,
            })
        })
        .collect();
    out.sort_by(|a, b| {
        b.modified_unix
            .cmp(&a.modified_unix)
            .then(b.name.cmp(&a.name))
    });
    Ok(out)
}

/// The staged restore, and whether its checksums were checked against a manifest.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StagedRestore {
    pub info: BackupInfo,
    pub checksum_verified: bool,
}

/// Stages a restore. The swap happens the next time the app starts, so the open database is
/// never replaced underneath the running worker.
#[tauri::command]
pub async fn backup_stage_restore(app: AppHandle, name: String) -> R<StagedRestore> {
    if !is_backup_name(&name) {
        return Err(CoreError::Validation {
            field: "backup",
            reason: "that is not a backup file".into(),
        }
        .to_wire());
    }
    let src: PathBuf = backup_dir(&app)?.join(&name);
    let live: PathBuf = app_dir(&app)?.join(LIVE_DB);
    let (info, checksum_verified) =
        tauri::async_runtime::spawn_blocking(move || stage_restore(&src, &live))
            .await
            .map_err(|_| CoreError::Unavailable.to_wire())?
            .map_err(|e| e.to_wire())?;
    Ok(StagedRestore {
        info,
        checksum_verified,
    })
}
