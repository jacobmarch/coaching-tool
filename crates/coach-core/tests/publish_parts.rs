use coach_core::Store;
use coach_core::composition::CompositionKind;
use coach_core::strategy::{Side, StrategyDraft};
use coach_core::versions::{Snapshot, read_snapshot};

fn draft(name: &str) -> StrategyDraft {
    StrategyDraft {
        name: name.into(),
        map: "Synthetic map".into(),
        side: Side::Attack,
        objective: "Synthetic objective".into(),
        note_markdown: "Synthetic note".into(),
    }
}

fn board_with_calibration(scale: &str) -> String {
    format!(
        r#"{{"schemaVersion":1,"markers":[],"lines":[],"areas":[],"hiddenLayers":[],"timeline":{{"durationMs":10000,"tracks":[]}},"calibration":{{"mapId":"synthetic-map","mapRevision":3,"floor":0,"imageWidthPx":1600,"imageHeightPx":900,"scaleMetresPerPixel":{scale},"scaleSource":"coach entered","scaleConfidence":"low","facingDegrees":0.0}}}}"#
    )
}

fn seeded_composition(store: &mut Store) -> (String, String) {
    store.seed_synthetic_catalog().unwrap();
    let (patches, agents) = store.catalog().unwrap();
    let patch_id = patches[0].0.clone();
    let agent_id = agents[0].0.clone();
    let comp = store
        .create_composition(
            "Synthetic comp",
            "Synthetic map",
            CompositionKind::Primary,
            &patch_id,
            1_000,
        )
        .unwrap();
    store
        .set_slot(&comp, 1, 1, None, Some(&agent_id), 1_100)
        .unwrap();
    (comp, agent_id)
}

#[test]
fn publish_freezes_composition_calibration_and_ability_definitions() {
    let mut store = Store::open_in_memory().unwrap();
    let (comp, agent_id) = seeded_composition(&mut store);
    let s = store.create_strategy(draft("Plan"), 1_000).unwrap();
    let id = s.summary.id.clone();
    store
        .save_board(&id, 0, &board_with_calibration("0.5"), 1_000)
        .unwrap();
    let rev = store
        .set_strategy_composition(&id, 1, Some(&comp), 1_200)
        .unwrap();
    assert_eq!(
        store.get_strategy(&id).unwrap().composition_id.as_deref(),
        Some(comp.as_str())
    );

    let v = store.publish_version(&id, rev, "with comp", 2_000).unwrap();
    let raw: String = store
        .conn_for_tests()
        .query_row(
            "SELECT snapshot_json FROM strategy_version WHERE id = ?1",
            [&v.id],
            |r| r.get(0),
        )
        .unwrap();
    let snap: Snapshot = read_snapshot(&raw).unwrap();
    assert_eq!(
        snap.composition.as_ref().map(|c| c.id.as_str()),
        Some(comp.as_str())
    );
    assert!(
        snap.calibration.is_some(),
        "calibration copied into the version"
    );
    let abilities = snap.abilities.expect("ability definitions recorded");
    assert!(abilities.iter().all(|a| a.agent_id == agent_id));

    // Changing the composition afterwards does not change the published snapshot.
    store.set_slot(&comp, 2, 1, None, None, 3_000).unwrap();
    let raw_after: String = store
        .conn_for_tests()
        .query_row(
            "SELECT snapshot_json FROM strategy_version WHERE id = ?1",
            [&v.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(raw, raw_after);
}

#[test]
fn an_older_version_without_these_parts_reads_as_not_recorded() {
    let mut store = Store::open_in_memory().unwrap();
    let s = store.create_strategy(draft("Old plan"), 1_000).unwrap();
    let id = s.summary.id.clone();
    let v = store.publish_version(&id, 1, "old", 2_000).unwrap();
    // Pretend the row was written before these parts existed.
    let old_style = r#"{"strategy":{"name":"Old plan","map":"Synthetic map","side":"attack","objective":"x","noteMarkdown":"n"},"board":null}"#;
    store
        .conn_for_tests()
        .execute_batch("DROP TRIGGER strategy_version_no_update;")
        .unwrap();
    store
        .conn_for_tests()
        .execute(
            "UPDATE strategy_version SET snapshot_json = ?1 WHERE id = ?2",
            [old_style, &v.id],
        )
        .unwrap();
    let raw: String = store
        .conn_for_tests()
        .query_row(
            "SELECT snapshot_json FROM strategy_version WHERE id = ?1",
            [&v.id],
            |r| r.get(0),
        )
        .unwrap();
    let snap = read_snapshot(&raw).unwrap();
    assert!(snap.composition.is_none());
    assert!(snap.abilities.is_none());
    assert!(snap.calibration.is_none());
    // Restoring still works and leaves the draft's current parts alone.
    let rev = store.restore_version(&id, &v.id, 1, 4_000).unwrap();
    assert!(rev >= 2);
}

#[test]
fn calibration_is_validated_on_save() {
    let mut store = Store::open_in_memory().unwrap();
    let s = store.create_strategy(draft("Plan"), 1_000).unwrap();
    let id = s.summary.id.clone();
    assert!(
        store
            .save_board(&id, 0, &board_with_calibration("0.5"), 1_000)
            .is_ok()
    );
    let s2 = store.create_strategy(draft("Plan 2"), 1_000).unwrap();
    assert!(
        store
            .save_board(&s2.summary.id, 0, &board_with_calibration("-1"), 1_000)
            .is_err()
    );
    let s3 = store.create_strategy(draft("Plan 3"), 1_000).unwrap();
    assert!(
        store
            .save_board(&s3.summary.id, 0, &board_with_calibration("null"), 1_000)
            .is_ok(),
        "uncalibrated is allowed"
    );
}
