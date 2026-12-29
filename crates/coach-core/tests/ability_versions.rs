//! Abilities on the board stay with their published version (T12). The ability's patch and values
//! are copied onto the board, so a later board edit or catalog change does not rewrite them.
//! Synthetic names only.

use coach_core::strategy::{Side, StrategyDraft};
use coach_core::{Store, StrategyId};

fn draft() -> StrategyDraft {
    StrategyDraft {
        name: "Plan".into(),
        map: "Synthetic map".into(),
        side: Side::Attack,
        objective: "Synthetic objective".into(),
        note_markdown: String::new(),
    }
}

fn board_with_ability(duration: serde_json::Value) -> String {
    serde_json::json!({
        "schemaVersion": 1,
        "markers": [],
        "lines": [],
        "areas": [{
            "id": "a1", "label": "Smoke (C)", "color": "#7cd992", "layer": 0,
            "center": {"x": 0.4, "y": 0.6}, "radius": 0.06,
            "ability": {
                "agentName": "Synthetic Alpha", "patchLabel": "Synthetic 1.0", "slot": "C",
                "abilityName": "Smoke", "delayMs": 1000, "durationMs": duration,
                "estimate": true, "verified": false, "note": "Synthetic note"
            }
        }],
        "timeline": {"durationMs": 10000, "tracks": []}
    })
    .to_string()
}

#[test]
fn a_published_ability_keeps_its_patch_and_values_after_the_draft_changes() {
    let mut store = Store::open_in_memory().unwrap();
    let id: StrategyId = store.create_strategy(draft(), 1_000).unwrap().summary.id;
    store
        .save_board(&id, 0, &board_with_ability(serde_json::json!(4000)), 1_100)
        .unwrap();
    let v1 = store.publish_version(&id, 1, "v1", 1_200).unwrap();

    // The coach removes the ability and changes its duration in the draft after publishing.
    let stored = store.get_board(&id).unwrap().unwrap();
    store
        .save_board(
            &id,
            stored.revision,
            &board_with_ability(serde_json::json!(9000)),
            1_300,
        )
        .unwrap();

    let current = store.get_strategy(&id).unwrap().summary.revision;
    store.restore_version(&id, &v1.id, current, 1_400).unwrap();
    let restored: serde_json::Value =
        serde_json::from_str(&store.get_board(&id).unwrap().unwrap().document_json).unwrap();
    let ability = &restored["areas"][0]["ability"];
    assert_eq!(ability["patchLabel"], "Synthetic 1.0");
    assert_eq!(
        ability["durationMs"], 4000,
        "the published duration, not the later edit"
    );
    assert_eq!(ability["estimate"], true);
    assert_eq!(ability["verified"], false);
}
