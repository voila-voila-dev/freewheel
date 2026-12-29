//! What nobody outside can guess.

use core::fmt;
use std::fs::File;
use std::io::{self, Read};

const RANDOMNESS_PATH: &str = "/dev/urandom";

/// Random bytes nobody else knows: a caller proves with them that it is at the address it says, and
/// new keys come from them.
#[derive(Clone)]
pub struct Secret(pub(super) [u8; 32]);

impl Secret {
    /// These bytes, for a test that must run the same way twice.
    #[must_use]
    pub const fn known(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// New ones, from the system.
    ///
    /// # Errors
    /// When the system gives none.
    pub fn random() -> io::Result<Self> {
        let mut bytes = [0; 32];
        File::open(RANDOMNESS_PATH)?.read_exact(&mut bytes)?;
        Ok(Self(bytes))
    }

    /// Its first half, as a number.
    pub(super) fn number(&self) -> u128 {
        let mut half = [0; 16];
        half.iter_mut()
            .zip(self.0)
            .for_each(|(to, from)| *to = from);
        u128::from_be_bytes(half)
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("(hidden secret)")
    }
}
