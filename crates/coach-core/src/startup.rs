//! Opening the workspace at launch. Failures are returned as data, never as a panic, so the app
//! can show what happened and offer a restore instead of closing without a window.

use std::path::{Path, PathBuf};

use crate::backup::{apply_pending_restore, snapshot_before_migration};
use crate::storage::Store;

/// Why the workspace could not open. The data file itself is left as it was.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupFailure {
    pub message: String,
    pub data_path: String,
    pub snapshot_path: Option<String>,
}

/// Opens the workspace, applying a staged restore and taking a pre-migration snapshot first.
pub fn open_for_startup(path: &Path) -> Result<Store, StartupFailure> {
    let failure = |message: String, snapshot: Option<PathBuf>| StartupFailure {
        message,
        data_path: path.display().to_string(),
        snapshot_path: snapshot.map(|p| p.display().to_string()),
    };
    apply_pending_restore(path)
        .map_err(|e| failure(format!("A staged restore could not be applied: {e}"), None))?;
    let snapshot = match snapshot_before_migration(path) {
        Ok(s) => s,
        Err(e) => {
            return Err(failure(
                format!("The data could not be copied before upgrading: {e}"),
                None,
            ));
        }
    };
    Store::open(path).map_err(|e| failure(e.to_string(), snapshot))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::MIGRATIONS;

    #[test]
    fn failed_migration_reports_intact_data_and_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        let live = dir.path().join("workspace.sqlite3");
        {
            // Build the current schema, then pretend the file is one version behind. The next
            // migration then fails against tables that already exist, which is a real rollback case.
            let _store = Store::open(&live).unwrap();
        }
        let latest = MIGRATIONS.last().unwrap().version;
        {
            let c = rusqlite::Connection::open(&live).unwrap();
            c.pragma_update(None, "user_version", latest - 1).unwrap();
        }

        let failure = open_for_startup(&live).err().expect("open must fail");
        assert!(
            failure.message.contains("rolled back"),
            "message: {}",
            failure.message
        );
        assert_eq!(failure.data_path, live.display().to_string());
        let snapshot = PathBuf::from(failure.snapshot_path.expect("snapshot is reported"));
        assert!(snapshot.exists(), "snapshot file must exist");

        // The live file still reports the older version: nothing was half-applied.
        let c = rusqlite::Connection::open_with_flags(
            &live,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        let v: i64 = c
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, latest - 1);
    }

    #[test]
    fn a_healthy_database_opens_without_failure() {
        let dir = tempfile::tempdir().unwrap();
        let live = dir.path().join("workspace.sqlite3");
        assert!(open_for_startup(&live).is_ok());
        assert!(open_for_startup(&live).is_ok());
    }
}
