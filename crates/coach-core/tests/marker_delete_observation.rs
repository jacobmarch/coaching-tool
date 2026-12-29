//! Deleting a Film Room marker must not make a linked observation disappear from its player.

use coach_core::Store;
use coach_core::film::MarkerFields;
use coach_core::observations::ObservationInput;

#[test]
fn an_observation_stays_on_its_player_after_its_marker_is_deleted() {
    let mut store = Store::open_in_memory().unwrap();
    let player = store.create_player("Alpha", 1).unwrap().id;
    let video = store.add_video("abcdefghijk", "Clip", 1).unwrap();
    let marker = store
        .add_marker(
            &video.id,
            &MarkerFields {
                at_ms: 5_000,
                note: "Late rotate",
                tags: &[],
                strategy_id: None,
                player_id: None,
            },
            2,
        )
        .unwrap();
    store
        .create_observation(
            &ObservationInput {
                title: "Late rotate from mid".into(),
                category: "execution".into(),
                player_ids: vec![player.clone()],
                marker_ids: vec![marker.id.clone()],
                ..Default::default()
            },
            3,
        )
        .unwrap();
    assert_eq!(store.observations_for_player(&player).unwrap().len(), 1);

    store.delete_marker(&marker.id).unwrap();
    assert_eq!(
        store.observations_for_player(&player).unwrap().len(),
        1,
        "the observation must not vanish with its clip"
    );
}
