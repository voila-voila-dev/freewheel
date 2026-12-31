//! How much comes through each way in.

use studio::Id;

/// What a rate is the mean of.
const OVER_US: u64 = 1_000_000;

/// How much comes through one way in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputRate {
    /// Which.
    pub input: Id,
    /// Bits a second, over the last second.
    pub bps: u64,
}

/// Measures every way in, from the bytes each has given since the beginning.
#[derive(Debug)]
pub struct InputRates {
    rates: Vec<InputRate>,
    /// At the last measure.
    bytes: Vec<u64>,
    measured_us: u64,
}

impl InputRates {
    /// Nothing came yet.
    #[must_use]
    pub fn new(inputs: impl Iterator<Item = Id>) -> Self {
        let rates: Vec<_> = inputs.map(|input| InputRate { input, bps: 0 }).collect();
        Self {
            bytes: vec![0; rates.len()],
            rates,
            measured_us: 0,
        }
    }

    /// The bytes given so far by each, in the same order. Measured once a second.
    pub fn follow(&mut self, now_us: u64, given: impl Iterator<Item = u64>) {
        let over_us = now_us.saturating_sub(self.measured_us);
        if over_us < OVER_US {
            return;
        }
        self.measured_us = now_us;
        for ((rate, before), now) in self.rates.iter_mut().zip(&mut self.bytes).zip(given) {
            rate.bps = now.saturating_sub(*before) * 8 * 1_000_000 / over_us;
            *before = now;
        }
    }

    /// The last measure.
    #[must_use]
    pub fn rates(&self) -> &[InputRate] {
        &self.rates
    }
}
