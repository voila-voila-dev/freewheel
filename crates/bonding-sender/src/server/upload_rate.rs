//! How fast recordings reach the server's disk.

use std::collections::VecDeque;
use std::time::Duration;

/// The rate is over the last this long: the server says what is safe every few seconds only.
pub const RATE_WINDOW: Duration = Duration::from_secs(30);

const BITS_PER_BYTE: u128 = 8;
const MILLISECONDS_PER_SECOND: u128 = 1_000;

/// Samples of a count of bytes that only grows, over [`RATE_WINDOW`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UploadRate {
    samples: VecDeque<(Duration, u64)>,
}

impl UploadRate {
    /// `bytes` had arrived at `now`; returns the rate, in bit/s.
    pub fn sample(&mut self, now: Duration, bytes: u64) -> u64 {
        self.samples.push_back((now, bytes));
        while self
            .samples
            .get(1)
            .is_some_and(|(at, _)| now.saturating_sub(*at) >= RATE_WINDOW)
        {
            self.samples.pop_front();
        }
        let Some((since, before)) = self.samples.front() else {
            return 0;
        };
        let bits = u128::from(bytes.saturating_sub(*before)) * BITS_PER_BYTE;
        (bits * MILLISECONDS_PER_SECOND)
            .checked_div(now.saturating_sub(*since).as_millis())
            .and_then(|rate| u64::try_from(rate).ok())
            .unwrap_or(0)
    }
}
