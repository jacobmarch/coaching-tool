use coach_core::Store;
use coach_core::matches::{Outcome, SessionKind};
use coach_core::round_detail::RoundDetailInput;

fn round_in_map(store: &mut Store) -> String {
    let session = store
        .create_session(
            "Scrim",
            "Opp",
            SessionKind::Scrim,
            "2026-12-28",
            None,
            1_000,
        )
        .unwrap();
    let map = store.add_map(&session, "Synthetic map").unwrap();
    store
        .record_round(&map, "op-detail-round-1", 1, Outcome::Win, 1_100)
        .unwrap();
    map
}

fn side_reason(side: Option<&str>, reason: Option<&str>) -> RoundDetailInput {
    RoundDetailInput {
        side: side.map(str::to_owned),
        reason: reason.map(str::to_owned),
        ..Default::default()
    }
}

#[test]
fn side_and_reason_can_be_set_and_corrected_with_revisions() {
    let mut store = Store::open_in_memory().unwrap();
    let map = round_in_map(&mut store);
    let first = store
        .set_round_detail(
            &map,
            1,
            1,
            &side_reason(Some("attack"), Some("elimination")),
            1_200,
        )
        .unwrap();
    assert_eq!(first.side.as_deref(), Some("attack"));
    assert_eq!(first.revision, 2);
    // A correction with the old revision is refused.
    assert!(
        store
            .set_round_detail(&map, 1, 1, &side_reason(Some("defense"), None), 1_300)
            .is_err()
    );
    let corrected = store
        .set_round_detail(
            &map,
            1,
            2,
            &side_reason(Some("defense"), Some("time")),
            1_400,
        )
        .unwrap();
    assert_eq!(corrected.side.as_deref(), Some("defense"));
    assert_eq!(corrected.reason.as_deref(), Some("time"));
}

#[test]
fn unrecorded_detail_stays_empty_and_bad_values_are_refused() {
    let mut store = Store::open_in_memory().unwrap();
    let map = round_in_map(&mut store);
    let untouched = &store.round_details(&map).unwrap()[0];
    assert_eq!(untouched.side, None);
    assert_eq!(untouched.plant, None);
    assert!(untouched.mistake_tags.is_empty());
    assert!(
        store
            .set_round_detail(&map, 1, 1, &side_reason(Some("left"), None), 1_200)
            .is_err()
    );
    assert!(
        store
            .set_round_detail(&map, 1, 1, &side_reason(None, Some("lucky")), 1_200)
            .is_err()
    );
    assert!(
        store
            .set_round_detail(&map, 9, 1, &side_reason(Some("attack"), None), 1_200)
            .is_err(),
        "unknown round"
    );
}

#[test]
fn economy_plant_defuse_tags_and_note_store_sorted_and_optional() {
    let mut store = Store::open_in_memory().unwrap();
    let map = round_in_map(&mut store);
    let detail = RoundDetailInput {
        economy_ours: Some("full_buy".into()),
        economy_theirs: Some("eco".into()),
        plant: Some("planted".into()),
        defuse: None,
        mistake_tags: vec![
            "poor_spacing".into(),
            "communication".into(),
            "poor_spacing".into(),
        ],
        note: Some("  Late rotate  ".into()),
        ..Default::default()
    };
    let row = store.set_round_detail(&map, 1, 1, &detail, 1_200).unwrap();
    assert_eq!(row.mistake_tags, vec!["communication", "poor_spacing"]);
    assert_eq!(row.note.as_deref(), Some("Late rotate"));
    assert_eq!(row.defuse, None, "not recorded stays empty");
    let bad = RoundDetailInput {
        plant: Some("maybe".into()),
        ..Default::default()
    };
    assert!(store.set_round_detail(&map, 1, 2, &bad, 1_300).is_err());
    let unknown_tag = RoundDetailInput {
        mistake_tags: vec!["lucky".into()],
        ..Default::default()
    };
    assert!(
        store
            .set_round_detail(&map, 1, 2, &unknown_tag, 1_300)
            .is_err()
    );
    assert_eq!(store.round_details(&map).unwrap()[0].revision, 2);
}

#[test]
fn opening_duel_execution_communication_and_heroes_are_per_team_and_optional() {
    let mut store = Store::open_in_memory().unwrap();
    let map = round_in_map(&mut store);
    let detail = RoundDetailInput {
        opening_duel: Some("ours".into()),
        communication: Some("poor".into()),
        execution: Some("mistake".into()),
        hero_ours: Some("yes".into()),
        hero_theirs: Some("unknown".into()),
        ..Default::default()
    };
    let row = store.set_round_detail(&map, 1, 1, &detail, 1_200).unwrap();
    assert_eq!(row.opening_duel.as_deref(), Some("ours"));
    assert_eq!(row.execution.as_deref(), Some("mistake"));
    assert_eq!(row.hero_ours.as_deref(), Some("yes"));
    assert_eq!(row.hero_theirs.as_deref(), Some("unknown"));
    let bad = RoundDetailInput {
        execution: Some("sloppy".into()),
        ..Default::default()
    };
    assert!(store.set_round_detail(&map, 1, 2, &bad, 1_300).is_err());
    // A correction that leaves the new fields out clears them, which is the coach's choice to make.
    let cleared = store
        .set_round_detail(&map, 1, 2, &RoundDetailInput::default(), 1_400)
        .unwrap();
    assert_eq!(cleared.opening_duel, None);
}
