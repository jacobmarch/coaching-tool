//! Restoring an old version whose picture was later taken off the board (T09 and T13 follow-up).
//! Pictures stay attached to the strategy, so the version's bytes are still there to draw.

use coach_core::assets::sha256_hex;
use coach_core::export::ExportOptions;
use coach_core::storage::Store;
use coach_core::strategy::{Side, StrategyDraft};

fn png(width: u32, height: u32, shade: u8) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, width, height);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().unwrap();
        let data: Vec<u8> = (0..width * height * 3)
            .map(|i| shade.wrapping_add(i as u8))
            .collect();
        w.write_image_data(&data).unwrap();
    }
    out
}

fn board_with(map: &str, lineup: Option<&str>) -> String {
    let pictures: Vec<serde_json::Value> = lineup
        .map(|sha| {
            vec![serde_json::json!({
                "id": "p1", "assetSha256": sha, "widthPx": 8, "heightPx": 8,
                "position": {"x": 0.1, "y": 0.1}, "width": 0.3
            })]
        })
        .unwrap_or_default();
    serde_json::json!({
        "schemaVersion": 1,
        "markers": [], "lines": [], "areas": [],
        "background": {"assetSha256": map, "widthPx": 40, "heightPx": 20},
        "pictures": pictures,
        "hiddenLayers": [],
        "timeline": {"durationMs": 10000, "tracks": []}
    })
    .to_string()
}

#[test]
fn restoring_a_version_brings_back_a_picture_removed_later_and_exports_it() {
    let dir = tempfile::tempdir().unwrap();
    let assets = dir.path().join("assets");
    let mut store = Store::open_in_memory().unwrap();
    let id = store
        .create_strategy(
            StrategyDraft {
                name: "Alpha site push".into(),
                map: "Ascent".into(),
                side: Side::Attack,
                objective: "Take A".into(),
                note_markdown: String::new(),
            },
            1_000,
        )
        .unwrap()
        .summary
        .id;
    let map = store
        .attach_image(&assets, &id, "map.png", &png(40, 20, 1), 2)
        .unwrap()
        .sha256;
    let lineup = store
        .attach_image(&assets, &id, "lineup.png", &png(8, 8, 7), 3)
        .unwrap()
        .sha256;

    // v1 has the map and one lineup picture.
    store
        .save_board(&id, 0, &board_with(&map, Some(&lineup)), 10)
        .unwrap();
    let rev = store.get_strategy(&id).unwrap().summary.revision;
    let v1 = store.publish_version(&id, rev, "with lineup", 20).unwrap();

    // The coach takes the lineup picture off the board and publishes v2 without it.
    let board_rev = store.get_board(&id).unwrap().unwrap().revision;
    store
        .save_board(&id, board_rev, &board_with(&map, None), 30)
        .unwrap();
    let rev = store.get_strategy(&id).unwrap().summary.revision;
    store
        .publish_version(&id, rev, "without lineup", 40)
        .unwrap();

    // Restoring v1 as a new draft brings the picture back, and its bytes are still attached.
    let rev = store.get_strategy(&id).unwrap().summary.revision;
    store.restore_version(&id, &v1.id, rev, 50).unwrap();
    let restored = store.get_board(&id).unwrap().unwrap();
    let doc: serde_json::Value = serde_json::from_str(&restored.document_json).unwrap();
    assert_eq!(
        doc["pictures"][0]["assetSha256"],
        serde_json::Value::String(lineup.clone())
    );
    assert_eq!(
        store.read_attached_image(&assets, &id, &lineup).unwrap(),
        png(8, 8, 7),
        "the restored picture is the same file, byte for byte"
    );
    assert_eq!(sha256_hex(&png(8, 8, 7)), lineup);

    // The restored draft exports with the picture, so nothing is lost on the way out.
    let pdf = store
        .export_strategy_pdf(&id, ExportOptions::default(), &assets)
        .unwrap();
    assert!(pdf.windows(b"/Im2 ".len()).any(|w| w == b"/Im2 "));
}

#[test]
fn an_old_version_with_a_picture_whose_file_is_gone_refuses_to_restore_quietly() {
    let dir = tempfile::tempdir().unwrap();
    let assets = dir.path().join("assets");
    let mut store = Store::open_in_memory().unwrap();
    let id = store
        .create_strategy(
            StrategyDraft {
                name: "Beta".into(),
                map: "Bind".into(),
                side: Side::Defense,
                objective: "Hold".into(),
                note_markdown: String::new(),
            },
            1_000,
        )
        .unwrap()
        .summary
        .id;
    let map = store
        .attach_image(&assets, &id, "map.png", &png(40, 20, 3), 2)
        .unwrap()
        .sha256;
    store
        .save_board(&id, 0, &board_with(&map, None), 10)
        .unwrap();
    let rev = store.get_strategy(&id).unwrap().summary.revision;
    let v1 = store.publish_version(&id, rev, "map only", 20).unwrap();

    // The picture file is removed from the app's files. Restoring must not pretend it is there.
    std::fs::remove_file(assets.join(coach_core::assets::file_name_for(&map))).unwrap();
    let rev = store.get_strategy(&id).unwrap().summary.revision;
    // The restore itself still succeeds, because the board refers to the picture by hash. The
    // picture read then reports the missing file, which the board shows instead of a blank map.
    store.restore_version(&id, &v1.id, rev, 50).unwrap();
    let err = store.read_attached_image(&assets, &id, &map).unwrap_err();
    assert!(format!("{err:?}").contains("missing"));
}
