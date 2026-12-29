//! Delete for observations, practice plans, objectives, compositions, strategies, attempts and
//! saved scoreboard names. Each refuses while another record depends on it.

use coach_core::attempts::AttemptInput;
use coach_core::composition::CompositionKind;
use coach_core::development::ObjectiveInput;
use coach_core::matches::{Outcome, SessionKind};
use coach_core::observations::ObservationInput;
use coach_core::practice::PlanInput;
use coach_core::strategy::{Side, StrategyDraft};
use coach_core::{CoreError, Store};

fn draft(name: &str) -> StrategyDraft {
    StrategyDraft {
        name: name.into(),
        map: "Synthetic map".into(),
        side: Side::Attack,
        objective: "Plant".into(),
        note_markdown: String::new(),
    }
}

fn objective_input() -> ObjectiveInput {
    ObjectiveInput {
        title: "Hold the B site".into(),
        baseline: String::new(),
        target: "Win 4 of 5 retakes".into(),
        measure: "Retake log".into(),
        drill: String::new(),
        due_on: None,
    }
}

fn plan_input() -> PlanInput {
    PlanInput {
        title: "Retake drill".into(),
        played_on: None,
        team_id: None,
        is_template: true,
    }
}

#[test]
fn an_observation_deletes_and_is_gone() {
    let mut store = Store::open_in_memory().unwrap();
    let obs = store
        .create_observation(
            &ObservationInput {
                title: "Late rotate".into(),
                category: "execution".into(),
                ..Default::default()
            },
            1,
        )
        .unwrap();
    store.delete_observation(&obs.id).unwrap();
    assert!(matches!(
        store.delete_observation(&obs.id),
        Err(CoreError::NotFound { .. })
    ));
}

#[test]
fn a_practice_plan_deletes() {
    let mut store = Store::open_in_memory().unwrap();
    let plan = store.create_plan(&plan_input(), 1).unwrap();
    store.delete_practice_plan(&plan.id).unwrap();
    assert!(store.list_plans().unwrap().is_empty());
}

#[test]
fn an_objective_in_a_practice_plan_is_kept_until_the_plan_drops_it() {
    let mut store = Store::open_in_memory().unwrap();
    let player = store.create_player("Ren", 1).unwrap();
    let objective = store
        .create_objective(&player.id, &objective_input(), 1)
        .unwrap();
    let dated = PlanInput {
        played_on: Some("2026-01-05".into()),
        is_template: false,
        ..plan_input()
    };
    let plan = store.create_plan(&dated, 2).unwrap();
    let saved = store
        .set_plan_objectives(
            &plan.id,
            plan.revision,
            std::slice::from_ref(&objective.id),
            3,
        )
        .unwrap();
    assert!(matches!(
        store.delete_objective(&objective.id),
        Err(CoreError::Validation {
            field: "objectiveId",
            ..
        })
    ));
    store
        .set_plan_objectives(&plan.id, saved.revision, &[], 4)
        .unwrap();
    store.delete_objective(&objective.id).unwrap();
}

#[test]
fn a_composition_used_by_a_strategy_is_kept_until_it_is_unlinked() {
    let mut store = Store::open_in_memory().unwrap();
    let patch = store.add_patch("Patch 1").unwrap();
    let comp = store
        .create_composition(
            "Five stack",
            "Synthetic map",
            CompositionKind::Primary,
            &patch,
            1,
        )
        .unwrap();
    let strategy = store.create_strategy(draft("Built on comp"), 2).unwrap();
    store
        .set_strategy_composition(
            &strategy.summary.id,
            strategy.summary.revision,
            Some(&comp),
            3,
        )
        .unwrap();
    assert!(matches!(
        store.delete_composition(&comp),
        Err(CoreError::Validation {
            field: "compositionId",
            ..
        })
    ));
    let current = store.get_strategy(&strategy.summary.id).unwrap();
    store
        .set_strategy_composition(&strategy.summary.id, current.summary.revision, None, 4)
        .unwrap();
    store.delete_composition(&comp).unwrap();
}

#[test]
fn an_unpublished_strategy_deletes_and_a_published_one_never_does() {
    let mut store = Store::open_in_memory().unwrap();
    let scratch = store.create_strategy(draft("Scratch"), 1).unwrap();
    store.delete_strategy(scratch.summary.id.as_str()).unwrap();

    let kept = store.create_strategy(draft("Published"), 2).unwrap();
    store
        .publish_version(&kept.summary.id, kept.summary.revision, "v1", 3)
        .unwrap();
    assert!(matches!(
        store.delete_strategy(kept.summary.id.as_str()),
        Err(CoreError::Validation {
            field: "strategyId",
            ..
        })
    ));
}

#[test]
fn an_attempt_deletes() {
    let mut store = Store::open_in_memory().unwrap();
    let strategy = store.create_strategy(draft("Attempts"), 1).unwrap();
    let session = store
        .create_session("Scrim", "Opp", SessionKind::Scrim, "2026-01-02", None, 1)
        .unwrap();
    let map = store.add_map(&session, "Synthetic map").unwrap();
    store
        .record_round(&map, "op-round-attempt-1", 1, Outcome::Win, 2)
        .unwrap();
    let attempt = store
        .add_attempt(
            &AttemptInput {
                strategy_id: strategy.summary.id.clone(),
                version_id: None,
                free_label: Some("call".into()),
                round: Some((map.clone(), 1)),
                call_order: 1,
                kind: "primary".into(),
                stage_reached: None,
                execution_outcome: None,
                objective_achieved: None,
                site_taken: None,
            },
            3,
        )
        .unwrap();
    store.delete_attempt(&attempt).unwrap();
    assert!(matches!(
        store.delete_attempt(&attempt),
        Err(CoreError::NotFound { .. })
    ));
}

#[test]
fn a_saved_scoreboard_name_is_removed_and_the_player_stays() {
    let mut store = Store::open_in_memory().unwrap();
    let player = store.create_player("Ren", 1).unwrap();
    store.add_player_alias("ren_99", &player.id, 2).unwrap();
    let key = store.list_player_aliases().unwrap()[0].0.clone();
    store.delete_player_alias(&key).unwrap();
    assert!(store.list_player_aliases().unwrap().is_empty());
    assert_eq!(store.list_players().unwrap().len(), 1);
}

fn score(player: &str, kills: i64) -> coach_core::scoreboard::ScoreLine {
    coach_core::scoreboard::ScoreLine {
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

#[test]
fn one_scoreboard_row_can_be_deleted_and_the_rest_of_the_map_stays() {
    use coach_core::scoreboard_store::ResolvedLine;
    let mut store = Store::open_in_memory().unwrap();
    let session = store
        .create_session("Scrim", "Opp", SessionKind::Scrim, "2026-01-02", None, 1)
        .unwrap();
    let map = store.add_map(&session, "Synthetic map").unwrap();
    let a = store.create_player("Alpha", 1).unwrap().id;
    let b = store.create_player("Bravo", 1).unwrap().id;
    let lines = vec![
        ResolvedLine {
            player_id: a.clone(),
            line: score("Alpha", 14),
        },
        ResolvedLine {
            player_id: b.clone(),
            line: score("Bravo", 9),
        },
    ];
    store
        .commit_scoreboard(&map, "csv", &lines, false, 2)
        .unwrap();

    store.delete_scoreboard_row(&map, &a).unwrap();
    assert!(store.stat_row(&map, &a).unwrap().is_none());
    assert!(store.stat_row(&map, &b).unwrap().is_some());
    assert!(matches!(
        store.delete_scoreboard_row(&map, &a),
        Err(CoreError::NotFound { .. })
    ));
}

#[test]
fn clearing_one_map_scoreboard_empties_it_and_allows_a_fresh_import() {
    use coach_core::scoreboard_store::ResolvedLine;
    let mut store = Store::open_in_memory().unwrap();
    let session = store
        .create_session("Scrim", "Opp", SessionKind::Scrim, "2026-01-02", None, 1)
        .unwrap();
    let map1 = store.add_map(&session, "Bind").unwrap();
    let map2 = store.add_map(&session, "Ascent").unwrap();
    let a = store.create_player("Alpha", 1).unwrap().id;
    let line = |m: &str| {
        vec![ResolvedLine {
            player_id: a.clone(),
            line: score("Alpha", if m == "one" { 14 } else { 5 }),
        }]
    };
    store
        .commit_scoreboard(&map1, "csv", &line("one"), false, 2)
        .unwrap();
    store
        .commit_scoreboard(&map2, "csv", &line("two"), false, 3)
        .unwrap();

    store.clear_map_scoreboard(&map1).unwrap();
    assert!(store.stat_row(&map1, &a).unwrap().is_none());
    assert!(
        store.stat_row(&map2, &a).unwrap().is_some(),
        "other map untouched"
    );

    let again = store
        .commit_scoreboard(&map1, "csv", &line("one"), false, 4)
        .unwrap();
    assert!(
        !again.already_imported,
        "a cleared map can be imported again"
    );
}

#[test]
fn an_archived_strategy_leaves_the_lists_keeps_its_versions_and_comes_back_on_restore() {
    let mut store = Store::open_in_memory().unwrap();
    let kept = store
        .create_strategy(draft("Published by mistake"), 1)
        .unwrap();
    store
        .publish_version(&kept.summary.id, kept.summary.revision, "v1", 2)
        .unwrap();

    let err = store.delete_strategy(kept.summary.id.as_str()).unwrap_err();
    match err {
        CoreError::Validation { reason, .. } => {
            assert!(
                reason.contains("Archive"),
                "refusal must point to archive: {reason}"
            )
        }
        other => panic!("expected a refusal, got {other:?}"),
    }

    store.archive_strategy(kept.summary.id.as_str(), 3).unwrap();
    assert!(
        store
            .list_strategies(50)
            .unwrap()
            .iter()
            .all(|s| s.id != kept.summary.id)
    );
    assert_eq!(store.list_archived_strategies().unwrap().len(), 1);
    assert!(
        store.get_strategy(&kept.summary.id).is_ok(),
        "still readable by id"
    );

    store.restore_strategy(kept.summary.id.as_str()).unwrap();
    assert!(
        store
            .list_strategies(50)
            .unwrap()
            .iter()
            .any(|s| s.id == kept.summary.id)
    );
    assert!(store.list_archived_strategies().unwrap().is_empty());
}
