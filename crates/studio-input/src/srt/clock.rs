//! The library's time.

use std::time::Instant;

/// Counts from the listener's beginning, as the library does.
#[derive(Debug, Clone, Copy)]
pub(super) struct Clock {
    began: Instant,
}

impl Clock {
    pub(super) const fn new(began: Instant) -> Self {
        Self { began }
    }

    pub(super) fn at(self, now: Instant) -> broadcast_core::stage::Instant {
        broadcast_core::stage::Instant::after_epoch(now.saturating_duration_since(self.began))
    }

    /// The minute it is: a caller has one to two of them to answer.
    pub(super) fn minute(self, now: Instant) -> u32 {
        let minutes = now.saturating_duration_since(self.began).as_secs() / 60;
        u32::try_from(minutes).unwrap_or(u32::MAX)
    }
}
