use coach_core::{Side, Strategy, StrategyDraft, StrategyId};

#[test]
fn draft_round_trips_with_camel_case_keys() {
    let json =
        r#"{"name":"B split","map":"Ascent","side":"defense","objective":"","noteMarkdown":"x"}"#;
    let draft: StrategyDraft = serde_json::from_str(json).unwrap();
    assert_eq!(draft.side, Side::Defense);
    assert_eq!(draft.note_markdown, "x");
    let back = serde_json::to_string(&draft).unwrap();
    assert!(back.contains("\"noteMarkdown\":\"x\""));
}

#[test]
fn unknown_side_is_rejected_on_the_wire() {
    let json = r#"{"name":"x","map":"","side":"middle","objective":"","noteMarkdown":""}"#;
    assert!(serde_json::from_str::<StrategyDraft>(json).is_err());
}

#[test]
fn ids_parse_only_generated_shape() {
    let id = StrategyId::generate();
    assert_eq!(StrategyId::parse(id.as_str()), Some(id.clone()));
    assert!(StrategyId::parse("str_ZZZ").is_none());
    assert!(StrategyId::parse("user-1").is_none());
    let upper = format!("str_{}", "A".repeat(32));
    assert!(StrategyId::parse(&upper).is_none());
}

#[test]
fn strategy_serializes_summary_fields_flat() {
    let mut store = coach_core::Store::open_in_memory().unwrap();
    let s: Strategy = store
        .create_strategy(
            StrategyDraft {
                name: "n".into(),
                map: "m".into(),
                side: Side::Attack,
                objective: "o".into(),
                note_markdown: String::new(),
            },
            5,
        )
        .unwrap();
    let v = serde_json::to_value(&s).unwrap();
    assert_eq!(v["revision"], 1);
    assert_eq!(v["updatedAtMs"], 5);
    assert!(v["id"].as_str().unwrap().starts_with("str_"));
}
