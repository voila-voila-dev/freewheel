//! The checksum of MPEG-TS tables.

/// ISO/IEC 13818-1, annex A: x^32 + x^26 + x^23 + ..., most significant bit first.
const POLYNOMIAL: u32 = 0x04C1_1DB7;

/// The CRC-32 of a table; 0 over a table that ends with its own checksum. Tables are short and
/// rare (a few a second): bit by bit is enough.
pub(super) fn crc32(bytes: &[u8]) -> u32 {
    bytes.iter().fold(u32::MAX, |crc, byte| {
        (0..8).fold(crc ^ (u32::from(*byte) << 24), |crc, _| {
            let shifted = crc << 1;
            if crc >> 31 == 1 {
                shifted ^ POLYNOMIAL
            } else {
                shifted
            }
        })
    })
}
