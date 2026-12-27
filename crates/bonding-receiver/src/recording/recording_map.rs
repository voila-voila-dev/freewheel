//! The map of a copy as it is on disk: which bytes are safe.
//!
//! Magic, number of runs, the runs (start and end offsets), then a checksum of it all; 64-bit
//! big-endian words.

use bonding_protocol::freewheel::ByteRange;

use super::held_ranges::HeldRanges;

/// `FWRMAP`, then the format's version.
const MAGIC: u64 = u64::from_be_bytes(*b"FWRMAP\x00\x01");
const WORD_LEN: usize = 8;
/// Magic, count and checksum.
const FIXED_WORDS: usize = 3;
const FNV_OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01B3;

/// The map that says `held` is safe.
#[must_use]
pub fn encode_map(held: &HeldRanges) -> Vec<u8> {
    let runs = held.runs();
    let mut out = Vec::with_capacity((FIXED_WORDS + 2 * runs.len()) * WORD_LEN);
    out.extend(MAGIC.to_be_bytes());
    out.extend((runs.len() as u64).to_be_bytes());
    for run in runs {
        out.extend(run.start.to_be_bytes());
        out.extend(run.end.to_be_bytes());
    }
    out.extend(checksum(&out).to_be_bytes());
    out
}

/// Reads a map; `None` if it is damaged in any way: a cut, a changed byte, runs that are empty,
/// out of order or touching.
#[must_use]
pub fn decode_map(bytes: &[u8]) -> Option<HeldRanges> {
    let (body, stored) = bytes.split_at_checked(bytes.len().checked_sub(WORD_LEN)?)?;
    if word(stored)? != checksum(body) {
        return None;
    }
    let mut words = body.chunks(WORD_LEN).map(word);
    if words.next()?? != MAGIC {
        return None;
    }
    let count = usize::try_from(words.next()??).ok()?;
    if body.len() != (FIXED_WORDS - 1 + count.checked_mul(2)?).checked_mul(WORD_LEN)? {
        return None;
    }
    let mut held = HeldRanges::default();
    while let Some(start) = words.next() {
        let run = ByteRange {
            start: start?,
            end: words.next()??,
        };
        if run.end <= run.start || (!held.is_empty() && run.start <= held.end()) {
            return None;
        }
        held.insert(run);
    }
    Some(held)
}

fn word(bytes: &[u8]) -> Option<u64> {
    Some(u64::from_be_bytes(bytes.try_into().ok()?))
}

/// FNV-1a: finds a torn or rotten map, not a forged one (the server's own disk is trusted).
fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(FNV_OFFSET_BASIS, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(FNV_PRIME)
    })
}
