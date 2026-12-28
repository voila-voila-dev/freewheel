//! How long each picture took.

use std::time::Duration;

/// Time per picture, to read as a median, a 99th percentile and a worst case.
#[derive(Debug, Clone, Default)]
pub struct Timings(Vec<Duration>);

impl Timings {
    /// Adds one picture's time.
    pub fn push(&mut self, time: Duration) {
        self.0.push(time);
    }

    /// The time under which `percent` of the pictures took, in milliseconds (0 without any).
    #[must_use]
    pub fn percentile_ms(&self, percent: usize) -> f64 {
        let mut sorted = self.0.clone();
        sorted.sort_unstable();
        let last = sorted.len().saturating_sub(1);
        sorted
            .get(last * percent.min(100) / 100)
            .map_or(0.0, |time| time.as_secs_f64() * 1000.0)
    }

    /// All of them together.
    #[must_use]
    pub fn total(&self) -> Duration {
        self.0.iter().sum()
    }
}
