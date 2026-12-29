use coach_core::assets::sha256_hex;
use coach_core::tactical::validate_board_json;
use coach_core::{Side, Store, StrategyDraft, StrategyId};

fn png(tag: u8) -> Vec<u8> {
    let mut v = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    v.extend_from_slice(&[0, 0, 0, 13]);
    v.extend_from_slice(b"IHDR");
    v.extend_from_slice(&80u32.to_be_bytes());
    v.extend_from_slice(&40u32.to_be_bytes());
    v.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0, tag]);
    v
}

fn strategy(store: &mut Store) -> StrategyId {
    store
        .create_strategy(
            StrategyDraft {
                name: "Ascent A".into(),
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

fn board_with(sha: &str) -> String {
    format!(
        r#"{{"schemaVersion":1,"markers":[],"background":{{"assetSha256":"{sha}","widthPx":80,"heightPx":40}}}}"#
    )
}

#[test]
fn background_must_be_a_well_formed_reference_with_a_pixel_size() {
    let sha = sha256_hex(&png(1));
    assert!(validate_board_json(&board_with(&sha)).is_ok());
    assert!(validate_board_json(&board_with("NOT-A-HASH")).is_err());
    assert!(validate_board_json(&board_with(&sha.to_uppercase())).is_err());
    let zero = format!(
        r#"{{"schemaVersion":1,"markers":[],"background":{{"assetSha256":"{sha}","widthPx":0,"heightPx":40}}}}"#
    );
    assert!(validate_board_json(&zero).is_err());
    let none = r#"{"schemaVersion":1,"markers":[],"background":null}"#;
    assert!(validate_board_json(none).is_ok());
}

#[test]
fn a_board_cannot_use_a_picture_that_is_not_attached_to_its_strategy() {
    let dir = tempfile::tempdir().unwrap();
    let assets = dir.path().join("assets");
    let mut store = Store::open_in_memory().unwrap();
    let id = strategy(&mut store);
    let sha = sha256_hex(&png(2));
    let refused = store.save_board(&id, 0, &board_with(&sha), 5);
    assert!(refused.is_err(), "unattached picture refused");

    store
        .attach_image(&assets, &id, "ascent.png", &png(2), 6)
        .unwrap();
    let saved = store.save_board(&id, 0, &board_with(&sha), 7).unwrap();
    assert_eq!(saved.revision, 1);
    assert!(
        store
            .get_board(&id)
            .unwrap()
            .unwrap()
            .document_json
            .contains(&sha)
    );
}

#[test]
fn pictures_are_read_only_for_their_own_strategy() {
    let dir = tempfile::tempdir().unwrap();
    let assets = dir.path().join("assets");
    let mut store = Store::open_in_memory().unwrap();
    let a = strategy(&mut store);
    let b = store
        .create_strategy(
            StrategyDraft {
                name: "Other".into(),
                map: "Bind".into(),
                side: Side::Defense,
                objective: String::new(),
                note_markdown: String::new(),
            },
            2,
        )
        .unwrap()
        .summary
        .id;
    let bytes = png(3);
    let info = store.attach_image(&assets, &a, "a.png", &bytes, 3).unwrap();
    assert_eq!(
        store
            .read_attached_image(&assets, &a, &info.sha256)
            .unwrap(),
        bytes
    );
    assert!(
        store
            .read_attached_image(&assets, &b, &info.sha256)
            .is_err()
    );
    assert!(
        store
            .read_attached_image(&assets, &a, "../../etc/passwd")
            .is_err()
    );
}

#[test]
fn a_lineup_picture_must_be_attached_and_well_formed() {
    let dir = tempfile::tempdir().unwrap();
    let assets = dir.path().join("assets");
    let mut store = Store::open_in_memory().unwrap();
    let id = strategy(&mut store);
    let sha = sha256_hex(&png(7));
    let doc = |sha: &str, width: &str| {
        format!(
            r#"{{"schemaVersion":1,"markers":[],"pictures":[{{"id":"p1","assetSha256":"{sha}","widthPx":80,"heightPx":40,"position":{{"x":0.2,"y":0.3}},"width":{width}}}]}}"#
        )
    };
    assert!(validate_board_json(&doc(&sha, "0.2")).is_ok());
    assert!(validate_board_json(&doc(&sha, "0")).is_err(), "zero width");
    assert!(
        validate_board_json(&doc(&sha, "1.5")).is_err(),
        "wider than the map"
    );
    assert!(
        store.save_board(&id, 0, &doc(&sha, "0.2"), 5).is_err(),
        "unattached picture refused"
    );

    store
        .attach_image(&assets, &id, "lineup.png", &png(7), 6)
        .unwrap();
    assert!(store.save_board(&id, 0, &doc(&sha, "0.2"), 7).is_ok());
}
