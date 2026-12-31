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

    /// The id written as 32 hexadecimal digits; `None` for anything else.
    #[must_use]
    pub fn from_hex(text: &str) -> Option<Self> {
        let digits = text.as_bytes();
        if digits.len() != 2 * Self::LEN {
            return None;
        }
        let mut bytes = [0; Self::LEN];
        for (byte, pair) in bytes.iter_mut().zip(digits.chunks_exact(2)) {
            let (high, low) = (hex_value(*pair.first()?)?, hex_value(*pair.get(1)?)?);
            *byte = high << 4 | low;
        }
        Some(Self(bytes))
    }

    /// Its bytes, as on the wire.
    #[must_use]
    pub const fn bytes(&self) -> &[u8; Self::LEN] {
        &self.0
    }
}

const fn hex_value(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        b'A'..=b'F' => Some(digit - b'A' + 10),
        _ => None,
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
