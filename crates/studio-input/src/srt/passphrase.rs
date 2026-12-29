//! What a caller must know to be let in.

use core::fmt;

/// What SRT accepts.
const LENGTHS: core::ops::RangeInclusive<usize> = 10..=79;

/// What a caller must know to be let in; it also encrypts the stream. Never shown, not even while
/// debugging.
#[derive(Clone, PartialEq, Eq)]
pub struct Passphrase(String);

impl Passphrase {
    /// `None` unless it has 10 to 79 bytes, as SRT asks.
    #[must_use]
    pub fn new(passphrase: &str) -> Option<Self> {
        LENGTHS
            .contains(&passphrase.len())
            .then(|| Self(passphrase.to_owned()))
    }

    pub(super) fn bytes(&self) -> Vec<u8> {
        self.0.as_bytes().to_vec()
    }
}

impl fmt::Debug for Passphrase {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("(hidden passphrase)")
    }
}
