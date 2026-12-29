//! Edit and delete for saved records: roster places, seasons, teams, players, match sessions
//! and maps. Each delete refuses when it would silently remove coaching or match data.

use coach_core::matches::{Outcome, SessionKind};
use coach_core::scoreboard::ScoreLine;
use coach_core::scoreboard_store::ResolvedLine;
use coach_core::{CoreError, Role, Store};

fn score_line(player: &str, kills: i64) -> ScoreLine {
    ScoreLine {
        line: 2,
        player: player.into(),
        kills: Some(kills),
        deaths: Some(3),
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

fn roster_fixture() -> (Store, String, String, String) {
    let mut store = Store::open_in_memory().unwrap();
    let team = store.create_team("Falcons", 1).unwrap();
    let season = store
        .create_season(&team, "2025 split", "2025-01-10")
        .unwrap();
    let player = store.create_player("Ren", 1).unwrap();
    (store, team, season.id, player.id)
}

#[test]
fn a_player_with_no_records_can_be_deleted_with_their_places_and_names() {
    let (mut store, _team, season, player) = roster_fixture();
    store
        .add_membership(&season, &player, Role::Starter, "2025-01-10")
        .unwrap();
    store.add_player_alias("ren_99", &player, 2).unwrap();

    let impact = store.player_impact(&player).unwrap();
    assert_eq!(
        (impact.places, impact.aliases, impact.linked_records),
        (1, 1, 0)
    );

    store.delete_player(&player).unwrap();
    assert!(store.list_players().unwrap().is_empty());
    assert!(store.list_player_aliases().unwrap().is_empty());
    assert!(store.season_roster(&season).unwrap().is_empty());
}

#[test]
fn a_player_used_by_a_scoreboard_is_kept_and_the_refusal_says_why() {
    let (mut store, _team, _season, player) = roster_fixture();
    let session = store
        .create_session("Scrim", "Opp", SessionKind::Scrim, "2026-01-02", None, 1)
        .unwrap();
    let map = store.add_map(&session, "Synthetic map").unwrap();
    let batch = vec![ResolvedLine {
        player_id: player.clone(),
        line: score_line("Ren", 12),
    }];
    store
        .commit_scoreboard(&map, "csv", &batch, false, 2)
        .unwrap();

    let impact = store.player_impact(&player).unwrap();
    assert!(impact.linked_records > 0);
    match store.delete_player(&player) {
        Err(CoreError::Validation { field, reason }) => {
            assert_eq!(field, "playerId");
            assert!(reason.contains("scoreboard rows"), "{reason}");
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
    assert_eq!(
        store.list_players().unwrap().len(),
        1,
        "player must still exist"
    );
}

#[test]
fn a_roster_place_can_be_edited_and_a_mistaken_one_deleted() {
    let (mut store, _team, season, player) = roster_fixture();
    let place = store
        .add_membership(&season, &player, Role::Starter, "2025-01-10")
        .unwrap();

    store
        .update_membership(&place.id, Role::Substitute, "2025-02-01", None)
        .unwrap();
    let roster = store.season_roster(&season).unwrap();
    assert_eq!(roster[0].membership.role, Role::Substitute);
    assert_eq!(roster[0].membership.start_on, "2025-02-01");

    assert!(matches!(
        store.update_membership(&place.id, Role::Starter, "2025-02-01", Some("2025-01-01")),
        Err(CoreError::Validation { field: "endOn", .. })
    ));

    store.delete_membership(&place.id).unwrap();
    assert!(store.player_history(&player).unwrap().is_empty());
    assert!(matches!(
        store.delete_membership(&place.id),
        Err(CoreError::NotFound {
            entity: "membership"
        })
    ));
}

#[test]
fn reopening_a_place_is_refused_when_the_player_has_another_open_place() {
    let (mut store, _team, season, player) = roster_fixture();
    let first = store
        .add_membership(&season, &player, Role::Starter, "2025-01-10")
        .unwrap();
    store.end_membership(&first.id, "2025-02-01").unwrap();
    store
        .add_membership(&season, &player, Role::Benched, "2025-02-02")
        .unwrap();
    assert!(matches!(
        store.update_membership(&first.id, Role::Starter, "2025-01-10", None),
        Err(CoreError::Validation { field: "endOn", .. })
    ));
}

#[test]
fn a_season_delete_removes_its_places_but_keeps_the_players() {
    let (mut store, _team, season, player) = roster_fixture();
    store
        .add_membership(&season, &player, Role::Starter, "2025-01-10")
        .unwrap();
    let impact = store.season_impact(&season).unwrap();
    assert_eq!(impact.places, 1);

    store
        .update_season(&season, "Renamed split", "2025-01-12")
        .unwrap();
    store.delete_season(&season).unwrap();
    assert_eq!(store.list_players().unwrap().len(), 1);
    assert!(store.player_history(&player).unwrap().is_empty());
}

#[test]
fn a_team_with_sessions_is_kept_and_an_empty_team_is_deleted_with_its_seasons() {
    let mut store = Store::open_in_memory().unwrap();
    let kept = store.create_team("Kept", 1).unwrap();
    store
        .create_session(
            "Official",
            "Opp",
            SessionKind::Official,
            "2026-01-02",
            Some(&kept),
            1,
        )
        .unwrap();
    assert!(matches!(
        store.delete_team(&kept),
        Err(CoreError::Validation {
            field: "teamId",
            ..
        })
    ));

    let empty = store.create_team("Mistake", 1).unwrap();
    store.create_season(&empty, "2025", "2025-01-10").unwrap();
    store.rename_team(&empty, "Renamed").unwrap();
    assert_eq!(store.team_impact(&empty).unwrap().seasons, 1);
    store.delete_team(&empty).unwrap();
    let names: Vec<String> = store
        .list_teams()
        .unwrap()
        .into_iter()
        .map(|t| t.1)
        .collect();
    assert_eq!(names, vec!["Kept".to_owned()]);
}

#[test]
fn a_session_can_be_edited_and_deleting_it_clears_its_scoreboard_so_players_become_free() {
    let (mut store, _team, _season, player) = roster_fixture();
    let session = store
        .create_session("Scrim", "Opp", SessionKind::Scrim, "2026-01-02", None, 1)
        .unwrap();
    store
        .update_session(
            &session,
            "Scrim one",
            " New opp ",
            SessionKind::Ranked,
            "2026-01-03",
        )
        .unwrap();
    let row = store
        .list_sessions()
        .unwrap()
        .into_iter()
        .find(|s| s.id == session)
        .unwrap();
    assert_eq!(
        (row.name.as_str(), row.opponent.as_str(), row.kind),
        ("Scrim one", "New opp", SessionKind::Ranked)
    );
    assert_eq!(row.played_on, "2026-01-03");

    let map = store.add_map(&session, "Synthetic map").unwrap();
    store
        .record_round(&map, "op-round-one-0001", 1, Outcome::Win, 2)
        .unwrap();
    let batch = vec![ResolvedLine {
        player_id: player.clone(),
        line: score_line("Ren", 9),
    }];
    store
        .commit_scoreboard(&map, "csv", &batch, false, 3)
        .unwrap();

    let impact = store.session_impact(&session).unwrap();
    assert_eq!((impact.maps, impact.rounds), (1, 1));
    assert!(impact.scoreboard_rows > 0);

    store.delete_session(&session).unwrap();
    assert!(store.list_sessions().unwrap().is_empty());
    assert_eq!(store.player_impact(&player).unwrap().linked_records, 0);
    store.delete_player(&player).unwrap();
}

#[test]
fn a_map_can_be_renamed_and_deleting_one_renumbers_the_rest() {
    let mut store = Store::open_in_memory().unwrap();
    let session = store
        .create_session("Scrim", "Opp", SessionKind::Scrim, "2026-01-02", None, 1)
        .unwrap();
    let first = store.add_map(&session, "Bind").unwrap();
    let second = store.add_map(&session, "Ascent").unwrap();
    let third = store.add_map(&session, "Haven").unwrap();
    store.update_map(&second, "Breeze").unwrap();
    store
        .record_round(&second, "op-round-two-0001", 1, Outcome::Loss, 2)
        .unwrap();
    let before = store.map_impact(&second).unwrap();
    assert_eq!((before.rounds, before.scoreboard_rows), (1, 0));

    store.delete_map(&second).unwrap();
    let maps = store.list_sessions().unwrap().remove(0).maps;
    assert_eq!(
        maps,
        vec![
            (first, 1, "Bind".to_owned()),
            (third, 2, "Haven".to_owned()),
        ]
    );
}
