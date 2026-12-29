//! Which pictures need no other to be decoded.

use crate::mpeg_ts::StreamKind;

const START_CODE: [u8; 3] = [0, 0, 1];
/// The slice of a keyframe (ITU-T H.264, table 7-1).
const H264_IDR: u8 = 5;
/// The slices of the pictures a decoder can start at (ITU-T H.265, table 7-1).
const H265_RANDOM_ACCESS: core::ops::RangeInclusive<u8> = 16..=21;

/// A decoder can start at this picture, in Annex B.
pub(super) fn is_keyframe(kind: StreamKind, unit: &[u8]) -> bool {
    unit.windows(START_CODE.len() + 1).any(|bytes| {
        let [start @ .., header] = bytes else {
            return false;
        };
        start == START_CODE
            && match kind {
                StreamKind::H264 => header & 0x1F == H264_IDR,
                StreamKind::H265 => H265_RANDOM_ACCESS.contains(&(header >> 1 & 0x3F)),
                StreamKind::Aac => false,
            }
    })
}
