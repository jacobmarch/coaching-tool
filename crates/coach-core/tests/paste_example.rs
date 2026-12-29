//! The format shown under "What format does the paste need?" must import without problems.

use coach_core::scoreboard::preview;

#[test]
fn the_documented_example_paste_previews_cleanly() {
    let text = "Player,K,D,A,ACS,Rounds\nAlpha,12,8,4,260,14\nBravo,7,11,2,180,14";
    let p = preview(text).expect("preview");
    assert!(p.problems.is_empty(), "problems: {:?}", p.problems);
    assert_eq!(p.lines.len(), 2);
    assert_eq!(p.lines[0].kills, Some(12));
    assert_eq!(p.lines[0].combat_score, Some(260));
    assert_eq!(p.lines[1].rounds_played, Some(14));
    assert!(p.unmapped_headers.is_empty());
    assert!(!p.mapped_fields.is_empty());
}
