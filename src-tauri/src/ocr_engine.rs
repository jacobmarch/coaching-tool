//! Reads a screenshot with the Windows OCR engine that is already on the PC. The image never
//! leaves the machine, and nothing is stored: the words only feed the import preview, and the coach
//! still checks and commits them.

use coach_core::ocr::{OcrEngine, OcrWord};
use coach_core::{CoreError, CoreResult};

/// The Windows OCR engine. Other platforms refuse with a clear message.
pub struct WindowsOcr;

fn unavailable(reason: &str) -> CoreError {
    CoreError::Validation {
        field: "image",
        reason: reason.into(),
    }
}

#[cfg(windows)]
impl OcrEngine for WindowsOcr {
    fn recognize(&self, png: &[u8]) -> CoreResult<Vec<OcrWord>> {
        windows_impl::recognize(png).map_err(|_| {
            unavailable(
                "the Windows text reader could not read this image; check that an OCR language is installed",
            )
        })
    }
}

#[cfg(not(windows))]
impl OcrEngine for WindowsOcr {
    fn recognize(&self, _png: &[u8]) -> CoreResult<Vec<OcrWord>> {
        Err(unavailable(
            "screenshot reading uses Windows text recognition and is only available on Windows",
        ))
    }
}

#[cfg(windows)]
mod windows_impl {
    use coach_core::ocr::OcrWord;
    use windows::Graphics::Imaging::BitmapDecoder;
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream};

    /// Decodes the PNG, runs Windows OCR and returns each word with its box in image pixels.
    /// Windows gives no confidence per word, so every word reports None.
    pub fn recognize(png: &[u8]) -> windows::core::Result<Vec<OcrWord>> {
        let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
        let stream = InMemoryRandomAccessStream::new()?;
        let writer = DataWriter::CreateDataWriter(&stream)?;
        writer.WriteBytes(png)?;
        writer.StoreAsync()?.join()?;
        writer.FlushAsync()?.join()?;
        stream.Seek(0)?;
        let decoder = BitmapDecoder::CreateAsync(&stream)?.join()?;
        let bitmap = decoder.GetSoftwareBitmapAsync()?.join()?;
        let result = engine.RecognizeAsync(&bitmap)?.join()?;
        let mut words = Vec::new();
        for line in result.Lines()? {
            for word in line.Words()? {
                let text = word.Text()?.to_string();
                let rect = word.BoundingRect()?;
                words.push(OcrWord {
                    text,
                    x: f64::from(rect.X),
                    y: f64::from(rect.Y),
                    w: f64::from(rect.Width),
                    h: f64::from(rect.Height),
                    confidence: None,
                });
            }
        }
        Ok(words)
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use coach_core::ocr::read_scoreboard_png;
    use coach_core::scoreboard::{Field, preview_with_mapping};

    /// Synthetic scoreboard (no real player data). Six columns in the standard order.
    const FIXTURE_1: &[u8] = include_bytes!("../tests/fixtures/scoreboard_synthetic.png");
    /// Synthetic scoreboard with a different size and column order: Rounds comes before K.
    const FIXTURE_2: &[u8] = include_bytes!("../tests/fixtures/scoreboard_synthetic_2.png");

    /// The standard fixture: the reader may drop the A and ACS header words, and the import must
    /// still give a preview with every row accepted and the right values.
    #[test]
    fn standard_scoreboard_imports_without_rejected_rows() {
        let import = read_scoreboard_png(&WindowsOcr, FIXTURE_1)
            .expect("Windows OCR should read the fixture");
        println!(
            "standard OCR text:\n{}\nnotes: {:?}",
            import.text, import.header_notes
        );
        assert!(
            import.preview.problems.is_empty(),
            "rows rejected: {:?}",
            import.preview.problems
        );
        assert_eq!(import.preview.lines.len(), 3);
        let alpha = &import.preview.lines[0];
        assert_eq!(alpha.player, "Alpha");
        assert_eq!(
            (alpha.kills, alpha.deaths, alpha.assists),
            (Some(12), Some(8), Some(3))
        );
        assert_eq!(
            (alpha.rounds_played, alpha.combat_score),
            (Some(10), Some(245))
        );
    }

    /// The other fixture: the coach assigns any column the reader could not name, the same way the
    /// import preview does. The test uses the known column order of the image as that choice.
    #[test]
    fn reordered_scoreboard_imports_after_naming_columns() {
        let import = read_scoreboard_png(&WindowsOcr, FIXTURE_2)
            .expect("Windows OCR should read the second fixture");
        println!(
            "reordered OCR text:\n{}\nnotes: {:?}",
            import.text, import.header_notes
        );
        let truth = [
            Field::RoundsPlayed,
            Field::Kills,
            Field::Deaths,
            Field::Assists,
            Field::CombatScore,
        ];
        let headers: Vec<String> = import
            .text
            .lines()
            .next()
            .unwrap_or("")
            .split('\t')
            .map(str::to_string)
            .collect();
        let overrides: Vec<(String, Option<Field>)> = headers
            .iter()
            .enumerate()
            .filter(|(i, h)| *i > 0 && import.preview.unmapped_headers.contains(h))
            .map(|(i, h)| (h.clone(), truth.get(i - 1).copied()))
            .collect();
        let preview = preview_with_mapping(&import.text, &overrides).expect("preview");
        assert!(
            preview.problems.is_empty(),
            "rows rejected: {:?}",
            preview.problems
        );
        assert_eq!(preview.lines.len(), 3);
        let alpha = &preview.lines[0];
        assert_eq!(
            (alpha.kills, alpha.deaths, alpha.assists),
            (Some(12), Some(8), Some(3))
        );
        assert_eq!(
            (alpha.rounds_played, alpha.combat_score),
            (Some(10), Some(245))
        );
    }
}
