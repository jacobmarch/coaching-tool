use coach_core::Store;
use coach_core::scoreboard::{Field, PlayerMatch, match_players, preview_with_mapping};

#[test]
fn a_coach_mapping_overrides_the_automatic_header_and_can_ignore_a_column() {
    let text = "Player,Score,Rounds\nAlpha,231,20\n";
    // Automatic mapping reads "Score" as combat score. The coach maps it to nothing and "Rounds"
    // to rounds played.
    let p = preview_with_mapping(
        text,
        &[
            ("Score".into(), None),
            ("Rounds".into(), Some(Field::RoundsPlayed)),
        ],
    )
    .unwrap();
    assert_eq!(p.lines[0].combat_score, None);
    assert_eq!(p.lines[0].rounds_played, Some(20));
    assert!(p.unmapped_headers.contains(&"Score".to_string()));
}

#[test]
fn an_exact_name_matches_ignoring_case_and_punctuation() {
    let roster = vec![("ply_1".to_string(), "Sam O'Neil".to_string())];
    let m = match_players(&["sam oneil".to_string()], &roster, &[]);
    assert_eq!(
        m,
        vec![PlayerMatch::Matched {
            player_id: "ply_1".into(),
            via: "name".into()
        }]
    );
}

#[test]
fn a_saved_alias_wins_and_an_unknown_name_stays_unmatched() {
    let roster = vec![("ply_1".to_string(), "Sam".to_string())];
    let aliases = vec![("xsnipe".to_string(), "ply_1".to_string())];
    let m = match_players(&["XSnipe".into(), "Nobody".into()], &roster, &aliases);
    assert_eq!(
        m[0],
        PlayerMatch::Matched {
            player_id: "ply_1".into(),
            via: "alias".into()
        }
    );
    assert_eq!(m[1], PlayerMatch::Unmatched);
}

#[test]
fn two_roster_players_with_the_same_key_are_ambiguous_not_picked() {
    let roster = vec![
        ("ply_1".to_string(), "Alex".to_string()),
        ("ply_2".to_string(), "alex".to_string()),
    ];
    let m = match_players(&["Alex".into()], &roster, &[]);
    assert!(matches!(&m[0], PlayerMatch::Ambiguous { player_ids } if player_ids.len() == 2));
}

#[test]
fn an_alias_is_saved_once_and_cannot_be_moved_to_another_player() {
    let mut store = Store::open_in_memory().unwrap();
    let a = store.create_player("Alpha", 1_000).unwrap();
    let b = store.create_player("Bravo", 1_000).unwrap();
    store.add_player_alias("XSnipe!", &a.id, 2_000).unwrap();
    // Saving the same alias for the same player again is harmless.
    store.add_player_alias("xsnipe", &a.id, 2_100).unwrap();
    assert_eq!(
        store.list_player_aliases().unwrap(),
        vec![("xsnipe".to_string(), a.id.clone())]
    );
    // The same name for another player is refused and the existing alias is kept.
    assert!(store.add_player_alias("XSnipe", &b.id, 2_200).is_err());
    assert_eq!(store.list_player_aliases().unwrap()[0].1, a.id);
    assert!(
        store.add_player_alias("   ", &a.id, 2_300).is_err(),
        "punctuation-only alias is refused"
    );
    assert!(
        store
            .add_player_alias("Ghost", "ply_missing", 2_400)
            .is_err()
    );
}

#[test]
fn match_results_serialize_with_camel_case_fields_for_the_screen() {
    let v = serde_json::to_value(PlayerMatch::Matched {
        player_id: "ply_1".into(),
        via: "name".into(),
    })
    .unwrap();
    assert_eq!(v["playerId"], "ply_1");
    assert_eq!(v["status"], "matched");
    let a = serde_json::to_value(PlayerMatch::Ambiguous {
        player_ids: vec!["a".into()],
    })
    .unwrap();
    assert_eq!(a["playerIds"][0], "a");
}
