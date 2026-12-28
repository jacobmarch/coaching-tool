//! Local backup and restore (T25). Backups are whole-database copies made with `VACUUM INTO`,
//! so they are consistent and compact. A restore is staged as a pending file and swapped in
//! at startup, before any connection is open, so the live database is never replaced while in use.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};

use crate::error::{CoreError, CoreResult};
use crate::storage::{MIGRATIONS, Store};

const PENDING_SUFFIX: &str = "restore-pending";
const PREVIOUS_SUFFIX: &str = "before-restore";

/// What a backup file holds, checked before it is trusted.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub schema_version: i64,
    pub bytes: u64,
}

/// Only names this module creates are accepted from the UI, so a name can never point outside
/// the backup folder.
pub fn is_backup_name(name: &str) -> bool {
    name.len() <= 80
        && name.starts_with("coach-")
        && name.ends_with(".sqlite3")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
        && !name.contains("..")
}

/// Writes a consistent copy of the open database to `dest`. `dest` must not exist yet.
pub fn write_backup(store: &Store, dest: &Path) -> CoreResult<BackupInfo> {
    if dest.exists() {
        return Err(CoreError::Validation {
            field: "backup",
            reason: "a backup with that name already exists".into(),
        });
    }
    let dest_str = dest.to_str().ok_or(CoreError::Validation {
        field: "backup",
        reason: "the backup path is not valid text".into(),
    })?;
    store.vacuum_into(dest_str)?;
    verify_file(dest)
}

/// Opens a file read-only and confirms it is an intact workspace from this or an older version.
pub fn verify_file(path: &Path) -> CoreResult<BackupInfo> {
    let invalid = |reason: &str| CoreError::Validation {
        field: "backup",
        reason: reason.to_owned(),
    };
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| invalid("the file could not be opened as a workspace"))?;
    let check: String = conn
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .map_err(|_| invalid("the file is not a readable workspace"))?;
    if check != "ok" {
        return Err(invalid("the file failed its integrity check"));
    }
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let latest = MIGRATIONS.last().map_or(0, |m| m.version);
    if version < 1 || version > latest {
        return Err(invalid("the file was made by a newer or unknown version"));
    }
    let bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    Ok(BackupInfo {
        schema_version: version,
        bytes,
    })
}

/// Checks `src` and stages it as the pending restore for `live`. The swap happens on next start.
pub fn stage_restore(src: &Path, live: &Path) -> CoreResult<BackupInfo> {
    let info = verify_file(src)?;
    let pending = sidecar(live, PENDING_SUFFIX);
    std::fs::copy(src, &pending).map_err(|_| CoreError::Validation {
        field: "backup",
        reason: "the restore could not be staged".into(),
    })?;
    Ok(info)
}

/// Runs before the database is opened. If a restore is staged, the current database (and its
/// WAL and SHM files) move aside to `*.before-restore`, and the staged file takes its place.
/// Returns true when a restore was applied.
pub fn apply_pending_restore(live: &Path) -> std::io::Result<bool> {
    let pending = sidecar(live, PENDING_SUFFIX);
    if !pending.exists() {
        return Ok(false);
    }
    for suffix in ["", "-wal", "-shm"] {
        let from = PathBuf::from(format!("{}{}", live.display(), suffix));
        if from.exists() {
            let to = PathBuf::from(format!("{}.{PREVIOUS_SUFFIX}{}", live.display(), suffix));
            std::fs::rename(&from, &to)?;
        }
    }
    std::fs::rename(&pending, live)?;
    Ok(true)
}

fn sidecar(live: &Path, suffix: &str) -> PathBuf {
    PathBuf::from(format!("{}.{suffix}", live.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_restricted_to_generated_shape() {
        assert!(is_backup_name("coach-20261228-210000.sqlite3"));
        assert!(!is_backup_name("../coach.sqlite3"));
        assert!(!is_backup_name("coach-a/b.sqlite3"));
        assert!(!is_backup_name("workspace.sqlite3"));
    }
}
