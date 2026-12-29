use coach_core::assets::{display_name_for, sha256_hex};
use coach_core::backup::{
    apply_pending_restore, assets_dir, stage_restore, verify_against_manifest,
    write_backup_with_assets,
};
use coach_core::{Side, Store, StrategyDraft};

/// A PNG header with a 1x1 IHDR, enough for the signature and size checks. The pixel data is not
/// decoded, so this is not a viewable image; the tests only need the bytes to be stable.
fn png(width: u32, height: u32, tag: u8) -> Vec<u8> {
    let mut v = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    v.extend_from_slice(&[0, 0, 0, 13]);
    v.extend_from_slice(b"IHDR");
    v.extend_from_slice(&width.to_be_bytes());
    v.extend_from_slice(&height.to_be_bytes());
    v.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0, tag]);
    v
}

fn strategy(store: &mut Store) -> coach_core::StrategyId {
    store
        .create_strategy(
            StrategyDraft {
                name: "Map pics".into(),
                map: "Ascent".into(),
                side: Side::Attack,
                objective: String::new(),
                note_markdown: String::new(),
            },
            1,
        )
        .unwrap()
        .summary
        .id
}

#[test]
fn attached_png_is_stored_by_hash_and_listed_once() {
    let dir = tempfile::tempdir().unwrap();
    let assets = dir.path().join("assets");
    let mut store = Store::open_in_memory().unwrap();
    let id = strategy(&mut store);
    let bytes = png(1920, 1080, 1);

    let first = store
        .attach_image(&assets, &id, "C:\\maps\\ascent.png", &bytes, 5)
        .unwrap();
    assert_eq!(first.width, 1920);
    assert_eq!(first.height, 1080);
    assert_eq!(first.display_name, "ascent.png");
    assert_eq!(first.sha256, sha256_hex(&bytes));
    assert!(assets.join(format!("{}.png", first.sha256)).exists());

    let again = store
        .attach_image(&assets, &id, "other.png", &bytes, 6)
        .unwrap();
    assert_eq!(
        again.id, first.id,
        "the same picture on the same strategy is one link"
    );
    assert_eq!(store.list_images(&id).unwrap().len(), 1);
}

#[test]
fn non_png_and_oversized_files_are_refused_before_anything_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let assets = dir.path().join("assets");
    let mut store = Store::open_in_memory().unwrap();
    let id = strategy(&mut store);
    assert!(
        store
            .attach_image(&assets, &id, "x.jpg", b"\xff\xd8\xff not png", 1)
            .is_err()
    );
    let mut big = png(10, 10, 2);
    big.resize(9 * 1024 * 1024, 0);
    assert!(
        store
            .attach_image(&assets, &id, "big.png", &big, 1)
            .is_err()
    );
    assert!(!assets.exists() || std::fs::read_dir(&assets).unwrap().next().is_none());
    assert!(store.list_images(&id).unwrap().is_empty());
}

#[test]
fn display_names_drop_folders_and_are_length_limited() {
    assert_eq!(display_name_for("/a/b/map.png"), "map.png");
    assert_eq!(display_name_for("   "), "image.png");
    assert_eq!(display_name_for(&"x".repeat(300)).chars().count(), 120);
}

#[test]
fn backup_copies_pictures_and_the_manifest_checks_them() {
    let dir = tempfile::tempdir().unwrap();
    let live = dir.path().join("workspace.sqlite3");
    let assets = dir.path().join("assets");
    let backup = dir.path().join("coach-img-1.sqlite3");
    {
        let mut store = Store::open(&live).unwrap();
        let id = strategy(&mut store);
        store
            .attach_image(&assets, &id, "lineup.png", &png(800, 600, 3), 2)
            .unwrap();
        write_backup_with_assets(&store, &backup, Some(&assets)).unwrap();
    }
    let manifest = verify_against_manifest(&backup).unwrap();
    assert_eq!(manifest.assets.len(), 1);
    let entry = &manifest.assets[0];
    assert!(assets_dir(&backup).join(&entry.relative_path).exists());

    // Altering the copied picture is refused, and nothing is staged.
    let copied = assets_dir(&backup).join(&entry.relative_path);
    let mut bytes = std::fs::read(&copied).unwrap();
    bytes[20] ^= 0xff;
    std::fs::write(&copied, &bytes).unwrap();
    assert!(stage_restore(&backup, &live).is_err());
    assert!(
        !dir.path()
            .join("workspace.sqlite3.restore-pending")
            .exists()
    );
}

#[test]
fn a_missing_picture_refuses_the_backup_rather_than_making_an_incomplete_one() {
    let dir = tempfile::tempdir().unwrap();
    let live = dir.path().join("workspace.sqlite3");
    let assets = dir.path().join("assets");
    let backup = dir.path().join("coach-img-2.sqlite3");
    let mut store = Store::open(&live).unwrap();
    let id = strategy(&mut store);
    let info = store
        .attach_image(&assets, &id, "m.png", &png(10, 10, 4), 2)
        .unwrap();
    std::fs::remove_file(assets.join(format!("{}.png", info.sha256))).unwrap();
    assert!(write_backup_with_assets(&store, &backup, Some(&assets)).is_err());
    assert!(!backup.exists());
}

#[test]
fn a_staged_restore_brings_its_pictures_back_with_the_database() {
    let dir = tempfile::tempdir().unwrap();
    let live = dir.path().join("workspace.sqlite3");
    let assets = dir.path().join("assets");
    let backup = dir.path().join("coach-img-3.sqlite3");
    let bytes = png(640, 480, 5);
    let sha = sha256_hex(&bytes);
    {
        let mut store = Store::open(&live).unwrap();
        let id = strategy(&mut store);
        store
            .attach_image(&assets, &id, "keep.png", &bytes, 2)
            .unwrap();
        write_backup_with_assets(&store, &backup, Some(&assets)).unwrap();
    }
    // The picture is lost from the app's folder; the restore brings it back.
    std::fs::remove_file(assets.join(format!("{sha}.png"))).unwrap();
    stage_restore(&backup, &live).unwrap();
    assert!(apply_pending_restore(&live).unwrap());
    assert_eq!(
        std::fs::read(assets.join(format!("{sha}.png"))).unwrap(),
        bytes
    );
    assert!(!dir.path().join("assets-pending").exists());
    let store = Store::open(&live).unwrap();
    let id = store.list_strategies(10).unwrap()[0].id.clone();
    assert_eq!(store.list_images(&id).unwrap()[0].sha256, sha);
}
