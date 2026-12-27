//! What names a recording: for good, and within a session.

use core::fmt;

/// A recording's name for good: 128 random bits the box draws when it first sees the file, the
/// same across restarts of either side. As text (files, logs), 32 hexadecimal digits.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct RecordingId([u8; RecordingId::LEN]);

impl RecordingId {
    /// Its length on the wire, in bytes.
    pub const LEN: usize = 16;

    /// The id made of `bytes`.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; Self::LEN]) -> Self {
        Self(bytes)
    }

    /// Its bytes, as on the wire.
    #[must_use]
    pub const fn bytes(&self) -> &[u8; Self::LEN] {
        &self.0
    }
}

impl fmt::Display for RecordingId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .iter()
            .try_for_each(|byte| write!(formatter, "{byte:02x}"))
    }
}

impl fmt::Debug for RecordingId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "RecordingId({self})")
    }
}

/// The box's short name for a recording within one session, given by its
/// [`RecordingOpen`](super::RecordingOpen). Never reused in the session for another recording: a
/// late copy of a chunk cannot land in the wrong one.
pub type RecordingNumber = u16;
