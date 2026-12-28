use coach_core::storage::{MIGRATIONS, Migration, migrate};
use coach_core::{CoreError, Side, Store, StrategyDraft, StrategyId};
use rusqlite::Connection;

fn draft(name: &str) -> StrategyDraft {
    StrategyDraft {
        name: name.into(),
        map: "Ascent".into(),
        side: Side::Attack,
        objective: "Take B".into(),
        note_markdown: "# Notes\n\nDefault B split.".into(),
    }
}

#[test]
fn create_then_get_returns_revision_one() {
    let mut store = Store::open_in_memory().unwrap();
    let created = store.create_strategy(draft("B split"), 1_000).unwrap();
    assert_eq!(created.summary.revision, 1);
    assert_eq!(created.summary.name, "B split");
    assert_eq!(created.note_markdown, "# Notes\n\nDefault B split.");
    let fetched = store.get_strategy(&created.summary.id).unwrap();
    assert_eq!(fetched, created);
}

#[test]
fn save_increments_revision_and_updates_content() {
    let mut store = Store::open_in_memory().unwrap();
    let s = store.create_strategy(draft("B split"), 1_000).unwrap();
    let saved = store
        .save_draft(&s.summary.id, 1, draft("B split v2"), 2_000)
        .unwrap();
    assert_eq!(saved.summary.revision, 2);
    assert_eq!(saved.summary.name, "B split v2");
    assert_eq!(saved.summary.updated_at_ms, 2_000);
}

#[test]
fn stale_write_is_rejected_and_changes_nothing() {
    let mut store = Store::open_in_memory().unwrap();
    let s = store.create_strategy(draft("B split"), 1_000).unwrap();
    store
        .save_draft(&s.summary.id, 1, draft("first"), 2_000)
        .unwrap();

    let err = store
        .save_draft(&s.summary.id, 1, draft("late tab"), 3_000)
        .unwrap_err();
    assert!(matches!(
        err,
        CoreError::StaleRevision {
            expected: 1,
            actual: 2
        }
    ));
    assert_eq!(err.code(), "stale_revision");

    let stored = store.get_strategy(&s.summary.id).unwrap();
    assert_eq!(
        stored.summary.name, "first",
        "the newer committed revision must survive"
    );
    assert_eq!(stored.summary.revision, 2);
}

#[test]
fn unknown_id_is_not_found() {
    let mut store = Store::open_in_memory().unwrap();
    let ghost = StrategyId::generate();
    let err = store.save_draft(&ghost, 1, draft("x"), 1).unwrap_err();
    assert!(matches!(err, CoreError::NotFound { entity: "strategy" }));
}

#[test]
fn validation_rejects_bad_input_before_writing() {
    let mut store = Store::open_in_memory().unwrap();
    let blank = StrategyDraft {
        name: "   ".into(),
        ..draft("x")
    };
    assert!(matches!(
        store.create_strategy(blank, 1),
        Err(CoreError::Validation { field: "name", .. })
    ));
    let long = StrategyDraft {
        name: "n".repeat(121),
        ..draft("x")
    };
    assert!(matches!(
        store.create_strategy(long, 1),
        Err(CoreError::Validation { field: "name", .. })
    ));
    let big_note = StrategyDraft {
        note_markdown: "a".repeat(200_001),
        ..draft("x")
    };
    assert!(matches!(
        store.create_strategy(big_note, 1),
        Err(CoreError::Validation {
            field: "noteMarkdown",
            ..
        })
    ));
    assert!(store.list_strategies(10).unwrap().is_empty());
}

#[test]
fn names_are_trimmed_and_unicode_length_is_counted_in_characters() {
    let mut store = Store::open_in_memory().unwrap();
    let s = store.create_strategy(draft("  Ångström  "), 1).unwrap();
    assert_eq!(s.summary.name, "Ångström");
    let exactly_120 = StrategyDraft {
        name: "é".repeat(120),
        ..draft("x")
    };
    assert!(store.create_strategy(exactly_120, 2).is_ok());
}

#[test]
fn list_orders_most_recent_first_with_stable_tie_break() {
    let mut store = Store::open_in_memory().unwrap();
    let a = store.create_strategy(draft("a"), 10).unwrap();
    let b = store.create_strategy(draft("b"), 20).unwrap();
    let names: Vec<_> = store
        .list_strategies(10)
        .unwrap()
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert_eq!(names, vec!["b", "a"]);
    store.save_draft(&a.summary.id, 1, draft("a2"), 30).unwrap();
    let ids: Vec<_> = store
        .list_strategies(10)
        .unwrap()
        .into_iter()
        .map(|s| s.id)
        .collect();
    assert_eq!(ids[0], a.summary.id);
    assert_eq!(ids[1], b.summary.id);
}

#[test]
fn data_survives_restart_on_disk() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("workspace.sqlite3");
    let id = {
        let mut store = Store::open(&path).unwrap();
        let s = store.create_strategy(draft("B split"), 1).unwrap();
        store
            .save_draft(&s.summary.id, 1, draft("B split saved"), 2)
            .unwrap();
        s.summary.id
    };
    let reopened = Store::open(&path).unwrap();
    let stored = reopened.get_strategy(&id).unwrap();
    assert_eq!(stored.summary.name, "B split saved");
    assert_eq!(stored.summary.revision, 2);
    assert_eq!(reopened.schema_version().unwrap(), 1);
}

#[test]
fn failed_migration_rolls_back_and_keeps_prior_version() {
    let conn = Connection::open_in_memory().unwrap();
    // Apply the real schema first, as an existing install would have it.
    migrate(&conn, MIGRATIONS).unwrap();
    let broken = [
        Migration {
            version: 1,
            sql: "SELECT 1;",
        },
        Migration {
            version: 2,
            sql: "CREATE TABLE scratch (id INTEGER); INSERT INTO no_such_table VALUES (1);",
        },
    ];
    let err = migrate(&conn, &broken).unwrap_err();
    assert!(matches!(err, CoreError::Migration { version: 2, .. }));
    let version: i64 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(
        version, 1,
        "user_version must not advance past a failed step"
    );
    let scratch_exists: bool = conn
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name = 'scratch'",
            [],
            |r| r.get::<_, i64>(0).map(|n| n > 0),
        )
        .unwrap();
    assert!(
        !scratch_exists,
        "the partial CREATE TABLE must be rolled back"
    );
}

#[test]
fn check_constraints_reject_invalid_rows_written_directly() {
    let conn = Connection::open_in_memory().unwrap();
    migrate(&conn, MIGRATIONS).unwrap();
    let bad_side = conn.execute(
        "INSERT INTO strategy (id, name, map, side, objective, note_markdown, revision, created_at_ms, updated_at_ms)
         VALUES ('str_x', 'n', '', 'middle', '', '', 1, 0, 0)",
        [],
    );
    assert!(bad_side.is_err(), "side CHECK must reject unknown values");
    let zero_revision = conn.execute(
        "INSERT INTO strategy (id, name, map, side, objective, note_markdown, revision, created_at_ms, updated_at_ms)
         VALUES ('str_y', 'n', '', 'attack', '', '', 0, 0, 0)",
        [],
    );
    assert!(zero_revision.is_err(), "revision CHECK must reject zero");
}

#[test]
fn wire_error_never_leaks_sql_text() {
    let err = CoreError::Storage(rusqlite::Error::InvalidQuery);
    let wire = err.to_wire();
    assert_eq!(wire.code, "storage");
    assert!(!wire.message.to_lowercase().contains("select"));
    let json = serde_json::to_string(&wire).unwrap();
    assert!(json.contains("\"retryable\":false"));
}
