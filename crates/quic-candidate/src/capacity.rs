//! The capacity report for the encoder (`bitrate_control::CapacityReport`), from noq's
//! per-path stats, so `lab-encoder` adapts as it does with our transport.

use std::time::Duration;

use bitrate_control::CapacityReport;

/// What noq says about one live path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PathCapacity {
    /// noq's bandwidth estimate, in bit/s, when its congestion controller gives one.
    pub bandwidth_estimate_bps: Option<u64>,
    /// Congestion window, in bytes.
    pub congestion_window_bytes: u64,
    /// Smoothed round-trip time.
    pub round_trip: Duration,
}

impl PathCapacity {
    /// What the path carries: noq's estimate, or a window per round trip.
    #[must_use]
    pub fn capacity_bps(&self) -> u64 {
        if let Some(estimate) = self.bandwidth_estimate_bps {
            return estimate;
        }
        let round_trip_us = self.round_trip.as_micros().max(1);
        let bps = u128::from(self.congestion_window_bytes) * 8 * 1_000_000 / round_trip_us;
        u64::try_from(bps).unwrap_or(u64::MAX)
    }
}

/// The report over the live paths, with what was sent and dropped in the last interval.
#[must_use]
pub fn capacity_report(paths: &[PathCapacity], sent_bps: u64, dropped_bps: u64) -> CapacityReport {
    CapacityReport {
        capacity_bps: paths.iter().map(PathCapacity::capacity_bps).sum(),
        sent_bps,
        overflow_bps: 0,
        dropped_bps,
        usable_links: u8::try_from(paths.len()).unwrap_or(u8::MAX),
    }
}

/// Bits per second from bytes counted over `interval`.
#[must_use]
pub fn bits_per_second(bytes: u64, interval: Duration) -> u64 {
    let micros = interval.as_micros().max(1);
    u64::try_from(u128::from(bytes) * 8 * 1_000_000 / micros).unwrap_or(u64::MAX)
}
