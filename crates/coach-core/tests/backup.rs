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
        automatic_backup(&store, dir.path(), &dir.path().join("assets"), 1_000_000)
            .unwrap()
            .is_some()
    );
    // Same day: nothing new.
    assert!(
        automatic_backup(
            &store,
            dir.path(),
            &dir.path().join("assets"),
            1_000_000 + 60
        )
        .unwrap()
        .is_none()
    );
    for i in 1..=10u64 {
        automatic_backup(
            &store,
            dir.path(),
            &dir.path().join("assets"),
            1_000_000 + i * day,
        )
        .unwrap();
    }
    let kept = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.starts_with(AUTO_PREFIX) && n.ends_with(".sqlite3")
        })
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

#[test]
fn backup_writes_a_manifest_and_restore_refuses_an_altered_copy() {
    use coach_core::backup::{Manifest, manifest_path, verify_against_manifest};

    let dir = tempfile::tempdir().unwrap();
    let live = dir.path().join("workspace.sqlite3");
    let backup = dir.path().join("coach-test-2.sqlite3");
    {
        let mut store = Store::open(&live).unwrap();
        store.create_strategy(draft("Kept"), 1_000).unwrap();
        let info = write_backup(&store, &backup).unwrap();
        assert_eq!(info.sha256.len(), 64);
    }
    assert!(manifest_path(&backup).exists());
    let manifest: Manifest =
        serde_json::from_str(&std::fs::read_to_string(manifest_path(&backup)).unwrap()).unwrap();
    assert!(
        manifest
            .row_counts
            .iter()
            .any(|(t, n)| t == "strategy" && *n == 1)
    );
    verify_against_manifest(&backup).unwrap();

    // Change one byte of the copy: the restore check refuses it and nothing is staged.
    let mut bytes = std::fs::read(&backup).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 0xff;
    std::fs::write(&backup, &bytes).unwrap();
    let before = std::fs::read(&live).unwrap();
    assert!(stage_restore(&backup, &live).is_err());
    assert!(
        !dir.path()
            .join("workspace.sqlite3.restore-pending")
            .exists()
    );
    assert_eq!(
        std::fs::read(&live).unwrap(),
        before,
        "the live database is untouched"
    );
}

#[test]
fn restore_accepts_a_backup_without_a_manifest_but_refuses_a_missing_asset() {
    use coach_core::backup::{AssetEntry, Manifest, manifest_path, verify_against_manifest};

    let dir = tempfile::tempdir().unwrap();
    let live = dir.path().join("workspace.sqlite3");
    let backup = dir.path().join("coach-test-3.sqlite3");
    {
        let store = Store::open(&live).unwrap();
        write_backup(&store, &backup).unwrap();
    }
    // No manifest (an earlier build): accepted after the integrity and schema checks, flagged as
    // unverified by checksum.
    std::fs::remove_file(manifest_path(&backup)).unwrap();
    let (_, verified) = stage_restore(&backup, &live).unwrap();
    assert!(!verified);
    std::fs::remove_file(dir.path().join("workspace.sqlite3.restore-pending")).unwrap();
    // A file that fails the integrity check is still refused without a manifest.
    std::fs::write(&backup, b"not a database").unwrap();
    assert!(stage_restore(&backup, &live).is_err());
    std::fs::remove_file(&backup).unwrap();
    {
        let store = Store::open(&live).unwrap();
        write_backup(&store, &backup).unwrap();
    }
    std::fs::remove_file(manifest_path(&backup)).unwrap();

    // A listed asset that is missing: refused, even though the database itself checks out.
    std::fs::remove_file(&backup).unwrap();
    {
        let store = Store::open(&live).unwrap();
        write_backup(&store, &backup).unwrap();
    }
    let mut manifest: Manifest =
        serde_json::from_str(&std::fs::read_to_string(manifest_path(&backup)).unwrap()).unwrap();
    manifest.assets.push(AssetEntry {
        relative_path: "map-ascent.png".into(),
        sha256: "00".repeat(32),
        bytes: 4,
    });
    std::fs::write(
        manifest_path(&backup),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();
    assert!(verify_against_manifest(&backup).is_err());
    assert!(
        !dir.path()
            .join("workspace.sqlite3.restore-pending")
            .exists()
    );
}
