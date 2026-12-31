//! The recording reaches the server's disk whatever restarts or fails on the way (M1b step 9):
//! the real sender and receiver on a simulated network, the server's disk in memory.

mod freewheel_network;

use std::net::Ipv4Addr;
use std::path::PathBuf;

use bonding_protocol::freewheel::RecordingStatus;
use bonding_sender::freewheel::{RecordingSettings, RecordingTransfer};
use freewheel_network::{LinkSpec, Network};
use freewheel_noise::Cipher;

const MS: u64 = 1_000;
const S: u64 = 1_000_000;
const MBPS: u64 = 1_000_000;
/// What two 8 Mbit/s links carry in two seconds: more than a restart may send again.
const TWO_SECONDS_BYTES: u64 = 4_000_000;

/// Something restarts.
type Restart = fn(&mut Network);

fn random_bytes(len: usize, seed: u64) -> Vec<u8> {
    let mut state = seed | 1;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state.to_le_bytes()[0]
        })
        .collect()
}

/// Two 8 Mbit/s links and a recording of `bytes`, not growing.
fn network(encrypted: bool, bytes: usize) -> Network {
    let mut network = Network::new(&[
        LinkSpec::new(30 * MS, 8 * MBPS),
        LinkSpec::new(50 * MS, 8 * MBPS),
    ]);
    if encrypted {
        network.enable_encryption(Cipher::ChaCha20Poly1305);
    }
    network.enable_recording(&RecordingSettings::new(PathBuf::from("/unused")));
    network.record(&random_bytes(bytes, 3));
    network
}

fn safe(network: &Network) -> bool {
    network
        .sender
        .recording()
        .is_some_and(RecordingTransfer::safe)
}

/// Runs until the box knows its recording is safe, at most `seconds`; then the copy must be it.
fn assert_safe_within(network: &mut Network, seconds: u64) {
    for _ in 0..seconds * 10 {
        if safe(network) {
            break;
        }
        network.run(100 * MS, 0);
    }
    assert!(safe(network), "not safe after {seconds} s");
    assert!(network.recording_copy_is_whole());
    assert_eq!(network.recording_copy(), network.recording());
}

#[test]
fn either_side_or_both_restarting_sends_only_what_was_not_safe() {
    const BYTES: usize = 12_000_000;
    let restarts: [(&str, Restart); 4] = [
        ("box", Network::restart_sender),
        ("server", Network::restart_receiver),
        ("server's power", Network::cut_receiver_power),
        ("both", |network| {
            network.cut_receiver_power();
            network.restart_sender();
        }),
    ];
    for encrypted in [false, true] {
        for (what, restart) in restarts {
            let mut network = network(encrypted, BYTES);
            network.run(5 * S, 0);
            assert!(!safe(&network));
            restart(&mut network);
            assert_safe_within(&mut network, 60);
            let twice = network.recording_bytes_received() - BYTES as u64;
            assert!(
                twice <= TWO_SECONDS_BYTES,
                "{what}, encrypted {encrypted}: {twice} bytes went twice"
            );
        }
    }
}

#[test]
fn a_box_restarted_once_all_is_safe_sends_nothing_again() {
    let mut network = network(true, 1_000_000);
    assert_safe_within(&mut network, 20);
    let received = network.recording_bytes_received();
    network.restart_sender();
    assert_safe_within(&mut network, 10);
    assert_eq!(network.recording_bytes_received(), received);
}

#[test]
fn nothing_goes_before_the_server_said_what_it_has() {
    let mut network = network(false, 1_000_000);
    for link in 0..2 {
        // The answers are lost; the box only hears nothing.
        network.set_downlink_lost(link, true);
    }
    network.run(5 * S, 0);
    assert_eq!(network.recording_bytes_received(), 0);
    for link in 0..2 {
        network.set_downlink_lost(link, false);
    }
    assert_safe_within(&mut network, 20);
}

#[test]
fn questions_and_answers_lost_on_one_link_go_by_the_other() {
    for uplink in [true, false] {
        let mut network = network(false, 1_000_000);
        network.run(200 * MS, 0);
        if uplink {
            network.set_uplink_lost(0, true);
        } else {
            network.set_downlink_lost(0, true);
        }
        assert_safe_within(&mut network, 30);
    }
}

#[test]
fn bytes_acknowledged_but_never_written_go_again() {
    let mut network = network(false, 3_000_000);
    network.run(500 * MS, 0);
    network.disk().failing_writes = 40;
    assert_safe_within(&mut network, 60);
}

#[test]
fn a_full_disk_waits_for_room_then_takes_the_rest() {
    let mut network = network(false, 3_000_000);
    network.run(S, 0);
    network.disk().full = true;
    network.run(20 * S, 0);
    let status = network
        .sender
        .recording()
        .and_then(RecordingTransfer::status);
    assert_eq!(status, Some(RecordingStatus::DiskFull));
    let received = network.recording_bytes_received();
    network.run(5 * S, 0);
    assert_eq!(network.recording_bytes_received(), received, "it waits");
    network.disk().full = false;
    assert_safe_within(&mut network, 90);
}

#[test]
fn a_recording_shorter_than_its_copy_is_a_new_one() {
    let mut network = network(false, 1_000_000);
    assert_safe_within(&mut network, 20);
    network.replace_recording(&random_bytes(400_000, 9));
    network.restart_sender();
    network.run(S, 0);
    assert_safe_within(&mut network, 20);
    assert_eq!(network.recording_copy().len(), 400_000);
    assert_eq!(network.disk().keys().count(), 2, "the first copy stays");
}

#[test]
fn a_recording_that_grows_after_all_is_whole_again_at_its_new_end() {
    let mut network = network(false, 500_300);
    assert_safe_within(&mut network, 20);
    network.record(&random_bytes(300_100, 5));
    network.run(100 * MS, 0);
    assert!(!safe(&network));
    assert_safe_within(&mut network, 20);
}

/// Only the link that may carry recordings does, questions included; the live stream uses both.
#[test]
fn a_link_left_out_carries_no_recording() {
    let mut network = Network::new(&[
        LinkSpec::new(30 * MS, 8 * MBPS),
        LinkSpec::new(50 * MS, 8 * MBPS),
    ]);
    let mut settings = RecordingSettings::new(PathBuf::from("/unused"));
    settings.links = vec![Ipv4Addr::new(10, 2, 0, 2)];
    network.enable_recording(&settings);
    network.record(&random_bytes(2_000_000, 3));
    network.run(2 * S, 0);
    let counts = network.take_data_counts();
    assert_eq!(counts[0], 0, "{counts:?}");
    assert!(counts[1] > 100, "{counts:?}");
    network.take_live_counts();
    network.run(S, 4 * MBPS);
    let live = network.take_live_counts();
    assert!(live.iter().all(|packets| *packets > 50), "{live:?}");
    // Without it, the recording waits, whatever else is up.
    network.set_up(1, false);
    network.run(2 * S, 0);
    network.take_data_counts();
    network.run(2 * S, 0);
    assert_eq!(network.take_data_counts(), [0, 0]);
    network.set_up(1, true);
    assert_safe_within(&mut network, 30);
}

/// Either side dies at random moments, and links drop, while the recording grows; then all is
/// left alone, as in the evening.
#[test]
fn any_mix_of_restarts_and_outages_ends_whole() {
    for seed in 1..=12_u64 {
        let mut state = seed;
        let mut random = |limit: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % limit
        };
        let mut network = network(seed % 2 == 0, 1_000);
        for step in 0..60 {
            network.record(&random_bytes(
                usize::try_from(random(200_000)).unwrap_or(0),
                seed * 100 + step,
            ));
            match random(8) {
                0 => network.restart_sender(),
                1 => network.restart_receiver(),
                2 => network.cut_receiver_power(),
                3 => network.set_up(usize::try_from(random(2)).unwrap_or(0), false),
                4 | 5 => (0..2).for_each(|link| network.set_up(link, true)),
                _ => {}
            }
            network.run(random(900) * MS, 400_000);
        }
        (0..2).for_each(|link| network.set_up(link, true));
        assert_safe_within(&mut network, 60);
    }
}

/// The server copied the recording elsewhere and let its own copy go: only a marker is left.
fn move_away(network: &mut Network) {
    let bytes = network.recording().len() as u64;
    network.let_copy_leave(bytes);
    assert_eq!(network.recording_copy(), [0_u8; 0], "the copy is gone");
}

#[test]
fn a_box_asking_for_a_moved_recording_sends_nothing() {
    let restarts: [(&str, Restart); 4] = [
        ("box", Network::restart_sender),
        ("server", Network::restart_receiver),
        ("server's power", Network::cut_receiver_power),
        ("both", |network| {
            network.cut_receiver_power();
            network.restart_sender();
        }),
    ];
    for encrypted in [false, true] {
        for (what, restart) in restarts {
            let mut network = network(encrypted, 1_000_000);
            assert_safe_within(&mut network, 20);
            move_away(&mut network);
            let received = network.recording_bytes_received();
            restart(&mut network);
            network.run(60 * S, 0);
            assert!(safe(&network), "{what}, encrypted {encrypted}");
            assert_eq!(
                network.recording_bytes_received(),
                received,
                "{what}, encrypted {encrypted}: nothing goes again"
            );
        }
    }
}

#[test]
fn a_moved_recording_that_grows_after_all_is_received_whole_again() {
    let mut network = network(true, 500_300);
    assert_safe_within(&mut network, 20);
    move_away(&mut network);
    network.record(&random_bytes(300_100, 5));
    network.run(100 * MS, 0);
    assert!(!safe(&network));
    assert_safe_within(&mut network, 60);
}
