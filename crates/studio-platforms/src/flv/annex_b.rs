//! Cuts H.264 with start codes into NAL units.

/// The end of a start code: two or three zeros come before it.
const START: [u8; 3] = [0, 0, 1];

/// The NAL units of `stream`, without their start codes. What comes before the first one is left out.
pub fn nal_units(stream: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut rest = after_start(stream);
    core::iter::from_fn(move || {
        let current = rest?;
        let next = find_start(current);
        rest = next.and_then(|at| current.get(at + START.len()..));
        let unit = current.get(..next.unwrap_or(current.len()))?;
        // A NAL unit never ends with a zero: those are the start of a longer start code, or padding.
        let length = unit
            .iter()
            .rposition(|byte| *byte != 0)
            .map_or(0, |at| at + 1);
        unit.get(..length)
    })
    .filter(|unit| !unit.is_empty())
}

fn find_start(bytes: &[u8]) -> Option<usize> {
    bytes
        .windows(START.len())
        .position(|window| window == START)
}

fn after_start(bytes: &[u8]) -> Option<&[u8]> {
    bytes.get(find_start(bytes)? + START.len()..)
}
