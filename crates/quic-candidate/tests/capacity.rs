//! The capacity report from noq's path stats.

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use quic_candidate::capacity::{PathCapacity, bits_per_second, capacity_report};

#[test]
fn estimate_wins_over_window() {
    let path = PathCapacity {
        bandwidth_estimate_bps: Some(3_000_000),
        congestion_window_bytes: 1,
        round_trip: Duration::from_millis(50),
    };
    assert_eq!(path.capacity_bps(), 3_000_000);
}

#[test]
fn window_per_round_trip_without_estimate() {
    let path = PathCapacity {
        bandwidth_estimate_bps: None,
        congestion_window_bytes: 50_000,
        round_trip: Duration::from_millis(100),
    };
    assert_eq!(path.capacity_bps(), 4_000_000);
}

#[test]
fn report_sums_the_paths() {
    let path = |bps| PathCapacity {
        bandwidth_estimate_bps: Some(bps),
        congestion_window_bytes: 0,
        round_trip: Duration::ZERO,
    };
    let report = capacity_report(&[path(1_000_000), path(2_000_000)], 500, 7);
    assert_eq!(report.capacity_bps, 3_000_000);
    assert_eq!(report.sent_bps, 500);
    assert_eq!(report.dropped_bps, 7);
    assert_eq!(report.overflow_bps, 0);
    assert_eq!(report.usable_links, 2);
}

#[test]
fn bits_per_second_over_an_interval() {
    assert_eq!(
        bits_per_second(12_500, Duration::from_millis(100)),
        1_000_000
    );
}
