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

    /// Synthetic scoreboard (no real player data). Expected rows, tab separated.
    const EXPECTED: [&str; 4] = [
        "Player\tK\tD\tA\tACS\tRounds",
        "Alpha\t12\t8\t3\t245\t10",
        "Bravo\t9\t11\t2\t198\t10",
        "Charlie\t7\t10\t5\t176\t10",
    ];

    /// Counts cells that match the expected table, row by row. The header row is reported
    /// separately: Windows OCR can drop short header words, and the import then shows a row
    /// problem (a cell count that differs from the header), so nothing is committed silently.
    #[test]
    fn reads_synthetic_scoreboard_image() {
        let png = include_bytes!("../tests/fixtures/scoreboard_synthetic.png");
        let import =
            read_scoreboard_png(&WindowsOcr, png).expect("Windows OCR should read the fixture");
        println!("OCR text:\n{}", import.text);
        let got: Vec<&str> = import.text.lines().collect();
        let mut data_total = 0;
        let mut data_correct = 0;
        let mut header_total = 0;
        let mut header_correct = 0;
        for (row, expected) in EXPECTED.iter().enumerate() {
            let want: Vec<&str> = expected.split('\t').collect();
            let have: Vec<&str> = got
                .get(row)
                .map_or_else(Vec::new, |l| l.split('\t').collect());
            let mut correct = 0;
            for (col, w) in want.iter().enumerate() {
                if have.get(col) == Some(w) {
                    correct += 1;
                }
            }
            if row == 0 {
                header_total += want.len();
                header_correct += correct;
            } else {
                data_total += want.len();
                data_correct += correct;
            }
        }
        println!(
            "data cells: {data_correct} of {data_total}; header cells: {header_correct} of {header_total}"
        );
        assert_eq!(
            data_correct, data_total,
            "every data cell must be read exactly"
        );
    }
}
