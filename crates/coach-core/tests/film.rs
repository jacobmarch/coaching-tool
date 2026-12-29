//! Film Room library: validation, markers in milliseconds, several maps and recordings, links,
//! stale edits, cascades and restart. All data is synthetic.

use coach_core::Store;
use coach_core::film::MarkerFields;
use coach_core::film::validate_youtube_id;
use coach_core::matches::SessionKind;
use coach_core::strategy::{Side, StrategyDraft};

const VIDEO: &str = "aaaaaaaaaaa";
const OTHER: &str = "bbbbbbbbbbb";

fn library() -> Store {
    let mut s = Store::open_in_memory().unwrap();
    s.add_video(VIDEO, "Synthetic scrim, part 1", 1_000)
        .unwrap();
    s
}

fn video_id(s: &Store, youtube: &str) -> String {
    s.list_videos(Some(youtube))
        .unwrap()
        .into_iter()
        .find(|v| v.youtube_id == youtube)
        .unwrap()
        .id
}

#[test]
fn only_eleven_character_ids_are_accepted() {
    assert!(validate_youtube_id(VIDEO).is_ok());
    assert!(validate_youtube_id("aaaaaaaaaa").is_err(), "too short");
    assert!(validate_youtube_id("aaaaaaaaaaaa").is_err(), "too long");
    assert!(validate_youtube_id("aaaaaaaaa a").is_err(), "space");
    assert!(
        validate_youtube_id("https://x").is_err(),
        "a URL is not an ID"
    );
    let mut s = Store::open_in_memory().unwrap();
    assert!(s.add_video("not an id!", "Title", 1).is_err());
}

#[test]
fn a_video_is_added_once_and_needs_a_title() {
    let mut s = library();
    assert!(s.add_video(VIDEO, "Again", 2).is_err(), "duplicate refused");
    assert!(s.add_video(OTHER, "   ", 2).is_err(), "blank title refused");
    assert!(
        s.add_video(OTHER, &"x".repeat(201), 2).is_err(),
        "long title refused"
    );
    assert_eq!(s.list_videos(None).unwrap().len(), 1);
}

#[test]
fn several_maps_per_video_and_several_recordings_per_map() {
    let mut s = library();
    let video = video_id(&s, VIDEO);
    let second = s
        .add_video(OTHER, "Synthetic scrim, part 2", 1_100)
        .unwrap();

    let session = s
        .create_session(
            "Scrim",
            "Synthetic opp",
            SessionKind::Scrim,
            "2026-12-20",
            None,
            1_000,
        )
        .unwrap();
    let map = s.add_map(&session, "Synthetic map").unwrap();

    s.add_map_segment(&video, "Map 1", 0, None).unwrap();
    s.add_map_segment(&video, "Map 2", 1_800_000, Some(&map))
        .unwrap();
    s.add_map_segment(&second.id, "Map 2 POV", 60_000, Some(&map))
        .unwrap();

    let segments = s.list_map_segments(&video).unwrap();
    assert_eq!(segments.len(), 2, "two maps in one video");
    let row = s.list_videos(Some(VIDEO)).unwrap().remove(0);
    assert_eq!(row.map_count, 2);
    let recordings_of_map: usize = s
        .list_videos(None)
        .unwrap()
        .iter()
        .flat_map(|v| s.list_map_segments(&v.id).unwrap())
        .filter(|m| m.match_map_id.as_deref() == Some(map.as_str()))
        .count();
    assert_eq!(recordings_of_map, 2, "one map, two recordings");
}

#[test]
fn map_segments_need_a_real_match_map_and_a_name() {
    let mut s = library();
    let video = video_id(&s, VIDEO);
    assert!(
        s.add_map_segment(&video, "Map", 0, Some("map_missing"))
            .is_err()
    );
    assert!(s.add_map_segment(&video, "", 0, None).is_err());
    assert!(
        s.add_map_segment(&video, "Map", -1, None).is_err(),
        "negative offset"
    );
    assert!(
        s.add_map_segment(&video, "Map", 36_000_001, None).is_err(),
        "over ten hours"
    );
}

#[test]
fn markers_store_milliseconds_and_list_in_time_order() {
    let mut s = library();
    let video = video_id(&s, VIDEO);
    s.add_marker(
        &video,
        &MarkerFields {
            at_ms: 90_500,
            note: "Late rotate",
            tags: &[],
            strategy_id: None,
            player_id: None,
        },
        2_000,
    )
    .unwrap();
    s.add_marker(
        &video,
        &MarkerFields {
            at_ms: 12_000,
            note: "Setup",
            tags: &[],
            strategy_id: None,
            player_id: None,
        },
        2_001,
    )
    .unwrap();
    let markers = s.list_markers(&video).unwrap();
    assert_eq!(
        markers.iter().map(|m| m.at_ms).collect::<Vec<_>>(),
        vec![12_000, 90_500]
    );
    assert!(
        s.add_marker(
            &video,
            &MarkerFields {
                at_ms: -5,
                note: "x",
                tags: &[],
                strategy_id: None,
                player_id: None
            },
            2_002
        )
        .is_err()
    );
}

#[test]
fn tags_are_normalized_and_bad_tags_are_refused() {
    let mut s = library();
    let video = video_id(&s, VIDEO);
    let m = s
        .add_marker(
            &video,
            &MarkerFields {
                at_ms: 5_000,
                note: "Tagged",
                tags: &["Missed-Angle".into(), "missed-angle".into(), "trade".into()],
                strategy_id: None,
                player_id: None,
            },
            2_000,
        )
        .unwrap();
    assert_eq!(
        m.tags,
        vec!["missed-angle".to_string(), "trade".to_string()]
    );
    assert!(
        s.add_marker(
            &video,
            &MarkerFields {
                at_ms: 1,
                note: "x",
                tags: &["has space".into()],
                strategy_id: None,
                player_id: None
            },
            2
        )
        .is_err()
    );
}

#[test]
fn a_stale_marker_edit_is_refused_and_the_newer_text_survives() {
    let mut s = library();
    let video = video_id(&s, VIDEO);
    let m = s
        .add_marker(
            &video,
            &MarkerFields {
                at_ms: 5_000,
                note: "First",
                tags: &[],
                strategy_id: None,
                player_id: None,
            },
            2_000,
        )
        .unwrap();
    let edited = s
        .update_marker(
            &m.id,
            m.revision,
            &MarkerFields {
                at_ms: 5_000,
                note: "Second",
                tags: &[],
                strategy_id: None,
                player_id: None,
            },
            2_100,
        )
        .unwrap();
    assert_eq!(edited.revision, 2);
    let stale = s.update_marker(
        &m.id,
        m.revision,
        &MarkerFields {
            at_ms: 6_000,
            note: "Stale",
            tags: &[],
            strategy_id: None,
            player_id: None,
        },
        2_200,
    );
    assert!(matches!(
        stale,
        Err(coach_core::CoreError::StaleRevision {
            expected: 1,
            actual: 2
        })
    ));
    let kept = s.list_markers(&video).unwrap().remove(0);
    assert_eq!((kept.note.as_str(), kept.at_ms), ("Second", 5_000));
}

#[test]
fn links_to_missing_strategies_and_players_are_refused() {
    let mut s = library();
    let video = video_id(&s, VIDEO);
    assert!(
        s.add_marker(
            &video,
            &MarkerFields {
                at_ms: 1,
                note: "x",
                tags: &[],
                strategy_id: Some("strat_missing"),
                player_id: None
            },
            2
        )
        .is_err()
    );
    assert!(
        s.add_marker(
            &video,
            &MarkerFields {
                at_ms: 1,
                note: "x",
                tags: &[],
                strategy_id: None,
                player_id: Some("player_missing")
            },
            2
        )
        .is_err()
    );

    let strategy = s
        .create_strategy(
            StrategyDraft {
                name: "Plan".into(),
                map: "Synthetic map".into(),
                side: Side::Attack,
                objective: "Synthetic".into(),
                note_markdown: String::new(),
            },
            1_000,
        )
        .unwrap()
        .summary
        .id;
    let player = s.create_player("Alpha", 1_000).unwrap();
    let m = s
        .add_marker(
            &video,
            &MarkerFields {
                at_ms: 7_000,
                note: "Linked",
                tags: &[],
                strategy_id: Some(strategy.as_str()),
                player_id: Some(player.id.as_str()),
            },
            2_000,
        )
        .unwrap();
    assert_eq!(m.player_id.as_deref(), Some(player.id.as_str()));
    assert_eq!(s.markers_for_player(&player.id).unwrap().len(), 1);
}

#[test]
fn removing_a_video_removes_its_markers_and_segments_only() {
    let mut s = library();
    let video = video_id(&s, VIDEO);
    let other = s.add_video(OTHER, "Keep", 1_100).unwrap();
    s.add_marker(
        &video,
        &MarkerFields {
            at_ms: 1_000,
            note: "Gone",
            tags: &[],
            strategy_id: None,
            player_id: None,
        },
        2_000,
    )
    .unwrap();
    s.add_map_segment(&video, "Map", 0, None).unwrap();
    s.add_marker(
        &other.id,
        &MarkerFields {
            at_ms: 2_000,
            note: "Kept",
            tags: &[],
            strategy_id: None,
            player_id: None,
        },
        2_000,
    )
    .unwrap();
    s.remove_video(&video).unwrap();
    assert_eq!(s.list_videos(None).unwrap().len(), 1);
    assert!(s.list_markers(&video).unwrap().is_empty());
    assert_eq!(s.list_markers(&other.id).unwrap().len(), 1);
}

#[test]
fn title_edits_check_the_revision() {
    let mut s = library();
    let video = video_id(&s, VIDEO);
    let row = s.list_videos(Some(VIDEO)).unwrap().remove(0);
    let renamed = s
        .update_video_title(&video, row.revision, "Renamed", 3_000)
        .unwrap();
    assert_eq!(renamed.title, "Renamed");
    assert!(
        s.update_video_title(&video, row.revision, "Stale", 3_100)
            .is_err()
    );
}

#[test]
fn markers_and_links_survive_a_restart_on_disk() {
    let dir = std::env::temp_dir().join(format!("film-restart-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("workspace.sqlite3");
    let _ = std::fs::remove_file(&path);
    {
        let mut s = Store::open(&path).unwrap();
        let v = s.add_video(VIDEO, "Restart", 1_000).unwrap();
        s.add_marker(
            &v.id,
            &MarkerFields {
                at_ms: 42_000,
                note: "Kept after restart",
                tags: &["trade".into()],
                strategy_id: None,
                player_id: None,
            },
            2_000,
        )
        .unwrap();
    }
    let s = Store::open(&path).unwrap();
    let v = s.list_videos(Some(VIDEO)).unwrap().remove(0);
    let m = s.list_markers(&v.id).unwrap().remove(0);
    assert_eq!((m.at_ms, m.note.as_str()), (42_000, "Kept after restart"));
    assert_eq!(m.tags, vec!["trade".to_string()]);
    let _ = std::fs::remove_dir_all(&dir);
}
