use coach_core::tactical::validate_board_json;
use coach_core::{CoreError, Side, Store, StrategyDraft, StrategyId};

fn strategy(store: &mut Store) -> StrategyId {
    store
        .create_strategy(
            StrategyDraft {
                name: "B split".into(),
                map: "Ascent".into(),
                side: Side::Attack,
                objective: String::new(),
                note_markdown: String::new(),
            },
            1,
        )
        .unwrap()
        .summary
        .id
}

const ONE: &str = r##"{"schemaVersion":1,"markers":[{"id":"m1","label":"P1","color":"#fff","layer":0,"position":{"x":0.25,"y":0.5}}]}"##;

#[test]
fn board_is_created_then_updated_with_revisions() {
    let mut store = Store::open_in_memory().unwrap();
    let id = strategy(&mut store);
    assert!(store.get_board(&id).unwrap().is_none());
    let first = store.save_board(&id, 0, ONE, 10).unwrap();
    assert_eq!(first.revision, 1);
    let second = store.save_board(&id, 1, ONE, 20).unwrap();
    assert_eq!(second.revision, 2);
    assert_eq!(store.get_board(&id).unwrap().unwrap().revision, 2);
}

#[test]
fn stale_board_save_is_rejected_and_keeps_the_newer_board() {
    let mut store = Store::open_in_memory().unwrap();
    let id = strategy(&mut store);
    store.save_board(&id, 0, ONE, 10).unwrap();
    let other = ONE.replace("P1", "Newer");
    store.save_board(&id, 1, &other, 20).unwrap();
    let err = store.save_board(&id, 1, ONE, 30).unwrap_err();
    assert!(matches!(
        err,
        CoreError::StaleRevision {
            expected: 1,
            actual: 2
        }
    ));
    assert!(
        store
            .get_board(&id)
            .unwrap()
            .unwrap()
            .document_json
            .contains("Newer")
    );
}

#[test]
fn board_survives_restart_on_disk() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("w.sqlite3");
    let id = {
        let mut store = Store::open(&path).unwrap();
        let id = strategy(&mut store);
        store.save_board(&id, 0, ONE, 10).unwrap();
        id
    };
    let reopened = Store::open(&path).unwrap();
    let board = reopened.get_board(&id).unwrap().unwrap();
    assert_eq!(board.revision, 1);
    assert_eq!(board.document_json, ONE);
}

#[test]
fn board_for_unknown_strategy_is_rejected() {
    let mut store = Store::open_in_memory().unwrap();
    let ghost = StrategyId::parse("str_00000000000000000000000000000000").unwrap();
    assert!(matches!(
        store.save_board(&ghost, 0, ONE, 1),
        Err(CoreError::NotFound { entity: "strategy" })
    ));
}

#[test]
fn deleting_is_blocked_while_a_board_references_the_strategy() {
    let mut store = Store::open_in_memory().unwrap();
    let id = strategy(&mut store);
    store.save_board(&id, 0, ONE, 10).unwrap();
    // Foreign keys are on, so a raw delete of the strategy must fail while the board exists.
    let raw = store_conn_for_test(&store);
    let res = raw.execute("DELETE FROM strategy WHERE id = ?1", [id.as_str()]);
    assert!(res.is_err());
}

fn store_conn_for_test(store: &Store) -> &rusqlite::Connection {
    store.conn_for_tests()
}

#[test]
fn validation_refuses_bad_boards() {
    assert!(validate_board_json("not json").is_err());
    assert!(validate_board_json(r#"{"markers":[]}"#).is_err());
    assert!(
        validate_board_json(r#"{"schemaVersion":2,"markers":[]}"#).is_err(),
        "newer schema"
    );
    assert!(validate_board_json(r#"{"schemaVersion":0,"markers":[]}"#).is_err());
    assert!(
        validate_board_json(r#"{"schemaVersion":1,"markers":[{"position":{"x":1.5,"y":0.2}}]}"#)
            .is_err()
    );
    assert!(
        validate_board_json(r#"{"schemaVersion":1,"markers":[{"position":{"x":0.1}}]}"#).is_err()
    );
    let many = format!(
        r#"{{"schemaVersion":1,"markers":[{}]}}"#,
        vec![r#"{"position":{"x":0.1,"y":0.1}}"#; 1001].join(",")
    );
    assert!(validate_board_json(&many).is_err());
    assert!(validate_board_json(ONE).is_ok());
}

#[test]
fn schema_two_install_upgrades_to_board_storage_without_losing_strategies() {
    use coach_core::storage::{MIGRATIONS, migrate};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.sqlite3");
    // Build a database exactly as an install at schema 2 would have it.
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        migrate(&conn, &MIGRATIONS[..2]).unwrap();
        conn.execute(
            "INSERT INTO strategy (id, name, map, side, objective, note_markdown, revision, created_at_ms, updated_at_ms)
             VALUES ('str_0123456789abcdef0123456789abcdef', 'Kept', '', 'attack', '', 'note', 3, 1, 2)",
            [],
        )
        .unwrap();
    }
    let mut store = Store::open(&path).unwrap();
    assert_eq!(
        store.schema_version().unwrap(),
        MIGRATIONS.last().unwrap().version
    );
    let id = StrategyId::parse("str_0123456789abcdef0123456789abcdef").unwrap();
    assert_eq!(
        store.get_strategy(&id).unwrap().summary.revision,
        3,
        "existing revisions are kept"
    );
    store.save_board(&id, 0, ONE, 5).unwrap();
    assert_eq!(store.get_board(&id).unwrap().unwrap().revision, 1);
}

#[test]
fn validation_checks_lines_areas_and_timeline() {
    let ok = r##"{"schemaVersion":1,"markers":[],"lines":[{"from":{"x":0.1,"y":0.1},"to":{"x":0.9,"y":0.9}}],"areas":[{"center":{"x":0.5,"y":0.5},"radius":0.1}],"timeline":{"durationMs":10000,"tracks":[{"entityId":"m1","keys":[{"atMs":0,"position":{"x":0.1,"y":0.1}},{"atMs":2000,"position":{"x":0.2,"y":0.2}}]}]}}"##;
    assert!(validate_board_json(ok).is_ok());
    assert!(
        validate_board_json(&ok.replace("\"x\":0.9", "\"x\":1.9")).is_err(),
        "line end off the map"
    );
    assert!(
        validate_board_json(&ok.replace("\"radius\":0.1", "\"radius\":0")).is_err(),
        "zero radius"
    );
    assert!(
        validate_board_json(&ok.replace("\"atMs\":2000", "\"atMs\":0")).is_err(),
        "keys not increasing"
    );
    assert!(
        validate_board_json(&ok.replace("\"atMs\":2000", "\"atMs\":20000")).is_err(),
        "key past the end"
    );
    assert!(
        validate_board_json(&ok.replace("\"atMs\":2000", "\"atMs\":2.5")).is_err(),
        "fractional time"
    );
    assert!(validate_board_json(&ok.replace("\"durationMs\":10000", "\"durationMs\":-1")).is_err());
}

fn timeline_doc(extra_tracks: &str, stages: &str) -> String {
    format!(
        r#"{{"schemaVersion":1,"markers":[{{"id":"m1","label":"A","position":{{"x":0.1,"y":0.1}},"layer":0}},{{"id":"m2","label":"B","position":{{"x":0.2,"y":0.2}},"layer":0}}],"lines":[],"areas":[],"hiddenLayers":[],"timeline":{{"durationMs":10000,"stages":{stages},"tracks":[{extra_tracks}]}}}}"#
    )
}

fn key(entity: &str, at: i64, sync: &str) -> String {
    format!(
        r#"{{"entityId":"{entity}",{sync}"keys":[{{"atMs":{at},"position":{{"x":0.5,"y":0.5}}}}]}}"#
    )
}

#[test]
fn sync_points_must_not_loop_and_stages_must_fit() {
    use coach_core::tactical::validate_board_json;
    let ok_sync = format!(
        "{},{}",
        key("m1", 0, ""),
        key("m2", 0, r#""sync":{"entityId":"m1","atMs":1000},"#)
    );
    assert!(validate_board_json(&timeline_doc(&ok_sync, "[]")).is_ok());

    let loop_sync = format!(
        "{},{}",
        key("m1", 0, r#""sync":{"entityId":"m2","atMs":0},"#),
        key("m2", 0, r#""sync":{"entityId":"m1","atMs":0},"#)
    );
    assert!(validate_board_json(&timeline_doc(&loop_sync, "[]")).is_err());

    let stages_ok = r#"[{"name":"Setup","startMs":0,"endMs":4000},{"name":"Execute","startMs":4000,"endMs":10000}]"#;
    assert!(validate_board_json(&timeline_doc(&ok_sync, stages_ok)).is_ok());
    let stages_overlap =
        r#"[{"name":"A","startMs":0,"endMs":5000},{"name":"B","startMs":4000,"endMs":10000}]"#;
    assert!(validate_board_json(&timeline_doc(&ok_sync, stages_overlap)).is_err());
    let stages_past_end = r#"[{"name":"A","startMs":0,"endMs":11000}]"#;
    assert!(validate_board_json(&timeline_doc(&ok_sync, stages_past_end)).is_err());
}

// ---------- Agent abilities on the board (T12) ----------

fn board_with_ability(ability: serde_json::Value) -> String {
    serde_json::json!({
        "schemaVersion": 1,
        "markers": [],
        "lines": [],
        "areas": [{
            "id": "a1", "label": "Smoke (C)", "color": "#7cd992", "layer": 0,
            "center": {"x": 0.5, "y": 0.5}, "radius": 0.06, "ability": ability
        }],
        "timeline": {"durationMs": 10000, "tracks": []}
    })
    .to_string()
}

fn good_ability() -> serde_json::Value {
    serde_json::json!({
        "agentName": "Synthetic Alpha", "patchLabel": "Synthetic 1.0", "slot": "C",
        "abilityName": "Smoke", "delayMs": 1000, "durationMs": null,
        "estimate": true, "verified": false, "note": "Synthetic note"
    })
}

#[test]
fn an_ability_with_valid_fields_is_accepted_and_unknown_duration_is_allowed() {
    let raw = board_with_ability(good_ability());
    assert!(coach_core::tactical::validate_board_json(&raw).is_ok());
    let mut timed = good_ability();
    timed["durationMs"] = serde_json::json!(7000);
    assert!(coach_core::tactical::validate_board_json(&board_with_ability(timed)).is_ok());
}

#[test]
fn bad_ability_fields_are_refused_before_saving() {
    let cases: Vec<(&str, serde_json::Value)> = vec![
        ("slot", serde_json::json!("Z")),
        ("delayMs", serde_json::json!(-1)),
        ("delayMs", serde_json::json!(600_001)),
        ("delayMs", serde_json::json!(1.5)),
        ("durationMs", serde_json::json!(-5)),
        ("estimate", serde_json::json!("yes")),
        ("verified", serde_json::Value::Null),
        ("agentName", serde_json::json!("")),
        ("abilityName", serde_json::json!("x".repeat(121))),
        ("note", serde_json::json!("x".repeat(501))),
    ];
    for (field, bad) in cases {
        let mut ability = good_ability();
        ability[field] = bad;
        assert!(
            coach_core::tactical::validate_board_json(&board_with_ability(ability)).is_err(),
            "{field} should be refused"
        );
    }
    let mut missing = good_ability();
    missing.as_object_mut().unwrap().remove("delayMs");
    assert!(coach_core::tactical::validate_board_json(&board_with_ability(missing)).is_err());
}
