//! Local screenshot reading for the scoreboard import (T23). The engine is behind the `OcrEngine`
//! trait, so a platform engine can be swapped without touching the import rules. Nothing is
//! uploaded and nothing is committed: the result is a paste-style text that goes through the same
//! preview as any other paste, and the coach still commits it.

use serde::Serialize;

use crate::error::{CoreError, CoreResult};
use crate::scoreboard::{Preview, preview_with_mapping};

/// PNG only. JPEG and other formats are refused, which keeps the decoder surface small.
pub const MAX_IMAGE_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_IMAGE_SIDE: u32 = 8192;
/// Below this confidence a word is shown as uncertain, when the engine reports confidence at all.
pub const LOW_CONFIDENCE: f64 = 0.6;

/// One recognized word with its box in image pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct OcrWord {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// Engines that give no confidence leave this as None.
    pub confidence: Option<f64>,
}

/// A platform or test engine. It reads only the bytes it is given and must not touch the network.
pub trait OcrEngine {
    fn recognize(&self, png: &[u8]) -> CoreResult<Vec<OcrWord>>;
}

/// A cell the coach should check before committing.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UncertainCell {
    pub line: usize,
    pub column: usize,
    pub text: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrImport {
    /// The reconstructed table text. Committing it is a separate step, as with a paste.
    pub text: String,
    pub preview: Preview,
    pub uncertain: Vec<UncertainCell>,
    /// Column names that were filled in or left for the coach, and why.
    pub header_notes: Vec<String>,
}

fn invalid(reason: &str) -> CoreError {
    CoreError::Validation {
        field: "image",
        reason: reason.into(),
    }
}

/// Checks the PNG signature, the header, and the size limits before any decoding. Returns the
/// width and height from the IHDR chunk.
pub fn check_png(bytes: &[u8]) -> CoreResult<(u32, u32)> {
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(invalid("image is larger than 8 MB"));
    }
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    if bytes.len() < 24 || bytes[..8] != SIGNATURE || &bytes[12..16] != b"IHDR" {
        return Err(invalid("only PNG screenshots can be read"));
    }
    let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if w == 0 || h == 0 || w > MAX_IMAGE_SIDE || h > MAX_IMAGE_SIDE {
        return Err(invalid("image dimensions are out of range"));
    }
    Ok((w, h))
}

/// Groups words into rows by vertical centre, then joins words that sit close together into one
/// cell. Returns rows of cell texts, top to bottom and left to right.
pub fn rows_from_words(words: &[OcrWord]) -> Vec<Vec<(String, Option<f64>)>> {
    if words.is_empty() {
        return Vec::new();
    }
    let mut sorted: Vec<&OcrWord> = words.iter().collect();
    sorted.sort_by(|a, b| (a.y + a.h / 2.0).total_cmp(&(b.y + b.h / 2.0)));
    let mut heights: Vec<f64> = words.iter().map(|w| w.h).collect();
    heights.sort_by(f64::total_cmp);
    let median_h = heights[heights.len() / 2].max(1.0);

    let mut rows: Vec<Vec<&OcrWord>> = Vec::new();
    let mut row_centre = f64::NAN;
    for w in sorted {
        let centre = w.y + w.h / 2.0;
        if rows.is_empty() || (centre - row_centre).abs() > median_h / 2.0 {
            rows.push(Vec::new());
            row_centre = centre;
        }
        if let Some(row) = rows.last_mut() {
            row.push(w);
        }
    }

    rows.into_iter()
        .map(|mut row| {
            row.sort_by(|a, b| a.x.total_cmp(&b.x));
            let mut cells: Vec<(String, Option<f64>)> = Vec::new();
            let mut last_right = f64::NEG_INFINITY;
            for w in row {
                let gap = w.x - last_right;
                match cells.last_mut() {
                    Some((text, conf)) if gap < median_h * 0.5 => {
                        text.push(' ');
                        text.push_str(&w.text);
                        *conf = match (*conf, w.confidence) {
                            (Some(a), Some(b)) => Some(a.min(b)),
                            _ => None,
                        };
                    }
                    _ => cells.push((w.text.clone(), w.confidence)),
                }
                last_right = w.x + w.w;
            }
            cells
        })
        .collect()
}

/// Reads a screenshot: checks it, runs the engine, rebuilds the rows, and previews them with the
/// normal scoreboard rules. Cells that look unsafe to commit are listed for the coach to check.
pub fn read_scoreboard_png(engine: &dyn OcrEngine, png: &[u8]) -> CoreResult<OcrImport> {
    check_png(png)?;
    let words = engine.recognize(png)?;
    let rows = rows_from_words(&words);
    if rows.is_empty() {
        return Err(invalid("no text was found in the image"));
    }
    let (rows, header_notes) = repair_header(rows);

    let mut uncertain = Vec::new();
    let mut lines_text = Vec::new();
    for (line_no, row) in rows.iter().enumerate() {
        let mut cells = Vec::new();
        for (col, (text, conf)) in row.iter().enumerate() {
            let mut reason = None;
            if let Some(c) = conf.filter(|c| *c < LOW_CONFIDENCE) {
                reason = Some(format!("low confidence ({:.0}%)", c * 100.0));
            }
            // Digits mixed with letters, such as "1O" or "l2", are the usual misreads in numbers.
            // Header row (line 0) and the first column (player names) are exempt.
            let has_digit = text.chars().any(|c| c.is_ascii_digit());
            let has_letter = text.chars().any(|c| c.is_alphabetic());
            if line_no > 0 && col > 0 && has_digit && has_letter && reason.is_none() {
                reason = Some("digits mixed with letters".into());
            }
            if let Some(reason) = reason {
                uncertain.push(UncertainCell {
                    line: line_no,
                    column: col,
                    text: text.clone(),
                    reason,
                });
            }
            cells.push(text.replace(['\t', '\n'], " "));
        }
        lines_text.push(cells.join("\t"));
    }
    let text = lines_text.join("\n");
    let preview = preview_with_mapping(&text, &[])?;
    Ok(OcrImport {
        text,
        preview,
        uncertain,
        header_notes,
    })
}

/// The column order of a standard scoreboard. It is used only to name columns the reader dropped.
pub const STANDARD_HEADERS: [&str; 6] = ["Player", "K", "D", "A", "ACS", "Rounds"];

/// The standard name of a header word, using the same aliases as the scoreboard import.
fn canonical_header(raw: &str) -> Option<&'static str> {
    let n: String = raw
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    match n.as_str() {
        "player" => Some("Player"),
        "k" | "kills" | "kill" => Some("K"),
        "d" | "deaths" | "death" => Some("D"),
        "a" | "assists" | "assist" => Some("A"),
        "acs" | "combatscore" | "score" => Some("ACS"),
        "rounds" | "roundsplayed" | "rnd" => Some("Rounds"),
        _ => None,
    }
}

/// The only standard header of `width` columns that contains the names read, in the same order.
/// Returns None when there is no such header or more than one, so nothing is guessed.
fn standard_header_for(read: &[String], width: usize) -> Option<Vec<&'static str>> {
    let mut found = Vec::new();
    for mask in 0u32..(1u32 << STANDARD_HEADERS.len()) {
        if mask.count_ones() as usize != width {
            continue;
        }
        let names: Vec<&'static str> = STANDARD_HEADERS
            .iter()
            .enumerate()
            .filter(|(i, _)| mask & (1 << i) != 0)
            .map(|(_, n)| *n)
            .collect();
        let mut pos = 0;
        let mut fits = true;
        for raw in read {
            let Some(name) = canonical_header(raw) else {
                fits = false;
                break;
            };
            match names[pos..].iter().position(|n| *n == name) {
                Some(p) => pos += p + 1,
                None => {
                    fits = false;
                    break;
                }
            }
        }
        if fits {
            found.push(names);
        }
    }
    if found.len() == 1 { found.pop() } else { None }
}

/// When the reader dropped header words, the header has fewer cells than the rows. The standard
/// order fills in the names when exactly one standard header fits. Otherwise every column gets a
/// placeholder name and the coach assigns them in the preview; nothing is matched by guess.
type Cells = Vec<Vec<(String, Option<f64>)>>;

fn repair_header(mut rows: Cells) -> (Cells, Vec<String>) {
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    let read: Vec<String> = rows
        .first()
        .map(|r| r.iter().map(|(t, _)| t.trim().to_string()).collect())
        .unwrap_or_default();
    if rows.len() < 2 || read.len() >= width {
        return (rows, Vec::new());
    }
    let mut notes = Vec::new();
    let names: Vec<String> = match standard_header_for(&read, width) {
        Some(standard) => {
            for (i, name) in standard.iter().enumerate() {
                if !read.iter().any(|r| canonical_header(r) == Some(name)) {
                    notes.push(format!(
                        "column {} had no readable name and is named \"{name}\" from the standard order",
                        i + 1
                    ));
                }
            }
            standard.iter().map(|s| (*s).to_string()).collect()
        }
        None => {
            notes.push(format!(
                "the header read {} of {} column names, so the columns are left for you to name in the preview. Column 1 is treated as the player column",
                read.len(),
                width
            ));
            (0..width)
                .map(|i| {
                    if i == 0 {
                        "Player".to_string()
                    } else {
                        format!("Column {}", i + 1)
                    }
                })
                .collect()
        }
    };
    rows[0] = names.into_iter().map(|n| (n, None)).collect();
    (rows, notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_png_oversized_and_bad_dimensions() {
        assert!(check_png(b"not an image at all, just text padding...").is_err());
        let mut jpeg = vec![0xff, 0xd8, 0xff];
        jpeg.resize(40, 0);
        assert!(check_png(&jpeg).is_err());
        let big = vec![0u8; MAX_IMAGE_BYTES + 1];
        assert!(check_png(&big).is_err());
        let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&0u32.to_be_bytes());
        png.extend_from_slice(&10u32.to_be_bytes());
        assert!(check_png(&png).is_err(), "zero width");
        png[16..20].copy_from_slice(&(MAX_IMAGE_SIDE + 1).to_be_bytes());
        assert!(check_png(&png).is_err(), "too wide");
        png[16..20].copy_from_slice(&1920u32.to_be_bytes());
        assert_eq!(check_png(&png).unwrap(), (1920, 10));
    }

    #[test]
    fn joins_close_words_and_splits_rows() {
        let w = |t: &str, x: f64, y: f64, c: Option<f64>| OcrWord {
            text: t.into(),
            x,
            y,
            w: 40.0,
            h: 20.0,
            confidence: c,
        };
        let words = vec![
            w("Synthetic", 10.0, 100.0, None),
            w("Ana", 55.0, 101.0, None),
            w("12", 300.0, 100.0, None),
            w("Player", 10.0, 10.0, None),
            w("Kills", 300.0, 11.0, None),
        ];
        let rows = rows_from_words(&words);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0][0].0, "Player");
        assert_eq!(rows[1][0].0, "Synthetic Ana");
        assert_eq!(rows[1][1].0, "12");
    }

    struct FakeEngine(Vec<OcrWord>);
    impl OcrEngine for FakeEngine {
        fn recognize(&self, _png: &[u8]) -> CoreResult<Vec<OcrWord>> {
            Ok(self.0.clone())
        }
    }

    fn word(t: &str, x: f64, y: f64) -> OcrWord {
        OcrWord {
            text: t.into(),
            x,
            y,
            w: 40.0,
            h: 20.0,
            confidence: None,
        }
    }

    /// A real PNG (synthetic scoreboard fixture), so the PNG check passes.
    const FIXTURE: &[u8] =
        include_bytes!("../../../src-tauri/tests/fixtures/scoreboard_synthetic.png");

    /// Six columns in the standard order, with the header read as only four names: A and ACS dropped.
    fn dropped_header_words() -> Vec<OcrWord> {
        let mut words = vec![
            word("Player", 10.0, 10.0),
            word("K", 200.0, 10.0),
            word("D", 260.0, 10.0),
            word("Rounds", 500.0, 10.0),
        ];
        let rows = [
            ["Alpha", "12", "8", "3", "245", "10"],
            ["Bravo", "9", "11", "2", "198", "10"],
            ["Charlie", "7", "10", "5", "176", "10"],
        ];
        let xs = [10.0, 200.0, 260.0, 320.0, 380.0, 500.0];
        for (r, row) in rows.iter().enumerate() {
            let y = 50.0 + 40.0 * r as f64;
            for (c, cell) in row.iter().enumerate() {
                words.push(word(cell, xs[c], y));
            }
        }
        words
    }

    #[test]
    fn dropped_header_words_are_filled_from_the_standard_order() {
        let import = read_scoreboard_png(&FakeEngine(dropped_header_words()), FIXTURE).unwrap();
        assert_eq!(
            import.text.lines().next().unwrap(),
            "Player\tK\tD\tA\tACS\tRounds"
        );
        assert_eq!(
            import.header_notes.len(),
            2,
            "A and ACS are both inferred: {:?}",
            import.header_notes
        );
        assert!(
            import.preview.problems.is_empty(),
            "no rows may be rejected: {:?}",
            import.preview.problems
        );
        assert_eq!(import.preview.lines.len(), 3);
    }

    #[test]
    fn header_in_another_order_is_not_guessed() {
        // Same six cells, but the header reads as Rounds before K: no standard header fits, so the
        // coach names the columns and nothing is matched by position.
        let words = vec![
            word("Player", 10.0, 10.0),
            word("Rounds", 200.0, 10.0),
            word("K", 260.0, 10.0),
            word("D", 320.0, 10.0),
        ];
        let mut all = words;
        all.extend(dropped_header_words().into_iter().filter(|w| w.y > 20.0));
        let import = read_scoreboard_png(&FakeEngine(all), FIXTURE).unwrap();
        assert_eq!(
            import.text.lines().next().unwrap(),
            "Player\tColumn 2\tColumn 3\tColumn 4\tColumn 5\tColumn 6"
        );
        assert!(import.header_notes[0].contains("left for you to name"));
        assert_eq!(import.preview.unmapped_headers.len(), 5);
    }

    #[test]
    fn full_header_is_left_alone() {
        let words = vec![
            word("Player", 10.0, 10.0),
            word("K", 200.0, 10.0),
            word("Rounds", 260.0, 10.0),
            word("Alpha", 10.0, 50.0),
            word("12", 200.0, 50.0),
            word("10", 260.0, 50.0),
        ];
        let import = read_scoreboard_png(&FakeEngine(words), FIXTURE).unwrap();
        assert!(import.header_notes.is_empty());
        assert_eq!(import.text.lines().next().unwrap(), "Player\tK\tRounds");
    }
}
