//! A copy that leaves the server's disk (M2 step 7): once the archive has it, a marker with its length stays, and
//! the box is still told "whole". On a disk in memory whose power goes at any moment.

use bonding_protocol::freewheel::{RecordingId, RecordingStatus};
use bonding_receiver::recording::{
    FORGET_IDLE_US, MemoryDisk, RecordingDisk, RecordingKey, RecordingStore, decode_length,
    encode_length,
};

const KEY: RecordingKey = RecordingKey {
    owner: None,
    id: RecordingId::from_bytes([7; RecordingId::LEN]),
};
const BYTES: u64 = 250;

fn no_failure(key: &RecordingKey, error: &std::io::Error) {
    unreachable!("{key:?}: {error}");
}

fn recording(bytes: u64) -> Vec<u8> {
    (0..bytes)
        .map(|index| u8::try_from(index % 251 + 1).unwrap_or(1))
        .collect()
}

/// A store with the recording, whole.
fn whole() -> RecordingStore<MemoryDisk> {
    let mut store = RecordingStore::new(MemoryDisk::default());
    assert!(store.write(0, KEY, 0, &recording(BYTES)).is_ok());
    let _ = store.open(0, KEY, Some(BYTES));
    store.sync(0, no_failure);
    assert!(store.disk().is_whole(&KEY));
    store
}

/// Lets go what the archive asked for; `true` if the copy left.
fn remove_leaving(store: &mut RecordingStore<MemoryDisk>) -> bool {
    let mut removed = false;
    store.remove_leaving(0, |_, result| removed = matches!(result, Ok(true)));
    removed
}

fn assert_told_whole(store: &mut RecordingStore<MemoryDisk>) {
    for ended_bytes in [None, Some(BYTES)] {
        let stored = store.open(0, KEY, ended_bytes);
        assert_eq!(stored.status, RecordingStatus::Complete);
        assert_eq!(stored.contiguous_bytes, BYTES);
        assert_eq!(stored.ranges, []);
    }
}

#[test]
fn a_moved_recording_is_still_whole_even_after_a_restart() {
    let mut store = whole();
    store.disk_mut().ask_to_leave(KEY, BYTES);
    assert!(remove_leaving(&mut store));
    assert_eq!(store.disk().copy(&KEY), None);
    assert_eq!(store.disk_mut().leaving(), [], "asked once");
    assert_told_whole(&mut store);
    store.sync(FORGET_IDLE_US, no_failure);
    assert_told_whole(&mut store);
    let mut store = RecordingStore::new(store.into_disk());
    assert_told_whole(&mut store);
    // A late chunk it had: nothing comes back.
    assert!(
        store
            .write(0, KEY, 100, &recording(BYTES)[100..200])
            .is_ok()
    );
    store.sync(0, no_failure);
    assert_eq!(store.disk().copy(&KEY), None);
    assert_told_whole(&mut store);
}

#[test]
fn an_empty_recording_can_move_too() {
    let mut store = RecordingStore::new(MemoryDisk::default());
    let _ = store.open(0, KEY, Some(0));
    store.disk_mut().ask_to_leave(KEY, 0);
    assert!(remove_leaving(&mut store));
    let mut store = RecordingStore::new(store.into_disk());
    assert_eq!(
        store.open(0, KEY, Some(0)).status,
        RecordingStatus::Complete
    );
}

#[test]
fn a_copy_that_is_not_what_was_archived_stays() {
    // Another length.
    let mut store = whole();
    store.disk_mut().ask_to_leave(KEY, BYTES - 1);
    assert!(!remove_leaving(&mut store));
    assert!(store.disk().is_whole(&KEY));
    assert_eq!(store.disk_mut().leaving(), [], "the archive asks again");

    // It grew since, synced or not.
    for synced in [false, true] {
        let mut store = whole();
        store.disk_mut().ask_to_leave(KEY, BYTES);
        assert!(store.write(0, KEY, BYTES, &[9; 10]).is_ok());
        if synced {
            store.sync(0, no_failure);
        }
        assert!(!remove_leaving(&mut store));
        assert_eq!(store.disk().copy(&KEY).map(<[u8]>::len), Some(260));
    }

    // It is still being received.
    let mut store = RecordingStore::new(MemoryDisk::default());
    assert!(store.write(0, KEY, 0, &recording(BYTES)).is_ok());
    store.sync(0, no_failure);
    store.disk_mut().ask_to_leave(KEY, BYTES);
    assert!(!remove_leaving(&mut store));
    assert!(store.disk().copy(&KEY).is_some());
}

#[test]
fn a_moved_recording_that_grows_is_received_again_from_its_start() {
    let mut store = whole();
    store.disk_mut().ask_to_leave(KEY, BYTES);
    assert!(remove_leaving(&mut store));
    let longer = recording(400);
    assert!(store.write(0, KEY, 300, &longer[300..]).is_ok());
    store.sync(0, no_failure);
    let stored = store.open(0, KEY, Some(400));
    assert_eq!(stored.status, RecordingStatus::Partial);
    assert_eq!(stored.contiguous_bytes, 0, "nothing is promised any more");
    assert!(store.write(0, KEY, 0, &longer[..300]).is_ok());
    store.sync(0, no_failure);
    assert_eq!(store.disk().copy(&KEY), Some(longer.as_slice()));
    assert!(store.disk().is_whole(&KEY));
}

/// The power goes after every possible number of disk operations: either the copy is there, whole, or the marker is.
#[test]
fn a_power_cut_at_any_moment_leaves_the_copy_or_the_marker() {
    let expected = recording(BYTES);
    let mut left = 0;
    for operations in 0..12 {
        let mut store = whole();
        store.disk_mut().ask_to_leave(KEY, BYTES);
        store.disk_mut().operations_left = Some(operations);
        let _ = remove_leaving(&mut store);
        let mut disk = store.into_disk();
        disk.power_cut(|| false);
        if disk.moved_bytes(&KEY).is_none() {
            assert_eq!(disk.copy(&KEY), Some(expected.as_slice()), "{operations}");
            assert!(disk.is_whole(&KEY), "{operations}");
        }
        let mut store = RecordingStore::new(disk);
        assert_told_whole(&mut store);
        // Nothing is left behind.
        remove_leaving(&mut store);
        if store.disk_mut().leaving().is_empty() && store.disk().copy(&KEY).is_none() {
            left += 1;
        }
        assert_told_whole(&mut store);
    }
    assert_eq!(left, 12, "every copy ends up leaving");
}

/// The same while a moved recording comes back: whatever is then called safe is there.
#[test]
fn a_power_cut_while_a_recording_comes_back_never_leaves_a_false_promise() {
    let longer = recording(400);
    for operations in 0..12 {
        let mut store = whole();
        store.disk_mut().ask_to_leave(KEY, BYTES);
        assert!(remove_leaving(&mut store));
        store.disk_mut().operations_left = Some(operations);
        let _ = store.write(0, KEY, 300, &longer[300..]);
        store.sync(0, |_, _| {});
        let _ = store.write(0, KEY, 0, &longer[..300]);
        store.sync(0, |_, _| {});
        let mut disk = store.into_disk();
        disk.power_cut(|| false);
        let moved = disk.moved_bytes(&KEY);
        let mut store = RecordingStore::new(disk);
        let stored = store.open(0, KEY, Some(400));
        if moved.is_none() {
            let safe = usize::try_from(stored.contiguous_bytes).unwrap_or(usize::MAX);
            let copy = store.disk().copy(&KEY).unwrap_or_default();
            assert_eq!(copy.get(..safe), longer.get(..safe), "{operations}");
        }
        assert!(store.write(0, KEY, 0, &longer).is_ok());
        store.sync(0, no_failure);
        assert_eq!(store.disk().copy(&KEY), Some(longer.as_slice()));
    }
}

#[test]
fn a_damaged_marker_is_no_marker() {
    let marker = encode_length(BYTES);
    assert_eq!(decode_length(&marker), Some(BYTES));
    for len in 0..marker.len() {
        assert_eq!(decode_length(&marker[..len]), None, "cut at {len}");
    }
    for bit in 0..marker.len() * 8 {
        let mut damaged = marker.clone();
        damaged[bit / 8] ^= 1 << (bit % 8);
        assert_eq!(decode_length(&damaged), None, "bit {bit}");
    }
}
