//! The freewheel sender and receiver together, on a simulated network: joining, carrying
//! SRT both ways, sharing traffic by expected arrival, leaving and taking back a dead link.

mod freewheel_network;

use freewheel_network::{LinkSpec, Network};
use freewheel_noise::Cipher;

const MS: u64 = 1_000;
const S: u64 = 1_000_000;
const MBPS: u64 = 1_000_000;

fn delivered_share(network: &Network) -> f64 {
    f64::from(u32::try_from(network.delivered().len()).unwrap_or(0)) / f64::from(network.sent())
}

#[test]
fn joins_and_carries_srt_both_ways() {
    let mut network = Network::new(&[LinkSpec::new(20 * MS, 10 * MBPS)]);
    network.run(300 * MS, 0);
    assert!(network.usable(0), "the link joined");
    network.run(2 * S, 3 * MBPS);
    network.run(200 * MS, 0);
    let missing: Vec<u32> = (0..network.sent())
        .filter(|number| !network.delivered().contains(number))
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
    network.srt_answer();
    network.run(100 * MS, 0);
    assert_eq!(network.to_caller(), 1);
}

/// M1b's "done when": one opening packet lost, whichever it is and on any link, delays nothing by
/// more than one retry. Every 10 ms of the opening is lost in turn, one way then the other.
#[test]
fn starts_on_time_whichever_opening_packet_is_lost() {
    const SLICE_US: u64 = 10 * MS;
    // One retry (250 ms) and the slowest round trip, with a slice of margin.
    const ON_TIME_US: u64 = 380 * MS;
    for links in 1..=3 {
        for encrypted in [false, true] {
            for (lost_link, uplink) in (0..links).flat_map(|link| [(link, true), (link, false)]) {
                for slice in 0..ON_TIME_US / SLICE_US {
                    let specs: Vec<LinkSpec> = (0..links)
                        .map(|link| LinkSpec::new((30 + 10 * link as u64) * MS, 8 * MBPS))
                        .collect();
                    let mut network = Network::new(&specs);
                    if encrypted {
                        network.enable_encryption(Cipher::ChaCha20Poly1305);
                    }
                    let lose = |network: &mut Network, lost| {
                        if uplink {
                            network.set_uplink_lost(lost_link, lost);
                        } else {
                            network.set_downlink_lost(lost_link, lost);
                        }
                    };
                    network.run(slice * SLICE_US, 0);
                    lose(&mut network, true);
                    network.run(SLICE_US, 0);
                    lose(&mut network, false);
                    network.run(ON_TIME_US - (slice + 1) * SLICE_US, 0);
                    assert!(
                        (0..links).any(|link| network.usable(link)),
                        "{links} links, encrypted {encrypted}, link {lost_link}, \
                         uplink {uplink}, lost from {} ms",
                        slice * 10
                    );
                }
            }
        }
    }
}

#[test]
fn prefers_the_link_that_arrives_first() {
    let mut network = Network::new(&[
        LinkSpec::new(20 * MS, 10 * MBPS),
        LinkSpec::new(100 * MS, 10 * MBPS),
    ]);
    network.run(500 * MS, 0);
    network.run(2 * S, 2 * MBPS);
    network.take_data_counts();
    network.run(3 * S, 2 * MBPS);
    let counts = network.take_data_counts();
    assert!(counts[0] > 9 * counts[1], "{counts:?}");
}

#[test]
fn spreads_a_stream_no_single_link_can_carry() {
    let mut network = Network::new(&[
        LinkSpec::new(30 * MS, 4 * MBPS),
        LinkSpec::new(50 * MS, 4 * MBPS),
    ]);
    network.run(500 * MS, 0);
    network.run(5 * S, 6 * MBPS);
    network.run(300 * MS, 0);
    let counts = network.take_data_counts();
    assert!(
        delivered_share(&network) > 0.98,
        "{}",
        delivered_share(&network)
    );
    assert!(counts.iter().all(|count| *count > 0), "{counts:?}");
}

#[test]
fn leaves_a_dead_link_and_takes_it_back_when_it_returns() {
    let mut network = Network::new(&[
        LinkSpec::new(30 * MS, 3 * MBPS),
        LinkSpec::new(30 * MS, 3 * MBPS),
    ]);
    network.run(500 * MS, 0);
    network.run(3 * S, 4 * MBPS);
    network.set_up(1, false);
    network.run(600 * MS, 2 * MBPS);
    assert!(!network.usable(1), "the dead link stalled");
    network.take_data_counts();
    network.run(2 * S, 2 * MBPS);
    assert_eq!(network.take_data_counts()[1], 0);
    network.set_up(1, true);
    network.run(200 * MS, 4 * MBPS);
    assert!(network.usable(1), "back within 200 ms");
    network.take_data_counts();
    network.run(2 * S, 4 * MBPS);
    let counts = network.take_data_counts();
    assert!(
        counts[1] * 3 > counts[0],
        "the returned link takes its share back: {counts:?}"
    );
}

/// CI 52391266219: the last packets of the stream's first burst lost on one link, which then got
/// nothing for the rest of the ride, 55 s, even once the other could not carry the stream.
#[test]
fn takes_back_a_link_that_lost_the_last_packets_it_was_given() {
    let mut network = Network::new(&[
        LinkSpec::new(20 * MS, 4 * MBPS),
        LinkSpec::new(20 * MS, 8 * MBPS),
    ]);
    network.run(500 * MS, 0);
    // Shorter than a stall: the link is still in use, its window full of packets that are gone.
    network.set_uplink_lost(0, true);
    network.run(150 * MS, 3 * MBPS);
    network.set_uplink_lost(0, false);
    network.run(3 * S, 3 * MBPS);
    assert!(network.usable(0), "the link never stalled");
    network.take_data_counts();
    network.run(2 * S, 3 * MBPS);
    let counts = network.take_data_counts();
    assert!(counts[0] * 3 > counts[1], "back in use: {counts:?}");

    network.set_rate(1, MBPS / 2);
    network.run(2 * S, 3 * MBPS);
    let (sent, delivered) = (network.sent(), network.delivered().len());
    network.run(5 * S, 3 * MBPS);
    let (sent, delivered) = (
        u64::from(network.sent() - sent),
        (network.delivered().len() - delivered) as u64,
    );
    assert!(
        100 * delivered > 97 * sent,
        "it carries the stream when the other cannot: {delivered} of {sent}"
    );
}

#[test]
fn moves_traffic_off_a_link_whose_capacity_collapses() {
    let mut network = Network::new(&[
        LinkSpec::new(30 * MS, 4 * MBPS),
        LinkSpec::new(30 * MS, 4 * MBPS),
    ]);
    network.run(500 * MS, 0);
    network.run(3 * S, 3 * MBPS);
    network.set_rate(0, MBPS / 2);
    network.run(S, 3 * MBPS);
    network.take_data_counts();
    let before = network.delivered().len();
    network.run(3 * S, 3 * MBPS);
    let counts = network.take_data_counts();
    let delivered = network.delivered().len() - before;
    assert!(counts[1] > 4 * counts[0], "{counts:?}");
    assert!(
        50 * delivered as u64 > 49 * (counts[0] + counts[1]),
        "{delivered} of {counts:?}"
    );
}

#[test]
fn does_not_fill_a_modem_queue_with_video_that_would_arrive_too_late() {
    let mut network = Network::new(&[LinkSpec {
        delay_us: 40 * MS,
        rate_bps: 6 * MBPS,
        max_queue_us: 3 * S,
    }]);
    network.run(500 * MS, 0);
    network.run(2 * S, 3 * MBPS);
    network.set_rate(0, MBPS);
    network.run(5 * S, 3 * MBPS);
    network.set_rate(0, 6 * MBPS);
    network.run(500 * MS, 3 * MBPS);
    network.take_latencies_us();
    network.run(2 * S, 3 * MBPS);
    let latencies_us = network.take_latencies_us();
    let late = latencies_us.iter().filter(|latency| **latency > S).count();
    assert!(!latencies_us.is_empty());
    assert_eq!(late, 0, "{late} of {} packets over 1 s", latencies_us.len());
}

#[test]
fn keeps_a_saturated_modem_queue_short_so_srt_does_not_read_it_as_clock_drift() {
    let mut network = Network::new(&[LinkSpec {
        delay_us: 40 * MS,
        rate_bps: 6 * MBPS,
        max_queue_us: 3 * S,
    }]);
    network.run(500 * MS, 0);
    network.run(2 * S, 3 * MBPS);
    network.set_rate(0, MBPS);
    network.run(2 * S, 3 * MBPS);
    network.take_latencies_us();
    network.run(3 * S, 3 * MBPS);
    let latencies_us = network.take_latencies_us();
    let slowest_us = latencies_us.iter().copied().max().unwrap_or(u64::MAX);
    assert!(!latencies_us.is_empty());
    assert!(
        slowest_us < 700 * MS,
        "slowest packet took {} ms",
        slowest_us / MS
    );
}

#[test]
fn a_restored_link_gets_an_even_share_back_when_no_link_is_full() {
    let mut network = Network::new(&[
        LinkSpec::new(20 * MS, 50 * MBPS),
        LinkSpec::new(20 * MS, 50 * MBPS),
    ]);
    network.run(500 * MS, 0);
    network.run(5 * S, 3 * MBPS);
    network.set_up(1, false);
    network.run(5 * S, 3 * MBPS);
    network.set_up(1, true);
    network.run(2 * S, 3 * MBPS);
    network.take_data_counts();
    network.run(3 * S, 3 * MBPS);
    let counts = network.take_data_counts();
    assert!(
        counts[1] * 100 >= (counts[0] + counts[1]) * 45,
        "what a link delivers only says what it was given, not what it can carry: {counts:?}"
    );
}

#[test]
fn tells_the_encoder_what_the_links_carry_and_when_they_cannot() {
    let mut network = Network::new(&[
        LinkSpec::new(30 * MS, 4 * MBPS),
        LinkSpec::new(50 * MS, 4 * MBPS),
    ]);
    network.run(500 * MS, 0);
    network.run(3 * S, 3 * MBPS);
    let _ = network.sender.capacity_report(network.now_us());
    network.run(S, 3 * MBPS);
    let calm = network.sender.capacity_report(network.now_us());
    assert_eq!(calm.usable_links, 2);
    assert!(calm.sent_bps > 3 * MBPS, "{calm:?}");
    assert!(calm.capacity_bps >= calm.sent_bps, "{calm:?}");
    assert!(
        calm.dropped_bps + calm.overflow_bps < calm.sent_bps / 50,
        "{calm:?}"
    );

    network.set_rate(0, MBPS);
    network.set_rate(1, MBPS);
    network.run(2 * S, 3 * MBPS);
    let _ = network.sender.capacity_report(network.now_us());
    network.run(S, 3 * MBPS);
    let short = network.sender.capacity_report(network.now_us());
    assert!(
        short.dropped_bps + short.overflow_bps > short.sent_bps / 10,
        "{short:?}"
    );
    assert!(short.capacity_bps < 3 * MBPS, "{short:?}");
}

#[test]
fn a_cut_leaves_no_usable_link_to_report() {
    let mut network = Network::new(&[LinkSpec::new(30 * MS, 8 * MBPS)]);
    network.run(500 * MS, 0);
    network.run(2 * S, 3 * MBPS);
    network.set_up(0, false);
    network.run(2 * S, 3 * MBPS);
    let report = network.sender.capacity_report(network.now_us());
    assert_eq!(report.usable_links, 0, "{report:?}");
}
