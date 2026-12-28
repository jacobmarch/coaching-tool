use coach_core::Store;
use coach_core::ids::StrategyId;
use coach_core::strategy::{Side, StrategyDraft};

const BOARD_A: &str = r#"{"schemaVersion":1,"markers":[],"lines":[],"areas":[],"hiddenLayers":[],"timeline":{"durationMs":10000,"tracks":[]}}"#;
const BOARD_B: &str = r##"{"schemaVersion":1,"markers":[{"id":"m1","label":"A","position":{"x":0.5,"y":0.5},"color":"#4a9eff","layer":0}],"lines":[],"areas":[],"hiddenLayers":[],"timeline":{"durationMs":10000,"tracks":[]}}"##;

fn draft(name: &str) -> StrategyDraft {
    StrategyDraft {
        name: name.into(),
        map: "Synthetic map".into(),
        side: Side::Attack,
        objective: "Synthetic objective".into(),
        note_markdown: format!("Notes for {name}"),
    }
}

#[test]
fn publishing_snapshots_the_draft_and_board_and_later_edits_do_not_change_it() {
    let mut store = Store::open_in_memory().unwrap();
    let s = store.create_strategy(draft("Plan one"), 1_000).unwrap();
    let id: StrategyId = s.summary.id.clone();
    store.save_board(&id, 0, BOARD_A, 1_000).unwrap();

    let v1 = store.publish_version(&id, 1, "first try", 2_000).unwrap();
    assert_eq!(v1.version_no, 1);

    // Edit the draft and board after publishing.
    let edited = store.save_draft(&id, 1, draft("Plan two"), 3_000).unwrap();
    store.save_board(&id, 1, BOARD_B, 3_000).unwrap();
    let v2 = store
        .publish_version(&id, edited.summary.revision, "", 4_000)
        .unwrap();
    assert_eq!(v2.version_no, 2);

    let list = store.list_versions(&id).unwrap();
    assert_eq!(
        list.iter().map(|v| v.version_no).collect::<Vec<_>>(),
        vec![2, 1]
    );
    assert_eq!(list[1].label, "first try");

    // Restoring v1 brings its draft and board back as a new revision, and keeps both versions.
    let current = store.get_strategy(&id).unwrap();
    let rev = store
        .restore_version(&id, &v1.id, current.summary.revision, 5_000)
        .unwrap();
    let restored = store.get_strategy(&id).unwrap();
    assert_eq!(restored.summary.name, "Plan one");
    assert_eq!(restored.summary.revision, rev);
    assert_eq!(
        store.get_board(&id).unwrap().unwrap().document_json,
        BOARD_A
    );
    assert_eq!(store.list_versions(&id).unwrap().len(), 2);
}

#[test]
fn stale_publish_and_stale_restore_are_refused() {
    let mut store = Store::open_in_memory().unwrap();
    let s = store.create_strategy(draft("Plan"), 1_000).unwrap();
    let id = s.summary.id.clone();
    assert!(store.publish_version(&id, 99, "", 2_000).is_err());
    let v = store.publish_version(&id, 1, "", 2_000).unwrap();
    assert!(store.restore_version(&id, &v.id, 99, 3_000).is_err());
}

#[test]
fn published_versions_cannot_be_changed_in_the_database() {
    let mut store = Store::open_in_memory().unwrap();
    let s = store.create_strategy(draft("Plan"), 1_000).unwrap();
    let id = s.summary.id.clone();
    store.publish_version(&id, 1, "", 2_000).unwrap();
    let update = store
        .conn_for_tests()
        .execute("UPDATE strategy_version SET label = 'changed'", []);
    assert!(update.is_err());
    let delete = store
        .conn_for_tests()
        .execute("DELETE FROM strategy_version", []);
    assert!(delete.is_err());
}

#[test]
fn restoring_a_version_without_a_board_removes_the_current_board() {
    let mut store = Store::open_in_memory().unwrap();
    let s = store.create_strategy(draft("Plan"), 1_000).unwrap();
    let id = s.summary.id.clone();
    let v = store.publish_version(&id, 1, "no board", 2_000).unwrap();
    store.save_board(&id, 0, BOARD_B, 3_000).unwrap();
    store.restore_version(&id, &v.id, 1, 4_000).unwrap();
    assert!(store.get_board(&id).unwrap().is_none());
}
