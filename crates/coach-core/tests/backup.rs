use coach_core::Store;
use coach_core::backup::{
    apply_pending_restore, is_backup_name, stage_restore, verify_file, write_backup,
};
use coach_core::strategy::{Side, StrategyDraft};

fn draft(name: &str) -> StrategyDraft {
    StrategyDraft {
        name: name.into(),
        map: "Ascent".into(),
        side: Side::Attack,
        objective: "Synthetic objective".into(),
        note_markdown: "Synthetic note".into(),
    }
}

#[test]
fn backup_round_trips_and_restore_swaps_on_next_start() {
    let dir = tempfile::tempdir().unwrap();
    let live = dir.path().join("workspace.sqlite3");
    let backup = dir.path().join("coach-test-1.sqlite3");

    {
        let mut store = Store::open(&live).unwrap();
        store.create_strategy(draft("Kept"), 1_000).unwrap();
        let info = write_backup(&store, &backup).unwrap();
        assert_eq!(
            info.schema_version,
            coach_core::storage::MIGRATIONS.last().unwrap().version
        );
        store
            .create_strategy(draft("Added after backup"), 2_000)
            .unwrap();
    }

    // Writing over an existing backup is refused.
    {
        let store = Store::open(&live).unwrap();
        assert!(write_backup(&store, &backup).is_err());
    }

    stage_restore(&backup, &live).unwrap();
    assert!(apply_pending_restore(&live).unwrap());
    assert!(
        !apply_pending_restore(&live).unwrap(),
        "nothing left to apply"
    );

    let restored = Store::open(&live).unwrap();
    let names: Vec<String> = restored
        .list_strategies(50)
        .unwrap()
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert_eq!(names, vec!["Kept".to_string()]);
    assert!(dir.path().join("workspace.sqlite3.before-restore").exists());
}

#[test]
fn damaged_or_foreign_files_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let junk = dir.path().join("coach-junk.sqlite3");
    std::fs::write(&junk, b"not a database at all, just text").unwrap();
    assert!(verify_file(&junk).is_err());

    let live = dir.path().join("workspace.sqlite3");
    assert!(stage_restore(&junk, &live).is_err());
    assert!(
        !dir.path()
            .join("workspace.sqlite3.restore-pending")
            .exists()
    );
}

#[test]
fn only_generated_backup_names_are_accepted() {
    assert!(is_backup_name("coach-20261228-210000.sqlite3"));
    assert!(!is_backup_name("../coach-x.sqlite3"));
    assert!(!is_backup_name("coach-x/../../y.sqlite3"));
    assert!(!is_backup_name("workspace.sqlite3"));
    assert!(!is_backup_name(""));
}

#[test]
fn automatic_backups_run_daily_and_keep_seven() {
    use coach_core::backup::{AUTO_KEEP, AUTO_MAX_AGE_SECS, AUTO_PREFIX, automatic_backup};
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let day = AUTO_MAX_AGE_SECS;
    assert!(
        automatic_backup(&store, dir.path(), 1_000_000)
            .unwrap()
            .is_some()
    );
    // Same day: nothing new.
    assert!(
        automatic_backup(&store, dir.path(), 1_000_000 + 60)
            .unwrap()
            .is_none()
    );
    for i in 1..=10u64 {
        automatic_backup(&store, dir.path(), 1_000_000 + i * day).unwrap();
    }
    let kept = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().starts_with(AUTO_PREFIX))
        .count();
    assert_eq!(kept, AUTO_KEEP);
}

#[test]
fn interrupted_backup_leaves_no_listed_file() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    // A stale partial file from an earlier interrupted write is replaced, not trusted.
    std::fs::write(dir.path().join("coach-x.sqlite3.partial"), b"half written").unwrap();
    let dest = dir.path().join("coach-x.sqlite3");
    write_backup(&store, &dest).unwrap();
    assert!(dest.exists());
    assert!(!dir.path().join("coach-x.sqlite3.partial").exists());
}

#[test]
fn snapshot_is_taken_before_an_older_database_is_migrated() {
    use coach_core::backup::snapshot_before_migration;
    let dir = tempfile::tempdir().unwrap();
    let live = dir.path().join("workspace.sqlite3");
    assert!(
        snapshot_before_migration(&live).unwrap().is_none(),
        "no database yet"
    );
    {
        let _store = Store::open(&live).unwrap();
    }
    // Already current: no snapshot.
    assert!(snapshot_before_migration(&live).unwrap().is_none());
    // Pretend the file is one version behind the latest migration.
    let latest = coach_core::storage::MIGRATIONS.last().unwrap().version;
    {
        let c = rusqlite::Connection::open(&live).unwrap();
        c.pragma_update(None, "user_version", latest - 1).unwrap();
    }
    let snap = snapshot_before_migration(&live).unwrap().expect("snapshot");
    assert!(snap.exists());
    assert!(snap.to_string_lossy().contains("before-migration-v"));
}
