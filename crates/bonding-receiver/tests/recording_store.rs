//! What the server says is safe survives a power cut at any moment (M1b step 9), on a disk in
//! memory that loses what was not synced.

use bonding_protocol::freewheel::{ByteRange, MAX_STATE_RANGES, RecordingId, RecordingStatus};
use bonding_receiver::recording::{
    FORGET_IDLE_US, HeldRanges, MemoryDisk, RecordingKey, RecordingStore, StoredRecording,
    decode_map, encode_map,
};

const KEY: RecordingKey = RecordingKey {
    owner: None,
    id: RecordingId::from_bytes([7; RecordingId::LEN]),
};
const CHUNK: usize = 100;

/// xorshift64: enough to vary the runs, the same every time.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, limit: usize) -> usize {
        usize::try_from(self.next() % limit as u64).unwrap_or(0)
    }
}

/// A recording without a zero byte: what the disk lost shows.
fn recording(len: usize) -> Vec<u8> {
    let mut random = Random(0x5EED);
    (0..len)
        .map(|_| u8::try_from(random.next() % 255 + 1).unwrap_or(1))
        .collect()
}

fn range(start: u64, end: u64) -> ByteRange {
    ByteRange { start, end }
}

fn no_failure(key: &RecordingKey, error: &std::io::Error) {
    unreachable!("{key:?}: {error}");
}

/// Everything `stored` calls safe is in the disk's copy as recorded.
fn assert_true(stored: &StoredRecording, disk: &MemoryDisk, recording: &[u8]) {
    let copy = disk.copy(&KEY).unwrap_or_default();
    let runs = [range(0, stored.contiguous_bytes)];
    for run in runs.iter().chain(&stored.ranges) {
        let bytes = usize::try_from(run.start).unwrap_or(0)..usize::try_from(run.end).unwrap_or(0);
        assert_eq!(
            copy.get(bytes.clone()),
            recording.get(bytes),
            "{run:?} is called safe"
        );
    }
}

#[test]
fn held_ranges_match_a_set_of_bytes() {
    let mut random = Random(1);
    for _ in 0..300 {
        let mut held = HeldRanges::default();
        let mut model = [false; 64];
        for _ in 0..12 {
            let start = random.below(64);
            let end = (start + random.below(12)).min(64);
            held.insert(range(start as u64, end as u64));
            model[start..end].fill(true);
        }
        for run in held.runs().windows(2) {
            assert!(run[0].end < run[1].start, "{held:?}");
        }
        for start in 0..64 {
            for end in start + 1..=64 {
                assert_eq!(
                    held.contains(range(start as u64, end as u64)),
                    model[start..end].iter().all(|byte| *byte),
                    "{start}..{end} in {held:?}"
                );
            }
        }
        let contiguous = model.iter().take_while(|byte| **byte).count();
        assert_eq!(held.contiguous_bytes(), contiguous as u64);
        assert_eq!(decode_map(&encode_map(&held)), Some(held));
    }
}

#[test]
fn a_damaged_map_is_no_map() {
    let mut held = HeldRanges::default();
    held.insert(range(0, 10));
    held.insert(range(20, 30));
    let map = encode_map(&held);
    for len in 0..map.len() {
        assert_eq!(decode_map(&map[..len]), None, "cut at {len}");
    }
    for bit in 0..map.len() * 8 {
        let mut damaged = map.clone();
        damaged[bit / 8] ^= 1 << (bit % 8);
        assert_eq!(decode_map(&damaged), None, "bit {bit}");
    }
}

#[test]
fn bytes_are_safe_only_once_synced() {
    let recording = recording(300);
    let mut store = RecordingStore::new(MemoryDisk::default());
    assert!(store.write(0, KEY, 0, &recording[..100]).is_ok());
    assert!(store.write(0, KEY, 200, &recording[200..]).is_ok());
    assert_eq!(store.open(0, KEY, None).contiguous_bytes, 0);
    store.sync(0, no_failure);
    let stored = store.open(0, KEY, None);
    assert_eq!(stored.contiguous_bytes, 100);
    assert_eq!(stored.ranges, [range(200, 300)]);
    assert_eq!(stored.status, RecordingStatus::Partial);
}

#[test]
fn a_recording_is_whole_once_it_ended_and_every_byte_is_safe() {
    let recording = recording(250);
    let mut store = RecordingStore::new(MemoryDisk::default());
    assert!(store.write(0, KEY, 0, &recording[..200]).is_ok());
    store.sync(0, no_failure);
    assert_eq!(
        store.open(0, KEY, Some(250)).status,
        RecordingStatus::Partial
    );
    assert!(store.write(0, KEY, 200, &recording[200..]).is_ok());
    assert_eq!(
        store.open(0, KEY, Some(250)).status,
        RecordingStatus::Partial,
        "written, not safe yet"
    );
    store.sync(0, no_failure);
    assert!(
        store.disk().is_whole(&KEY),
        "without waiting to be asked again"
    );
    assert_eq!(
        store.open(0, KEY, Some(250)).status,
        RecordingStatus::Complete
    );
    // It grows after all: no longer whole, until the rest is there.
    assert!(store.write(0, KEY, 200, &[9; 100]).is_ok());
    assert!(!store.disk().is_whole(&KEY));
    let _ = store.open(0, KEY, Some(300));
    store.sync(0, no_failure);
    assert_eq!(
        store.open(0, KEY, Some(300)).status,
        RecordingStatus::Complete
    );
}

#[test]
fn an_empty_recording_is_whole_at_once() {
    let mut store = RecordingStore::new(MemoryDisk::default());
    assert_eq!(
        store.open(0, KEY, Some(0)).status,
        RecordingStatus::Complete
    );
}

#[test]
fn a_restart_finds_what_was_safe() {
    let recording = recording(300);
    let mut store = RecordingStore::new(MemoryDisk::default());
    assert!(store.write(0, KEY, 0, &recording[..200]).is_ok());
    store.sync(0, no_failure);
    assert!(store.write(0, KEY, 200, &recording[200..]).is_ok());
    let mut disk = store.into_disk();
    disk.power_cut(|| false);
    let mut store = RecordingStore::new(disk);
    assert_eq!(store.open(0, KEY, None).contiguous_bytes, 200);
}

#[test]
fn a_copy_whose_map_is_damaged_starts_again() {
    let recording = recording(200);
    let mut store = RecordingStore::new(MemoryDisk::default());
    assert!(store.write(0, KEY, 0, &recording).is_ok());
    let _ = store.open(0, KEY, Some(200));
    store.sync(0, no_failure);
    let mut disk = store.into_disk();
    assert!(disk.is_whole(&KEY));
    disk.damage_map(&KEY);
    let mut store = RecordingStore::new(disk);
    let stored = store.open(0, KEY, Some(200));
    assert_eq!(
        (stored.contiguous_bytes, stored.status),
        (0, RecordingStatus::Partial)
    );
    assert!(!store.disk().is_whole(&KEY));
    assert!(store.write(0, KEY, 0, &recording).is_ok());
    store.sync(0, no_failure);
    assert!(store.disk().is_whole(&KEY));
}

#[test]
fn a_full_disk_says_so_until_there_is_room() {
    let mut disk = MemoryDisk::default();
    disk.full = true;
    let mut store = RecordingStore::new(disk);
    assert!(store.write(0, KEY, 0, &[1; 10]).is_err());
    assert_eq!(store.open(0, KEY, None).status, RecordingStatus::DiskFull);
    store.disk_mut().full = false;
    assert_eq!(store.open(0, KEY, None).status, RecordingStatus::Partial);
    assert!(store.write(0, KEY, 0, &[1; 10]).is_ok());
}

#[test]
fn what_a_failed_sync_may_have_lost_is_not_safe() {
    let mut disk = MemoryDisk::default();
    disk.failing_syncs = true;
    let mut store = RecordingStore::new(disk);
    assert!(store.write(0, KEY, 0, &[1; 10]).is_ok());
    let mut failures = 0;
    store.sync(0, |_, _| failures += 1);
    assert_eq!(failures, 1);
    store.disk_mut().failing_syncs = false;
    store.sync(0, no_failure);
    assert_eq!(
        store.open(0, KEY, None).contiguous_bytes,
        0,
        "a later sync that works does not bring them back"
    );
    assert!(store.write(0, KEY, 0, &[1; 10]).is_ok());
    store.sync(0, no_failure);
    assert_eq!(store.open(0, KEY, None).contiguous_bytes, 10);
}

#[test]
fn an_answer_carries_at_most_what_a_packet_does() {
    let mut store = RecordingStore::new(MemoryDisk::default());
    for index in 0..MAX_STATE_RANGES as u64 + 20 {
        assert!(store.write(0, KEY, 10 + index * 10, &[1; 5]).is_ok());
    }
    store.sync(0, no_failure);
    let stored = store.open(0, KEY, None);
    assert_eq!(stored.ranges.len(), MAX_STATE_RANGES);
    assert_eq!(stored.ranges[0], range(10, 15));
}

#[test]
fn an_idle_recording_is_forgotten_and_found_again() {
    let mut store = RecordingStore::new(MemoryDisk::default());
    assert!(store.write(0, KEY, 0, &[1; 10]).is_ok());
    store.sync(0, no_failure);
    store.sync(FORGET_IDLE_US, no_failure);
    assert_eq!(store.open(FORGET_IDLE_US, KEY, None).contiguous_bytes, 10);
}

/// The power goes after every possible number of disk operations, each unsynced write surviving
/// or not at random: what is then called safe is always there, and the upload always ends whole.
#[test]
fn a_power_cut_at_any_moment_never_leaves_a_false_promise() {
    let recording = recording(20 * CHUNK + 37);
    let ended = Some(recording.len() as u64);
    let mut random = Random(99);
    for operations in 0..90 {
        for _ in 0..8 {
            let mut disk = MemoryDisk::default();
            disk.operations_left = Some(operations);
            let mut store = RecordingStore::new(disk);
            let mut promised = 0;
            for _ in 0..60 {
                let start = random.below(21) * CHUNK;
                let end = (start + CHUNK).min(recording.len());
                let _ = store.write(0, KEY, start as u64, &recording[start..end]);
                if random.below(4) == 0 {
                    store.sync(0, |_, _| {});
                    promised = store.open(0, KEY, ended).contiguous_bytes.max(promised);
                }
            }
            let mut disk = store.into_disk();
            disk.power_cut(|| random.below(2) == 0);
            let mut store = RecordingStore::new(disk);
            let stored = store.open(0, KEY, ended);
            assert_true(&stored, store.disk(), &recording);
            assert!(
                stored.contiguous_bytes >= promised,
                "{promised} bytes were promised before the cut, {} after",
                stored.contiguous_bytes
            );
            if store.disk().is_whole(&KEY) {
                assert_eq!(store.disk().copy(&KEY), Some(recording.as_slice()));
            }
            // The box sends the rest.
            for (index, bytes) in recording.chunks(CHUNK).enumerate() {
                assert!(store.write(0, KEY, (index * CHUNK) as u64, bytes).is_ok());
            }
            store.sync(0, no_failure);
            assert!(store.disk().is_whole(&KEY));
            assert_eq!(store.disk().copy(&KEY), Some(recording.as_slice()));
        }
    }
}
