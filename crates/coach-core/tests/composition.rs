// Synthetic catalog only. Agent and ability names are placeholders, not game data.
use coach_core::composition::Warning;
use coach_core::{CompositionKind, CoreError, Store};

struct Fixture {
    store: Store,
    patch_a: String,
    patch_b: String,
    alpha: String,
    beta: String,
    players: Vec<String>,
}

fn fixture() -> Fixture {
    let mut store = Store::open_in_memory().unwrap();
    let patch_a = store.add_patch("Synthetic 1.0").unwrap();
    let patch_b = store.add_patch("Synthetic 1.1").unwrap();
    let alpha = store.add_agent("Synthetic Alpha", "duelist").unwrap();
    let beta = store.add_agent("Synthetic Beta", "controller").unwrap();
    store
        .add_ability(&alpha, &patch_a, "C", "Blink", true)
        .unwrap();
    store
        .add_ability(&alpha, &patch_a, "X", "Wall", false)
        .unwrap();
    store
        .add_ability(&alpha, &patch_b, "C", "Blink", true)
        .unwrap();
    store
        .add_ability(&beta, &patch_a, "Q", "Smoke", true)
        .unwrap();
    let team = store.create_team("Falcons", 1).unwrap();
    let _season = store.create_season(&team, "2025", "2025-01-01").unwrap();
    let players = (1..=5)
        .map(|i| store.create_player(&format!("P{i}"), 1).unwrap().id)
        .collect();
    Fixture {
        store,
        patch_a,
        patch_b,
        alpha,
        beta,
        players,
    }
}

#[test]
fn new_composition_has_five_empty_slots_and_missing_warnings() {
    let mut f = fixture();
    let id = f
        .store
        .create_composition(
            "Default A",
            "Synthetic Map",
            CompositionKind::Primary,
            &f.patch_a,
            1,
        )
        .unwrap();
    let c = f.store.get_composition(&id).unwrap();
    assert_eq!(c.slots.len(), 5);
    assert_eq!(c.revision, 1);
    let warnings = f.store.composition_warnings(&id).unwrap();
    assert_eq!(
        warnings
            .iter()
            .filter(|w| matches!(w, Warning::MissingAgent { .. }))
            .count(),
        5
    );
}

#[test]
fn slot_edits_need_the_current_revision_and_valid_slot_numbers() {
    let mut f = fixture();
    let id = f
        .store
        .create_composition("Default A", "Map", CompositionKind::Primary, &f.patch_a, 1)
        .unwrap();
    let c2 = f
        .store
        .set_slot(&id, 1, 1, Some(&f.players[0]), Some(&f.alpha), 2)
        .unwrap();
    assert_eq!(c2.revision, 2);
    assert_eq!(c2.slots[0].agent_id.as_deref(), Some(f.alpha.as_str()));
    assert!(matches!(
        f.store.set_slot(&id, 1, 2, None, None, 3),
        Err(CoreError::StaleRevision {
            expected: 1,
            actual: 2
        })
    ));
    assert!(matches!(
        f.store.set_slot(&id, 2, 6, None, None, 3),
        Err(CoreError::Validation {
            field: "slotNo",
            ..
        })
    ));
}

#[test]
fn conflicting_assignments_warn_without_blocking_the_save() {
    let mut f = fixture();
    let id = f
        .store
        .create_composition("Dup", "Map", CompositionKind::Alternate, &f.patch_a, 1)
        .unwrap();
    f.store
        .set_slot(&id, 1, 1, Some(&f.players[0]), Some(&f.alpha), 2)
        .unwrap();
    f.store
        .set_slot(&id, 2, 2, Some(&f.players[0]), Some(&f.alpha), 3)
        .unwrap();
    let warnings = f.store.composition_warnings(&id).unwrap();
    assert!(
        warnings
            .iter()
            .any(|w| matches!(w, Warning::DuplicateAgent { slots, .. } if slots == &vec![1, 2]))
    );
    assert!(
        warnings
            .iter()
            .any(|w| matches!(w, Warning::DuplicatePlayer { .. }))
    );
}

#[test]
fn an_agent_without_abilities_in_the_patch_is_flagged() {
    let mut f = fixture();
    let id = f
        .store
        .create_composition("Beta only", "Map", CompositionKind::Primary, &f.patch_a, 1)
        .unwrap();
    // Beta has abilities in patch A only, so a patch-B composition flags it.
    let in_b = f
        .store
        .create_composition("Beta in B", "Map", CompositionKind::Primary, &f.patch_b, 1)
        .unwrap();
    f.store.set_slot(&id, 1, 1, None, Some(&f.beta), 2).unwrap();
    f.store
        .set_slot(&in_b, 1, 1, None, Some(&f.beta), 2)
        .unwrap();
    assert!(
        !f.store
            .composition_warnings(&id)
            .unwrap()
            .iter()
            .any(|w| matches!(w, Warning::AgentNotInPatch { .. }))
    );
    assert!(
        f.store
            .composition_warnings(&in_b)
            .unwrap()
            .iter()
            .any(|w| matches!(w, Warning::AgentNotInPatch { .. }))
    );
}

#[test]
fn published_versions_are_immutable_snapshots() {
    let mut f = fixture();
    let id = f
        .store
        .create_composition("Default A", "Map", CompositionKind::Primary, &f.patch_a, 1)
        .unwrap();
    f.store
        .set_slot(&id, 1, 1, Some(&f.players[0]), Some(&f.alpha), 2)
        .unwrap();
    let v1 = f.store.publish_composition(&id, 2, 3).unwrap();
    assert_eq!(v1, 1);
    // Edit the draft after publishing, then publish again.
    f.store
        .set_slot(&id, 2, 1, Some(&f.players[0]), Some(&f.beta), 4)
        .unwrap();
    let v2 = f.store.publish_composition(&id, 3, 5).unwrap();
    assert_eq!(v2, 2);
    let versions = f.store.composition_versions(&id).unwrap();
    assert_eq!(versions.len(), 2);
    assert!(versions[0].2.contains(&f.alpha));
    assert!(!versions[0].2.contains(&f.beta));
}

#[test]
fn source_copy_records_lineage_and_edits_do_not_reach_the_source() {
    let mut f = fixture();
    let src = f
        .store
        .create_composition("Source", "Map", CompositionKind::Primary, &f.patch_a, 1)
        .unwrap();
    f.store
        .set_slot(&src, 1, 1, Some(&f.players[0]), Some(&f.alpha), 2)
        .unwrap();
    let copy = f.store.copy_composition(&src, "Scrim copy", 3).unwrap();
    let copied = f.store.get_composition(&copy).unwrap();
    assert_eq!(copied.source_id.as_deref(), Some(src.as_str()));
    assert_eq!(copied.slots[0].agent_id.as_deref(), Some(f.alpha.as_str()));
    f.store
        .set_slot(&copy, 1, 1, None, Some(&f.beta), 4)
        .unwrap();
    let source = f.store.get_composition(&src).unwrap();
    assert_eq!(
        source.slots[0].agent_id.as_deref(),
        Some(f.alpha.as_str()),
        "source untouched"
    );
    assert_eq!(source.revision, 2);
}

#[test]
fn swapping_an_agent_reports_removed_and_added_abilities_and_keeps_the_published_version() {
    let mut f = fixture();
    let id = f
        .store
        .create_composition("Swap", "Map", CompositionKind::Primary, &f.patch_a, 1)
        .unwrap();
    f.store
        .set_slot(&id, 1, 1, Some(&f.players[0]), Some(&f.alpha), 2)
        .unwrap();
    f.store.publish_composition(&id, 2, 3).unwrap();
    let (updated, change) = f.store.swap_agent(&id, 2, 1, &f.beta, 4).unwrap();
    assert_eq!(updated.slots[0].agent_id.as_deref(), Some(f.beta.as_str()));
    assert_eq!(
        updated.slots[0].player_id.as_deref(),
        Some(f.players[0].as_str()),
        "the player stays in the slot"
    );
    assert!(change.removed.iter().any(|a| a == "C Blink"));
    assert!(change.removed.iter().any(|a| a == "X Wall"));
    assert_eq!(change.added, vec!["Q Smoke".to_string()]);
    // The published version still records Alpha.
    let versions = f.store.composition_versions(&id).unwrap();
    assert!(versions[0].2.contains(&f.alpha));
}

#[test]
fn catalog_rules_reject_bad_inputs() {
    let mut f = fixture();
    assert!(
        f.store.add_agent("Synthetic Alpha", "duelist").is_err(),
        "agent names are unique"
    );
    assert!(f.store.add_agent("New", "support").is_err(), "unknown role");
    assert!(
        f.store
            .add_ability(&f.alpha, &f.patch_a, "Z", "Nope", true)
            .is_err(),
        "unknown ability slot"
    );
    assert!(
        f.store
            .create_composition("x", "   ", CompositionKind::Primary, &f.patch_a, 1)
            .is_err()
    );
}

#[test]
fn warnings_serialize_with_camel_case_fields_for_the_ui() {
    let mut f = fixture();
    let id = f
        .store
        .create_composition("Wire", "Map", CompositionKind::Primary, &f.patch_a, 1)
        .unwrap();
    let w = f.store.composition_warnings(&id).unwrap();
    let json = serde_json::to_value(&w[0]).unwrap();
    assert_eq!(json["code"], "missingAgent");
    assert_eq!(json["slotNo"], 1);
}
