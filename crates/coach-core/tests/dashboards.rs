//! Dashboard groups and drill-down (T20) and map splits in player profiles (T21). Synthetic data
//! and placeholder names only.

use std::collections::BTreeSet;

use coach_core::analytics::{AnalyticsFilter, Bucket, Dimension, GroupRef, drill, drill_group};
use coach_core::attempts::AttemptInput;
use coach_core::matches::{Outcome, SessionKind};
use coach_core::scoreboard::ScoreLine;
use coach_core::strategy::{Side, StrategyDraft};
use coach_core::{CompositionKind, Store, StrategyId};

fn line(player: &str, rounds: i64, damage: Option<i64>) -> ScoreLine {
    ScoreLine {
        line: 1,
        player: player.into(),
        kills: None,
        deaths: None,
        assists: None,
        rounds_played: Some(rounds),
        damage,
        combat_score: None,
        kast_rounds: None,
        first_kills: None,
        first_deaths: None,
        kast_fraction: None,
    }
}

fn draft(name: &str, map: &str) -> StrategyDraft {
    StrategyDraft {
        name: name.into(),
        map: map.into(),
        side: Side::Attack,
        objective: "Synthetic objective".into(),
        note_markdown: String::new(),
    }
}

fn primary(
    strategy: &StrategyId,
    version: Option<&str>,
    round: (&str, i64),
    order: i64,
) -> AttemptInput {
    AttemptInput {
        strategy_id: strategy.clone(),
        version_id: version.map(str::to_owned),
        free_label: None,
        round: Some((round.0.to_owned(), round.1)),
        call_order: order,
        kind: "primary".into(),
        stage_reached: None,
        execution_outcome: None,
        objective_achieved: None,
        site_taken: None,
    }
}

fn record(store: &mut Store, map: &str, tag: &str, outcomes: &[Outcome]) {
    for (i, outcome) in outcomes.iter().enumerate() {
        let no = i64::try_from(i + 1).unwrap();
        store
            .record_round(map, &format!("op-{tag}-r{no:03}-xx"), no, *outcome, 1_100)
            .unwrap();
    }
}

/// Team One plays Ascent with composition A (version v1) and Team Two plays Bind with
/// composition B (version v2), plus one unversioned attempt on Bind.
struct Fixture {
    store: Store,
    #[allow(dead_code)]
    strategy_a: StrategyId,
    v1: String,
    v2: String,
    team_one: String,
    team_two: String,
    comp_a: String,
    comp_b: String,
    map1: String,
    map2: String,
    map3: String,
}

fn fixture() -> Fixture {
    let mut store = Store::open_in_memory().unwrap();
    let patch = store.add_patch("Synthetic 1.0").unwrap();
    let comp_a = store
        .create_composition("Comp A", "Ascent", CompositionKind::Primary, &patch, 1)
        .unwrap();
    let comp_b = store
        .create_composition("Comp B", "Bind", CompositionKind::Primary, &patch, 1)
        .unwrap();
    let team_one = store.create_team("Team One", 1).unwrap();
    let team_two = store.create_team("Team Two", 1).unwrap();

    let s1 = store
        .create_session(
            "S1",
            "Opp",
            SessionKind::Scrim,
            "2026-03-01",
            Some(&team_one),
            1_000,
        )
        .unwrap();
    let map1 = store.add_map(&s1, "Ascent").unwrap();
    let map3 = store.add_map(&s1, "Ascent").unwrap();
    let s2 = store
        .create_session(
            "S2",
            "Opp",
            SessionKind::Scrim,
            "2026-03-02",
            Some(&team_two),
            1_000,
        )
        .unwrap();
    let map2 = store.add_map(&s2, "Bind").unwrap();

    let strategy_a = store
        .create_strategy(draft("Plan A", "Ascent"), 1_000)
        .unwrap()
        .summary
        .id;
    let rev = store.get_strategy(&strategy_a).unwrap().summary.revision;
    let rev = store
        .set_strategy_composition(&strategy_a, rev, Some(&comp_a), 1_200)
        .unwrap();
    let v1 = store
        .publish_version(&strategy_a, rev, "v1", 1_300)
        .unwrap()
        .id;

    let strategy_b = store
        .create_strategy(draft("Plan B", "Bind"), 1_000)
        .unwrap()
        .summary
        .id;
    let rev = store.get_strategy(&strategy_b).unwrap().summary.revision;
    let rev = store
        .set_strategy_composition(&strategy_b, rev, Some(&comp_b), 1_200)
        .unwrap();
    let v2 = store
        .publish_version(&strategy_b, rev, "v2", 1_300)
        .unwrap()
        .id;

    // Ascent: W W L W for version v1.
    record(
        &mut store,
        &map1,
        "m1",
        &[Outcome::Win, Outcome::Win, Outcome::Loss, Outcome::Win],
    );
    for no in 1..=4 {
        store
            .add_attempt(
                &primary(&strategy_a, Some(&v1), (&map1, no), no),
                2_000 + no,
            )
            .unwrap();
    }
    // Bind: W L for version v2, and W unversioned from strategy B.
    record(
        &mut store,
        &map2,
        "m2",
        &[Outcome::Win, Outcome::Loss, Outcome::Win],
    );
    store
        .add_attempt(&primary(&strategy_b, Some(&v2), (&map2, 1), 1), 2_100)
        .unwrap();
    store
        .add_attempt(&primary(&strategy_b, Some(&v2), (&map2, 2), 2), 2_101)
        .unwrap();
    store
        .add_attempt(&primary(&strategy_b, None, (&map2, 3), 3), 2_102)
        .unwrap();

    Fixture {
        store,
        strategy_a,
        v1,
        v2,
        team_one,
        team_two,
        comp_a,
        comp_b,
        map1,
        map2,
        map3,
    }
}

fn ids(v: &[String]) -> BTreeSet<String> {
    v.iter().cloned().collect()
}

#[test]
fn teams_and_compositions_group_every_attempt_once() {
    let f = fixture();
    let facts = f.store.attempt_facts(&AnalyticsFilter::default()).unwrap();
    assert_eq!(facts.len(), 7);

    let by_team = coach_core::analytics::win_loss_by(&facts, |a| a.team_id.as_deref());
    assert_eq!(by_team[&f.team_one].completed, 4);
    assert_eq!(by_team[&f.team_one].wins, 3);
    assert_eq!(by_team[&f.team_two].completed, 3);
    assert_eq!(by_team[&f.team_two].wins, 2);

    let by_comp = coach_core::analytics::win_loss_by(&facts, |a| a.composition_id.as_deref());
    assert_eq!(by_comp[&f.comp_a].completed, 4);
    assert_eq!(
        by_comp[&f.comp_b].completed, 2,
        "the unversioned call has no composition"
    );
    assert_eq!(
        by_comp[""].completed, 1,
        "unknown composition is its own group, not dropped"
    );

    let names: Vec<_> = facts.iter().filter_map(|a| a.team_name.clone()).collect();
    assert!(names.contains(&"Team One".to_string()));
    assert!(names.contains(&"Team Two".to_string()));
}

#[test]
fn group_drill_lists_only_the_records_in_that_group() {
    let f = fixture();
    let facts = f.store.attempt_facts(&AnalyticsFilter::default()).unwrap();

    let team_one_wins = drill_group(
        &facts,
        &GroupRef {
            dimension: Dimension::Team,
            key: f.team_one.clone(),
        },
        Bucket::RawWins,
    );
    let team_two_wins = drill_group(
        &facts,
        &GroupRef {
            dimension: Dimension::Team,
            key: f.team_two.clone(),
        },
        Bucket::RawWins,
    );
    assert_eq!(team_one_wins.len(), 3);
    assert_eq!(team_two_wins.len(), 2);

    let all_wins = ids(&drill(&facts, Bucket::RawWins));
    let union: BTreeSet<String> = ids(&team_one_wins)
        .union(&ids(&team_two_wins))
        .cloned()
        .collect();
    assert_eq!(
        union, all_wins,
        "group drill-downs add up to the whole-scope figure"
    );
    assert!(ids(&team_one_wins).is_disjoint(&ids(&team_two_wins)));

    let version_losses = drill_group(
        &facts,
        &GroupRef {
            dimension: Dimension::Version,
            key: f.v1.clone(),
        },
        Bucket::RawLosses,
    );
    assert_eq!(version_losses.len(), 1);

    let unversioned = drill_group(
        &facts,
        &GroupRef {
            dimension: Dimension::Version,
            key: String::new(),
        },
        Bucket::RawWins,
    );
    assert_eq!(
        unversioned.len(),
        1,
        "the unversioned call sits under the empty key"
    );

    let map_wins = drill_group(
        &facts,
        &GroupRef {
            dimension: Dimension::Map,
            key: "Ascent".into(),
        },
        Bucket::RawWins,
    );
    assert_eq!(map_wins.len(), 3);

    let composition_b = drill_group(
        &facts,
        &GroupRef {
            dimension: Dimension::Composition,
            key: f.comp_b.clone(),
        },
        Bucket::Unfinished,
    );
    assert!(composition_b.is_empty());
    let _ = &f.v2;
}

#[test]
fn player_rates_keep_their_own_coverage_and_split_by_map() {
    let mut f = fixture();
    let alpha = f.store.create_player("Alpha", 1_000).unwrap().id;
    let bravo = f.store.create_player("Bravo", 1_000).unwrap().id;
    f.store
        .save_manual_stats(&f.map1, &alpha, &line("Alpha", 4, Some(600)), 2_000)
        .unwrap();
    f.store
        .save_manual_stats(&f.map3, &alpha, &line("Alpha", 2, Some(360)), 2_000)
        .unwrap();
    f.store
        .save_manual_stats(&f.map2, &alpha, &line("Alpha", 3, None), 2_000)
        .unwrap();
    f.store
        .save_manual_stats(&f.map1, &bravo, &line("Bravo", 4, Some(400)), 2_000)
        .unwrap();

    let rows = f.store.player_rates(&AnalyticsFilter::default()).unwrap();
    assert_eq!(rows.len(), 2);
    let a = rows.iter().find(|r| r.player_id == alpha).unwrap();
    assert_eq!(a.display_name, "Alpha");
    assert_eq!(a.adr.rounds_in_scope, 9);
    assert_eq!(
        a.adr.rounds_with_value, 6,
        "the map without damage is outside the denominator"
    );
    assert!((a.adr.value.unwrap() - 160.0).abs() < 1e-9);
    let b = rows.iter().find(|r| r.player_id == bravo).unwrap();
    assert!((b.adr.value.unwrap() - 100.0).abs() < 1e-9);

    let splits = f
        .store
        .player_map_splits(&AnalyticsFilter {
            player_id: Some(alpha.clone()),
            ..Default::default()
        })
        .unwrap();
    let names: Vec<_> = splits.iter().map(|s| s.map_name.as_str()).collect();
    assert_eq!(names, ["Ascent", "Bind"]);
    let ascent = &splits[0];
    assert!(
        (ascent.adr.value.unwrap() - 160.0).abs() < 1e-9,
        "two recorded Ascent maps combine into one split"
    );
    assert_eq!(ascent.adr.rounds_with_value, 6);
    let bind = &splits[1];
    assert_eq!(
        bind.adr.value, None,
        "no damage on Bind is an em dash, not zero"
    );
    assert_eq!(
        (bind.adr.rounds_with_value, bind.adr.rounds_in_scope),
        (0, 3)
    );

    let records = f
        .store
        .rate_record_ids(&AnalyticsFilter {
            player_id: Some(alpha.clone()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(records.len(), 3, "every stat row behind the rate is listed");
    assert!(records.iter().all(|r| r.ends_with(&format!(":{alpha}"))));
}

#[test]
fn map_splits_need_a_player_and_a_scope_limits_them() {
    let mut f = fixture();
    let alpha = f.store.create_player("Alpha", 1_000).unwrap().id;
    f.store
        .save_manual_stats(&f.map1, &alpha, &line("Alpha", 4, Some(600)), 2_000)
        .unwrap();
    assert!(
        f.store
            .player_map_splits(&AnalyticsFilter::default())
            .is_err()
    );
    let only_bind = AnalyticsFilter {
        player_id: Some(alpha),
        map_name: Some("Bind".into()),
        ..Default::default()
    };
    assert!(f.store.player_map_splits(&only_bind).unwrap().is_empty());
    let _ = (&f.team_two, &f.map2);
}
