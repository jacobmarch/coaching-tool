use coach_core::agent_import::rename_agent;
use coach_core::{Store, parse_lines};

fn count(store: &Store, sql: &str) -> i64 {
    store
        .conn_for_tests()
        .query_row(sql, [], |r| r.get(0))
        .unwrap()
}

#[test]
fn agents_abilities_and_newer_patches_are_recorded_separately() {
    let mut store = Store::open_in_memory().unwrap();
    let first = "Synthetic Zed | controller | 9.10 | coach notes | medium\n\
                  ability | Synthetic Zed | 9.10 | c | Smoke | 12 m | unknown | 6 s\n\
                  ability | Synthetic Zed | 9.10 | q | Wall\n";
    let (lines, bad) = parse_lines(first).unwrap();
    let report = store.import_agent_lines(&lines, bad).unwrap();
    assert_eq!(report.added.len(), 3);
    assert!(report.rejected.is_empty());
    assert_eq!(
        count(&store, "SELECT count(*) FROM ability WHERE verified = 0"),
        2
    );
    assert_eq!(
        count(
            &store,
            "SELECT count(*) FROM ability WHERE range_text = 'unknown'"
        ),
        1
    );

    // Same agent for a newer patch adds a record; the old record is untouched.
    let newer = "Synthetic Zed | controller | 9.11 | coach notes, new patch | high\n";
    let (lines, bad) = parse_lines(newer).unwrap();
    let report = store.import_agent_lines(&lines, bad).unwrap();
    assert_eq!(report.added, vec!["Synthetic Zed"]);
    assert_eq!(count(&store, "SELECT count(*) FROM agent"), 1);
    assert_eq!(count(&store, "SELECT count(*) FROM agent_patch"), 2);

    // Entering the same patch again is refused, not overwritten.
    let (lines, bad) = parse_lines("Synthetic Zed | controller | 9.10 | again | low\n").unwrap();
    let report = store.import_agent_lines(&lines, bad).unwrap();
    assert!(report.added.is_empty());
    assert!(report.rejected[0].reason.contains("already recorded"));
    let conf: String = store
        .conn_for_tests()
        .query_row(
            "SELECT ap.confidence FROM agent_patch ap JOIN patch p ON p.id = ap.patch_id WHERE p.label = '9.10'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(conf, "medium");

    // A role change is refused.
    let (lines, bad) = parse_lines("Synthetic Zed | duelist | 9.12 | x | low\n").unwrap();
    let report = store.import_agent_lines(&lines, bad).unwrap();
    assert!(
        report.rejected[0]
            .reason
            .contains("catalogued as controller")
    );
}

#[test]
fn rename_fixes_a_typo_and_keeps_its_id() {
    let mut store = Store::open_in_memory().unwrap();
    let (lines, bad) = parse_lines("Synthetic Zde | duelist | 9.10 | notes | medium\n").unwrap();
    store.import_agent_lines(&lines, bad).unwrap();
    let (_, agents) = store.catalog().unwrap();
    let id = agents[0].0.clone();
    rename_agent(&mut store, &id, "Synthetic Zed").unwrap();
    let (_, agents) = store.catalog().unwrap();
    assert_eq!(agents[0].0, id);
    assert_eq!(agents[0].1, "Synthetic Zed");
}

#[test]
fn a_rejected_line_never_reaches_storage() {
    let mut store = Store::open_in_memory().unwrap();
    let (lines, bad) = parse_lines("Bad | flyer | 9.10 | s | high\n").unwrap();
    let report = store.import_agent_lines(&lines, bad).unwrap();
    assert!(report.added.is_empty());
    assert_eq!(count(&store, "SELECT count(*) FROM agent"), 0);
}

#[test]
fn ability_line_with_range_radius_and_duration_parses() {
    let (lines, bad) =
        parse_lines("ability | Synthetic Zed | 9.10 | c | Smoke | 12 m | unknown | 6 s\n").unwrap();
    assert!(bad.is_empty(), "{bad:?}");
    assert_eq!(lines.len(), 1);
}
