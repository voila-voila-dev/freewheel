//! A run of consecutive bytes of a recording.

/// Bytes `start` to `end` of a recording, `end` not included.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ByteRange {
    /// Offset of the first byte.
    pub start: u64,
    /// Offset just past the last byte.
    pub end: u64,
}
