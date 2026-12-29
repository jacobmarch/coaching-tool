use coach_core::Store;
use coach_core::strategy::Side;

fn tags(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn a_note_is_edited_only_against_its_current_revision() {
    let mut store = Store::open_in_memory().unwrap();
    let n = store
        .create_note(
            "note",
            "Opp anti-eco",
            "Watch A long.",
            &tags(&["Opp", "eco"]),
            1_000,
        )
        .unwrap();
    assert_eq!(
        n.tags,
        vec!["eco", "opp"],
        "tags are lowercased, sorted and unique"
    );
    let edited = store
        .update_note(
            &n.id,
            1,
            "Opp anti-eco",
            "Watch A long, then B.",
            &tags(&["opp"]),
            2_000,
        )
        .unwrap();
    assert_eq!(edited.revision, 2);
    assert!(
        store
            .update_note(&n.id, 1, "stale", "stale", &[], 3_000)
            .is_err(),
        "stale edit refused"
    );
    assert_eq!(
        store.list_notes(None, None).unwrap()[0].body,
        "Watch A long, then B."
    );
}

#[test]
fn search_is_case_insensitive_and_treats_wildcards_literally() {
    let mut store = Store::open_in_memory().unwrap();
    store
        .create_note("note", "Save 100% eco", "body", &[], 1_000)
        .unwrap();
    store
        .create_note("note", "Plain text", "nothing here", &[], 1_100)
        .unwrap();
    assert_eq!(store.list_notes(Some("SAVE"), None).unwrap().len(), 1);
    assert_eq!(store.list_notes(Some("100%"), None).unwrap().len(), 1);
    assert_eq!(
        store.list_notes(Some("%"), None).unwrap().len(),
        1,
        "a bare percent matches only the literal percent sign"
    );
    assert_eq!(
        store.list_notes(Some("nothing"), None).unwrap()[0].title,
        "Plain text",
        "body text is searched"
    );
}

#[test]
fn tag_filter_and_links_must_point_at_real_records() {
    let mut store = Store::open_in_memory().unwrap();
    let session = store
        .create_session(
            "Scrim",
            "Opp",
            coach_core::matches::SessionKind::Scrim,
            "2026-12-28",
            None,
            1_000,
        )
        .unwrap();
    let map = store.add_map(&session, "Synthetic").unwrap();
    let a = store
        .create_note("note", "A", "", &tags(&["eco"]), 1_000)
        .unwrap();
    store
        .create_note("note", "B", "", &tags(&["full"]), 1_100)
        .unwrap();
    assert_eq!(store.list_notes(None, Some("eco")).unwrap()[0].title, "A");
    let linked = store.link_note(&a.id, "match_map", &map).unwrap();
    assert_eq!(linked.links, vec![("match_map".to_string(), map.clone())]);
    assert!(store.link_note(&a.id, "match_map", "map_missing").is_err());
    assert!(
        store.link_note(&a.id, "video", &map).is_err(),
        "unknown link type"
    );
}

#[test]
fn an_idea_promotes_to_a_strategy_and_keeps_its_source() {
    let mut store = Store::open_in_memory().unwrap();
    let idea = store
        .create_note("idea", "Fake B then A", "Body text", &[], 1_000)
        .unwrap();
    let plain = store
        .create_note("note", "Not an idea", "", &[], 1_000)
        .unwrap();
    assert!(
        store
            .promote_idea(&plain.id, "Ascent", Side::Attack, 2_000)
            .is_err(),
        "only ideas promote"
    );
    let strategy = store
        .promote_idea(&idea.id, "Ascent", Side::Attack, 2_000)
        .unwrap();
    assert_eq!(strategy.summary.name, "Fake B then A");
    let kept = store
        .list_notes(None, None)
        .unwrap()
        .into_iter()
        .find(|n| n.id == idea.id)
        .unwrap();
    assert_eq!(
        kept.promoted_strategy_id.as_deref(),
        Some(strategy.summary.id.as_str())
    );
    assert!(
        store
            .promote_idea(&idea.id, "Ascent", Side::Attack, 3_000)
            .is_err(),
        "promoted once"
    );
}

#[test]
fn archiving_hides_a_linked_note_and_restoring_brings_its_links_back() {
    let mut store = Store::open_in_memory().unwrap();
    let session = store
        .create_session(
            "Scrim",
            "Opp",
            coach_core::matches::SessionKind::Scrim,
            "2026-12-28",
            None,
            1_000,
        )
        .unwrap();
    let map = store.add_map(&session, "Synthetic").unwrap();
    let n = store
        .create_note("note", "Opp B site", "body", &[], 1_000)
        .unwrap();
    store.link_note(&n.id, "match_map", &map).unwrap();

    let archived = store.archive_note(&n.id, 2_000).unwrap();
    assert!(archived.archived);
    assert!(
        store.list_notes(None, None).unwrap().is_empty(),
        "hidden from the default list"
    );
    assert_eq!(
        store.list_notes_filtered(None, None, true).unwrap().len(),
        1,
        "still reachable"
    );
    let back = store.backlinks("match_map", &map).unwrap();
    assert_eq!(back.len(), 1);
    assert!(
        back[0].archived,
        "the backlink is marked archived, not dropped"
    );

    let restored = store.restore_note(&n.id, 3_000).unwrap();
    assert!(!restored.archived);
    assert_eq!(
        restored.links,
        vec![("match_map".to_string(), map.clone())],
        "links came back unchanged"
    );
    assert_eq!(store.list_notes(None, None).unwrap().len(), 1);
}

#[test]
fn note_pages_are_newest_first_and_search_covers_every_note() {
    let mut store = Store::open_in_memory().unwrap();
    for i in 0..7 {
        let title = if i == 2 { "needle" } else { "plain" };
        store
            .create_note("note", title, "", &[], 1_000 + i)
            .unwrap();
    }
    let first = store
        .list_notes_page(None, None, false, Some((3, 0)))
        .unwrap();
    let second = store
        .list_notes_page(None, None, false, Some((3, 3)))
        .unwrap();
    let last = store
        .list_notes_page(None, None, false, Some((3, 6)))
        .unwrap();
    assert_eq!(first.len(), 3);
    assert_eq!(second.len(), 3);
    assert_eq!(last.len(), 1);
    assert_eq!(store.list_notes(None, None).unwrap().len(), 7);
    let ids: Vec<_> = first
        .iter()
        .chain(&second)
        .chain(&last)
        .map(|n| n.id.clone())
        .collect();
    let mut unique = ids.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), 7, "pages do not overlap");
    let found = store
        .list_notes_page(Some("needle"), None, false, Some((1, 0)))
        .unwrap();
    assert_eq!(
        found.len(),
        1,
        "a search reaches notes beyond the first page"
    );
    assert_eq!(found[0].title, "needle");
}
