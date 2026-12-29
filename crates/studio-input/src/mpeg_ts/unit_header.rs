//! The header before each picture or sound (the PES header).

use super::Timestamp;

const START: [u8; 3] = [0, 0, 1];
/// Start, stream id, length, two bytes of flags, length of the optional fields.
const FIXED_BYTES: usize = 9;
/// The first packet of a unit holds at least this much: the longest header we use.
pub(super) const MAX_HEADER_BYTES: usize = FIXED_BYTES + u8::MAX as usize;

/// What a unit's header says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct UnitHeader {
    pub(super) shown_at: Option<Timestamp>,
    pub(super) decoded_at: Option<Timestamp>,
    /// Bytes before the content.
    pub(super) header_bytes: usize,
    /// Bytes of the whole unit, header included, when it says so (pictures often do not).
    pub(super) total_bytes: Option<usize>,
}

/// What the first bytes of a unit are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HeaderRead {
    Whole(UnitHeader),
    /// More bytes are needed.
    TooShort,
    /// It is not a unit's header.
    Wrong,
}

impl UnitHeader {
    pub(super) fn read(bytes: &[u8]) -> HeaderRead {
        let [
            zero,
            zero_again,
            one,
            _,
            long,
            short,
            marker,
            flags,
            optional,
            rest @ ..,
        ] = bytes
        else {
            return HeaderRead::TooShort;
        };
        if [*zero, *zero_again, *one] != START || marker >> 6 != 0b10 {
            return HeaderRead::Wrong;
        }
        let Some(fields) = rest.get(..usize::from(*optional)) else {
            return HeaderRead::TooShort;
        };
        let shown_at = (flags & 0x80 != 0)
            .then(|| Timestamp::read(fields))
            .flatten();
        let decoded_at = (flags & 0xC0 == 0xC0)
            .then(|| fields.get(5..).and_then(Timestamp::read))
            .flatten();
        let length = usize::from(u16::from_be_bytes([*long, *short]));
        HeaderRead::Whole(Self {
            shown_at,
            decoded_at: decoded_at.or(shown_at),
            header_bytes: FIXED_BYTES + fields.len(),
            total_bytes: (length > 0).then_some(START.len() + 3 + length),
        })
    }
}
