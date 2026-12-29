//! Practice plans (T22). Synthetic names and data only.

use coach_core::attempts::AttemptInput;
use coach_core::development::ObjectiveInput;
use coach_core::matches::{Outcome, SessionKind};
use coach_core::practice::{ActivityInput, PlanInput};
use coach_core::strategy::{Side, StrategyDraft};
use coach_core::{CoreError, Store};

fn plan(title: &str, date: &str) -> PlanInput {
    PlanInput {
        title: title.into(),
        played_on: Some(date.into()),
        team_id: None,
        is_template: false,
    }
}

fn template(title: &str) -> PlanInput {
    PlanInput {
        title: title.into(),
        played_on: None,
        team_id: None,
        is_template: true,
    }
}

fn activity(title: &str, minutes: i64, players: &[String]) -> ActivityInput {
    ActivityInput {
        title: title.into(),
        duration_min: minutes,
        kind: "drill".into(),
        strategy_id: None,
        marker_id: None,
        note: String::new(),
        player_ids: players.to_vec(),
        done: false,
    }
}

fn is_validation(err: &CoreError, field_name: &str) -> bool {
    matches!(err, CoreError::Validation { field, .. } if *field == field_name)
}

#[test]
fn plan_needs_date_and_templates_have_none() {
    let mut store = Store::open_in_memory().unwrap();
    assert!(is_validation(
        &store
            .create_plan(
                &PlanInput {
                    title: "No date".into(),
                    played_on: None,
                    team_id: None,
                    is_template: false,
                },
                1_000
            )
            .unwrap_err(),
        "playedOn"
    ));
    assert!(is_validation(
        &store
            .create_plan(
                &PlanInput {
                    title: "Dated template".into(),
                    played_on: Some("2026-03-01".into()),
                    team_id: None,
                    is_template: true,
                },
                1_000
            )
            .unwrap_err(),
        "playedOn"
    ));
    let t = store.create_plan(&template("Warm-up set"), 1_000).unwrap();
    assert!(t.is_template);
    assert_eq!(t.played_on, None);
    assert_eq!(t.status, "planned");
    let p = store
        .create_plan(&plan("Tuesday", "2026-03-03"), 1_000)
        .unwrap();
    assert!(!p.is_template);
    assert_eq!(store.list_plans().unwrap().len(), 2);
}

#[test]
fn activities_are_ordered_and_total_minutes_are_computed() {
    let mut store = Store::open_in_memory().unwrap();
    let p = store
        .create_plan(&plan("Drills", "2026-03-03"), 1_000)
        .unwrap();
    let items = vec![
        activity("Warm-up", 10, &[]),
        activity("Crosshair", 20, &[]),
        activity("Review", 15, &[]),
    ];
    let saved = store
        .save_activities(&p.id, p.revision, &items, 1_100)
        .unwrap();
    let positions: Vec<i64> = saved.activities.iter().map(|a| a.position).collect();
    assert_eq!(positions, vec![1, 2, 3]);
    assert_eq!(saved.total_minutes, 45);
    assert_eq!(saved.activities[0].title, "Warm-up");
    assert_eq!(saved.revision, p.revision + 1);
}

#[test]
fn stale_revision_is_refused_and_bad_input_changes_nothing() {
    let mut store = Store::open_in_memory().unwrap();
    let p = store
        .create_plan(&plan("Drills", "2026-03-03"), 1_000)
        .unwrap();
    let saved = store
        .save_activities(&p.id, p.revision, &[activity("Warm-up", 10, &[])], 1_100)
        .unwrap();
    let stale = store
        .save_activities(&p.id, p.revision, &[activity("Other", 5, &[])], 1_200)
        .unwrap_err();
    assert!(matches!(stale, CoreError::StaleRevision { .. }));

    let bad = store
        .save_activities(
            &p.id,
            saved.revision,
            &[activity("Good", 5, &[]), activity("Bad", 5000, &[])],
            1_300,
        )
        .unwrap_err();
    assert!(is_validation(&bad, "durationMin"));
    let after = store.get_plan(&p.id).unwrap();
    assert_eq!(after.activities.len(), 1);
    assert_eq!(after.activities[0].title, "Warm-up");
    assert_eq!(after.revision, saved.revision);
}

#[test]
fn unknown_kind_and_missing_player_are_refused() {
    let mut store = Store::open_in_memory().unwrap();
    let p = store
        .create_plan(&plan("Drills", "2026-03-03"), 1_000)
        .unwrap();
    let mut odd = activity("Odd", 5, &[]);
    odd.kind = "party".into();
    assert!(is_validation(
        &store
            .save_activities(&p.id, p.revision, &[odd], 1_100)
            .unwrap_err(),
        "kind"
    ));
    let missing = vec!["plr-missing".to_string()];
    assert!(matches!(
        store
            .save_activities(&p.id, p.revision, &[activity("Ghost", 5, &missing)], 1_100)
            .unwrap_err(),
        CoreError::NotFound { .. }
    ));
}

#[test]
fn template_copies_activities_and_assignments_but_not_session_records() {
    let mut store = Store::open_in_memory().unwrap();
    let ana = store.create_player("Synthetic Ana", 1_000).unwrap().id;
    let bo = store.create_player("Synthetic Bo", 1_000).unwrap().id;
    let t = store.create_plan(&template("Standard set"), 1_000).unwrap();
    let t = store
        .save_activities(
            &t.id,
            t.revision,
            &[activity("Aim", 20, &[ana.clone(), bo.clone()])],
            1_100,
        )
        .unwrap();

    let p = store
        .plan_from_template(&t.id, "2026-04-01", 2_000)
        .unwrap();
    assert!(!p.is_template);
    assert_eq!(p.played_on.as_deref(), Some("2026-04-01"));
    assert_eq!(p.activities.len(), 1);
    assert_eq!(p.activities[0].player_ids.len(), 2);
    assert!(!p.activities[0].done);
    assert!(p.attendance.is_empty());
    assert!(p.debrief.is_empty());
    assert!(p.followups.is_empty());

    let p = store
        .set_attendance(&p.id, p.revision, &[(ana.clone(), "present".into())], 2_100)
        .unwrap();
    let p = store
        .set_status_and_debrief(&p.id, p.revision, "completed", "Good session", 2_200)
        .unwrap();
    let again = store
        .plan_from_template(&t.id, "2026-04-08", 3_000)
        .unwrap();
    assert!(again.attendance.is_empty());
    assert!(again.debrief.is_empty());
    assert_eq!(again.status, "planned");
    assert_eq!(p.status, "completed");
}

#[test]
fn attendance_rejects_unknown_status_and_duplicates_and_templates() {
    let mut store = Store::open_in_memory().unwrap();
    let ana = store.create_player("Synthetic Ana", 1_000).unwrap().id;
    let p = store
        .create_plan(&plan("Scrim prep", "2026-03-05"), 1_000)
        .unwrap();
    assert!(is_validation(
        &store
            .set_attendance(&p.id, p.revision, &[(ana.clone(), "maybe".into())], 1_100)
            .unwrap_err(),
        "attendance"
    ));
    assert!(is_validation(
        &store
            .set_attendance(
                &p.id,
                p.revision,
                &[
                    (ana.clone(), "present".into()),
                    (ana.clone(), "late".into())
                ],
                1_100
            )
            .unwrap_err(),
        "attendance"
    ));
    let t = store.create_plan(&template("Set"), 1_000).unwrap();
    assert!(is_validation(
        &store
            .set_attendance(&t.id, t.revision, &[(ana.clone(), "present".into())], 1_100)
            .unwrap_err(),
        "attendance"
    ));
}

#[test]
fn status_history_keeps_debrief_on_reopen() {
    let mut store = Store::open_in_memory().unwrap();
    let p = store
        .create_plan(&plan("Drills", "2026-03-03"), 1_000)
        .unwrap();
    let p = store
        .set_status_and_debrief(&p.id, p.revision, "completed", "Went well", 1_100)
        .unwrap();
    let p = store
        .set_status_and_debrief(&p.id, p.revision, "planned", "Went well", 1_200)
        .unwrap();
    let p = store
        .set_status_and_debrief(
            &p.id,
            p.revision,
            "completed",
            "Went well, rerun crosshair",
            1_300,
        )
        .unwrap();
    let statuses: Vec<&str> = p.events.iter().map(|e| e.status.as_str()).collect();
    assert_eq!(statuses, vec!["completed", "planned", "completed"]);
    assert_eq!(p.debrief, "Went well, rerun crosshair");
    // Saving with the same status adds no history entry.
    let p2 = store
        .set_status_and_debrief(&p.id, p.revision, "completed", "Same", 1_400)
        .unwrap();
    assert_eq!(p2.events.len(), 3);
}

#[test]
fn followups_toggle_and_templates_cannot_complete() {
    let mut store = Store::open_in_memory().unwrap();
    let p = store
        .create_plan(&plan("Drills", "2026-03-03"), 1_000)
        .unwrap();
    let f = store
        .add_followup(&p.id, "Check the spike timings", 1_100)
        .unwrap();
    store.set_followup_done(&f.id, true).unwrap();
    let p = store.get_plan(&p.id).unwrap();
    assert!(p.followups[0].done);
    assert!(matches!(
        store.set_followup_done("pfu-missing", true).unwrap_err(),
        CoreError::NotFound { .. }
    ));
    let t = store.create_plan(&template("Set"), 1_000).unwrap();
    assert!(is_validation(
        &store
            .set_status_and_debrief(&t.id, t.revision, "completed", "", 1_100)
            .unwrap_err(),
        "status"
    ));
}

#[test]
fn list_puts_templates_first_and_newest_practice_first() {
    let mut store = Store::open_in_memory().unwrap();
    store
        .create_plan(&plan("Older", "2026-02-01"), 1_000)
        .unwrap();
    store
        .create_plan(&plan("Newer", "2026-03-01"), 1_000)
        .unwrap();
    store.create_plan(&template("Set"), 1_000).unwrap();
    let titles: Vec<String> = store
        .list_plans()
        .unwrap()
        .into_iter()
        .map(|p| p.title)
        .collect();
    assert_eq!(titles, vec!["Set", "Newer", "Older"]);
}

#[test]
fn objectives_link_and_suggestions_show_due_goals_and_repeated_tags() {
    let mut store = Store::open_in_memory().unwrap();
    let ana = store.create_player("Synthetic Ana", 1_000).unwrap().id;
    let due = store
        .create_objective(
            &ana,
            &ObjectiveInput {
                title: "Fewer entry deaths".into(),
                baseline: "4 per map".into(),
                target: "2 per map".into(),
                measure: "entry deaths per map".into(),
                due_on: Some("2026-03-10".into()),
                drill: String::new(),
            },
            1_000,
        )
        .unwrap();
    store
        .create_objective(
            &ana,
            &ObjectiveInput {
                title: "Later goal".into(),
                baseline: String::new(),
                target: "Target".into(),
                measure: "Measure".into(),
                due_on: Some("2026-06-01".into()),
                drill: String::new(),
            },
            1_000,
        )
        .unwrap();

    let p = store
        .create_plan(&plan("Drills", "2026-03-03"), 1_000)
        .unwrap();
    store
        .set_plan_objectives(&p.id, p.revision, std::slice::from_ref(&due.id), 1_100)
        .unwrap();
    let p = store.get_plan(&p.id).unwrap();
    assert_eq!(p.objective_ids, vec![due.id.clone()]);

    // Two primary attempts carry the same mistake tag; one carries another.
    let s = store
        .create_session("S1", "Opp", SessionKind::Scrim, "2026-03-01", None, 1_000)
        .unwrap();
    let map = store.add_map(&s, "Ascent").unwrap();
    let strategy = store
        .create_strategy(
            StrategyDraft {
                name: "Plan".into(),
                map: "Ascent".into(),
                side: Side::Attack,
                objective: "Objective".into(),
                note_markdown: String::new(),
            },
            1_000,
        )
        .unwrap()
        .summary
        .id;
    let mut attempts = Vec::new();
    for no in 1..=2 {
        store
            .record_round(&map, &format!("op-r{no:03}-xx"), no, Outcome::Loss, 1_100)
            .unwrap();
        store
            .conn_for_tests()
            .execute(
                "UPDATE match_round SET mistake_tags = 'late_rotate' WHERE map_id = ?1 AND round_no = ?2",
                rusqlite::params![map, no],
            )
            .unwrap();
        let id = store
            .add_attempt(
                &AttemptInput {
                    strategy_id: strategy.clone(),
                    version_id: None,
                    free_label: None,
                    round: Some((map.clone(), no)),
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
        attempts.push(id);
    }
    let s = store.practice_suggestions("2026-03-31").unwrap();
    assert_eq!(s.due_goals.len(), 1);
    assert_eq!(s.due_goals[0].objective_id, due.id);
    assert_eq!(s.due_goals[0].player_name, "Synthetic Ana");
    assert_eq!(s.repeated_tags.len(), 1);
    assert_eq!(s.repeated_tags[0].tag, "late_rotate");
    assert_eq!(s.repeated_tags[0].attempt_ids.len(), 2);
    // Nothing is due before the goal's date.
    assert!(
        store
            .practice_suggestions("2026-03-09")
            .unwrap()
            .due_goals
            .is_empty()
    );
    let _ = ana;
}
