//! What comes out of the encoder.

/// One picture out of the encoder: not always the last one in, and not in the order they are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncodedPicture {
    /// Bytes written.
    pub bytes: usize,
    /// When to show it, in frames, as given with it.
    pub shown_at: i64,
    /// When to decode it, in frames: before 0 for the first ones when some are shown later than
    /// those that follow.
    pub decoded_at: i64,
    /// Can be decoded without those before it.
    pub keyframe: bool,
}
