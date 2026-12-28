//! The server's answer: what of a recording is on its disk.

use super::byte_range::ByteRange;
use super::encode_error::EncodeError;
use super::lengths::{BYTE_RANGE_LEN, RECORDING_STATE_HEADER_LEN};
use super::recording_id::{RecordingId, RecordingNumber};
use super::recording_status::RecordingStatus;

/// What of a recording is on the server's disk, borrowed from the buffer it was read from. Only
/// this makes bytes safe: an ACK says they were received.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordingState<'a> {
    /// The recording's short name in the session.
    pub number: RecordingNumber,
    /// Its name for good.
    pub id: RecordingId,
    /// Random at each start of the server: another one tells the box that the server restarted,
    /// so that what it had acknowledged may be lost.
    pub run_id: u64,
    /// Whether the server takes it, and has it whole.
    pub status: RecordingStatus,
    /// Every byte before this offset is on disk.
    pub contiguous_bytes: u64,
    /// What is on disk beyond, as much as fits.
    pub ranges: ByteRanges<'a>,
}

impl<'a> RecordingState<'a> {
    /// The state of a recording with nothing on disk past its contiguous bytes. Add ranges with
    /// [`with_ranges`](Self::with_ranges).
    #[must_use]
    pub const fn new(
        number: RecordingNumber,
        id: RecordingId,
        run_id: u64,
        status: RecordingStatus,
        contiguous_bytes: u64,
    ) -> Self {
        Self {
            number,
            id,
            run_id,
            status,
            contiguous_bytes,
            ranges: ByteRanges { bytes: &[] },
        }
    }

    /// The same state with `ranges`, written into `out`.
    ///
    /// # Errors
    /// `out` too small, or [`EncodeError::BadRanges`]: ranges empty, out of order, or touching
    /// the one before or the contiguous bytes (they would be one run). At most
    /// [`MAX_STATE_RANGES`](super::MAX_STATE_RANGES) fit a datagram, checked when it is encoded.
    pub fn with_ranges(self, ranges: &[ByteRange], out: &'a mut [u8]) -> Result<Self, EncodeError> {
        let needed = ranges.len() * BYTE_RANGE_LEN;
        let out = out
            .get_mut(..needed)
            .ok_or(EncodeError::BufferTooSmall { needed })?;
        for (slot, range) in out.chunks_exact_mut(BYTE_RANGE_LEN).zip(ranges) {
            let (start, end) = slot.split_at_mut(BYTE_RANGE_LEN / 2);
            start.copy_from_slice(&range.start.to_be_bytes());
            end.copy_from_slice(&range.end.to_be_bytes());
        }
        let ranges = ByteRanges::parse(out, self.contiguous_bytes).ok_or(EncodeError::BadRanges)?;
        Ok(Self { ranges, ..self })
    }

    /// Length of its encoding, in bytes.
    pub(crate) const fn encoded_len(&self) -> usize {
        RECORDING_STATE_HEADER_LEN + self.ranges.bytes.len()
    }
}

/// The ranges of a [`RecordingState`] as they are on the wire: in order, none empty, none
/// touching another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ByteRanges<'a> {
    bytes: &'a [u8],
}

impl<'a> ByteRanges<'a> {
    /// Wraps the bytes after a state's fixed fields; `None` unless they are whole ranges that
    /// keep the rules above, the first one past `contiguous_bytes`.
    pub(crate) fn parse(bytes: &'a [u8], contiguous_bytes: u64) -> Option<Self> {
        if !bytes.len().is_multiple_of(BYTE_RANGE_LEN) {
            return None;
        }
        let ranges = Self { bytes };
        let mut known_end = contiguous_bytes;
        for range in ranges.iter() {
            if range.start <= known_end || range.end <= range.start {
                return None;
            }
            known_end = range.end;
        }
        Some(ranges)
    }

    /// The ranges, in order.
    pub fn iter(&self) -> impl Iterator<Item = ByteRange> + 'a {
        self.bytes.chunks_exact(BYTE_RANGE_LEN).filter_map(|pair| {
            let (start, end) = pair.split_at(BYTE_RANGE_LEN / 2);
            Some(ByteRange {
                start: u64::from_be_bytes(start.try_into().ok()?),
                end: u64::from_be_bytes(end.try_into().ok()?),
            })
        })
    }

    /// How many ranges there are.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.bytes.len() / BYTE_RANGE_LEN
    }

    /// `true` when there is none.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// The ranges as they are on the wire.
    pub(crate) const fn bytes(&self) -> &'a [u8] {
        self.bytes
    }
}
