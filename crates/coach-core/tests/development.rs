//! Assessments on a rubric, and objectives with history. Synthetic data only.

use coach_core::development::{
    AssessmentInput, ObjectiveInput, RUBRIC_VERSION, Rating, criteria_for,
};
use coach_core::film::MarkerFields;
use coach_core::observations::ObservationInput;
use coach_core::{CoreError, Store};

fn duelist_ratings(score: i64) -> Vec<Rating> {
    criteria_for("duelist")
        .unwrap()
        .iter()
        .map(|c| Rating {
            criterion: (*c).into(),
            score,
        })
        .collect()
}

fn assessment(role: &str, ratings: Vec<Rating>) -> AssessmentInput {
    AssessmentInput {
        role: role.into(),
        ratings,
        rationale: "Synthetic rationale".into(),
        review_on: "2027-01-15".into(),
        observation_ids: vec![],
    }
}

fn objective() -> ObjectiveInput {
    ObjectiveInput {
        title: "Fewer early entry deaths".into(),
        baseline: "4 early deaths per map".into(),
        target: "2 early deaths per map".into(),
        measure: "Early deaths per map over the next three maps".into(),
        due_on: Some("2027-02-01".into()),
        drill: "Two-person entry drill".into(),
    }
}

fn player(s: &mut Store) -> String {
    s.create_player("Alpha", 1_000).unwrap().id
}

#[test]
fn an_assessment_rates_every_criterion_of_its_role_once() {
    let mut s = Store::open_in_memory().unwrap();
    let p = player(&mut s);
    let ok = s
        .create_assessment(&p, &assessment("duelist", duelist_ratings(3)), 2_000)
        .unwrap();
    assert_eq!(ok.rubric_version, RUBRIC_VERSION);
    assert_eq!(ok.ratings.len(), 4);

    let missing = assessment("duelist", duelist_ratings(3)[..2].to_vec());
    assert!(
        s.create_assessment(&p, &missing, 2_100).is_err(),
        "every criterion is required"
    );

    let mut dup = duelist_ratings(3);
    dup.push(Rating {
        criterion: "Entry timing".into(),
        score: 2,
    });
    assert!(
        s.create_assessment(&p, &assessment("duelist", dup), 2_200)
            .is_err()
    );

    let wrong = vec![Rating {
        criterion: "Smoke and wall timing".into(),
        score: 3,
    }];
    assert!(
        s.create_assessment(&p, &assessment("duelist", wrong), 2_300)
            .is_err(),
        "a criterion from another role"
    );

    let out_of_range = {
        let mut r = duelist_ratings(3);
        r[0].score = 5;
        r
    };
    assert!(
        s.create_assessment(&p, &assessment("duelist", out_of_range), 2_400)
            .is_err()
    );
    assert!(
        s.create_assessment(&p, &assessment("astronaut", vec![]), 2_500)
            .is_err(),
        "unknown role"
    );

    let mut bad_date = assessment("duelist", duelist_ratings(3));
    bad_date.review_on = "2027-1-5".into();
    assert!(s.create_assessment(&p, &bad_date, 2_600).is_err());
}

#[test]
fn assessments_keep_their_evidence_and_list_newest_first() {
    let mut s = Store::open_in_memory().unwrap();
    let p = player(&mut s);
    let obs = s
        .create_observation(
            &ObservationInput {
                title: "Entry".into(),
                category: "execution".into(),
                ..Default::default()
            },
            1_000,
        )
        .unwrap();
    let mut first = assessment("duelist", duelist_ratings(2));
    first.observation_ids = vec![obs.id.clone()];
    let a = s.create_assessment(&p, &first, 2_000).unwrap();
    s.create_assessment(&p, &assessment("duelist", duelist_ratings(3)), 3_000)
        .unwrap();
    let listed = s.list_assessments(&p).unwrap();
    assert_eq!(listed[0].created_at_ms, 3_000);
    assert_eq!(listed[1].id, a.id);
    assert_eq!(listed[1].observation_ids, vec![obs.id]);

    let mut missing = assessment("duelist", duelist_ratings(2));
    missing.observation_ids = vec!["obs_missing".into()];
    assert!(matches!(
        s.create_assessment(&p, &missing, 4_000),
        Err(CoreError::NotFound { .. })
    ));
}

#[test]
fn an_objective_keeps_its_history_and_evidence_when_reopened() {
    let mut s = Store::open_in_memory().unwrap();
    let p = player(&mut s);
    let obj = s.create_objective(&p, &objective(), 2_000).unwrap();
    assert_eq!(obj.status, "active");
    assert_eq!(obj.history.len(), 1);

    let video = s.add_video("aaaaaaaaaaa", "Synthetic", 1_000).unwrap();
    let marker = s
        .add_marker(
            &video.id,
            &MarkerFields {
                at_ms: 5_000,
                note: "Entry",
                tags: &[],
                strategy_id: None,
                player_id: None,
            },
            1_100,
        )
        .unwrap();
    let linked = s.link_objective_clip(&obj.id, &marker.id).unwrap();
    assert_eq!(linked.marker_ids, vec![marker.id.clone()]);

    let done = s
        .set_objective_status(
            &obj.id,
            linked.revision,
            "completed",
            "Two deaths over three maps",
            3_000,
        )
        .unwrap();
    assert_eq!(done.status, "completed");
    let reopened = s
        .set_objective_status(
            &obj.id,
            done.revision,
            "reopened",
            "Died early again",
            4_000,
        )
        .unwrap();
    assert_eq!(reopened.status, "reopened");
    let statuses: Vec<&str> = reopened.history.iter().map(|e| e.status.as_str()).collect();
    assert_eq!(
        statuses,
        vec!["active", "completed", "reopened"],
        "history is kept in order"
    );
    assert_eq!(reopened.marker_ids, vec![marker.id], "the clip link stays");
}

#[test]
fn a_stale_objective_change_is_refused() {
    let mut s = Store::open_in_memory().unwrap();
    let p = player(&mut s);
    let obj = s.create_objective(&p, &objective(), 2_000).unwrap();
    let edited = s
        .update_objective(&obj.id, obj.revision, &objective(), 2_100)
        .unwrap();
    assert_eq!(edited.revision, obj.revision + 1);
    assert!(matches!(
        s.set_objective_status(&obj.id, obj.revision, "completed", "", 2_200),
        Err(CoreError::StaleRevision { .. })
    ));
    assert!(
        s.set_objective_status(&obj.id, edited.revision, "archived", "", 2_300)
            .is_err(),
        "unknown status"
    );
}

#[test]
fn an_objective_needs_a_target_and_a_measure() {
    let mut s = Store::open_in_memory().unwrap();
    let p = player(&mut s);
    let mut no_target = objective();
    no_target.target = "  ".into();
    assert!(s.create_objective(&p, &no_target, 2_000).is_err());
    let mut no_measure = objective();
    no_measure.measure = String::new();
    assert!(s.create_objective(&p, &no_measure, 2_000).is_err());
    let mut bad_due = objective();
    bad_due.due_on = Some("soon".into());
    assert!(s.create_objective(&p, &bad_due, 2_000).is_err());
    assert!(s.list_objectives(&p).unwrap().is_empty());
}
