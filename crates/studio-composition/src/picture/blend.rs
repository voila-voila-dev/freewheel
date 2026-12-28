//! One plane over another.

/// `over` at `opacity` / 255 on `under`, rounded.
const fn blend(under: u8, over: u8, opacity: u8) -> u8 {
    let sum = over as u16 * opacity as u16 + under as u16 * (255 - opacity) as u16 + 128;
    // Exact division by 255 of a 16-bit product.
    ((sum + (sum >> 8)) >> 8).to_le_bytes()[0]
}

/// Lays `over` on `under`, each sample with its own opacity.
pub fn blend_each(under: &mut [u8], over: &[u8], opacities: &[u8]) {
    for ((under, over), opacity) in under.iter_mut().zip(over).zip(opacities) {
        *under = blend(*under, *over, *opacity);
    }
}

/// Lays `over` on `under`, all with the same opacity.
pub fn blend_all(under: &mut [u8], over: &[u8], opacity: u8) {
    for (under, over) in under.iter_mut().zip(over) {
        *under = blend(*under, *over, opacity);
    }
}
