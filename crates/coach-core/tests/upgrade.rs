//! Upgrade from an older database. A file made at schema 1 (the first release shape) must open with
//! every later migration applied, keep its rows, and pass integrity and foreign-key checks.

use coach_core::storage::{MIGRATIONS, migrate};
use coach_core::{Side, Store, StrategyDraft, StrategyId};
use rusqlite::{Connection, params};

fn temp_path(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("coach-upgrade-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("workspace.sqlite3")
}

#[test]
fn schema_one_database_upgrades_with_rows_intact() {
    let path = temp_path("schema1");
    let strategy_id = "str_0000000000000000000000000000abcd";
    {
        // An install that only ever received migration 1, with one strategy written by that version.
        let conn = Connection::open(&path).unwrap();
        migrate(&conn, &MIGRATIONS[..1]).unwrap();
        conn.execute(
            "INSERT INTO strategy (id, name, map, side, objective, note_markdown, revision, created_at_ms, updated_at_ms)
             VALUES (?1, 'Older strategy', 'Ascent', 'attack', 'Old objective', 'Old note', 3, 1000, 2000)",
            params![strategy_id],
        )
        .unwrap();
    }

    // Opening with the current build applies every later step.
    let store = Store::open(&path).unwrap();
    let id = StrategyId::parse(strategy_id).unwrap();
    let strategy = store.get_strategy(&id).unwrap();
    assert_eq!(strategy.summary.name, "Older strategy");
    assert_eq!(strategy.summary.map, "Ascent");
    assert_eq!(strategy.note_markdown, "Old note");
    assert_eq!(
        strategy.summary.revision, 3,
        "the revision written by the old build is kept"
    );
    drop(store);

    let conn = Connection::open(&path).unwrap();
    let version: i64 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(
        version,
        MIGRATIONS.len() as i64,
        "every migration must be applied"
    );
    let integrity: String = conn
        .pragma_query_value(None, "integrity_check", |r| r.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
    let fk_violations = conn
        .prepare("PRAGMA foreign_key_check")
        .unwrap()
        .query_map([], |_| Ok(()))
        .unwrap()
        .count();
    assert_eq!(fk_violations, 0);
}

#[test]
fn upgraded_database_accepts_the_new_features() {
    // After the upgrade, the current draft-save path still works on the old row: a save with the
    // stored revision succeeds and a stale save is still refused.
    let path = temp_path("save-after");
    let strategy_id = "str_00000000000000000000000000001111";
    {
        let conn = Connection::open(&path).unwrap();
        migrate(&conn, &MIGRATIONS[..1]).unwrap();
        conn.execute(
            "INSERT INTO strategy (id, name, map, side, objective, note_markdown, revision, created_at_ms, updated_at_ms)
             VALUES (?1, 'Older strategy', 'Bind', 'defense', 'Old objective', '', 1, 1000, 1000)",
            params![strategy_id],
        )
        .unwrap();
    }
    let mut store = Store::open(&path).unwrap();
    let id = StrategyId::parse(strategy_id).unwrap();
    let current = store.get_strategy(&id).unwrap();
    let draft = StrategyDraft {
        name: "Renamed after upgrade".into(),
        map: "Bind".into(),
        side: Side::Defense,
        objective: "Old objective".into(),
        note_markdown: String::new(),
    };
    let rev = current.summary.revision;
    let saved = store.save_draft(&id, rev, draft.clone(), 3000).unwrap();
    assert_eq!(saved.summary.revision, rev + 1);
    assert!(store.save_draft(&id, rev, draft, 4000).is_err());
}
