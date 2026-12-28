//! Colours, from red, green and blue to what video holds.

/// Luma and the two chroma samples of a colour whose parts go from 0 to 1: BT.709, limited range, as
/// every HD stream.
#[must_use]
pub fn yuv([red, green, blue]: [f32; 3]) -> [u8; 3] {
    let luma = 0.2126 * red + 0.7152 * green + 0.0722 * blue;
    let blue_difference = (blue - luma) / 1.8556;
    let red_difference = (red - luma) / 1.5748;
    [
        to_byte(16.0 + 219.0 * luma),
        to_byte(128.0 + 224.0 * blue_difference),
        to_byte(128.0 + 224.0 * red_difference),
    ]
}

/// The nearest byte.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped
#[must_use]
pub fn to_byte(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

/// Red, green and blue of a sample, for people to see.
#[must_use]
pub fn rgb([luma, cb, cr]: [u8; 3]) -> [u8; 3] {
    let luma = (f32::from(luma) - 16.0) / 219.0;
    let blue_difference = (f32::from(cb) - 128.0) / 224.0 * 1.8556;
    let red_difference = (f32::from(cr) - 128.0) / 224.0 * 1.5748;
    let (red, blue) = (luma + red_difference, luma + blue_difference);
    let green = (luma - 0.2126 * red - 0.0722 * blue) / 0.7152;
    [red, green, blue].map(|part| to_byte(part * 255.0))
}
