//! A time in the stream.

/// Ticks per second.
const CLOCK_HZ: i64 = 90_000;
/// Timestamps have 33 bits: they start again from 0 after 26.5 hours.
const WRAP_TICKS: i64 = 1 << 33;

/// A time on the sender's clock, in ticks of 1/90000 s, modulo 2^33.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timestamp(u64);

impl Timestamp {
    /// From its ticks; only the 33 low bits count.
    #[must_use]
    pub const fn from_ticks(ticks: u64) -> Self {
        Self(ticks % WRAP_TICKS.unsigned_abs())
    }

    /// Its ticks.
    #[must_use]
    pub const fn ticks(self) -> u64 {
        self.0
    }

    /// How long after `earlier` it is, in microseconds, negative if before: the shortest way round
    /// the clock, so right across the wrap for times less than 13 hours apart.
    #[must_use]
    pub const fn microseconds_since(self, earlier: Self) -> i64 {
        let ahead = (self.0.cast_signed() - earlier.0.cast_signed()).rem_euclid(WRAP_TICKS);
        let ticks = if ahead >= WRAP_TICKS / 2 {
            ahead - WRAP_TICKS
        } else {
            ahead
        };
        ticks * 1_000_000 / CLOCK_HZ
    }

    /// Reads the five bytes of a timestamp; `None` if a marker bit is missing.
    pub(super) fn read(bytes: &[u8]) -> Option<Self> {
        let [first, second, third, fourth, fifth, ..] = *bytes else {
            return None;
        };
        if first & 1 == 0 || third & 1 == 0 || fifth & 1 == 0 {
            return None;
        }
        Some(Self(
            u64::from(first >> 1 & 0x07) << 30
                | u64::from(second) << 22
                | u64::from(third >> 1) << 15
                | u64::from(fourth) << 7
                | u64::from(fifth >> 1),
        ))
    }
}
