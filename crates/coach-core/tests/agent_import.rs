use coach_core::Store;
use coach_core::agent_import::parse_agent_lines;

#[test]
fn import_adds_agents_with_source_and_rejects_duplicates() {
    let mut store = Store::open_in_memory().unwrap();
    let text = "Synthetic Zed | controller | 9.10 | entered by coach from patch notes | medium\n\
                synthetic zed | controller | 9.10 | again | low\n\
                Synthetic Yu | initiator | 9.10 | entered by coach | unknown\n";
    let (lines, bad) = parse_agent_lines(text).unwrap();
    let report = store.import_agents(&lines, bad).unwrap();
    assert_eq!(report.added, vec!["Synthetic Zed", "Synthetic Yu"]);
    assert_eq!(report.rejected.len(), 1);
    assert!(report.rejected[0].reason.contains("already in the catalog"));

    let (_, agents) = store.catalog().unwrap();
    let zed = agents
        .iter()
        .find(|a| a.1 == "Synthetic Zed")
        .expect("stored");
    assert_eq!(zed.2, "controller");
    let (source, confidence): (String, String) = store
        .conn_for_tests()
        .query_row(
            "SELECT source, confidence FROM agent WHERE name = 'Synthetic Zed'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(source, "entered by coach from patch notes");
    assert_eq!(confidence, "medium");
}

#[test]
fn a_rejected_line_never_reaches_storage() {
    let mut store = Store::open_in_memory().unwrap();
    let (lines, bad) = parse_agent_lines("Bad | flyer | 9.10 | s | high\n").unwrap();
    let report = store.import_agents(&lines, bad).unwrap();
    assert!(report.added.is_empty());
    assert_eq!(report.rejected.len(), 1);
    let (_, agents) = store.catalog().unwrap();
    assert!(agents.is_empty());
}
