//! Reads PNG pictures.

use std::io::Cursor;

use png::{ColorType, Decoder, Transformations};

use crate::RgbaImage;

/// The largest width and height, and the largest picture: 64 MB once read.
const LARGEST_SIDE: u32 = 8192;
const MOST_PIXELS: u64 = 16_000_000;

/// The picture in a PNG file, or what is wrong.
pub fn read_png(bytes: &[u8]) -> Result<RgbaImage, String> {
    let said =
        |error: png::DecodingError| format!("is not a PNG picture the studio reads: {error}");
    let mut decoder = Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(Transformations::normalize_to_color8() | Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(said)?;
    let (width, height) = (reader.info().width, reader.info().height);
    if width.max(height) > LARGEST_SIDE || u64::from(width) * u64::from(height) > MOST_PIXELS {
        return Err(format!("is too large: {width} × {height}"));
    }
    let size = reader.output_buffer_size().ok_or("is too large")?;
    let mut samples = vec![0; size];
    let frame = reader.next_frame(&mut samples).map_err(said)?;
    let pixels = match frame.color_type {
        ColorType::Rgba => samples
            .chunks_exact(4)
            .map(|pixel| [pixel[0], pixel[1], pixel[2], pixel[3]])
            .collect(),
        ColorType::GrayscaleAlpha => samples
            .chunks_exact(2)
            .map(|pixel| [pixel[0], pixel[0], pixel[0], pixel[1]])
            .collect(),
        other => return Err(format!("has colours the studio does not read: {other:?}")),
    };
    let pixels_of = |side: u32| usize::try_from(side).unwrap_or(0);
    RgbaImage::new(pixels_of(width), pixels_of(height), pixels)
        .ok_or_else(|| "is damaged".to_owned())
}
