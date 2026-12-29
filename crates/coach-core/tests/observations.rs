//! Observations: validation, independent quality ratings, custom tags, and the attempt-to-clip
//! and clip-to-attempt links. All data is synthetic.

use coach_core::attempts::AttemptInput;
use coach_core::film::{Marker, MarkerFields};
use coach_core::matches::{Outcome, SessionKind};
use coach_core::observations::{ObservationInput, QualityInput};
use coach_core::strategy::{Side, StrategyDraft};
use coach_core::{CoreError, Store};

struct Fixture {
    store: Store,
    attempt: String,
    marker: Marker,
    player: String,
}

fn fixture() -> Fixture {
    let mut store = Store::open_in_memory().unwrap();
    let strategy = store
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
    let session = store
        .create_session(
            "Scrim",
            "Opp",
            SessionKind::Scrim,
            "2026-12-20",
            None,
            1_000,
        )
        .unwrap();
    let map = store.add_map(&session, "Synthetic map").unwrap();
    store
        .record_round(&map, "op-obs-round-001-xx", 1, Outcome::Loss, 1_100)
        .unwrap();
    let attempt = store
        .add_attempt(
            &AttemptInput {
                strategy_id: strategy.clone(),
                version_id: None,
                free_label: None,
                round: Some((map.clone(), 1)),
                call_order: 1,
                kind: "primary".into(),
                stage_reached: None,
                execution_outcome: None,
                objective_achieved: None,
                site_taken: None,
            },
            1_200,
        )
        .unwrap();
    let video = store
        .add_video("aaaaaaaaaaa", "Synthetic VOD", 1_000)
        .unwrap();
    let marker = store
        .add_marker(
            &video.id,
            &MarkerFields {
                at_ms: 65_000,
                note: "Late rotate",
                tags: &[],
                strategy_id: None,
                player_id: None,
            },
            1_300,
        )
        .unwrap();
    let player = store.create_player("Alpha", 1_000).unwrap().id;
    Fixture {
        store,
        attempt,
        marker,
        player,
    }
}

fn base(title: &str) -> ObservationInput {
    ObservationInput {
        title: title.into(),
        category: "execution".into(),
        ..Default::default()
    }
}

#[test]
fn an_observation_is_saved_with_players_tags_and_links() {
    let mut f = fixture();
    let input = ObservationInput {
        player_ids: vec![f.player.clone()],
        tags: vec!["Missed-Angle".into(), "custom-tag".into()],
        attempt_ids: vec![f.attempt.clone()],
        marker_ids: vec![f.marker.id.clone()],
        hero_ours: Some("yes".into()),
        hero_theirs: Some("unknown".into()),
        execution_stage: Some("Post-plant".into()),
        ..base("Missed the far angle")
    };
    let saved = f.store.create_observation(&input, 2_000).unwrap();
    assert_eq!(
        saved.tags,
        vec!["custom-tag".to_string(), "missed-angle".to_string()]
    );
    assert_eq!(saved.player_ids, vec![f.player.clone()]);
    assert_eq!(saved.hero_theirs.as_deref(), Some("unknown"));
    assert_eq!(saved.revision, 1);
}

#[test]
fn design_and_execution_are_rated_separately_and_each_once() {
    let mut f = fixture();
    let ok = ObservationInput {
        quality: vec![
            QualityInput {
                axis: "design".into(),
                rating: "poor".into(),
                rationale: "Plan left a gap".into(),
            },
            QualityInput {
                axis: "execution".into(),
                rating: "good".into(),
                rationale: String::new(),
            },
        ],
        ..base("Two ratings")
    };
    let saved = f.store.create_observation(&ok, 2_000).unwrap();
    assert_eq!(saved.quality.len(), 2);
    let twice = ObservationInput {
        quality: vec![
            QualityInput {
                axis: "design".into(),
                rating: "good".into(),
                rationale: String::new(),
            },
            QualityInput {
                axis: "design".into(),
                rating: "poor".into(),
                rationale: String::new(),
            },
        ],
        ..base("Duplicate axis")
    };
    assert!(f.store.create_observation(&twice, 2_100).is_err());
    let bad_axis = ObservationInput {
        quality: vec![QualityInput {
            axis: "outcome".into(),
            rating: "good".into(),
            rationale: String::new(),
        }],
        ..base("Bad axis")
    };
    assert!(f.store.create_observation(&bad_axis, 2_200).is_err());
}

#[test]
fn invalid_fields_and_missing_links_are_refused_and_nothing_is_saved() {
    let mut f = fixture();
    assert!(
        f.store.create_observation(&base(""), 1).is_err(),
        "title required"
    );
    let bad_cat = ObservationInput {
        category: "vibes".into(),
        ..base("x")
    };
    assert!(f.store.create_observation(&bad_cat, 1).is_err());
    let bad_hero = ObservationInput {
        hero_ours: Some("maybe".into()),
        ..base("x")
    };
    assert!(f.store.create_observation(&bad_hero, 1).is_err());
    let bad_tag = ObservationInput {
        tags: vec!["has space".into()],
        ..base("x")
    };
    assert!(f.store.create_observation(&bad_tag, 1).is_err());
    let no_attempt = ObservationInput {
        attempt_ids: vec!["attempt_missing".into()],
        ..base("x")
    };
    assert!(matches!(
        f.store.create_observation(&no_attempt, 1),
        Err(CoreError::NotFound { entity: "attempt" })
    ));
    let no_player = ObservationInput {
        player_ids: vec!["player_missing".into()],
        ..base("x")
    };
    assert!(f.store.create_observation(&no_player, 1).is_err());
    assert!(f.store.observations_with_tag("x").unwrap().is_empty());
}

#[test]
fn attempt_to_clip_and_back_through_the_evidence_links() {
    let mut f = fixture();
    let input = ObservationInput {
        attempt_ids: vec![f.attempt.clone()],
        marker_ids: vec![f.marker.id.clone()],
        ..base("Evidence")
    };
    f.store.create_observation(&input, 2_000).unwrap();
    let clips = f.store.clips_for_attempt(&f.attempt).unwrap();
    assert_eq!(clips.len(), 1);
    assert_eq!(clips[0].at_ms, 65_000, "the clip comes back with its time");
    assert_eq!(
        f.store.attempts_for_clip(&f.marker.id).unwrap(),
        vec![f.attempt.clone()]
    );
}

#[test]
fn an_edit_checks_the_revision_and_replaces_links() {
    let mut f = fixture();
    let saved = f.store.create_observation(&base("First"), 2_000).unwrap();
    let input = ObservationInput {
        marker_ids: vec![f.marker.id.clone()],
        ..base("Edited")
    };
    let edited = f
        .store
        .update_observation(&saved.id, saved.revision, &input, 2_100)
        .unwrap();
    assert_eq!((edited.title.as_str(), edited.revision), ("Edited", 2));
    assert_eq!(edited.marker_ids, vec![f.marker.id.clone()]);
    let stale = f
        .store
        .update_observation(&saved.id, 1, &base("Stale"), 2_200);
    assert!(matches!(
        stale,
        Err(CoreError::StaleRevision {
            expected: 1,
            actual: 2
        })
    ));
    assert_eq!(f.store.get_observation(&saved.id).unwrap().title, "Edited");
}

#[test]
fn deleting_a_clip_removes_only_the_link() {
    let mut f = fixture();
    let input = ObservationInput {
        marker_ids: vec![f.marker.id.clone()],
        attempt_ids: vec![f.attempt.clone()],
        ..base("Keep me")
    };
    let saved = f.store.create_observation(&input, 2_000).unwrap();
    f.store.delete_marker(&f.marker.id).unwrap();
    let after = f.store.get_observation(&saved.id).unwrap();
    assert!(after.marker_ids.is_empty(), "the link is gone");
    assert_eq!(
        after.attempt_ids,
        vec![f.attempt.clone()],
        "the attempt link stays"
    );
    assert_eq!(after.title, "Keep me");
}

#[test]
fn observations_are_found_by_tag_once_each() {
    let mut f = fixture();
    let input = ObservationInput {
        tags: vec!["communication".into(), "rotation".into()],
        ..base("Two tags")
    };
    f.store.create_observation(&input, 2_000).unwrap();
    assert_eq!(
        f.store
            .observations_with_tag("Communication")
            .unwrap()
            .len(),
        1
    );
    assert!(
        f.store
            .observations_with_tag("unknown-tag")
            .unwrap()
            .is_empty()
    );
}
