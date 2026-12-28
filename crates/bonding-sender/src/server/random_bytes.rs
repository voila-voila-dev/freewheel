//! The system's randomness.

use std::fs::File;
use std::io::{self, Read};

const RANDOMNESS_PATH: &str = "/dev/urandom";

/// `LEN` random bytes.
///
/// # Errors
/// No randomness available.
pub(crate) fn random_bytes<const LEN: usize>() -> io::Result<[u8; LEN]> {
    let mut bytes = [0; LEN];
    File::open(RANDOMNESS_PATH)?.read_exact(&mut bytes)?;
    Ok(bytes)
}
