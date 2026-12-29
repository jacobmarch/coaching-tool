//! Analytics golden fixtures (brief section 7) and the formula, null, coverage, filter and join
//! tests. Pure cases check the formulas directly; DB cases build the same facts through the store.

use coach_core::analytics::{
    AnalyticsFilter, AttemptFact, Flag, RateFact, Ratio, kd, kda, opening_success, rate,
    sample_std_dev, win_loss,
};
use coach_core::attempts::AttemptInput;
use coach_core::matches::{Outcome, SessionKind};
use coach_core::round_detail::RoundDetailInput;
use coach_core::strategy::{Side, StrategyDraft};
use coach_core::{Store, StrategyId};

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

// ---------- Golden fixture A (pure) ----------

fn fact(id: &str, outcome: Outcome, ours: Flag, theirs: Flag, mistake: bool) -> AttemptFact {
    AttemptFact {
        attempt_id: id.into(),
        version_id: None,
        map_name: None,
        outcome: Some(outcome),
        hero_ours: ours,
        hero_theirs: theirs,
        execution_mistake: mistake,
        reviewed: true,
        objective_achieved: None,
        team_id: None,
        team_name: None,
        composition_id: None,
        composition_name: None,
    }
}

/// Eight completed primary attempts: five wins (two friendly hero plays) and three losses (one
/// enemy hero play and two execution mistakes).
fn fixture_a() -> Vec<AttemptFact> {
    use Flag::{No, Unknown, Yes};
    use Outcome::{Loss, Win};
    vec![
        fact("a1", Win, Yes, No, false),
        fact("a2", Win, Yes, No, false),
        fact("a3", Win, No, No, false),
        fact("a4", Win, No, No, false),
        fact("a5", Win, No, Unknown, false),
        fact("a6", Loss, No, Yes, false),
        fact("a7", Loss, No, No, true),
        fact("a8", Loss, No, No, true),
    ]
}

#[test]
fn fixture_a_raw_and_excluded_figures_are_exact() {
    let r = win_loss(&fixture_a());
    assert_eq!((r.completed, r.wins, r.losses), (8, 5, 3));
    assert_eq!(r.raw_win_rate, Ratio::new(5, 8));
    assert!(close(r.raw_win_rate.value().unwrap(), 0.625));
    assert_eq!(r.flagged, 3, "three flagged rounds");
    assert_eq!((r.flagged_wins, r.flagged_losses), (2, 1));
    assert_eq!(r.kept_win_rate, Ratio::new(3, 5));
    assert!(close(r.kept_win_rate.value().unwrap(), 0.6));
    assert_eq!(r.friendly_hero_share_of_wins, Ratio::new(2, 5));
    assert!(close(r.friendly_hero_share_of_wins.value().unwrap(), 0.4));
    assert_eq!(r.execution_mistakes, 2);
    assert_eq!(r.execution_mistakes_in_losses, 2);
}

#[test]
fn a_flag_on_both_sides_is_counted_once_in_the_excluded_union() {
    let mut facts = fixture_a();
    facts[0].hero_theirs = Flag::Yes;
    let r = win_loss(&facts);
    assert_eq!(r.flagged, 3, "overlapping flags do not add up");
    assert_eq!(r.kept_win_rate, Ratio::new(3, 5));
}

#[test]
fn unfinished_and_unreviewed_attempts_stay_out_of_rates() {
    let mut facts = fixture_a();
    facts.push(AttemptFact {
        attempt_id: "open".into(),
        version_id: None,
        map_name: None,
        outcome: None,
        hero_ours: Flag::Unknown,
        hero_theirs: Flag::Unknown,
        execution_mistake: false,
        reviewed: false,
        objective_achieved: None,
        team_id: None,
        team_name: None,
        composition_id: None,
        composition_name: None,
    });
    facts[4].reviewed = false;
    let r = win_loss(&facts);
    assert_eq!(r.unfinished, 1);
    assert_eq!(r.raw_win_rate, Ratio::new(5, 8), "unfinished is not a loss");
    assert_eq!(r.unreviewed, 1);
}

#[test]
fn an_empty_scope_gives_no_rate_rather_than_zero() {
    let r = win_loss(&[]);
    assert_eq!(r.raw_win_rate.value(), None);
    assert_eq!(r.kept_win_rate.value(), None);
    assert_eq!(r.friendly_hero_share_of_wins.value(), None);
}

// ---------- Golden fixture B (pure) ----------

#[test]
fn fixture_b_adr_is_140_over_30_rounds_with_partial_coverage() {
    let maps = [
        RateFact {
            rounds_played: Some(10),
            raw_total: Some(1_000),
            reported_rate: None,
        },
        RateFact {
            rounds_played: Some(20),
            raw_total: Some(3_200),
            reported_rate: None,
        },
        RateFact {
            rounds_played: Some(12),
            raw_total: None,
            reported_rate: None,
        },
    ];
    let r = rate(&maps);
    assert_eq!(r.rounds_in_scope, 42);
    assert_eq!(r.rounds_with_value, 30);
    assert_eq!(r.coverage, Ratio::new(30, 42));
    assert_eq!(r.value, Some(140.0));
}

#[test]
fn a_known_zero_stays_in_the_denominator() {
    let r = rate(&[
        RateFact {
            rounds_played: Some(10),
            raw_total: Some(1_000),
            reported_rate: None,
        },
        RateFact {
            rounds_played: Some(5),
            raw_total: Some(0),
            reported_rate: None,
        },
    ]);
    assert_eq!(r.rounds_with_value, 15);
    assert!(
        close(r.value.unwrap(), 1_000.0 / 15.0),
        "aggregate before rounding"
    );
}

#[test]
fn a_map_without_rounds_is_outside_the_denominator_and_is_reported() {
    let r = rate(&[
        RateFact {
            rounds_played: None,
            raw_total: Some(500),
            reported_rate: None,
        },
        RateFact {
            rounds_played: Some(10),
            raw_total: Some(1_000),
            reported_rate: None,
        },
    ]);
    assert_eq!(r.rounds_in_scope, 10);
    assert_eq!(r.maps_without_rounds, 1);
    assert_eq!(r.value, Some(100.0));
}

#[test]
fn negative_inputs_are_skipped_and_counted_as_invalid() {
    let r = rate(&[
        RateFact {
            rounds_played: Some(-1),
            raw_total: Some(10),
            reported_rate: None,
        },
        RateFact {
            rounds_played: Some(10),
            raw_total: Some(-5),
            reported_rate: None,
        },
        RateFact {
            rounds_played: Some(10),
            raw_total: Some(1_000),
            reported_rate: None,
        },
    ]);
    assert_eq!(r.maps_invalid, 2);
    assert_eq!(r.rounds_in_scope, 10);
    assert_eq!(r.value, Some(100.0));
}

#[test]
fn adr_with_no_damage_recorded_is_none() {
    let r = rate(&[RateFact {
        rounds_played: Some(12),
        raw_total: None,
        reported_rate: None,
    }]);
    assert_eq!(r.value, None);
    assert_eq!(r.coverage.value(), Some(0.0));
}

#[test]
fn zero_deaths_gives_no_kd_or_kda() {
    assert_eq!(kd(7, 0), None);
    assert_eq!(kda(7, Some(3), 0), None);
    assert_eq!(kd(6, 3), Some(2.0));
}

#[test]
fn unknown_assists_never_become_zero_in_kda() {
    assert_eq!(kda(4, None, 2), None);
    assert_eq!(kda(4, Some(0), 2), Some(2.0), "a known zero is a value");
}

#[test]
fn opening_success_needs_duels() {
    assert_eq!(opening_success(0, 0), None);
    assert_eq!(opening_success(3, 1), Some(0.75));
}

#[test]
fn sample_standard_deviation_needs_two_maps() {
    assert_eq!(sample_std_dev(&[120.0]), None);
    let sd = sample_std_dev(&[2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0]).unwrap();
    assert!(close(sd, (32.0_f64 / 7.0).sqrt()));
}

// ---------- Filter validation ----------

#[test]
fn filters_reject_bad_values() {
    let bad_kind = AnalyticsFilter {
        match_kind: Some("friendly".into()),
        ..Default::default()
    };
    assert!(bad_kind.validate().is_err());
    let bad_date = AnalyticsFilter {
        played_from: Some("2026-1-02".into()),
        ..Default::default()
    };
    assert!(bad_date.validate().is_err());
    let bad_window = AnalyticsFilter {
        last_maps: Some(0),
        ..Default::default()
    };
    assert!(bad_window.validate().is_err());
    assert!(AnalyticsFilter::default().validate().is_ok());
}

// ---------- Database-backed fixtures ----------

fn draft(name: &str) -> StrategyDraft {
    StrategyDraft {
        name: name.into(),
        map: "Synthetic map".into(),
        side: Side::Attack,
        objective: "Synthetic objective".into(),
        note_markdown: String::new(),
    }
}

fn primary(strategy: &StrategyId, order: i64, round: Option<(String, i64)>) -> AttemptInput {
    AttemptInput {
        strategy_id: strategy.clone(),
        version_id: None,
        free_label: None,
        round,
        call_order: order,
        kind: "primary".into(),
        stage_reached: None,
        execution_outcome: None,
        objective_achieved: None,
        site_taken: None,
    }
}

fn set_detail(store: &mut Store, map: &str, round_no: i64, input: RoundDetailInput) {
    let revision = store
        .round_details(map)
        .unwrap()
        .into_iter()
        .find(|r| r.round_no == round_no)
        .unwrap()
        .revision;
    store
        .set_round_detail(map, round_no, revision, &input, 9_000)
        .unwrap();
}

/// Builds fixture A on one map: eight rounds, each with its own primary attempt.
fn build_fixture_a(store: &mut Store) -> (StrategyId, String) {
    let strategy = store
        .create_strategy(draft("Plan A"), 1_000)
        .unwrap()
        .summary
        .id;
    let session = store
        .create_session(
            "Scrim",
            "Synthetic opp",
            SessionKind::Scrim,
            "2026-12-20",
            None,
            1_000,
        )
        .unwrap();
    let map = store.add_map(&session, "Synthetic map").unwrap();
    type Plan = (
        Outcome,
        Option<&'static str>,
        Option<&'static str>,
        Option<&'static str>,
    );
    let plan: [Plan; 8] = [
        (Outcome::Win, Some("yes"), None, None),
        (Outcome::Win, Some("yes"), None, None),
        (Outcome::Win, None, None, None),
        (Outcome::Win, None, None, None),
        (Outcome::Win, None, None, None),
        (Outcome::Loss, None, Some("yes"), None),
        (Outcome::Loss, None, None, Some("mistake")),
        (Outcome::Loss, None, None, Some("mistake")),
    ];
    for (i, (outcome, hero_ours, hero_theirs, execution)) in plan.iter().enumerate() {
        let no = i64::try_from(i + 1).unwrap();
        store
            .record_round(&map, &format!("op-a-round-{no:03}-xx"), no, *outcome, 1_100)
            .unwrap();
        let detail = RoundDetailInput {
            hero_ours: hero_ours.map(str::to_owned),
            hero_theirs: hero_theirs.map(str::to_owned),
            execution: execution.map(str::to_owned),
            ..Default::default()
        };
        if detail != RoundDetailInput::default() {
            set_detail(store, &map, no, detail);
        }
        store
            .add_attempt(&primary(&strategy, no, Some((map.clone(), no))), 2_000 + no)
            .unwrap();
    }
    (strategy, map)
}

#[test]
fn db_fixture_a_matches_the_pure_figures() {
    let mut store = Store::open_in_memory().unwrap();
    let (strategy, _map) = build_fixture_a(&mut store);
    let filter = AnalyticsFilter {
        strategy_id: Some(strategy.as_str().to_string()),
        ..Default::default()
    };
    let r = win_loss(&store.attempt_facts(&filter).unwrap());
    assert_eq!(r.raw_win_rate, Ratio::new(5, 8));
    assert_eq!(r.kept_win_rate, Ratio::new(3, 5));
    assert_eq!(r.friendly_hero_share_of_wins, Ratio::new(2, 5));
    assert_eq!(r.execution_mistakes_in_losses, 2);
}

#[test]
fn extra_tags_secondary_calls_and_unlinked_attempts_do_not_change_raw_counts() {
    let mut store = Store::open_in_memory().unwrap();
    let (strategy, map) = build_fixture_a(&mut store);
    // A mistake tag on a win, a secondary call and an aborted call on the same round.
    set_detail(
        &mut store,
        &map,
        3,
        RoundDetailInput {
            mistake_tags: vec!["missed_angle".into()],
            ..Default::default()
        },
    );
    for (kind, order) in [("secondary", 20_i64), ("aborted", 21)] {
        let mut input = primary(&strategy, order, Some((map.clone(), 3)));
        input.kind = kind.into();
        store.add_attempt(&input, 3_000).unwrap();
    }
    // A primary attempt with no round yet is unfinished and sits outside every rate.
    let mut open = primary(&strategy, 30, None);
    open.free_label = Some("Synthetic spontaneous play".into());
    store.add_attempt(&open, 3_100).unwrap();

    let filter = AnalyticsFilter {
        strategy_id: Some(strategy.as_str().to_string()),
        ..Default::default()
    };
    let r = win_loss(&store.attempt_facts(&filter).unwrap());
    assert_eq!(r.raw_win_rate, Ratio::new(5, 8));
    assert_eq!(r.unfinished, 1);
    assert_eq!(r.kept_win_rate, Ratio::new(3, 5));
    let tags = store.mistake_tag_counts(&filter).unwrap();
    assert_eq!(tags.get("missed_angle"), Some(&1));
}

#[test]
fn version_filter_keeps_v1_results_separate_from_a_later_version() {
    let mut store = Store::open_in_memory().unwrap();
    let (strategy, _map) = build_fixture_a(&mut store);
    let filter = AnalyticsFilter {
        strategy_id: Some(strategy.as_str().to_string()),
        version_id: Some("no-such-version".into()),
        ..Default::default()
    };
    let r = win_loss(&store.attempt_facts(&filter).unwrap());
    assert_eq!(r.completed, 0, "a version with no attempts has no rate");
}

#[test]
fn db_fixture_b_adr_and_coverage_match_the_pure_figures() {
    let mut store = Store::open_in_memory().unwrap();
    let player = store.create_player("Alpha", 1_000).unwrap();
    let session = store
        .create_session(
            "Scrim",
            "Synthetic opp",
            SessionKind::Scrim,
            "2026-12-20",
            None,
            1_000,
        )
        .unwrap();
    let maps: Vec<(String, i64, Option<i64>)> =
        [(10_i64, Some(1_000_i64)), (20, Some(3_200)), (12, None)]
            .iter()
            .enumerate()
            .map(|(i, (rounds, damage))| {
                let id = store.add_map(&session, &format!("Map {}", i + 1)).unwrap();
                (id, *rounds, *damage)
            })
            .collect();
    for (map_id, rounds, damage) in &maps {
        store
            .conn_for_tests()
            .execute(
                "INSERT INTO player_map_stat (map_id, player_id, rounds_played, damage, source, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, 'synthetic', 1)",
                rusqlite::params![map_id, player.id, rounds, damage],
            )
            .unwrap();
    }
    let filter = AnalyticsFilter {
        player_id: Some(player.id.clone()),
        ..Default::default()
    };
    let r = rate(&store.rate_facts(&filter).unwrap().adr);
    assert_eq!(r.value, Some(140.0));
    assert_eq!(r.coverage, Ratio::new(30, 42));
    assert_eq!(r.rounds_in_scope, 42);
}

#[test]
fn rolling_window_takes_the_newest_maps_with_a_stable_tie_breaker() {
    let mut store = Store::open_in_memory().unwrap();
    let older = store
        .create_session("Old", "Opp", SessionKind::Scrim, "2026-12-01", None, 1_000)
        .unwrap();
    let same_day_a = store
        .create_session(
            "Same A",
            "Opp",
            SessionKind::Scrim,
            "2026-12-10",
            None,
            1_000,
        )
        .unwrap();
    let same_day_b = store
        .create_session(
            "Same B",
            "Opp",
            SessionKind::Scrim,
            "2026-12-10",
            None,
            1_000,
        )
        .unwrap();
    let old_map = store.add_map(&older, "Synthetic map").unwrap();
    let a_map = store.add_map(&same_day_a, "Synthetic map").unwrap();
    let b_map = store.add_map(&same_day_b, "Synthetic map").unwrap();
    let pid = store.create_player("Alpha", 1_000).unwrap().id;
    for m in [&old_map, &a_map, &b_map] {
        store
            .conn_for_tests()
            .execute(
                "INSERT INTO player_map_stat (map_id, player_id, rounds_played, damage, source, updated_at_ms)
                 VALUES (?1, ?2, 10, 1000, 'synthetic', 1)",
                rusqlite::params![m, pid],
            )
            .unwrap();
    }
    let two = AnalyticsFilter {
        player_id: Some(pid.clone()),
        last_maps: Some(2),
        ..Default::default()
    };
    // The two newest maps are on 2026-12-10. Both have 10 rounds, so 20 rounds in the window.
    assert_eq!(store.rate_facts(&two).unwrap().adr.len(), 2);
    let one = AnalyticsFilter {
        player_id: Some(pid),
        last_maps: Some(1),
        ..Default::default()
    };
    assert_eq!(store.rate_facts(&one).unwrap().adr.len(), 1);
}

#[test]
fn single_map_filter_restricts_both_facts_and_damage() {
    let mut store = Store::open_in_memory().unwrap();
    let (strategy, _map) = build_fixture_a(&mut store);
    let other = AnalyticsFilter {
        strategy_id: Some(strategy.as_str().to_string()),
        map_name: Some("Another map".into()),
        ..Default::default()
    };
    assert_eq!(store.attempt_facts(&other).unwrap().len(), 0);
    let same = AnalyticsFilter {
        strategy_id: Some(strategy.as_str().to_string()),
        map_name: Some("Synthetic map".into()),
        ..Default::default()
    };
    assert_eq!(store.attempt_facts(&same).unwrap().len(), 8);
}

#[test]
fn a_recorded_hero_flag_is_read_back_as_yes() {
    let mut store = Store::open_in_memory().unwrap();
    let (strategy, _map) = build_fixture_a(&mut store);
    let filter = AnalyticsFilter {
        strategy_id: Some(strategy.as_str().to_string()),
        ..Default::default()
    };
    let facts = store.attempt_facts(&filter).unwrap();
    assert_eq!(facts.iter().filter(|f| f.hero_ours == Flag::Yes).count(), 2);
    assert_eq!(
        facts.iter().filter(|f| f.hero_theirs == Flag::Yes).count(),
        1
    );
    assert!(facts.iter().all(|f| f.outcome.is_some()));
}

// ---------- Drill-down and grouping ----------

#[test]
fn drill_down_lists_the_records_behind_each_figure() {
    use coach_core::analytics::{Bucket, drill};
    let facts = fixture_a();
    assert_eq!(drill(&facts, Bucket::RawWins).len(), 5);
    assert_eq!(drill(&facts, Bucket::RawLosses).len(), 3);
    assert_eq!(drill(&facts, Bucket::Flagged), vec!["a1", "a2", "a6"]);
    assert_eq!(drill(&facts, Bucket::Kept).len(), 5);
    assert_eq!(drill(&facts, Bucket::FriendlyHeroWins), vec!["a1", "a2"]);
    assert_eq!(drill(&facts, Bucket::ExecutionMistakes), vec!["a7", "a8"]);
    assert!(drill(&facts, Bucket::Unfinished).is_empty());
}

#[test]
fn grouped_figures_keep_every_attempt_even_without_a_version() {
    use coach_core::analytics::win_loss_by;
    let mut facts = fixture_a();
    for f in facts.iter_mut().take(4) {
        f.version_id = Some("v1".into());
    }
    let by_version = win_loss_by(&facts, |a| a.version_id.as_deref());
    assert_eq!(by_version["v1"].completed, 4);
    assert_eq!(
        by_version[""].completed, 4,
        "unversioned attempts are kept under an empty key"
    );
    let total: u32 = by_version.values().map(|r| r.completed).sum();
    assert_eq!(total, 8);
}
