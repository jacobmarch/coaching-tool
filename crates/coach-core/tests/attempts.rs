use coach_core::Store;
use coach_core::attempts::{AttemptInput, VersionScope};
use coach_core::strategy::{Side, StrategyDraft};

fn draft(name: &str) -> StrategyDraft {
    StrategyDraft {
        name: name.into(),
        map: "Synthetic map".into(),
        side: Side::Attack,
        objective: "Synthetic objective".into(),
        note_markdown: "n".into(),
    }
}

fn attempt(strategy: &coach_core::ids::StrategyId, kind: &str, order: i64) -> AttemptInput {
    AttemptInput {
        strategy_id: strategy.clone(),
        version_id: None,
        free_label: None,
        round: None,
        call_order: order,
        kind: kind.into(),
        stage_reached: None,
        execution_outcome: None,
        objective_achieved: None,
        site_taken: None,
    }
}

/// A round needs a match session, a map and a round row to link against.
fn round(store: &mut Store, round_no: i64) -> (String, i64) {
    use coach_core::matches::{Outcome, SessionKind};
    let session = store
        .create_session(
            "Synthetic scrim",
            "Synthetic opp",
            SessionKind::Scrim,
            "2026-12-28",
            None,
            1_000,
        )
        .unwrap();
    let map_id = store.add_map(&session, "Synthetic map").unwrap();
    store
        .record_round(
            &map_id,
            &format!("op-round-{round_no}-abcdef"),
            round_no,
            Outcome::Win,
            1_100,
        )
        .unwrap();
    (map_id, round_no)
}

#[test]
fn one_primary_per_round_and_other_kinds_are_kept_side_by_side() {
    let mut store = Store::open_in_memory().unwrap();
    let s = store.create_strategy(draft("Plan"), 1_000).unwrap();
    let id = s.summary.id.clone();
    let (map, no) = round(&mut store, 1);

    let mut primary = attempt(&id, "primary", 1);
    primary.round = Some((map.clone(), no));
    store.add_attempt(&primary, 2_000).unwrap();

    let mut second = attempt(&id, "secondary", 2);
    second.round = Some((map.clone(), no));
    store.add_attempt(&second, 2_100).unwrap();

    let mut aborted = attempt(&id, "aborted", 3);
    aborted.round = Some((map.clone(), no));
    store.add_attempt(&aborted, 2_200).unwrap();

    let mut again = attempt(&id, "primary", 4);
    again.round = Some((map.clone(), no));
    assert!(
        store.add_attempt(&again, 2_300).is_err(),
        "second primary refused"
    );

    let kinds: Vec<String> = store
        .list_attempts(&id, &VersionScope::All)
        .unwrap()
        .into_iter()
        .map(|a| a.kind)
        .collect();
    assert_eq!(kinds, vec!["primary", "secondary", "aborted"]);
}

#[test]
fn attempts_follow_the_version_that_was_run_and_can_be_linked_later() {
    let mut store = Store::open_in_memory().unwrap();
    let s = store.create_strategy(draft("Plan"), 1_000).unwrap();
    let id = s.summary.id.clone();
    let v1 = store.publish_version(&id, 1, "v1", 2_000).unwrap();

    // A spontaneous play with a free label, not tied to any version.
    let mut free = attempt(&id, "primary", 1);
    free.free_label = Some("spontaneous B rush".into());
    let free_id = store.add_attempt(&free, 3_000).unwrap();

    // An attempt run on v1.
    let mut on_v1 = attempt(&id, "primary", 1);
    on_v1.version_id = Some(v1.id.clone());
    store.add_attempt(&on_v1, 3_100).unwrap();

    let default_view = store
        .list_attempts(&id, &VersionScope::Version(v1.id.clone()))
        .unwrap();
    assert_eq!(default_view.len(), 1, "version-specific by default");
    assert_eq!(
        store.list_attempts(&id, &VersionScope::All).unwrap().len(),
        2,
        "combined only when asked"
    );
    assert_eq!(
        store
            .list_attempts(&id, &VersionScope::Unassigned)
            .unwrap()
            .len(),
        1
    );

    // Later association links the free-label attempt to v1, once.
    store.assign_attempt_version(&free_id, &v1.id).unwrap();
    assert!(store.assign_attempt_version(&free_id, &v1.id).is_err());
    assert_eq!(
        store
            .list_attempts(&id, &VersionScope::Version(v1.id.clone()))
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn a_version_from_another_strategy_is_refused() {
    let mut store = Store::open_in_memory().unwrap();
    let a = store.create_strategy(draft("A"), 1_000).unwrap().summary.id;
    let b = store.create_strategy(draft("B"), 1_000).unwrap().summary.id;
    let v = store.publish_version(&b, 1, "", 2_000).unwrap();
    let mut bad = attempt(&a, "primary", 1);
    bad.version_id = Some(v.id);
    assert!(store.add_attempt(&bad, 3_000).is_err());
}

#[test]
fn bad_inputs_are_refused_with_a_reason() {
    let mut store = Store::open_in_memory().unwrap();
    let s = store.create_strategy(draft("Plan"), 1_000).unwrap();
    let id = s.summary.id.clone();
    assert!(store.add_attempt(&attempt(&id, "maybe", 1), 2_000).is_err());
    assert!(
        store
            .add_attempt(&attempt(&id, "primary", 0), 2_000)
            .is_err()
    );
    let mut half = attempt(&id, "primary", 1);
    half.round = Some(("nope".into(), 1));
    assert!(store.add_attempt(&half, 2_000).is_err(), "round must exist");
}
