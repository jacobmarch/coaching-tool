//! Portable strategy files and the PDF sheet (T13). Synthetic names only. Privacy checks look for
//! the private note text, player names and observation text in the output.

use coach_core::composition::CompositionKind;
use coach_core::export::{EXPORT_FORMAT, ExportOptions};
use coach_core::export_pdf::pdf_text;
use coach_core::strategy::{Side, StrategyDraft};
use coach_core::{CoreError, Store, StrategyId};

const PRIVATE_NOTE: &str = "PRIVATE-NOTE-SENTINEL review the rotation timing";
const PLAYER: &str = "PLAYER-NAME-SENTINEL";

fn draft(note: &str) -> StrategyDraft {
    StrategyDraft {
        name: "Alpha site push".into(),
        map: "Ascent".into(),
        side: Side::Attack,
        objective: "Take A and hold".into(),
        note_markdown: note.into(),
    }
}

fn board() -> String {
    serde_json::json!({
        "schemaVersion": 1,
        "markers": [{"id": "m1", "label": "P1", "color": "#67a8ff", "layer": 0, "position": {"x": 0.3, "y": 0.4}}],
        "lines": [{"id": "l1", "color": "#e8eaed", "layer": 0, "from": {"x": 0.1, "y": 0.1}, "to": {"x": 0.4, "y": 0.5}, "arrow": true}],
        "areas": [{
            "id": "a1", "label": "Smoke (C) (est.)", "color": "#7cd992", "layer": 0,
            "center": {"x": 0.5, "y": 0.5}, "radius": 0.06,
            "ability": {"agentName": "Synthetic Alpha", "patchLabel": "Synthetic 1.0", "slot": "C",
                        "abilityName": "Smoke", "delayMs": 1000, "durationMs": null,
                        "estimate": true, "verified": false, "note": "Synthetic lineup note"}
        }],
        "hiddenLayers": [],
        "timeline": {"durationMs": 10000, "tracks": []}
    })
    .to_string()
}

/// A strategy with a private note, a board and a composition whose slot names a player.
fn fixture() -> (Store, StrategyId) {
    let mut store = Store::open_in_memory().unwrap();
    let id = store
        .create_strategy(draft(PRIVATE_NOTE), 1_000)
        .unwrap()
        .summary
        .id;
    store.save_board(&id, 0, &board(), 1_100).unwrap();
    let patch = store.add_patch("Synthetic 1.0").unwrap();
    let agent = store.add_agent("Synthetic Alpha", "duelist").unwrap();
    let player = store.create_player(PLAYER, 1_000).unwrap().id;
    let comp = store
        .create_composition("Comp A", "Ascent", CompositionKind::Primary, &patch, 1_000)
        .unwrap();
    store
        .set_slot(&comp, 1, 1, Some(&player), Some(&agent), 1_100)
        .unwrap();
    let rev = store.get_strategy(&id).unwrap().summary.revision;
    store
        .set_strategy_composition(&id, rev, Some(&comp), 1_200)
        .unwrap();
    (store, id)
}

#[test]
fn export_leaves_out_private_notes_and_players_by_default() {
    let (store, id) = fixture();
    let text = store
        .export_strategy(&id, ExportOptions::default(), 2_000)
        .unwrap()
        .to_string();
    assert!(text.contains(EXPORT_FORMAT));
    assert!(
        !text.contains(PRIVATE_NOTE),
        "private note is off by default"
    );
    assert!(!text.contains(PLAYER), "players are never exported");
    assert!(
        text.contains("private notes"),
        "the file says what it left out"
    );
    assert!(
        text.contains("Synthetic Alpha"),
        "agent names are kept for the manifest"
    );
}

#[test]
fn export_includes_the_note_only_when_asked() {
    let (store, id) = fixture();
    let text = store
        .export_strategy(
            &id,
            ExportOptions {
                include_private_notes: true,
            },
            2_000,
        )
        .unwrap()
        .to_string();
    assert!(text.contains(PRIVATE_NOTE));
    assert!(!text.contains("private notes"));
}

#[test]
fn an_export_imports_back_as_a_new_strategy_with_the_same_board_and_manifest() {
    let (mut store, id) = fixture();
    let original = store
        .export_strategy(
            &id,
            ExportOptions {
                include_private_notes: true,
            },
            2_000,
        )
        .unwrap();
    let summary = store.import_strategy(&original.to_string(), 3_000).unwrap();
    assert_eq!(summary.name, "Alpha site push (imported)");
    assert!(summary.board_imported);
    assert_eq!(summary.abilities, 1);
    assert_ne!(
        summary.strategy_id,
        id.as_str(),
        "import makes a new strategy"
    );

    let new_id = StrategyId::parse(&summary.strategy_id).unwrap();
    let again = store
        .export_strategy(
            &new_id,
            ExportOptions {
                include_private_notes: true,
            },
            2_000,
        )
        .unwrap();
    assert_eq!(
        again["board"], original["board"],
        "board survives the round trip"
    );
    assert_eq!(
        again["dependencies"]["abilities"],
        original["dependencies"]["abilities"]
    );
    assert_eq!(
        again["strategy"]["objective"],
        original["strategy"]["objective"]
    );
    assert_eq!(
        again["strategy"]["noteMarkdown"],
        original["strategy"]["noteMarkdown"]
    );
    // The composition is recorded as text, not linked to the source record.
    assert!(
        store
            .get_strategy(&new_id)
            .unwrap()
            .composition_id
            .is_none()
    );
}

#[test]
fn import_refuses_files_it_cannot_read_safely() {
    let (mut store, id) = fixture();
    let good: serde_json::Value = serde_json::from_str(
        &store
            .export_strategy(&id, ExportOptions::default(), 2_000)
            .unwrap()
            .to_string(),
    )
    .unwrap();

    let mut wrong_format = good.clone();
    wrong_format["format"] = "something-else".into();
    let mut newer = good.clone();
    newer["formatVersion"] = 2.into();
    let mut bad_side = good.clone();
    bad_side["strategy"]["side"] = "middle".into();
    let mut bad_board = good.clone();
    bad_board["board"]["areas"][0]["ability"]["slot"] = "Z".into();
    let mut no_strategy = good.clone();
    no_strategy.as_object_mut().unwrap().remove("strategy");

    for (label, value) in [
        ("format", wrong_format),
        ("newer version", newer),
        ("side", bad_side),
        ("board", bad_board),
        ("strategy section", no_strategy),
    ] {
        let before = store
            .list_strategies(100)
            .map(|v| v.len())
            .unwrap_or_default();
        let result = store.import_strategy(&value.to_string(), 4_000);
        assert!(result.is_err(), "{label} should be refused");
        assert_eq!(
            store
                .list_strategies(100)
                .map(|v| v.len())
                .unwrap_or_default(),
            before,
            "a refused {label} file leaves no strategy behind"
        );
    }
    assert!(matches!(
        store.import_strategy("not json", 4_000),
        Err(CoreError::Validation { .. })
    ));
}

#[test]
fn pdf_sheet_is_a_well_formed_single_page_and_keeps_notes_out_by_default() {
    let (store, id) = fixture();
    let pdf = store
        .export_strategy_pdf(&id, ExportOptions::default(), &std::env::temp_dir())
        .unwrap();
    let text = String::from_utf8_lossy(&pdf).to_string();
    assert!(text.starts_with("%PDF-1.4"));
    assert!(text.trim_end().ends_with("%%EOF"));
    assert!(text.contains("/Type /Page /"));
    assert!(text.contains("/Count 1"));
    assert!(text.contains("Alpha site push"));
    assert!(text.contains("Synthetic Alpha C: Smoke"));
    assert!(text.contains("unverified, estimate"));
    assert!(
        !text.contains(PRIVATE_NOTE),
        "notes stay out of the default sheet"
    );

    let with_note = store
        .export_strategy_pdf(
            &id,
            ExportOptions {
                include_private_notes: true,
            },
            &std::env::temp_dir(),
        )
        .unwrap();
    assert!(String::from_utf8_lossy(&with_note).contains("review the rotation timing"));

    // The cross-reference table must point at the object lines it lists.
    let startxref: usize = text
        .rsplit("startxref\n")
        .next()
        .and_then(|s| s.lines().next())
        .and_then(|s| s.parse().ok())
        .expect("startxref offset");
    assert!(text[startxref..].starts_with("xref\n"));
    for (n, line) in text[startxref..].lines().skip(3).take(6).enumerate() {
        let off: usize = line[..10].parse().unwrap();
        assert!(
            text[off..].starts_with(&format!("{} 0 obj", n + 1)),
            "object {} offset is wrong",
            n + 1
        );
    }
}

#[test]
fn pdf_text_is_escaped_and_ascii_only() {
    assert_eq!(pdf_text(r"a(b)\c"), r"a\(b\)\\c");
    assert_eq!(pdf_text("Café ✓"), "Caf? ?");
}
