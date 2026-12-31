//! A recording's length as a small file: what stays of a copy that moved, and what the archive leaves beside one
//! that may go.
//!
//! Magic, length, then a checksum of both; 64-bit big-endian words.

use super::checksum::{WORD_LEN, checked_body, with_checksum, word};

/// `FWRLEN`, then the format's version.
const MAGIC: u64 = u64::from_be_bytes(*b"FWRLEN\x00\x01");

/// The file that says `bytes`.
#[must_use]
pub fn encode_length(bytes: u64) -> Vec<u8> {
    let mut body = Vec::with_capacity(3 * WORD_LEN);
    body.extend(MAGIC.to_be_bytes());
    body.extend(bytes.to_be_bytes());
    with_checksum(body)
}

/// Reads it; `None` if it is damaged in any way.
#[must_use]
pub fn decode_length(file: &[u8]) -> Option<u64> {
    let (magic, bytes) = checked_body(file)?.split_at_checked(WORD_LEN)?;
    if word(magic)? != MAGIC {
        return None;
    }
    word(bytes)
}
