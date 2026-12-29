//! What comes out of the encoder.

/// One encoded picture, or one piece of encoded sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Encoded<'a> {
    /// Which of the two.
    pub kind: EncodedKind,
    /// When to decode it, in microseconds since the stream began. Never goes back.
    pub decoded_at_us: u64,
    /// Its bytes: H.264 with start codes (Annex B), or one raw AAC-LC frame.
    pub bytes: &'a [u8],
}

/// A picture or a sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodedKind {
    /// A picture.
    Picture {
        /// When to show it, in microseconds since the stream began: at the earliest when it is decoded.
        shown_at_us: u64,
        /// Can be decoded without those before it.
        keyframe: bool,
    },
    /// A sound, played as soon as it is decoded.
    Sound,
}
