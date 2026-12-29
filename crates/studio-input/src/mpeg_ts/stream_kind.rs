//! What a stream carries.

/// The streams the studio reads; a stream of any other kind is left aside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamKind {
    /// Pictures in H.264.
    H264,
    /// Pictures in H.265.
    H265,
    /// Sound in AAC, each frame with its ADTS header.
    Aac,
}

impl StreamKind {
    /// From the type a program's table gives (ISO/IEC 13818-1, table 2-34).
    pub(super) const fn from_stream_type(stream_type: u8) -> Option<Self> {
        match stream_type {
            0x0F => Some(Self::Aac),
            0x1B => Some(Self::H264),
            0x24 => Some(Self::H265),
            _ => None,
        }
    }

    /// It carries pictures.
    #[must_use]
    pub const fn is_picture(self) -> bool {
        matches!(self, Self::H264 | Self::H265)
    }
}
