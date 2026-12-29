use coach_core::export::{ExportOptions, MAX_IMPORT_BYTES};
use coach_core::{Side, Store, StrategyDraft};

fn png(tag: u8) -> Vec<u8> {
    let mut v = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    v.extend_from_slice(&[0, 0, 0, 13]);
    v.extend_from_slice(b"IHDR");
    v.extend_from_slice(&40u32.to_be_bytes());
    v.extend_from_slice(&20u32.to_be_bytes());
    v.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0, tag]);
    v
}

fn source_with_board(dir: &std::path::Path) -> (Store, coach_core::StrategyId, String) {
    let mut store = Store::open_in_memory().unwrap();
    let id = store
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
        .id;
    let assets = dir.join("assets");
    let info = store
        .attach_image(&assets, &id, "ascent.png", &png(9), 2)
        .unwrap();
    let board = format!(
        r#"{{"schemaVersion":1,"markers":[],"background":{{"assetSha256":"{}","widthPx":40,"heightPx":20}}}}"#,
        info.sha256
    );
    store.save_board(&id, 0, &board, 3).unwrap();
    (store, id, info.sha256)
}

#[test]
fn an_export_with_pictures_imports_into_another_profile() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let (store, id, sha) = source_with_board(src.path());
    let value = store
        .export_strategy_with_pictures(
            &src.path().join("assets"),
            &id,
            ExportOptions::default(),
            10,
        )
        .unwrap();
    let text = value.to_string();
    assert!(text.len() < MAX_IMPORT_BYTES);

    let mut other = Store::open_in_memory().unwrap();
    let summary = other
        .import_strategy_with_pictures(&dst.path().join("assets"), &text, 20)
        .unwrap();
    assert!(summary.board_imported);
    assert!(
        dst.path()
            .join("assets")
            .join(format!("{sha}.png"))
            .exists()
    );
    let new_id = coach_core::StrategyId::parse(&summary.strategy_id).unwrap();
    let imported = other.list_images(&new_id).unwrap();
    assert_eq!(imported.len(), 1);
    assert_eq!(imported[0].sha256, sha);
    assert_eq!(imported[0].display_name, "ascent.png");
}

#[test]
fn an_import_with_a_changed_picture_stores_nothing() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let (store, id, _) = source_with_board(src.path());
    let mut value = store
        .export_strategy_with_pictures(
            &src.path().join("assets"),
            &id,
            ExportOptions::default(),
            10,
        )
        .unwrap();
    // Swap the picture for other bytes that do not match the checksum.
    let other_bytes = png(1);
    use base64::Engine;
    value["pictures"][0]["dataBase64"] =
        serde_json::Value::String(base64::engine::general_purpose::STANDARD.encode(&other_bytes));

    let mut target = Store::open_in_memory().unwrap();
    assert!(
        target
            .import_strategy_with_pictures(&dst.path().join("assets"), &value.to_string(), 20)
            .is_err()
    );
    assert!(
        target.list_strategies(10).unwrap().is_empty(),
        "no strategy left behind"
    );
}

#[test]
fn an_import_missing_a_picture_the_board_uses_stores_nothing() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let (store, id, _) = source_with_board(src.path());
    let mut value = store
        .export_strategy_with_pictures(
            &src.path().join("assets"),
            &id,
            ExportOptions::default(),
            10,
        )
        .unwrap();
    value["pictures"] = serde_json::Value::Array(vec![]);
    let mut target = Store::open_in_memory().unwrap();
    assert!(
        target
            .import_strategy_with_pictures(&dst.path().join("assets"), &value.to_string(), 20)
            .is_err()
    );
    assert!(target.list_strategies(10).unwrap().is_empty());
}

#[test]
fn a_plain_import_refuses_an_export_that_carries_pictures() {
    let src = tempfile::tempdir().unwrap();
    let (store, id, _) = source_with_board(src.path());
    let value = store
        .export_strategy_with_pictures(
            &src.path().join("assets"),
            &id,
            ExportOptions::default(),
            10,
        )
        .unwrap();
    let mut target = Store::open_in_memory().unwrap();
    assert!(target.import_strategy(&value.to_string(), 20).is_err());
}
