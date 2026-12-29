use coach_core::{Side, Store, StrategyDraft, StrategyId};

const BOARD: &str = r##"{"schemaVersion":1,"markers":[{"id":"m1","label":"P1","color":"#fff","layer":0,"position":{"x":0.25,"y":0.5}}]}"##;

fn draft(name: &str) -> StrategyDraft {
    StrategyDraft {
        name: name.into(),
        map: "Ascent".into(),
        side: Side::Attack,
        objective: "Fewer entry deaths".into(),
        note_markdown: "Hold the mid pair".into(),
    }
}

fn source(store: &mut Store) -> StrategyId {
    let id = store
        .create_strategy(draft("A site push"), 1)
        .unwrap()
        .summary
        .id;
    let saved = store
        .save_draft(&id, 1, draft("A site push v2"), 2)
        .unwrap();
    assert_eq!(saved.summary.revision, 2);
    store.save_board(&id, 0, BOARD, 3).unwrap();
    id
}

#[test]
fn duplicate_copies_text_and_board_and_records_the_source_revision() {
    let mut store = Store::open_in_memory().unwrap();
    let id = source(&mut store);
    let copy = store.duplicate_strategy(&id, 10).unwrap();

    assert_ne!(copy.summary.id, id);
    assert_eq!(copy.summary.name, "A site push v2 (copy)");
    assert_eq!(copy.summary.map, "Ascent");
    assert_eq!(copy.objective, "Fewer entry deaths");
    assert_eq!(copy.note_markdown, "Hold the mid pair");
    assert_eq!(copy.summary.revision, 1, "the copy starts its own history");
    assert_eq!(copy.copied_from_id.as_deref(), Some(id.as_str()));
    assert_eq!(copy.copied_from_revision, Some(2));
    assert_eq!(
        store
            .get_board(&copy.summary.id)
            .unwrap()
            .unwrap()
            .document_json,
        BOARD
    );
}

#[test]
fn edits_to_the_copy_do_not_change_the_source_and_back() {
    let mut store = Store::open_in_memory().unwrap();
    let id = source(&mut store);
    let copy = store.duplicate_strategy(&id, 10).unwrap();
    store
        .save_draft(&copy.summary.id, 1, draft("Copy only"), 11)
        .unwrap();
    store
        .save_board(
            &copy.summary.id,
            1,
            "{\"schemaVersion\":1,\"markers\":[]}",
            12,
        )
        .unwrap();

    let original = store.get_strategy(&id).unwrap();
    assert_eq!(original.summary.name, "A site push v2");
    assert_eq!(original.summary.revision, 2);
    assert_eq!(store.get_board(&id).unwrap().unwrap().document_json, BOARD);
    assert!(original.copied_from_id.is_none());
}

#[test]
fn duplicating_a_strategy_without_a_board_copies_no_board() {
    let mut store = Store::open_in_memory().unwrap();
    let id = store.create_strategy(draft("Plain"), 1).unwrap().summary.id;
    let copy = store.duplicate_strategy(&id, 2).unwrap();
    assert!(store.get_board(&copy.summary.id).unwrap().is_none());
}

#[test]
fn duplicating_a_missing_strategy_is_not_found() {
    let mut store = Store::open_in_memory().unwrap();
    let id = source(&mut store);
    let _ = id;
    let missing = StrategyId::generate();
    assert!(store.duplicate_strategy(&missing, 5).is_err());
}
