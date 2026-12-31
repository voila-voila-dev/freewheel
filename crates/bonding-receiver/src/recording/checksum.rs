//! What tells that a small file of ours is damaged: 64-bit big-endian words, the last one a checksum.

/// Length of a word, in bytes.
pub(crate) const WORD_LEN: usize = 8;
const FNV_OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01B3;

/// `body` with its checksum after it.
pub(crate) fn with_checksum(mut body: Vec<u8>) -> Vec<u8> {
    body.extend(checksum(&body).to_be_bytes());
    body
}

/// What comes before the checksum; `None` if it does not match.
pub(crate) fn checked_body(bytes: &[u8]) -> Option<&[u8]> {
    let (body, stored) = bytes.split_at_checked(bytes.len().checked_sub(WORD_LEN)?)?;
    (word(stored)? == checksum(body)).then_some(body)
}

/// A word; `None` if `bytes` is not one.
pub(crate) fn word(bytes: &[u8]) -> Option<u64> {
    Some(u64::from_be_bytes(bytes.try_into().ok()?))
}

/// FNV-1a: finds a torn or rotten file, not a forged one (the server's own disk is trusted).
fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(FNV_OFFSET_BASIS, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(FNV_PRIME)
    })
}
