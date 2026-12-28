use coach_core::Store;
use coach_core::matches::{Outcome, SessionKind};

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

#[test]
fn side_and_reason_can_be_set_and_corrected_with_revisions() {
    let mut store = Store::open_in_memory().unwrap();
    let map = round_in_map(&mut store);
    let first = store
        .set_round_detail(&map, 1, 1, Some("attack"), Some("elimination"), 1_200)
        .unwrap();
    assert_eq!(first.side.as_deref(), Some("attack"));
    assert_eq!(first.revision, 2);

    // A correction with the old revision is refused.
    assert!(
        store
            .set_round_detail(&map, 1, 1, Some("defense"), None, 1_300)
            .is_err()
    );
    let corrected = store
        .set_round_detail(&map, 1, 2, Some("defense"), Some("time"), 1_400)
        .unwrap();
    assert_eq!(corrected.side.as_deref(), Some("defense"));
    assert_eq!(corrected.reason.as_deref(), Some("time"));
}

#[test]
fn unrecorded_detail_stays_null_and_bad_values_are_refused() {
    let mut store = Store::open_in_memory().unwrap();
    let map = round_in_map(&mut store);
    let untouched: (Option<String>, Option<String>) = store
        .conn_for_tests()
        .query_row(
            "SELECT side, reason FROM match_round WHERE map_id = ?1 AND round_no = 1",
            [&map],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(untouched, (None, None));
    assert!(
        store
            .set_round_detail(&map, 1, 1, Some("left"), None, 1_200)
            .is_err()
    );
    assert!(
        store
            .set_round_detail(&map, 1, 1, None, Some("lucky"), 1_200)
            .is_err()
    );
    assert!(
        store
            .set_round_detail(&map, 9, 1, Some("attack"), None, 1_200)
            .is_err(),
        "unknown round"
    );
}
