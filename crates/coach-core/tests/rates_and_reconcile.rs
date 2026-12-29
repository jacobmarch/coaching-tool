//! Source-reported rates kept beside raw totals, and observation reconciliation after evidence
//! changes. Synthetic data only.

use coach_core::analytics::{AnalyticsFilter, RateFact, rate};
use coach_core::film::MarkerFields;
use coach_core::observations::ObservationInput;
use coach_core::{CoreError, Store};

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn a_reported_rate_stands_in_only_when_the_raw_total_is_missing() {
    let r = rate(&[RateFact {
        rounds_played: Some(10),
        raw_total: None,
        reported_rate: Some(100.0),
    }]);
    assert_eq!(r.value, Some(100.0));
    assert!(r.estimated);
    assert_eq!(r.reported_maps, 1);
}

#[test]
fn a_raw_total_wins_over_a_disagreeing_reported_rate() {
    let r = rate(&[RateFact {
        rounds_played: Some(10),
        raw_total: Some(1_000),
        reported_rate: Some(150.0),
    }]);
    assert_eq!(
        r.value,
        Some(100.0),
        "the raw total is used, the report is not added on top"
    );
    assert!(!r.estimated);
    assert_eq!(r.discrepancy_maps, 1, "the disagreement is shown");
}

#[test]
fn mixing_raw_and_reported_maps_marks_the_aggregate_estimated() {
    let r = rate(&[
        RateFact {
            rounds_played: Some(10),
            raw_total: Some(1_000),
            reported_rate: None,
        },
        RateFact {
            rounds_played: Some(10),
            raw_total: None,
            reported_rate: Some(160.0),
        },
    ]);
    assert!(close(r.value.unwrap(), 130.0));
    assert!(r.estimated);
    assert_eq!(r.coverage.value(), Some(1.0));
}

#[test]
fn reported_kast_fraction_combines_with_raw_kast_rounds() {
    let r = rate(&[
        RateFact {
            rounds_played: Some(20),
            raw_total: None,
            reported_rate: Some(0.6),
        },
        RateFact {
            rounds_played: Some(10),
            raw_total: Some(10),
            reported_rate: None,
        },
    ]);
    assert!(
        close(r.value.unwrap(), 22.0 / 30.0),
        "aggregate before rounding"
    );
    assert!(r.estimated);
}

#[test]
fn zero_rounds_and_no_value_give_no_rate() {
    let r = rate(&[RateFact {
        rounds_played: Some(0),
        raw_total: Some(0),
        reported_rate: None,
    }]);
    assert_eq!(r.value, None, "a known zero round count is not a rate");
    let none = rate(&[RateFact {
        rounds_played: Some(12),
        raw_total: None,
        reported_rate: None,
    }]);
    assert_eq!(none.value, None);
    assert_eq!(none.coverage.value(), Some(0.0));
}

#[test]
fn invalid_reported_values_are_refused_before_saving() {
    let mut s = Store::open_in_memory().unwrap();
    let player = s.create_player("Alpha", 1_000).unwrap().id;
    let session = s
        .create_session(
            "Scrim",
            "Opp",
            coach_core::matches::SessionKind::Scrim,
            "2026-12-20",
            None,
            1_000,
        )
        .unwrap();
    let map = s.add_map(&session, "Synthetic map").unwrap();
    s.conn_for_tests()
        .execute(
            "INSERT INTO player_map_stat (map_id, player_id, rounds_played, source, updated_at_ms)
             VALUES (?1, ?2, 10, 'synthetic', 1)",
            rusqlite::params![map, player],
        )
        .unwrap();
    assert!(
        s.set_reported_rates(&map, &player, None, Some(-1.0), None, 2)
            .is_err()
    );
    assert!(
        s.set_reported_rates(&map, &player, Some(f64::NAN), None, None, 2)
            .is_err()
    );
    assert!(
        s.set_reported_rates(&map, &player, None, None, Some(1.5), 2)
            .is_err()
    );
    s.set_reported_rates(&map, &player, Some(240.0), Some(150.0), Some(0.7), 2)
        .unwrap();
    let filter = AnalyticsFilter {
        player_id: Some(player.clone()),
        ..Default::default()
    };
    let facts = s.rate_facts(&filter).unwrap();
    assert_eq!(facts.adr[0].reported_rate, Some(150.0));
    assert_eq!(facts.acs[0].reported_rate, Some(240.0));
    assert_eq!(facts.kast[0].reported_rate, Some(0.7));
    assert!(matches!(
        s.set_reported_rates("map_missing", &player, None, Some(1.0), None, 3),
        Err(CoreError::NotFound { .. })
    ));
}

fn observed_clip(s: &mut Store) -> (String, String) {
    let video = s.add_video("aaaaaaaaaaa", "Synthetic", 1_000).unwrap();
    let marker = s
        .add_marker(
            &video.id,
            &MarkerFields {
                at_ms: 30_000,
                note: "Clip",
                tags: &[],
                strategy_id: None,
                player_id: None,
            },
            1_100,
        )
        .unwrap();
    let obs = s
        .create_observation(
            &ObservationInput {
                title: "Evidence".into(),
                category: "execution".into(),
                marker_ids: vec![marker.id.clone()],
                ..Default::default()
            },
            1_200,
        )
        .unwrap();
    (marker.id, obs.id)
}

#[test]
fn moving_a_clip_flags_its_observations_for_review() {
    let mut s = Store::open_in_memory().unwrap();
    let (marker_id, obs_id) = observed_clip(&mut s);
    assert!(s.observations_needing_review().unwrap().is_empty());
    let m = s
        .list_markers(&s.list_videos(None).unwrap()[0].id.clone())
        .unwrap()
        .remove(0);
    s.update_marker(
        &m.id,
        m.revision,
        &MarkerFields {
            at_ms: 31_000,
            note: "Clip",
            tags: &[],
            strategy_id: None,
            player_id: None,
        },
        1_300,
    )
    .unwrap();
    let flagged = s.observations_needing_review().unwrap();
    assert_eq!(flagged.len(), 1);
    assert!(flagged[0].needs_review);
    assert_eq!(flagged[0].id, obs_id);
    let _ = marker_id;
}

#[test]
fn a_note_only_edit_to_a_clip_does_not_flag_it() {
    let mut s = Store::open_in_memory().unwrap();
    let (_marker_id, _obs) = observed_clip(&mut s);
    let video = s.list_videos(None).unwrap().remove(0);
    let m = s.list_markers(&video.id).unwrap().remove(0);
    s.update_marker(
        &m.id,
        m.revision,
        &MarkerFields {
            at_ms: 30_000,
            note: "Reworded",
            tags: &[],
            strategy_id: None,
            player_id: None,
        },
        1_300,
    )
    .unwrap();
    assert!(s.observations_needing_review().unwrap().is_empty());
}

#[test]
fn deleting_a_clip_flags_it_and_reconciling_clears_the_flag() {
    let mut s = Store::open_in_memory().unwrap();
    let (marker_id, obs_id) = observed_clip(&mut s);
    s.delete_marker(&marker_id).unwrap();
    let flagged = s.get_observation(&obs_id).unwrap();
    assert!(flagged.needs_review);
    assert!(flagged.marker_ids.is_empty());
    let stale = s.reconcile_observation(&obs_id, flagged.revision + 1, 2_000);
    assert!(matches!(stale, Err(CoreError::StaleRevision { .. })));
    let done = s
        .reconcile_observation(&obs_id, flagged.revision, 2_000)
        .unwrap();
    assert!(!done.needs_review);
    assert_eq!(done.reconciled_at_ms, Some(2_000));
    assert_eq!(done.revision, flagged.revision + 1);
    assert!(s.observations_needing_review().unwrap().is_empty());
}
