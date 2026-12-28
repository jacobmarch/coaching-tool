use coach_core::matches::{Outcome, SessionKind};
use coach_core::{CoreError, Store};

fn session_with_map(store: &mut Store) -> (String, String) {
    let s = store
        .create_session(
            "Scrim 1",
            "Synthetic Team",
            SessionKind::Scrim,
            "2025-03-01",
            None,
            1,
        )
        .unwrap();
    let m = store.add_map(&s, "Synthetic Map A").unwrap();
    (s, m)
}

#[test]
fn sessions_number_maps_and_reject_bad_dates() {
    let mut store = Store::open_in_memory().unwrap();
    let (s, _m1) = session_with_map(&mut store);
    store.add_map(&s, "Synthetic Map B").unwrap();
    let rows = store.list_sessions().unwrap();
    assert_eq!(
        rows[0].maps.iter().map(|m| m.1).collect::<Vec<_>>(),
        vec![1, 2]
    );
    assert!(
        store
            .create_session("x", "y", SessionKind::Other, "2025-02-30x", None, 1)
            .is_err()
    );
    assert!(matches!(
        store.add_map("mse_missing", "m"),
        Err(CoreError::NotFound { .. })
    ));
}

#[test]
fn quick_entry_advances_the_next_round_exactly_once() {
    let mut store = Store::open_in_memory().unwrap();
    let (_s, m) = session_with_map(&mut store);
    let st = store
        .record_round(&m, "op-000001", 1, Outcome::Win, 10)
        .unwrap();
    assert_eq!((st.wins, st.losses, st.next_round), (1, 0, 2));
    let st = store
        .record_round(&m, "op-000002", 2, Outcome::Loss, 11)
        .unwrap();
    assert_eq!((st.wins, st.losses, st.next_round), (1, 1, 3));
}

#[test]
fn a_double_press_with_the_same_op_id_changes_nothing() {
    let mut store = Store::open_in_memory().unwrap();
    let (_s, m) = session_with_map(&mut store);
    let first = store
        .record_round(&m, "op-double-01", 1, Outcome::Win, 10)
        .unwrap();
    let second = store
        .record_round(&m, "op-double-01", 1, Outcome::Win, 11)
        .unwrap();
    assert_eq!(first, second);
    assert_eq!(second.rounds.len(), 1);
}

#[test]
fn recording_an_already_recorded_round_is_refused() {
    let mut store = Store::open_in_memory().unwrap();
    let (_s, m) = session_with_map(&mut store);
    store
        .record_round(&m, "op-000010", 1, Outcome::Win, 10)
        .unwrap();
    let err = store
        .record_round(&m, "op-000011", 1, Outcome::Loss, 11)
        .unwrap_err();
    assert!(matches!(
        err,
        CoreError::Validation {
            field: "roundNo",
            ..
        }
    ));
}

#[test]
fn undo_removes_the_newest_change_and_a_second_press_does_nothing() {
    let mut store = Store::open_in_memory().unwrap();
    let (_s, m) = session_with_map(&mut store);
    store
        .record_round(&m, "op-000020", 1, Outcome::Win, 10)
        .unwrap();
    let before = store.map_state(&m).unwrap();
    store
        .record_round(&m, "op-000021", 2, Outcome::Loss, 11)
        .unwrap();
    let seq = store.newest_live_seq(&m).unwrap().unwrap();
    let undone = store.undo_round(&m, seq).unwrap();
    assert_eq!(undone.rounds, before.rounds);
    assert_eq!(undone.next_round, 2);
    // Pressing undo again with the same entry must not undo anything further.
    let again = store.undo_round(&m, seq).unwrap();
    assert_eq!(again.rounds, before.rounds);
}

#[test]
fn only_the_most_recent_change_can_be_undone() {
    let mut store = Store::open_in_memory().unwrap();
    let (_s, m) = session_with_map(&mut store);
    store
        .record_round(&m, "op-000030", 1, Outcome::Win, 10)
        .unwrap();
    let older = store.newest_live_seq(&m).unwrap().unwrap();
    store
        .record_round(&m, "op-000031", 2, Outcome::Win, 11)
        .unwrap();
    assert!(matches!(
        store.undo_round(&m, older),
        Err(CoreError::Validation { field: "seq", .. })
    ));
}

#[test]
fn correction_needs_the_current_revision_and_keeps_the_history() {
    let mut store = Store::open_in_memory().unwrap();
    let (_s, m) = session_with_map(&mut store);
    store
        .record_round(&m, "op-000040", 1, Outcome::Loss, 10)
        .unwrap();
    let fixed = store
        .correct_round(&m, "op-000041", 1, Outcome::Win, 1, 20)
        .unwrap();
    assert_eq!((fixed.wins, fixed.losses), (1, 0));
    assert!(matches!(
        store.correct_round(&m, "op-000042", 1, Outcome::Loss, 1, 21),
        Err(CoreError::StaleRevision {
            expected: 1,
            actual: 2
        })
    ));
    // Undoing the correction restores the original loss.
    let seq = store.newest_live_seq(&m).unwrap().unwrap();
    let back = store.undo_round(&m, seq).unwrap();
    assert_eq!((back.wins, back.losses), (0, 1));
}

#[test]
fn skipped_rounds_are_not_invented() {
    let mut store = Store::open_in_memory().unwrap();
    let (_s, m) = session_with_map(&mut store);
    store
        .record_round(&m, "op-000050", 1, Outcome::Win, 10)
        .unwrap();
    let st = store
        .record_round(&m, "op-000051", 3, Outcome::Loss, 11)
        .unwrap();
    assert_eq!(
        (st.wins, st.losses),
        (1, 1),
        "round 2 is unknown and not counted"
    );
    assert_eq!(st.next_round, 2);
}

#[test]
fn bad_inputs_are_rejected_before_writing() {
    let mut store = Store::open_in_memory().unwrap();
    let (_s, m) = session_with_map(&mut store);
    assert!(store.record_round(&m, "short", 1, Outcome::Win, 1).is_err());
    assert!(
        store
            .record_round(&m, "op-000060", 0, Outcome::Win, 1)
            .is_err()
    );
    assert!(
        store
            .record_round(&m, "op-000061", 61, Outcome::Win, 1)
            .is_err()
    );
    assert!(store.map_state(&m).unwrap().rounds.is_empty());
}

#[test]
fn overtime_flag_is_stored_per_map() {
    let mut store = Store::open_in_memory().unwrap();
    let (_s, m) = session_with_map(&mut store);
    let rev = store.set_overtime(&m, true, 1, 2_000).unwrap();
    assert_eq!(rev, 2);
    let state = store.map_state(&m).unwrap();
    assert!(state.overtime);
    assert_eq!(state.overtime_revision, 2);
}

#[test]
fn overtime_correction_needs_the_current_revision_and_keeps_history() {
    let mut store = Store::open_in_memory().unwrap();
    let (_s, m) = session_with_map(&mut store);
    store.set_overtime(&m, true, 1, 2_000).unwrap();
    // A screen that still shows revision 1 is refused and nothing changes.
    assert!(store.set_overtime(&m, false, 1, 3_000).is_err());
    assert!(store.map_state(&m).unwrap().overtime);
    let rev = store.set_overtime(&m, false, 2, 4_000).unwrap();
    assert_eq!(rev, 3);
    assert_eq!(
        store.overtime_history(&m).unwrap(),
        vec![(true, false, 2_000), (false, true, 4_000)]
    );
}

#[test]
fn a_session_resumes_after_restart_with_the_same_score() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("w.sqlite3");
    let m = {
        let mut store = Store::open(&path).unwrap();
        let (_s, m) = session_with_map(&mut store);
        store
            .record_round(&m, "op-000070", 1, Outcome::Win, 10)
            .unwrap();
        store
            .record_round(&m, "op-000071", 2, Outcome::Loss, 11)
            .unwrap();
        m
    };
    let store = Store::open(&path).unwrap();
    let st = store.map_state(&m).unwrap();
    assert_eq!((st.wins, st.losses, st.next_round), (1, 1, 3));
    assert!(st.can_undo);
}
