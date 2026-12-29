use coach_core::{CoreError, Role, Store};

#[test]
fn rename_keeps_history_attached_to_the_same_player() {
    let mut store = Store::open_in_memory().unwrap();
    let team = store.create_team("Falcons", 1).unwrap();
    let s24 = store
        .create_season(&team, "2024 split", "2024-01-10")
        .unwrap();
    let s25 = store
        .create_season(&team, "2025 split", "2025-01-10")
        .unwrap();
    let p = store.create_player("Ren", 1).unwrap();
    store
        .add_membership(&s24.id, &p.id, Role::Starter, "2024-01-10")
        .unwrap();
    let m25 = store
        .add_membership(&s25.id, &p.id, Role::Substitute, "2025-01-10")
        .unwrap();
    store.rename_player(&p.id, "Renata", 2).unwrap();

    let history = store.player_history(&p.id).unwrap();
    assert_eq!(history.len(), 2, "both seasons must still be linked");
    assert!(history.iter().all(|h| h.player_name == "Renata"));
    assert_eq!(history[1].membership.id, m25.id);
    assert_eq!(history[1].membership.role, Role::Substitute);
}

#[test]
fn one_open_place_per_player_per_season_but_history_can_repeat() {
    let mut store = Store::open_in_memory().unwrap();
    let team = store.create_team("Falcons", 1).unwrap();
    let season = store
        .create_season(&team, "2025 split", "2025-01-10")
        .unwrap();
    let p = store.create_player("Ren", 1).unwrap();
    let first = store
        .add_membership(&season.id, &p.id, Role::Starter, "2025-01-10")
        .unwrap();
    assert!(matches!(
        store.add_membership(&season.id, &p.id, Role::Substitute, "2025-02-01"),
        Err(CoreError::Validation {
            field: "playerId",
            ..
        })
    ));
    store.end_membership(&first.id, "2025-02-01").unwrap();
    // After closing, the same player may be placed again, and both rows stay in history.
    store
        .add_membership(&season.id, &p.id, Role::Benched, "2025-02-02")
        .unwrap();
    assert_eq!(store.player_history(&p.id).unwrap().len(), 2);
}

#[test]
fn roster_lists_only_open_memberships_and_benching_does_not_erase_history() {
    let mut store = Store::open_in_memory().unwrap();
    let team = store.create_team("Falcons", 1).unwrap();
    let season = store
        .create_season(&team, "2025 split", "2025-01-10")
        .unwrap();
    let a = store.create_player("Ana", 1).unwrap();
    let b = store.create_player("Bo", 1).unwrap();
    let ma = store
        .add_membership(&season.id, &a.id, Role::Starter, "2025-01-10")
        .unwrap();
    store
        .add_membership(&season.id, &b.id, Role::Substitute, "2025-01-10")
        .unwrap();
    assert_eq!(store.season_roster(&season.id).unwrap().len(), 2);

    store.end_membership(&ma.id, "2025-03-01").unwrap();
    let roster = store.season_roster(&season.id).unwrap();
    assert_eq!(roster.len(), 1);
    assert_eq!(roster[0].player_name, "Bo");
    // The closed membership is still there for history.
    let hist = store.player_history(&a.id).unwrap();
    assert_eq!(hist[0].membership.end_on.as_deref(), Some("2025-03-01"));
}

#[test]
fn end_date_cannot_precede_start_and_dates_must_exist() {
    let mut store = Store::open_in_memory().unwrap();
    let team = store.create_team("Falcons", 1).unwrap();
    let season = store
        .create_season(&team, "2025 split", "2025-01-10")
        .unwrap();
    let p = store.create_player("Ana", 1).unwrap();
    let m = store
        .add_membership(&season.id, &p.id, Role::Starter, "2025-01-10")
        .unwrap();
    assert!(matches!(
        store.end_membership(&m.id, "2024-12-31"),
        Err(CoreError::Validation { field: "endOn", .. })
    ));
    assert!(matches!(
        store.add_membership(&season.id, &p.id, Role::Starter, "2025-13-01"),
        Err(CoreError::Validation {
            field: "startOn",
            ..
        })
    ));
    assert!(matches!(
        store.create_season(&team, "x", "2025/01/10"),
        Err(CoreError::Validation {
            field: "startsOn",
            ..
        })
    ));
}

#[test]
fn player_names_are_validated_and_trimmed() {
    let mut store = Store::open_in_memory().unwrap();
    assert_eq!(
        store.create_player("  Ren  ", 1).unwrap().display_name,
        "Ren"
    );
    assert!(matches!(
        store.create_player("   ", 1),
        Err(CoreError::Validation {
            field: "displayName",
            ..
        })
    ));
    assert!(matches!(
        store.create_player(&"x".repeat(65), 1),
        Err(CoreError::Validation { .. })
    ));
    let p = store.create_player("Ok", 1).unwrap();
    assert!(matches!(
        store.rename_player("ply_missing", "Z", 2),
        Err(CoreError::NotFound { entity: "player" })
    ));
    assert_eq!(
        store
            .rename_player(&p.id, "Renamed", 3)
            .unwrap()
            .display_name,
        "Renamed"
    );
}

#[test]
fn memberships_reject_unknown_season_or_player() {
    let mut store = Store::open_in_memory().unwrap();
    let team = store.create_team("Falcons", 1).unwrap();
    let season = store
        .create_season(&team, "2025 split", "2025-01-10")
        .unwrap();
    let p = store.create_player("Ana", 1).unwrap();
    assert!(
        store
            .add_membership("sea_nope", &p.id, Role::Starter, "2025-01-10")
            .is_err()
    );
    assert!(
        store
            .add_membership(&season.id, "ply_nope", Role::Starter, "2025-01-10")
            .is_err()
    );
}
