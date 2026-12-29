//! Decodes attached PNG pictures for the PDF sheet (T13 follow-up). Pictures are coach-supplied
//! files, so every size is checked before anything is allocated. Only PNG is accepted.

use std::io::{Cursor, Write};

use flate2::Compression;
use flate2::write::ZlibEncoder;

use crate::error::{CoreError, CoreResult};

/// Largest side accepted for a picture drawn on a sheet, in pixels.
pub const MAX_SIDE_PX: u32 = 6_000;
/// Largest pixel count accepted, which bounds the decoded buffer to about 96 MB of RGBA.
pub const MAX_PIXELS: u64 = 24_000_000;

/// An 8-bit picture split into colour and opacity, ready for a PDF image object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RasterImage {
    pub width: u32,
    pub height: u32,
    /// Row-major RGB, three bytes per pixel.
    pub rgb: Vec<u8>,
    /// Row-major opacity, one byte per pixel, present only when the picture has transparency.
    pub alpha: Option<Vec<u8>>,
}

fn invalid(reason: &str) -> CoreError {
    CoreError::Validation {
        field: "image",
        reason: reason.into(),
    }
}

/// Decodes a PNG into 8-bit RGB, with opacity kept apart when present. Palette, low bit depth,
/// 16-bit and transparency chunks are normalised by the decoder; anything else is refused.
pub fn decode_png(bytes: &[u8]) -> CoreResult<RasterImage> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder
        .read_info()
        .map_err(|_| invalid("the picture is not a readable PNG"))?;
    let (width, height) = reader.info().size();
    if width == 0 || height == 0 || width > MAX_SIDE_PX || height > MAX_SIDE_PX {
        return Err(invalid("the picture is too large for a sheet"));
    }
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(invalid("the picture is too large for a sheet"));
    }
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| invalid("the picture is too large for a sheet"))?;
    let mut buf = vec![0_u8; size];
    let frame = reader
        .next_frame(&mut buf)
        .map_err(|_| invalid("the picture could not be decoded"))?;
    let color = frame.color_type;
    let pixels = (width as usize) * (height as usize);
    let data = &buf[..frame.buffer_size()];
    let (rgb, alpha) = match color {
        png::ColorType::Rgb => (data.to_vec(), None),
        png::ColorType::Rgba => {
            let mut rgb = Vec::with_capacity(pixels * 3);
            let mut alpha = Vec::with_capacity(pixels);
            let (pixels4, _) = data.as_chunks::<4>();
            for px in pixels4 {
                rgb.extend_from_slice(&px[..3]);
                alpha.push(px[3]);
            }
            (rgb, Some(alpha))
        }
        png::ColorType::Grayscale => {
            let rgb = data.iter().flat_map(|&g| [g, g, g]).collect();
            (rgb, None)
        }
        png::ColorType::GrayscaleAlpha => {
            let mut rgb = Vec::with_capacity(pixels * 3);
            let mut alpha = Vec::with_capacity(pixels);
            let (pixels2, _) = data.as_chunks::<2>();
            for px in pixels2 {
                rgb.extend_from_slice(&[px[0], px[0], px[0]]);
                alpha.push(px[1]);
            }
            (rgb, Some(alpha))
        }
        png::ColorType::Indexed => return Err(invalid("the picture could not be decoded")),
    };
    if rgb.len() != pixels * 3 {
        return Err(invalid("the picture could not be decoded"));
    }
    Ok(RasterImage {
        width,
        height,
        rgb,
        alpha,
    })
}

/// zlib-compresses bytes for a PDF `FlateDecode` stream.
pub fn zlib(data: &[u8]) -> CoreResult<Vec<u8>> {
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
    enc.write_all(data).map_err(|_| CoreError::Unavailable)?;
    enc.finish().map_err(|_| CoreError::Unavailable)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 2×1 RGBA PNG: one opaque red pixel and one half-transparent blue pixel.
    fn sample_png() -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, 2, 1);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().expect("header");
            w.write_image_data(&[255, 0, 0, 255, 0, 0, 255, 128])
                .expect("data");
        }
        out
    }

    #[test]
    fn splits_colour_and_opacity() {
        let img = decode_png(&sample_png()).expect("decodes");
        assert_eq!((img.width, img.height), (2, 1));
        assert_eq!(img.rgb, vec![255, 0, 0, 0, 0, 255]);
        assert_eq!(img.alpha, Some(vec![255, 128]));
    }

    #[test]
    fn refuses_bytes_that_are_not_png() {
        assert!(decode_png(b"GIF89a not a png").is_err());
        assert!(decode_png(&[]).is_err());
    }

    #[test]
    fn refuses_oversized_headers_before_decoding() {
        // Header only: a 6001 × 1 PNG has a valid signature and IHDR but no image data.
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, MAX_SIDE_PX + 1, 1);
            enc.set_color(png::ColorType::Grayscale);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().expect("header");
            w.write_image_data(&vec![0_u8; (MAX_SIDE_PX + 1) as usize])
                .expect("data");
        }
        assert!(decode_png(&out).is_err());
    }
}
