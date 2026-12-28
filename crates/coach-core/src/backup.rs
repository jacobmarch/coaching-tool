//! Local backup and restore (T25). Backups are whole-database copies made with `VACUUM INTO`,
//! so they are consistent and compact. A restore is staged as a pending file and swapped in
//! at startup, before any connection is open, so the live database is never replaced while in use.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};

use crate::error::{CoreError, CoreResult};
use crate::storage::{MIGRATIONS, Store};

const PENDING_SUFFIX: &str = "restore-pending";
const PREVIOUS_SUFFIX: &str = "before-restore";
const PARTIAL_SUFFIX: &str = "partial";

pub const AUTO_PREFIX: &str = "coach-auto-";
/// Newest automatic backups kept. Older automatic ones are deleted after a new one is written.
pub const AUTO_KEEP: usize = 7;
/// An automatic backup is made when the newest one is at least this old.
pub const AUTO_MAX_AGE_SECS: u64 = 24 * 60 * 60;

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
///
/// The copy is written to a `.partial` file, checked, and only then renamed into place. An
/// interrupted write leaves only the `.partial` file, which is removed on the next attempt and is
/// never listed as a backup.
pub fn write_backup(store: &Store, dest: &Path) -> CoreResult<BackupInfo> {
    if dest.exists() {
        return Err(CoreError::Validation {
            field: "backup",
            reason: "a backup with that name already exists".into(),
        });
    }
    let partial = sidecar(dest, PARTIAL_SUFFIX);
    let _ = std::fs::remove_file(&partial);
    let partial_str = partial.to_str().ok_or(CoreError::Validation {
        field: "backup",
        reason: "the backup path is not valid text".into(),
    })?;
    let result = store
        .vacuum_into(partial_str)
        .and_then(|()| verify_file(&partial));
    match result {
        Ok(info) => {
            std::fs::rename(&partial, dest).map_err(|_| CoreError::Validation {
                field: "backup",
                reason: "the backup could not be saved".into(),
            })?;
            Ok(info)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&partial);
            Err(e)
        }
    }
}

/// Makes a copy of the database just before a migration runs, so a failed upgrade can be undone
/// by restoring it. Returns the snapshot path, or None when there is nothing to protect yet.
pub fn snapshot_before_migration(live: &Path) -> std::io::Result<Option<PathBuf>> {
    if !live.exists() {
        return Ok(None);
    }
    let conn = Connection::open_with_flags(live, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(std::io::Error::other)?;
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(std::io::Error::other)?;
    let latest = MIGRATIONS.last().map_or(0, |m| m.version);
    if version < 1 || version >= latest {
        return Ok(None);
    }
    let dest = live.with_file_name(format!("workspace.before-migration-v{version}.sqlite3"));
    if dest.exists() {
        return Ok(Some(dest));
    }
    let dest_str = dest
        .to_str()
        .ok_or_else(|| std::io::Error::other("path is not text"))?;
    conn.execute("VACUUM INTO ?1", [dest_str])
        .map_err(std::io::Error::other)?;
    Ok(Some(dest))
}

/// Automatic backups: at most one a day, keeping the newest `AUTO_KEEP`. Manual backups are never
/// pruned. Returns the new backup's name when one was written.
pub fn automatic_backup(store: &Store, dir: &Path, now_secs: u64) -> CoreResult<Option<String>> {
    let mut auto: Vec<u64> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(Result::ok)
                .filter_map(|e| e.file_name().into_string().ok())
                .filter_map(|n| auto_secs(&n))
                .collect()
        })
        .unwrap_or_default();
    auto.sort_unstable_by(|a, b| b.cmp(a));
    if auto
        .first()
        .is_some_and(|&newest| now_secs < newest + AUTO_MAX_AGE_SECS)
    {
        return Ok(None);
    }
    let name = format!("{AUTO_PREFIX}{now_secs}.sqlite3");
    write_backup(store, &dir.join(&name))?;
    for old in auto.iter().skip(AUTO_KEEP - 1) {
        let _ = std::fs::remove_file(dir.join(format!("{AUTO_PREFIX}{old}.sqlite3")));
    }
    Ok(Some(name))
}

fn auto_secs(name: &str) -> Option<u64> {
    name.strip_prefix(AUTO_PREFIX)?
        .strip_suffix(".sqlite3")?
        .parse()
        .ok()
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
