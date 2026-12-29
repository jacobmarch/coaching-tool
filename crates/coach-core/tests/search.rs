//! Global search (T26). Synthetic names only.

use coach_core::Store;
use coach_core::matches::SessionKind;
use coach_core::practice::PlanInput;
use coach_core::search::SearchScope;
use coach_core::strategy::{Side, StrategyDraft};

fn draft(name: &str, map: &str) -> StrategyDraft {
    StrategyDraft {
        name: name.into(),
        map: map.into(),
        side: Side::Attack,
        objective: "Synthetic objective".into(),
        note_markdown: String::new(),
    }
}

#[test]
fn finds_each_kind_and_ignores_wildcards_in_input() {
    let mut store = Store::open_in_memory().unwrap();
    store
        .create_strategy(draft("Alpha site push", "Ascent"), 1_000)
        .unwrap();
    store
        .create_strategy(draft("Beta mid", "Bind"), 1_000)
        .unwrap();
    store.create_player("Synthetic Alpha", 1_000).unwrap();
    store
        .create_plan(
            &PlanInput {
                title: "Alpha drills".into(),
                played_on: Some("2026-03-03".into()),
                team_id: None,
                is_template: false,
            },
            1_000,
        )
        .unwrap();
    store
        .create_session(
            "Alpha scrim",
            "Opp",
            SessionKind::Scrim,
            "2026-03-01",
            None,
            1_000,
        )
        .unwrap();

    let hits = store.global_search("alpha", &SearchScope::All).unwrap();
    let kinds: Vec<&str> = hits.iter().map(|h| h.kind.as_str()).collect();
    assert!(kinds.contains(&"strategy"));
    assert!(kinds.contains(&"player"));
    assert!(kinds.contains(&"practice"));
    assert!(kinds.contains(&"session"));
    assert_eq!(hits.len(), 4);

    // A bare wildcard matches nothing, not everything.
    assert!(
        store
            .global_search("%", &SearchScope::All)
            .unwrap()
            .is_empty()
    );
    assert!(
        store
            .global_search("_", &SearchScope::All)
            .unwrap()
            .is_empty()
    );
    assert!(
        store
            .global_search("   ", &SearchScope::All)
            .unwrap()
            .is_empty()
    );
    // Case is ignored and the map name is searched too.
    assert_eq!(
        store
            .global_search("ASCENT", &SearchScope::All)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn team_scope_keeps_team_records_and_drops_personal_strategies() {
    let mut store = Store::open_in_memory().unwrap();
    let team = store.create_team("Synthetic Team", 1_000).unwrap();
    let personal = store
        .create_session(
            "Alpha personal",
            "Opp",
            SessionKind::Scrim,
            "2026-03-01",
            None,
            1_000,
        )
        .unwrap();
    let teamed = store
        .create_session(
            "Alpha team",
            "Opp",
            SessionKind::Scrim,
            "2026-03-02",
            Some(&team),
            1_000,
        )
        .unwrap();
    store
        .create_strategy(draft("Alpha plan", "Ascent"), 1_000)
        .unwrap();
    store.create_player("Synthetic Alpha", 1_000).unwrap();

    let team_hits = store
        .global_search("alpha", &SearchScope::Team(team.clone()))
        .unwrap();
    assert!(team_hits.iter().all(|h| h.kind != "strategy"));
    assert_eq!(
        team_hits
            .iter()
            .filter(|h| h.kind == "session")
            .map(|h| h.id.as_str())
            .collect::<Vec<_>>(),
        vec![teamed.as_str()]
    );
    assert!(
        team_hits.iter().all(|h| h.kind != "player"),
        "no season membership, so no roster player"
    );

    let personal_hits = store
        .global_search("alpha", &SearchScope::Personal)
        .unwrap();
    assert!(
        personal_hits
            .iter()
            .any(|h| h.kind == "strategy" && h.scope == "Personal library")
    );
    assert_eq!(
        personal_hits
            .iter()
            .filter(|h| h.kind == "session")
            .map(|h| h.id.as_str())
            .collect::<Vec<_>>(),
        vec![personal.as_str()]
    );

    assert!(matches!(
        store
            .global_search("alpha", &SearchScope::Team("team-missing".into()))
            .unwrap_err(),
        coach_core::CoreError::NotFound { .. }
    ));
}
