use coach_core::Store;
use coach_core::scoreboard::{ScoreLine, TEMPLATE_CSV, preview};
use coach_core::scoreboard_store::ResolvedLine;

fn line(player: &str, kills: Option<i64>) -> ScoreLine {
    ScoreLine {
        line: 2,
        player: player.into(),
        kills,
        deaths: None,
        assists: None,
        rounds_played: None,
        damage: None,
        combat_score: None,
        kast_rounds: None,
        first_kills: None,
        first_deaths: None,
        kast_fraction: None,
    }
}

fn setup() -> (Store, String, String) {
    let mut store = Store::open_in_memory().unwrap();
    let session = store
        .create_session(
            "Scrim",
            "Opp",
            coach_core::matches::SessionKind::Scrim,
            "2026-12-28",
            None,
            1_000,
        )
        .unwrap();
    let map = store.add_map(&session, "Synthetic map").unwrap();
    let a = store.create_player("Alpha", 1_000).unwrap().id;
    (store, map, a)
}

fn one(player: &str, kills: i64) -> Vec<ResolvedLine> {
    vec![ResolvedLine {
        player_id: player.into(),
        line: line("x", Some(kills)),
    }]
}

#[test]
fn undoing_a_bad_batch_removes_what_it_added() {
    let (mut store, map, a) = setup();
    let batch = store
        .commit_scoreboard(&map, "csv", &one(&a, 9), false, 2_000)
        .unwrap()
        .batch_id
        .unwrap();
    assert_eq!(store.undo_scoreboard_batch(&batch, 3_000).unwrap(), (1, 0));
    assert_eq!(store.stat_row(&map, &a).unwrap(), None);
    assert!(
        store.undo_scoreboard_batch(&batch, 3_100).is_err(),
        "a second undo is refused"
    );
}

#[test]
fn undoing_an_update_restores_the_prior_values() {
    let (mut store, map, a) = setup();
    store
        .commit_scoreboard(&map, "csv", &one(&a, 5), false, 2_000)
        .unwrap();
    let second = store
        .commit_scoreboard(&map, "csv", &one(&a, 9), false, 3_000)
        .unwrap()
        .batch_id
        .unwrap();
    assert_eq!(
        store.stat_row(&map, &a).unwrap(),
        Some((Some(9), None, false))
    );
    store.undo_scoreboard_batch(&second, 4_000).unwrap();
    assert_eq!(
        store.stat_row(&map, &a).unwrap(),
        Some((Some(5), None, false))
    );
}

#[test]
fn undo_keeps_a_later_batch_and_a_later_manual_edit() {
    let (mut store, map, a) = setup();
    let first = store
        .commit_scoreboard(&map, "csv", &one(&a, 5), false, 2_000)
        .unwrap()
        .batch_id
        .unwrap();
    // A later manual correction must survive undoing the earlier batch.
    store
        .save_manual_stats(&map, &a, &line("Alpha", Some(7)), 3_000)
        .unwrap();
    assert_eq!(
        store.undo_scoreboard_batch(&first, 4_000).unwrap(),
        (0, 1),
        "changed since, so kept"
    );
    assert_eq!(
        store.stat_row(&map, &a).unwrap(),
        Some((Some(7), None, true))
    );
}

#[test]
fn undoing_a_batch_leaves_later_edits_of_other_players_intact() {
    let (mut store, map, a) = setup();
    let b = store.create_player("Bravo", 1_000).unwrap().id;
    let both = vec![
        ResolvedLine {
            player_id: a.clone(),
            line: line("Alpha", Some(3)),
        },
        ResolvedLine {
            player_id: b.clone(),
            line: line("Bravo", Some(4)),
        },
    ];
    let batch = store
        .commit_scoreboard(&map, "csv", &both, false, 2_000)
        .unwrap()
        .batch_id
        .unwrap();
    store
        .save_manual_stats(&map, &b, &line("Bravo", Some(8)), 3_000)
        .unwrap();
    assert_eq!(store.undo_scoreboard_batch(&batch, 4_000).unwrap(), (1, 1));
    assert_eq!(store.stat_row(&map, &a).unwrap(), None);
    assert_eq!(
        store.stat_row(&map, &b).unwrap(),
        Some((Some(8), None, true))
    );
}

#[test]
fn the_template_has_the_recognized_headers_and_no_rows() {
    let p = preview(TEMPLATE_CSV).unwrap();
    assert!(p.lines.is_empty() && p.problems.is_empty());
    assert!(
        p.unmapped_headers.is_empty(),
        "every template column is one the import recognizes"
    );
}

#[test]
fn a_tie_is_a_draw_only_on_a_finished_map() {
    use coach_core::scoreboard::{MapResult, map_result, total_mismatch};
    assert_eq!(map_result(7, 7, true), MapResult::Draw);
    assert_eq!(map_result(7, 7, false), MapResult::Unfinished);
    assert_eq!(map_result(13, 4, false), MapResult::Win);
    assert_eq!(map_result(2, 13, true), MapResult::Loss);
    assert!(total_mismatch(Some((13, 7)), Some((13, 7))).is_none());
    assert!(
        total_mismatch(Some((13, 7)), Some((12, 7)))
            .unwrap()
            .contains("12-7")
    );
    assert!(
        total_mismatch(None, Some((12, 7))).is_none(),
        "unknown recorded score is never compared"
    );
}
