//! The two tables that say which stream is what.

use super::StreamKind;

const PROGRAMS_TABLE: u8 = 0;
const STREAMS_TABLE: u8 = 2;
/// Bytes before the entries, in both tables.
const HEADER_BYTES: usize = 8;
const CHECKSUM_BYTES: usize = 4;

/// The table is for now, not for later.
fn is_current(table: &[u8]) -> bool {
    table.get(5).is_some_and(|flags| flags & 1 == 1)
}

fn thirteen_bits(high: u8, low: u8) -> u16 {
    u16::from_be_bytes([high & 0x1F, low])
}

fn twelve_bits(high: u8, low: u8) -> usize {
    usize::from(u16::from_be_bytes([high & 0x0F, low]))
}

/// Where the first program's table is (the PAT). A camera sends one program.
pub(super) fn first_program(table: &[u8]) -> Option<u16> {
    if *table.first()? != PROGRAMS_TABLE || !is_current(table) {
        return None;
    }
    let entries = table.get(HEADER_BYTES..table.len().checked_sub(CHECKSUM_BYTES)?)?;
    entries.chunks_exact(4).find_map(|entry| match *entry {
        // Program 0 is the network's own table.
        [0, 0, _, _] => None,
        [_, _, high, low] => Some(thirteen_bits(high, low)),
        _ => None,
    })
}

/// The streams of a program that we read, in its order (the PMT); `None` if it is not that table.
pub(super) fn streams(table: &[u8]) -> Option<impl Iterator<Item = (u16, StreamKind)>> {
    if *table.first()? != STREAMS_TABLE || !is_current(table) {
        return None;
    }
    let body = table.get(HEADER_BYTES..table.len().checked_sub(CHECKSUM_BYTES)?)?;
    let [_, _, high, low, rest @ ..] = body else {
        return None;
    };
    let mut entries = rest.get(twelve_bits(*high, *low)..)?;
    Some(
        std::iter::from_fn(move || {
            let [stream_type, high, low, more, less, rest @ ..] = entries else {
                return None;
            };
            entries = rest.get(twelve_bits(*more, *less)..).unwrap_or_default();
            Some((
                thirteen_bits(*high, *low),
                StreamKind::from_stream_type(*stream_type),
            ))
        })
        .filter_map(|(stream_id, kind)| Some((stream_id, kind?))),
    )
}
