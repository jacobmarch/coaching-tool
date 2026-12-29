use coach_core::scoreboard::{Field, preview};

const CLEAN: &str =
    "Player,K,D,A,Rounds,ACS,KAST\nAlpha,14,9,3,20,231,72%\nBravo,6,0,2,20,140,0%\n";

#[test]
fn a_clean_csv_previews_every_mapped_field() {
    let p = preview(CLEAN).unwrap();
    assert_eq!(p.problems, vec![]);
    assert_eq!(p.lines.len(), 2);
    let alpha = &p.lines[0];
    assert_eq!(
        (alpha.kills, alpha.deaths, alpha.assists),
        (Some(14), Some(9), Some(3))
    );
    assert_eq!(alpha.combat_score, Some(231));
    assert!((alpha.kast_fraction.unwrap() - 0.72).abs() < 1e-9);
    assert!(
        p.mapped_fields
            .contains(&format!("{:?}", Field::KastPercent))
    );
}

#[test]
fn a_known_zero_stays_zero_and_a_blank_stays_unknown() {
    let p = preview("Player,K,D,FK\nAlpha,0,0,\n").unwrap();
    let line = &p.lines[0];
    assert_eq!(line.deaths, Some(0), "a typed zero is a known zero");
    assert_eq!(line.first_kills, None, "a blank is unavailable, never zero");
}

#[test]
fn a_percentage_without_a_percent_sign_is_refused_not_guessed() {
    let p = preview("Player,KAST\nAlpha,0.72\n").unwrap();
    assert!(p.lines.is_empty());
    assert_eq!(p.problems[0].line, 2);
    assert_eq!(p.problems[0].column.as_deref(), Some("KAST"));
}

#[test]
fn negative_fractional_and_out_of_range_values_are_reported_with_line_numbers() {
    let p = preview("Player,K,KAST\nAlpha,-1,10%\nBravo,2.5,10%\nCharlie,3,150%\nDelta,4,20%\n")
        .unwrap();
    assert_eq!(p.lines.len(), 1, "only the clean line is kept");
    assert_eq!(p.lines[0].player, "Delta");
    let lines: Vec<usize> = p.problems.iter().map(|x| x.line).collect();
    assert_eq!(lines, vec![2, 3, 4]);
}

#[test]
fn a_duplicate_player_and_a_short_row_are_reported_and_the_rest_still_previews() {
    let p = preview("Player,K\nAlpha,1\nalpha,2\nBravo\nCharlie,3\n").unwrap();
    assert_eq!(
        p.lines
            .iter()
            .map(|l| l.player.as_str())
            .collect::<Vec<_>>(),
        vec!["Alpha", "Charlie"]
    );
    let messages: Vec<&str> = p.problems.iter().map(|x| x.message.as_str()).collect();
    assert!(messages.iter().any(|m| m.contains("appears twice")));
    assert!(messages.iter().any(|m| m.contains("cells")));
}

#[test]
fn tab_separated_clipboard_text_is_detected_and_quoted_commas_stay_in_a_name() {
    let p = preview("Player\tK\n\"Alpha, the Star\"\t5\n").unwrap();
    assert_eq!(p.delimiter, "tab");
    assert_eq!(p.lines[0].player, "Alpha, the Star");
    assert_eq!(p.lines[0].kills, Some(5));
}

#[test]
fn unmapped_columns_are_listed_and_not_imported() {
    let p = preview("Player,K,Mystery\nAlpha,3,???\n").unwrap();
    assert_eq!(p.unmapped_headers, vec!["Mystery".to_string()]);
    assert_eq!(p.lines[0].kills, Some(3));
}

#[test]
fn a_paste_without_a_player_column_or_with_no_rows_is_refused() {
    assert!(preview("K,D\n1,2\n").is_err());
    assert!(preview("   \n\n").is_err());
}

#[test]
fn an_oversized_batch_is_refused_before_parsing() {
    let mut text = String::from("Player,K\n");
    for i in 0..501 {
        text.push_str(&format!("P{i},1\n"));
    }
    assert!(preview(&text).is_err());
}
