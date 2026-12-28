use coach_core::Store;
use coach_core::scoreboard::{ScoreLine, preview};
use coach_core::scoreboard_store::ResolvedLine;

fn line(player: &str, kills: Option<i64>, deaths: Option<i64>) -> ScoreLine {
    ScoreLine {
        line: 2,
        player: player.into(),
        kills,
        deaths,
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

fn setup() -> (Store, String, String, String) {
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
    let b = store.create_player("Bravo", 1_000).unwrap().id;
    (store, map, a, b)
}

#[test]
fn a_commit_writes_one_batch_and_an_identical_reimport_adds_nothing() {
    let (mut store, map, a, b) = setup();
    let batch = vec![
        ResolvedLine {
            player_id: a.clone(),
            line: line("Alpha", Some(14), Some(9)),
        },
        ResolvedLine {
            player_id: b.clone(),
            line: line("Bravo", Some(0), None),
        },
    ];
    let first = store
        .commit_scoreboard(&map, "csv", &batch, false, 2_000)
        .unwrap();
    assert!(first.batch_id.is_some());
    assert_eq!((first.added, first.updated), (2, 0));
    assert_eq!(
        store.stat_row(&map, &b).unwrap(),
        Some((Some(0), None, false)),
        "known zero kept, blank stays unknown"
    );

    let again = store
        .commit_scoreboard(&map, "csv", &batch, false, 3_000)
        .unwrap();
    assert!(again.already_imported);
    assert_eq!((again.added, again.updated), (0, 0));
    // Reordering the same content is still the same batch.
    let reordered = vec![batch[1].clone(), batch[0].clone()];
    assert!(
        store
            .commit_scoreboard(&map, "csv", &reordered, false, 3_100)
            .unwrap()
            .already_imported
    );
}

#[test]
fn an_unknown_incoming_value_never_overwrites_a_known_one() {
    let (mut store, map, a, _b) = setup();
    store
        .commit_scoreboard(
            &map,
            "csv",
            &[ResolvedLine {
                player_id: a.clone(),
                line: line("Alpha", Some(14), Some(9)),
            }],
            false,
            2_000,
        )
        .unwrap();
    let r = store
        .commit_scoreboard(
            &map,
            "csv",
            &[ResolvedLine {
                player_id: a.clone(),
                line: line("Alpha", None, Some(11)),
            }],
            false,
            3_000,
        )
        .unwrap();
    assert_eq!(r.updated, 1);
    assert_eq!(
        store.stat_row(&map, &a).unwrap(),
        Some((Some(14), Some(11), false))
    );
}

#[test]
fn a_hand_correction_is_shown_as_a_conflict_and_nothing_is_written_until_accepted() {
    let (mut store, map, a, _b) = setup();
    store
        .save_manual_stats(&map, &a, &line("Alpha", Some(12), Some(9)), 2_000)
        .unwrap();
    let incoming = vec![ResolvedLine {
        player_id: a.clone(),
        line: line("Alpha", Some(14), Some(9)),
    }];

    let review = store
        .commit_scoreboard(&map, "csv", &incoming, false, 3_000)
        .unwrap();
    assert!(review.batch_id.is_none());
    assert_eq!(review.conflicts.len(), 1);
    assert_eq!(review.conflicts[0].field, "kills");
    assert_eq!(review.conflicts[0].current.as_deref(), Some("12"));
    assert_eq!(review.conflicts[0].incoming, "14");
    assert_eq!(
        store.stat_row(&map, &a).unwrap(),
        Some((Some(12), Some(9), true)),
        "manual value untouched"
    );

    let accepted = store
        .commit_scoreboard(&map, "csv", &incoming, true, 4_000)
        .unwrap();
    assert!(accepted.batch_id.is_some());
    assert_eq!(
        store.stat_row(&map, &a).unwrap(),
        Some((Some(14), Some(9), false))
    );
}

#[test]
fn a_failed_commit_leaves_no_partial_batch() {
    let (mut store, map, a, _b) = setup();
    let bad = vec![
        ResolvedLine {
            player_id: a.clone(),
            line: line("Alpha", Some(1), Some(1)),
        },
        ResolvedLine {
            player_id: "ply_missing".into(),
            line: line("Ghost", Some(1), Some(1)),
        },
    ];
    assert!(
        store
            .commit_scoreboard(&map, "csv", &bad, false, 2_000)
            .is_err()
    );
    assert_eq!(
        store.stat_row(&map, &a).unwrap(),
        None,
        "the valid line was rolled back with the bad one"
    );
    let dup = vec![
        ResolvedLine {
            player_id: a.clone(),
            line: line("Alpha", Some(1), Some(1)),
        },
        ResolvedLine {
            player_id: a.clone(),
            line: line("Alpha", Some(2), Some(2)),
        },
    ];
    assert!(
        store
            .commit_scoreboard(&map, "csv", &dup, false, 2_000)
            .is_err()
    );
}

#[test]
fn a_paste_from_the_preview_commits_with_its_parsed_values() {
    let (mut store, map, a, _b) = setup();
    let p = preview("Player,K,D,KAST\nAlpha,7,3,80%\n").unwrap();
    let resolved: Vec<ResolvedLine> = p
        .lines
        .iter()
        .map(|l| ResolvedLine {
            player_id: a.clone(),
            line: l.clone(),
        })
        .collect();
    let r = store
        .commit_scoreboard(&map, "paste", &resolved, false, 2_000)
        .unwrap();
    assert_eq!(r.added, 1);
    assert_eq!(
        store.stat_row(&map, &a).unwrap(),
        Some((Some(7), Some(3), false))
    );
}
