//! Damages a stream the way a bad network, or somebody hostile, would.

/// Deterministic damage: the same seed damages the same stream the same way.
#[derive(Debug, Clone)]
pub struct Damage {
    state: u64,
}

/// One access unit in this many is damaged.
const DAMAGED_ONE_IN: u64 = 4;
/// Most bits flipped in one unit.
const MOST_FLIPS: u64 = 16;

impl Damage {
    /// Damage number `seed`.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// The next number of the sequence (`SplitMix64`).
    const fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    /// A position under `length` (0 when it is empty).
    fn position(&mut self, length: usize) -> usize {
        usize::try_from(self.next() % (length.max(1) as u64)).unwrap_or(0)
    }

    /// What arrives of `access_unit`: most of the time all of it; otherwise it is lost, cut, has a
    /// hole, has bits flipped, or comes twice.
    #[must_use]
    pub fn apply(&mut self, access_unit: &[u8]) -> Vec<u8> {
        let mut unit = access_unit.to_vec();
        if !self.next().is_multiple_of(DAMAGED_ONE_IN) {
            return unit;
        }
        match self.next() % 5 {
            0 => unit.clear(),
            1 => {
                let end = self.position(unit.len());
                unit.truncate(end);
            }
            2 => {
                let start = self.position(unit.len());
                let end = start + self.position(unit.len() - start);
                unit.drain(start..end);
            }
            3 => {
                for _ in 0..=self.next() % MOST_FLIPS {
                    let at = self.position(unit.len());
                    let bit = self.next() % 8;
                    if let Some(byte) = unit.get_mut(at) {
                        *byte ^= 1 << bit;
                    }
                }
            }
            _ => unit.extend_from_slice(access_unit),
        }
        unit
    }
}
