//! Saved replay playback: round trip, replacement, deletion with the match, refused input, and an
//! upgrade from the schema that main shipped before migration 29.

use std::collections::BTreeMap;

use coach_core::matches::SessionKind;
use coach_core::replay::{ReplayData, ReplayDeath, ReplayPlayer, ReplaySample};
use coach_core::storage::{MIGRATIONS, migrate};
use coach_core::{CoreError, Store};
use rusqlite::{Connection, params};

fn temp_path(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("coach-replay-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("workspace.sqlite3")
}

fn sample(t: u32, x: f32) -> ReplaySample {
    ReplaySample {
        time_ms: t,
        x,
        y: -x / 2.0,
        yaw: 90.0,
    }
}

fn data() -> ReplayData {
    let mut tracks = BTreeMap::new();
    tracks.insert(
        4001,
        vec![sample(0, 10.0), sample(250, 12.5), sample(500, 15.0)],
    );
    tracks.insert(4002, vec![sample(0, -3.0), sample(250, -3.5)]);
    ReplayData {
        source_name: "match-a.vrf".into(),
        replay_build: Some("11.11".into()),
        duration_ms: 600_000,
        round_starts_ms: vec![0, 120_000],
        deaths: vec![ReplayDeath {
            time_ms: 5_000,
            killer_guid: 4002,
            victim_guid: 4001,
        }],
        plants_ms: vec![40_000],
        tracks,
    }
}

fn players() -> Vec<ReplayPlayer> {
    vec![
        ReplayPlayer {
            character_guid: 4001,
            name: Some("Alpha".into()),
            agent: Some("Jett".into()),
            team: Some("A".into()),
        },
        ReplayPlayer {
            character_guid: 4002,
            name: None,
            agent: None,
            team: None,
        },
    ]
}

fn new_map(store: &mut Store) -> (String, String) {
    let session = store
        .create_session(
            "Scrim one",
            "Rivals",
            SessionKind::Scrim,
            "2027-01-02",
            None,
            1_000,
        )
        .unwrap();
    let map = store.add_map(&session, "Ascent").unwrap();
    (session, map)
}

#[test]
fn replay_round_trips_with_players_and_shows_in_the_list() {
    let path = temp_path("round-trip");
    let mut store = Store::open(&path).unwrap();
    let (_, map) = new_map(&mut store);
    assert!(store.replay_for_map(&map).unwrap().is_none());

    store.save_replay(&map, &data(), &players(), 2_000).unwrap();

    let saved = store.replay_for_map(&map).unwrap().expect("saved replay");
    assert_eq!(saved.data, data());
    assert_eq!(saved.players, players());
    let list = store.list_replays().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].map_name, "Ascent");
    assert_eq!(list[0].source_name, "match-a.vrf");
    assert_eq!(list[0].session_name, "Scrim one");
}

#[test]
fn saving_again_replaces_the_players_and_keeps_one_row() {
    let path = temp_path("resave");
    let mut store = Store::open(&path).unwrap();
    let (_, map) = new_map(&mut store);
    store.save_replay(&map, &data(), &players(), 2_000).unwrap();

    let only_one = vec![ReplayPlayer {
        character_guid: 4002,
        name: Some("Bravo".into()),
        agent: Some("Sova".into()),
        team: Some("B".into()),
    }];
    store.save_replay(&map, &data(), &only_one, 3_000).unwrap();

    let saved = store.replay_for_map(&map).unwrap().unwrap();
    assert_eq!(saved.players, only_one);
    assert_eq!(store.list_replays().unwrap().len(), 1);
}

#[test]
fn deleting_the_match_removes_its_replay() {
    let path = temp_path("cascade");
    let mut store = Store::open(&path).unwrap();
    let (session, map) = new_map(&mut store);
    store.save_replay(&map, &data(), &players(), 2_000).unwrap();

    store.delete_session(&session).unwrap();

    assert!(store.replay_for_map(&map).unwrap().is_none());
    let conn = Connection::open(&path).unwrap();
    let left: i64 = conn
        .query_row("SELECT COUNT(*) FROM replay_player", [], |r| r.get(0))
        .unwrap();
    assert_eq!(left, 0, "player rows go with the match");
}

#[test]
fn refuses_bad_input_and_saves_nothing() {
    let path = temp_path("refuse");
    let mut store = Store::open(&path).unwrap();
    let (_, map) = new_map(&mut store);

    let bad_team = vec![ReplayPlayer {
        team: Some("C".into()),
        ..players()[0].clone()
    }];
    assert!(matches!(
        store.save_replay(&map, &data(), &bad_team, 1),
        Err(CoreError::Validation { field: "team", .. })
    ));

    let twice = vec![players()[0].clone(), players()[0].clone()];
    assert!(matches!(
        store.save_replay(&map, &data(), &twice, 1),
        Err(CoreError::Validation {
            field: "players",
            ..
        })
    ));

    let mut too_long = data();
    too_long
        .tracks
        .insert(9999, (0..20_001).map(|i| sample(i * 250, 0.0)).collect());
    assert!(matches!(
        store.save_replay(&map, &too_long, &players(), 1),
        Err(CoreError::Validation {
            field: "tracks",
            ..
        })
    ));

    assert!(matches!(
        store.save_replay("mmp_missing", &data(), &players(), 1),
        Err(CoreError::NotFound { .. })
    ));

    assert!(store.replay_for_map(&map).unwrap().is_none());
}

#[test]
fn schema_28_database_upgrades_with_matches_intact() {
    let path = temp_path("upgrade-28");
    {
        // A database as main ships it: every migration up to 28, with a match that has a round.
        let conn = Connection::open(&path).unwrap();
        migrate(&conn, &MIGRATIONS[..28]).unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        conn.execute(
            "INSERT INTO match_session (id, name, opponent, kind, played_on, created_at_ms)
             VALUES ('mse_old', 'Old scrim', 'Rivals', 'scrim', '2026-12-20', 1000)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO match_map (id, session_id, map_no, map_name) VALUES ('mmp_old', 'mse_old', 1, 'Bind')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO match_round (map_id, round_no, outcome, revision, updated_at_ms)
             VALUES ('mmp_old', 1, 'win', 1, 1000)",
            [],
        )
        .unwrap();
    }

    let mut store = Store::open(&path).unwrap();
    let sessions = store.list_sessions().unwrap();
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].rounds_won, 1);
    assert!(store.replay_for_map("mmp_old").unwrap().is_none());
    store
        .save_replay("mmp_old", &data(), &players(), 2_000)
        .unwrap();
    assert_eq!(
        store.replay_for_map("mmp_old").unwrap().unwrap().data,
        data()
    );
    drop(store);

    let conn = Connection::open(&path).unwrap();
    let version: i64 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(version, MIGRATIONS.len() as i64);
    let integrity: String = conn
        .pragma_query_value(None, "integrity_check", |r| r.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
    let fk_violations = conn
        .prepare("PRAGMA foreign_key_check")
        .unwrap()
        .query_map([], |_| Ok(()))
        .unwrap()
        .count();
    assert_eq!(fk_violations, 0);
    let round_still_there: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM match_round WHERE map_id = ?1 AND outcome = ?2",
            params!["mmp_old", "win"],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(round_still_there, 1);
}
