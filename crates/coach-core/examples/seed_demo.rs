// Temporary seeding helper for native screenshots. Synthetic data only. Not committed.
use coach_core::Store;
use coach_core::matches::{Outcome, SessionKind};
use coach_core::observations::ObservationInput;
use coach_core::practice::PlanInput;
use coach_core::roster::Role;
use coach_core::strategy::{Side, StrategyDraft};

const BOARD: &str = r##"{"schemaVersion":1,"markers":[{"id":"m1","label":"A","color":"#67a8ff","layer":0,"position":{"x":0.25,"y":0.5}},{"id":"m2","label":"B","color":"#ff8a80","layer":0,"position":{"x":0.7,"y":0.4}}]}"##;

fn main() {
    let path = std::env::args().nth(1).expect("db path");
    let mut store = Store::open(std::path::Path::new(&path)).unwrap();
    let now = 1_767_000_000_000i64;

    let strat = store
        .create_strategy(
            StrategyDraft {
                name: "Alpha A site push".into(),
                map: "Ascent".into(),
                side: Side::Attack,
                objective: "Take A site after a fast mid rotate".into(),
                note_markdown: "Smoke A main, flash the corner, trade on the second contact."
                    .into(),
            },
            now,
        )
        .unwrap();
    let sid = strat.summary.id.clone();
    store.save_board(&sid, 0, BOARD, now).unwrap();
    store.publish_version(&sid, 1, "v1", now).unwrap();

    let team = store.create_team("Synthetic Team", now).unwrap();
    let season = store
        .create_season(&team, "Spring 2027", "2026-12-01")
        .unwrap();
    let alpha = store.create_player("Alpha", now).unwrap();
    let bravo = store.create_player("Bravo", now).unwrap();
    let charlie = store.create_player("Charlie", now).unwrap();
    store
        .add_membership(&season.id, &alpha.id, Role::Starter, "2026-12-01")
        .unwrap();
    store
        .add_membership(&season.id, &bravo.id, Role::Starter, "2026-12-01")
        .unwrap();
    store
        .add_membership(&season.id, &charlie.id, Role::Substitute, "2026-12-01")
        .unwrap();

    let session = store
        .create_session(
            "Scrim 1",
            "Synthetic Opponent",
            SessionKind::Scrim,
            "2026-12-27",
            Some(&team),
            now,
        )
        .unwrap();
    let map = store.add_map(&session, "Ascent").unwrap();
    for (i, out) in [Outcome::Win, Outcome::Loss, Outcome::Win, Outcome::Win]
        .iter()
        .enumerate()
    {
        let round_no = i as i64 + 1;
        store
            .record_round(&map, &format!("op-seed-{round_no:04}"), round_no, *out, now)
            .unwrap();
    }

    let attempt_id = store
        .add_attempt(
            &coach_core::attempts::AttemptInput {
                strategy_id: sid.clone(),
                version_id: None,
                free_label: None,
                round: Some((map.clone(), 1)),
                call_order: 1,
                kind: "primary".into(),
                stage_reached: None,
                execution_outcome: None,
                objective_achieved: Some(true),
                site_taken: Some(true),
            },
            now,
        )
        .unwrap();

    let video = store
        .add_video("dQw4w9WgXcQ", "Synthetic scrim VOD", now)
        .unwrap();
    let marker = store
        .add_marker(
            &video.id,
            &coach_core::film::MarkerFields {
                at_ms: 42_000,
                note: "Late rotate from mid left the A corridor open",
                tags: &["rotation".to_string()],
                strategy_id: Some(sid.as_str()),
                player_id: Some(alpha.id.as_str()),
            },
            now,
        )
        .unwrap();

    store
        .create_observation(
            &ObservationInput {
                title: "Bravo peeks early on A long".into(),
                category: "execution".into(),
                detail: "Pre-aims the long corner before the utility lands".into(),
                execution_stage: None,
                follow_up: "Drill the delayed peek".into(),
                player_ids: vec![bravo.id.clone()],
                tags: vec!["peek".into()],
                hero_ours: None,
                hero_theirs: None,
                attempt_ids: vec![attempt_id.clone()],
                marker_ids: vec![marker.id.clone()],
                quality: vec![],
            },
            now,
        )
        .unwrap();

    store
        .create_note(
            "idea",
            "Mid split test",
            "Try a two-player mid split on Ascent.",
            &["ascent".into()],
            now,
        )
        .unwrap();

    let plan = store
        .create_plan(
            &PlanInput {
                title: "Thursday A site drills".into(),
                played_on: Some("2026-12-31".into()),
                team_id: Some(team.clone()),
                is_template: false,
            },
            now,
        )
        .unwrap();
    store
        .save_activities(
            &plan.id,
            plan.revision,
            &[coach_core::practice::ActivityInput {
                title: "Alpha A site push, five reps".into(),
                duration_min: 30,
                kind: "drill".into(),
                strategy_id: Some(sid.as_str().to_owned()),
                marker_id: Some(marker.id.clone()),
                note: "Watch the late rotate from the clip".into(),
                player_ids: vec![alpha.id.clone()],
                done: false,
            }],
            now,
        )
        .unwrap();
    let objective = store
        .create_objective(
            &alpha.id,
            &coach_core::development::ObjectiveInput {
                title: "Hold the A corridor".into(),
                baseline: "Late rotates in 3 of 4 rounds".into(),
                target: "Rotate on the first call".into(),
                measure: "late rotates per map".into(),
                due_on: None,
                drill: "Five reps of the A push".into(),
            },
            now,
        )
        .unwrap();
    store
        .link_objective_clip(&objective.id, &marker.id)
        .unwrap();
    println!("seeded {path}");
}
