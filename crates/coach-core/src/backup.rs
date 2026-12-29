//! Local backup and restore (T25). Backups are whole-database copies made with `VACUUM INTO`,
//! so they are consistent and compact. A restore is staged as a pending file and swapped in
//! at startup, before any connection is open, so the live database is never replaced while in use.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};
use sha2::{Digest, Sha256};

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
    pub sha256: String,
}

pub const MANIFEST_FORMAT: &str = "coach-backup-manifest";
pub const MANIFEST_FORMAT_VERSION: i64 = 1;
/// Tables whose row counts the manifest records. A restore recounts them and must match.
pub const COUNTED_TABLES: [&str; 12] = [
    "strategy",
    "player",
    "team",
    "match_session",
    "match_map",
    "match_round",
    "strategy_attempt",
    "practice_plan",
    "objective",
    "film_video",
    "film_marker",
    "observation",
];

/// One file a record refers to, stored beside the backup under `<backup>-assets/`. The app stores
/// no such files yet, so the list is empty; restore still checks every entry that is listed.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetEntry {
    pub relative_path: String,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub format: String,
    pub format_version: i64,
    pub created_at_secs: u64,
    pub schema_version: i64,
    pub database_sha256: String,
    pub database_bytes: u64,
    pub row_counts: Vec<(String, i64)>,
    pub assets: Vec<AssetEntry>,
}

pub fn manifest_path(backup: &Path) -> PathBuf {
    PathBuf::from(format!("{}.manifest.json", backup.display()))
}

pub fn assets_dir(backup: &Path) -> PathBuf {
    assets_dir_path(backup)
}

fn assets_dir_path(backup: &Path) -> PathBuf {
    PathBuf::from(format!("{}-assets", backup.display()))
}

/// Folder beside the live database where pictures from a staged restore wait until the swap.
pub const PENDING_ASSETS_DIR: &str = "assets-pending";

pub fn sha256_file(path: &Path) -> CoreResult<String> {
    let mut file = std::fs::File::open(path).map_err(|_| CoreError::Unavailable)?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher).map_err(|_| CoreError::Unavailable)?;
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

fn count_rows(path: &Path) -> CoreResult<Vec<(String, i64)>> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut out = Vec::with_capacity(COUNTED_TABLES.len());
    for table in COUNTED_TABLES {
        let n: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?;
        out.push((table.to_owned(), n));
    }
    Ok(out)
}

fn build_manifest(
    db: &Path,
    schema_version: i64,
    bytes: u64,
    sha: &str,
    assets: Vec<AssetEntry>,
) -> CoreResult<Manifest> {
    Ok(Manifest {
        format: MANIFEST_FORMAT.into(),
        format_version: MANIFEST_FORMAT_VERSION,
        created_at_secs: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
        schema_version,
        database_sha256: sha.to_owned(),
        database_bytes: bytes,
        row_counts: count_rows(db)?,
        assets,
    })
}

/// Checks a backup against its manifest: the file hash, size, schema version, row counts, and each
/// listed asset. Any mismatch is refused, and nothing is changed by this check.
pub fn verify_against_manifest(backup: &Path) -> CoreResult<Manifest> {
    let invalid = |reason: &str| CoreError::Validation {
        field: "backup",
        reason: reason.to_owned(),
    };
    let text = std::fs::read_to_string(manifest_path(backup)).map_err(|_| {
        invalid("this backup has no manifest, so it cannot be checked; make a new backup")
    })?;
    let manifest: Manifest =
        serde_json::from_str(&text).map_err(|_| invalid("the backup manifest is not readable"))?;
    if manifest.format != MANIFEST_FORMAT || manifest.format_version != MANIFEST_FORMAT_VERSION {
        return Err(invalid("the backup manifest is from an unknown format"));
    }
    let bytes = std::fs::metadata(backup).map(|m| m.len()).unwrap_or(0);
    if bytes != manifest.database_bytes {
        return Err(invalid("the backup file size does not match its manifest"));
    }
    if sha256_file(backup)? != manifest.database_sha256 {
        return Err(invalid("the backup file was altered after it was made"));
    }
    let info = verify_file(backup)?;
    if info.schema_version != manifest.schema_version {
        return Err(invalid("the backup schema does not match its manifest"));
    }
    if count_rows(backup)? != manifest.row_counts {
        return Err(invalid("the backup row counts do not match its manifest"));
    }
    let dir = assets_dir(backup);
    for asset in &manifest.assets {
        let rel = Path::new(&asset.relative_path);
        let safe = rel
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)));
        if !safe {
            return Err(invalid("the backup lists an asset outside its folder"));
        }
        let file = dir.join(rel);
        let meta = std::fs::metadata(&file)
            .map_err(|_| invalid("a file the backup refers to is missing"))?;
        if meta.len() != asset.bytes || sha256_file(&file)? != asset.sha256 {
            return Err(invalid("a file the backup refers to was altered"));
        }
    }
    Ok(manifest)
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
    write_backup_with_assets(store, dest, None)
}

/// Like `write_backup`, and also copies every picture the database refers to from `assets_dir`
/// into the backup's asset folder. A missing picture refuses the backup rather than making an
/// incomplete one.
pub fn write_backup_with_assets(
    store: &Store,
    dest: &Path,
    assets_dir: Option<&Path>,
) -> CoreResult<BackupInfo> {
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
    let partial_assets = PathBuf::from(format!("{}.partial", assets_dir_path(dest).display()));
    let _ = std::fs::remove_dir_all(&partial_assets);
    let result = store.vacuum_into(partial_str).and_then(|()| {
        let info = verify_file(&partial)?;
        let sha = sha256_file(&partial)?;
        let mut entries = Vec::new();
        for (asset_sha, bytes) in store.referenced_image_files()? {
            let from = assets_dir
                .map(|d| d.join(crate::assets::file_name_for(&asset_sha)))
                .ok_or(CoreError::Unavailable)?;
            if !from.exists() {
                return Err(CoreError::Validation {
                    field: "backup",
                    reason: "a picture on a strategy is missing from the app's files".into(),
                });
            }
            std::fs::create_dir_all(&partial_assets).map_err(|_| CoreError::Unavailable)?;
            let rel = crate::assets::file_name_for(&asset_sha);
            std::fs::copy(&from, partial_assets.join(&rel)).map_err(|_| CoreError::Unavailable)?;
            entries.push(AssetEntry {
                relative_path: rel,
                sha256: asset_sha,
                bytes,
            });
        }
        let manifest = build_manifest(&partial, info.schema_version, info.bytes, &sha, entries)?;
        let json = serde_json::to_string_pretty(&manifest).map_err(|_| CoreError::Unavailable)?;
        Ok((
            BackupInfo {
                sha256: sha,
                ..info
            },
            json,
        ))
    });
    match result {
        Ok((info, json)) => {
            let save_failed = |_| CoreError::Validation {
                field: "backup",
                reason: "the backup could not be saved".into(),
            };
            std::fs::rename(&partial, dest).map_err(save_failed)?;
            if partial_assets.exists() {
                std::fs::rename(&partial_assets, assets_dir_path(dest)).map_err(save_failed)?;
            }
            std::fs::write(manifest_path(dest), json).map_err(save_failed)?;
            Ok(info)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&partial);
            let _ = std::fs::remove_dir_all(&partial_assets);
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
pub fn automatic_backup(
    store: &Store,
    dir: &Path,
    assets: &Path,
    now_secs: u64,
) -> CoreResult<Option<String>> {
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
    write_backup_with_assets(store, &dir.join(&name), Some(assets))?;
    for old in auto.iter().skip(AUTO_KEEP - 1) {
        let file = dir.join(format!("{AUTO_PREFIX}{old}.sqlite3"));
        let _ = std::fs::remove_file(manifest_path(&file));
        let _ = std::fs::remove_dir_all(assets_dir(&file));
        let _ = std::fs::remove_file(&file);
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
        sha256: String::new(),
    })
}

/// Checks `src` and stages it as the pending restore for `live`. The swap happens on next start.
///
/// A backup with a manifest must pass the manifest check first. A backup without one (made by an
/// earlier build) is still accepted after the integrity and schema checks; the returned flag is
/// false in that case, so the caller can warn that its checksums could not be verified.
pub fn stage_restore(src: &Path, live: &Path) -> CoreResult<(BackupInfo, bool)> {
    let checksum_verified = manifest_path(src).exists();
    let manifest = if checksum_verified {
        Some(verify_against_manifest(src)?)
    } else {
        None
    };
    let info = verify_file(src)?;
    if let Some(manifest) = &manifest {
        let staged_dir = live
            .parent()
            .map(|p| p.join(PENDING_ASSETS_DIR))
            .ok_or(CoreError::Unavailable)?;
        let _ = std::fs::remove_dir_all(&staged_dir);
        std::fs::create_dir_all(&staged_dir).map_err(|_| CoreError::Unavailable)?;
        for asset in &manifest.assets {
            std::fs::copy(
                assets_dir_path(src).join(&asset.relative_path),
                staged_dir.join(&asset.relative_path),
            )
            .map_err(|_| CoreError::Validation {
                field: "backup",
                reason: "a picture in the backup could not be staged".into(),
            })?;
        }
    }
    let pending = sidecar(live, PENDING_SUFFIX);
    std::fs::copy(src, &pending).map_err(|_| CoreError::Validation {
        field: "backup",
        reason: "the restore could not be staged".into(),
    })?;
    Ok((info, checksum_verified))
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
    if let Some(parent) = live.parent() {
        let staged = parent.join(PENDING_ASSETS_DIR);
        if staged.is_dir() {
            let target = parent.join("assets");
            std::fs::create_dir_all(&target)?;
            for entry in std::fs::read_dir(&staged)? {
                let entry = entry?;
                std::fs::rename(entry.path(), target.join(entry.file_name()))?;
            }
            std::fs::remove_dir(&staged)?;
        }
    }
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
