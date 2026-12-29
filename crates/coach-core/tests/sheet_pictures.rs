//! PDF sheets draw the map picture and lineup pictures, keep the map's shape, and refuse to
//! leave a picture out silently (T13 follow-up).

use std::io::Read;

use coach_core::export::ExportOptions;
use coach_core::storage::Store;
use coach_core::strategy::{Side, StrategyDraft};
use coach_core::{StrategyId, assets::sha256_hex};

fn rgb_png(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, width, height);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().unwrap();
        let data: Vec<u8> = (0..width * height * 3).map(|i| (i % 251) as u8).collect();
        w.write_image_data(&data).unwrap();
    }
    out
}

fn rgba_png(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, width, height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().unwrap();
        let data: Vec<u8> = (0..width * height * 4).map(|i| (i % 253) as u8).collect();
        w.write_image_data(&data).unwrap();
    }
    out
}

/// Strategy with a 2:1 map picture and one lineup picture on the board, both attached.
fn fixture(dir: &std::path::Path) -> (Store, StrategyId, String, String) {
    let assets = dir.join("assets");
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
        .attach_image(&assets, &id, "map.png", &rgb_png(40, 20), 2)
        .unwrap();
    let lineup = store
        .attach_image(&assets, &id, "lineup.png", &rgba_png(8, 4), 3)
        .unwrap();
    let board = serde_json::json!({
        "schemaVersion": 1,
        "markers": [],
        "lines": [],
        "areas": [],
        "background": {"assetSha256": map.sha256, "widthPx": 40, "heightPx": 20},
        "pictures": [{
            "id": "p1", "assetSha256": lineup.sha256, "widthPx": 8, "heightPx": 4,
            "position": {"x": 0.1, "y": 0.2}, "width": 0.25
        }],
        "hiddenLayers": [],
        "timeline": {"durationMs": 10000, "tracks": []}
    })
    .to_string();
    // A new strategy has no board yet, so its first save expects revision 0.
    store.save_board(&id, 0, &board, 1_100).unwrap();
    (store, id, map.sha256, lineup.sha256)
}

fn find(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    haystack[from..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| p + from)
}

/// Extracts the decoded bytes of the colour image with the given width. Works on raw bytes: image
/// data is binary, so text offsets would drift.
fn image_stream(pdf: &[u8], width: u32) -> Vec<u8> {
    let marker = format!("/Width {width} /Height ");
    // The colour image is the one in RGB; a soft mask is grey and has the same width.
    let at = (0..pdf.len())
        .filter_map(|from| find(pdf, marker.as_bytes(), from))
        .find(|&at| {
            find(pdf, b"/DeviceRGB", at)
                .is_some_and(|c| c < find(pdf, b"stream\n", at).unwrap_or(usize::MAX))
        })
        .expect("colour image dictionary");
    let start = find(pdf, b"stream\n", at).expect("stream") + "stream\n".len();
    let end = find(pdf, b"\nendstream", start).expect("endstream");
    let mut out = Vec::new();
    flate2::read::ZlibDecoder::new(&pdf[start..end])
        .read_to_end(&mut out)
        .expect("zlib");
    out
}

#[test]
fn pdf_embeds_map_and_lineup_pictures_with_transparency() {
    let dir = tempfile::tempdir().unwrap();
    let (store, id, _, _) = fixture(dir.path());
    let pdf = store
        .export_strategy_pdf(&id, ExportOptions::default(), &dir.path().join("assets"))
        .unwrap();
    let has = |needle: &str| find(&pdf, needle.as_bytes(), 0).is_some();
    assert!(has("/Subtype /Image"));
    assert!(has("/XObject << /Im1 "), "page refers to both pictures");
    assert!(has("/Im2 "));
    assert!(has("/SMask "), "the RGBA lineup keeps its transparency");
    assert!(has("/DeviceGray"));
    // The map picture is drawn across the whole board and keeps its 2:1 shape: 520 wide, 260 high.
    assert!(
        has("q 520.00 0 0 260.00 "),
        "map picture keeps the board's aspect"
    );
}

#[test]
fn embedded_pixels_round_trip_to_the_attached_files() {
    let dir = tempfile::tempdir().unwrap();
    let (store, id, _, _) = fixture(dir.path());
    let pdf = store
        .export_strategy_pdf(&id, ExportOptions::default(), &dir.path().join("assets"))
        .unwrap();
    let expected: Vec<u8> = (0..40 * 20 * 3).map(|i| (i % 251) as u8).collect();
    let got = image_stream(&pdf, 40);
    assert_eq!(
        got.len(),
        expected.len(),
        "decoded size; first bytes {:?}",
        &got[..got.len().min(8)]
    );
    assert_eq!(got, expected);
    let lineup_rgb = image_stream(&pdf, 8);
    assert_eq!(lineup_rgb.len(), 8 * 4 * 3);
}

#[test]
fn xref_offsets_point_at_their_objects() {
    let dir = tempfile::tempdir().unwrap();
    let (store, id, _, _) = fixture(dir.path());
    let pdf = store
        .export_strategy_pdf(&id, ExportOptions::default(), &dir.path().join("assets"))
        .unwrap();
    let tail = find(&pdf, b"startxref\n", 0).expect("startxref");
    let xref: usize = std::str::from_utf8(&pdf[tail + 10..])
        .unwrap()
        .lines()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(pdf[xref..].starts_with(b"xref\n"));
    let table = std::str::from_utf8(&pdf[xref..tail]).unwrap();
    let entries: Vec<&str> = table
        .lines()
        .skip(3)
        .take_while(|l| l.len() == 19)
        .collect();
    assert!(
        entries.len() >= 9,
        "catalogue, page, content, fonts, two pictures and a mask"
    );
    for (i, entry) in entries.iter().enumerate() {
        let n = i + 1;
        let offset: usize = entry[..10].parse().unwrap();
        assert!(
            pdf[offset..].starts_with(format!("{n} 0 obj").as_bytes()),
            "object {n} is at its listed offset"
        );
    }
}

#[test]
fn a_missing_picture_file_fails_the_export_instead_of_dropping_it() {
    let dir = tempfile::tempdir().unwrap();
    let (store, id, map_sha, _) = fixture(dir.path());
    let assets = dir.path().join("assets");
    std::fs::remove_file(assets.join(coach_core::assets::file_name_for(&map_sha))).unwrap();
    let err = store
        .export_strategy_pdf(&id, ExportOptions::default(), &assets)
        .unwrap_err();
    assert!(format!("{err:?}").contains("picture"));
}

#[test]
fn a_picture_not_attached_to_the_strategy_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (mut store, id, _, _) = fixture(dir.path());
    // Hash of bytes that were never attached to this strategy.
    let other = sha256_hex(b"something else");
    let mut board: serde_json::Value =
        serde_json::from_str(&store.get_board(&id).unwrap().unwrap().document_json).unwrap();
    board["background"]["assetSha256"] = serde_json::Value::String(other);
    let rev = store.get_board(&id).unwrap().unwrap().revision;
    assert!(
        store
            .save_board(&id, rev, &board.to_string(), 1_200)
            .is_err()
    );
}
