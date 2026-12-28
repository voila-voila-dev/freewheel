//! How many pictures a second.

use crate::json::{Fields, Json, JsonError};

/// Sound samples in a second, per channel.
pub const SAMPLES_PER_SECOND: u64 = 48_000;
const MICROSECONDS_PER_SECOND: u64 = 1_000_000;

/// Pictures the studio makes in a second, the same for all its outputs. Each goes with a whole number
/// of sound samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureRate {
    /// 25 pictures a second.
    P25,
    /// 30 pictures a second.
    P30,
    /// 50 pictures a second.
    P50,
    /// 60 pictures a second.
    P60,
}

impl PictureRate {
    /// Every rate.
    pub const ALL: [Self; 4] = [Self::P25, Self::P30, Self::P50, Self::P60];

    /// Pictures in a second.
    #[must_use]
    pub const fn per_second(self) -> u64 {
        match self {
            Self::P25 => 25,
            Self::P30 => 30,
            Self::P50 => 50,
            Self::P60 => 60,
        }
    }

    /// Sound samples that go with each picture, per channel.
    #[must_use]
    pub const fn samples_per_picture(self) -> u64 {
        SAMPLES_PER_SECOND / self.per_second()
    }

    /// When picture `number` is due after picture 0, in microseconds, rounded down.
    #[must_use]
    pub const fn time_us(self, number: u64) -> u64 {
        let rate = self.per_second();
        number / rate * MICROSECONDS_PER_SECOND + number % rate * MICROSECONDS_PER_SECOND / rate
    }

    /// Pictures in a duration, to the nearest.
    #[must_use]
    pub const fn pictures_in(self, duration_us: u64) -> u64 {
        duration_us
            .saturating_mul(self.per_second())
            .saturating_add(MICROSECONDS_PER_SECOND / 2)
            / MICROSECONDS_PER_SECOND
    }

    pub(super) fn read(fields: &mut Fields) -> Result<Self, JsonError> {
        let number = fields.whole("picturesPerSecond", 0, u32::MAX)?;
        Self::ALL
            .into_iter()
            .find(|rate| rate.per_second() == u64::from(number))
            .ok_or_else(|| fields.error("picturesPerSecond", "must be 25, 30, 50 or 60"))
    }

    pub(super) fn to_json(self) -> Json {
        Json::Number(match self {
            Self::P25 => 25.0,
            Self::P30 => 30.0,
            Self::P50 => 50.0,
            Self::P60 => 60.0,
        })
    }
}
