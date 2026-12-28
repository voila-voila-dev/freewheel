//! The box finds its way back by itself (M1b step 9): its modems and the server come, go and move.

mod freewheel_network;

use std::error::Error;
use std::fs;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use bonding_sender::freewheel::{RecordingSettings, RecordingTransfer};
use bonding_sender::server::{
    ServerLookup, ServerName, SourceListChanges, SourceListWatcher, next_address,
};
use freewheel_network::{LinkSpec, Network};
use freewheel_noise::Cipher;

const MS: u64 = 1_000;
const S: u64 = 1_000_000;
const MBPS: u64 = 1_000_000;
const A: Ipv4Addr = Ipv4Addr::new(10, 1, 0, 2);
const B: Ipv4Addr = Ipv4Addr::new(10, 2, 0, 2);

#[test]
fn a_list_counts_once_two_reads_agree_or_its_writer_says_so() {
    let mut changes = SourceListChanges::default();
    assert_eq!(
        changes.on_read(vec![A, B], false),
        Some(vec![A, B]),
        "first"
    );
    assert_eq!(changes.on_read(vec![A], false), None, "half written?");
    assert_eq!(changes.on_read(vec![A, B], false), None, "it was");
    assert_eq!(changes.on_read(vec![B], false), None);
    assert_eq!(changes.on_read(vec![B], false), Some(vec![B]));
    assert_eq!(changes.on_read(vec![B], false), None);
    assert_eq!(changes.on_read(vec![A], true), Some(vec![A]));
}

#[test]
fn an_empty_first_list_may_be_one_not_written_yet() {
    let mut changes = SourceListChanges::default();
    assert_eq!(changes.on_read(vec![], false), None, "just created?");
    assert_eq!(changes.on_read(vec![A], false), Some(vec![A]), "it was");

    let mut changes = SourceListChanges::default();
    assert_eq!(changes.on_read(vec![], false), None);
    assert_eq!(changes.on_read(vec![], false), Some(vec![]), "no link");
}

#[test]
fn a_silent_address_gives_way_to_the_next_one() {
    let at = |last: u8| SocketAddrV4::new(Ipv4Addr::new(192, 0, 2, last), 5_000);
    assert_eq!(next_address(at(1), &[at(1)]), None);
    assert_eq!(next_address(at(1), &[]), None);
    assert_eq!(next_address(at(1), &[at(1), at(2)]), Some(at(2)));
    assert_eq!(next_address(at(2), &[at(1), at(2)]), Some(at(1)));
    assert_eq!(next_address(at(1), &[at(3)]), Some(at(3)), "it moved");
}

/// Waits for something, at most a while.
fn wait<T>(mut look: impl FnMut() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + Duration::from_secs(60);
    while Instant::now() < deadline {
        if let Some(seen) = look() {
            return Some(seen);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    None
}

#[test]
fn a_list_that_does_not_exist_yet_is_found_then_followed() -> Result<(), Box<dyn Error>> {
    let path = std::env::temp_dir().join(format!("freewheel-sources-{}", std::process::id()));
    let _ = fs::remove_file(&path);
    let watcher = SourceListWatcher::start(path.clone())?;
    assert_eq!(watcher.changed(), None);
    fs::write(&path, format!("{A}\n"))?;
    assert_eq!(wait(|| watcher.changed()), Some(vec![A]));
    fs::write(&path, format!("{A}\n{B}\n"))?;
    assert_eq!(wait(|| watcher.changed()), Some(vec![A, B]));
    fs::remove_file(&path)?;
    fs::write(&path, "")?;
    watcher.read_now();
    assert_eq!(wait(|| watcher.changed()), Some(vec![]));
    fs::remove_file(&path)?;
    Ok(())
}

#[test]
fn an_address_needs_no_resolver_and_can_be_asked_again() -> Result<(), Box<dyn Error>> {
    let lookup = ServerLookup::start(ServerName {
        host: "127.0.0.1".to_owned(),
        port: 5_000,
    })?;
    let address = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 5_000);
    assert_eq!(lookup.wait(), Some(address));
    assert_eq!(lookup.found(), None);
    lookup.look_again();
    assert_eq!(wait(|| lookup.found()), Some(vec![address]));
    Ok(())
}

/// The evening: the box is on, nothing answers for a long time, no live stream runs; then a link is
/// back.
#[test]
fn the_upload_runs_again_within_five_seconds_of_a_link_back() {
    for encrypted in [false, true] {
        let mut network = Network::new(&[
            LinkSpec::new(30 * MS, 8 * MBPS),
            LinkSpec::new(50 * MS, 8 * MBPS),
        ]);
        if encrypted {
            network.enable_encryption(Cipher::ChaCha20Poly1305);
        }
        network.enable_recording(&RecordingSettings::new(PathBuf::from("/unused")));
        network.record(&vec![5; 6_000_000]);
        (0..2).for_each(|link| network.set_up(link, false));
        network.run(120 * S, 0);
        network.set_up(1, true);
        network.run(5 * S, 0);
        let received = network.recording_bytes_received();
        assert!(received > 1_000_000, "{received} bytes, {encrypted}");
        // Again, once a session was open: the server forgets it meanwhile.
        network.set_up(1, false);
        network.run(120 * S, 0);
        let before = network.recording_bytes_received();
        network.set_up(0, true);
        network.run(5 * S, 0);
        assert!(network.recording_bytes_received() > before + 1_000_000);
        network.run(10 * S, 0);
        assert!(
            network
                .sender
                .recording()
                .is_some_and(RecordingTransfer::safe)
        );
    }
}
