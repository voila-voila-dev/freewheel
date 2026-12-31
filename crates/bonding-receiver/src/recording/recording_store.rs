//! What of each recording is safe on the server's disk.

use std::collections::HashMap;
use std::io;

use bonding_protocol::freewheel::{ByteRange, MAX_STATE_RANGES, RecordingStatus};

use super::held_ranges::HeldRanges;
use super::recording_disk::RecordingDisk;
use super::recording_key::RecordingKey;
use super::recording_map::{decode_map, encode_map};
use super::stored_recording::StoredRecording;

/// A recording nothing came for during this long is forgotten (its files closed); the next
/// chunk or question reads its map again.
pub const FORGET_IDLE_US: u64 = 60_000_000;

/// One recording being received.
#[derive(Debug, Default)]
struct Copy {
    /// Synced, and written in the map: would survive a power cut.
    safe: HeldRanges,
    /// Written since the last sync.
    written: HeldRanges,
    /// The recording's whole length, once the box said it ended.
    ended_bytes: Option<u64>,
    whole: bool,
    /// The archive has it: only a marker is left here.
    moved: bool,
    disk_full: bool,
    last_used_us: u64,
}

/// The recordings on a disk. A byte is safe once it is synced **and then** in the map, so a crash
/// at any moment leaves a map that says less than the disk holds, never more.
///
/// Call [`sync`](Self::sync) regularly: nothing becomes safe otherwise.
#[derive(Debug)]
pub struct RecordingStore<D> {
    disk: D,
    copies: HashMap<RecordingKey, Copy>,
}

impl<D: RecordingDisk> RecordingStore<D> {
    /// The recordings on `disk`, each read when first asked for.
    #[must_use]
    pub fn new(disk: D) -> Self {
        Self {
            disk,
            copies: HashMap::new(),
        }
    }

    /// The disk.
    #[must_use]
    pub const fn disk(&self) -> &D {
        &self.disk
    }

    /// The disk, to be changed.
    pub const fn disk_mut(&mut self) -> &mut D {
        &mut self.disk
    }

    /// The disk alone, without what was only known in memory: what a restart leaves.
    #[must_use]
    pub fn into_disk(self) -> D {
        self.disk
    }

    /// The box opens `key`, or asks where it stands: `ended_bytes` long if it has ended.
    pub fn open(
        &mut self,
        now_us: u64,
        key: RecordingKey,
        ended_bytes: Option<u64>,
    ) -> StoredRecording {
        let copy = copy(&mut self.disk, &mut self.copies, now_us, &key);
        copy.ended_bytes = ended_bytes;
        if copy.disk_full && self.disk.has_room() {
            copy.disk_full = false;
        }
        mark_whole(&mut self.disk, &key, copy);
        let held = &copy.safe;
        StoredRecording {
            key,
            status: if copy.whole {
                RecordingStatus::Complete
            } else if copy.disk_full {
                RecordingStatus::DiskFull
            } else {
                RecordingStatus::Partial
            },
            contiguous_bytes: held.contiguous_bytes(),
            ranges: held
                .beyond()
                .iter()
                .take(MAX_STATE_RANGES)
                .copied()
                .collect(),
        }
    }

    /// Writes `bytes` at `offset` in `key`'s copy, unless it has them already. They are safe once
    /// [`sync`](Self::sync) says nothing against it.
    ///
    /// # Errors
    /// They were not written; the box finds them missing and sends them again.
    pub fn write(
        &mut self,
        now_us: u64,
        key: RecordingKey,
        offset: u64,
        bytes: &[u8],
    ) -> io::Result<()> {
        let copy = copy(&mut self.disk, &mut self.copies, now_us, &key);
        let range = ByteRange {
            start: offset,
            end: offset
                .checked_add(bytes.len() as u64)
                .ok_or(io::ErrorKind::InvalidInput)?,
        };
        if copy.safe.contains(range) || copy.written.contains(range) {
            return Ok(());
        }
        if copy.moved {
            // It grew after all. What it had is not here any more: all of it is received again, and the archive
            // keeps what it has.
            self.disk.unmark_moved(&key)?;
            self.disk.remove_copy(&key)?;
            *copy = Copy {
                ended_bytes: copy.ended_bytes,
                last_used_us: copy.last_used_us,
                ..Copy::default()
            };
        }
        if copy.whole {
            self.disk.set_whole(&key, false)?;
            copy.whole = false;
        }
        let result = self.disk.write(&key, offset, bytes);
        match &result {
            Ok(()) => {
                copy.disk_full = false;
                copy.written.insert(range);
            }
            Err(error) => copy.disk_full = error.kind() == io::ErrorKind::StorageFull,
        }
        result
    }

    /// Makes safe what was written since the last call, and forgets the recordings idle for
    /// [`FORGET_IDLE_US`]. Calls `failed` for each one the disk could not promise.
    pub fn sync(&mut self, now_us: u64, mut failed: impl FnMut(&RecordingKey, &io::Error)) {
        let disk = &mut self.disk;
        for (key, copy) in &mut self.copies {
            if !copy.written.is_empty() {
                if let Err(error) = disk.sync(key) {
                    // The system may have dropped those writes and will not say so again: they
                    // do not count, and the box sends them again.
                    copy.written.clear();
                    failed(key, &error);
                    continue;
                }
                let mut safe = copy.safe.clone();
                safe.insert_all(&copy.written);
                if let Err(error) = disk.replace_map(key, &encode_map(&safe)) {
                    // Synced but not in the map: tried again at the next call.
                    copy.disk_full = error.kind() == io::ErrorKind::StorageFull;
                    failed(key, &error);
                    continue;
                }
                copy.safe = safe;
                copy.written.clear();
            }
            mark_whole(disk, key, copy);
        }
        self.copies.retain(|key, copy| {
            let kept = !copy.written.is_empty()
                || now_us.saturating_sub(copy.last_used_us) < FORGET_IDLE_US;
            if !kept {
                disk.release(key);
            }
            kept
        });
    }

    /// Lets go of the copies the archive asked to leave, each one only if it is whole and as long as what the
    /// archive has. The marker is there before anything is deleted. Calls `done` for each: `true` if it left, `false`
    /// if it stays (it changed since: the archive will ask again).
    pub fn remove_leaving(
        &mut self,
        now_us: u64,
        mut done: impl FnMut(&RecordingKey, io::Result<bool>),
    ) {
        for (key, archived_bytes) in self.disk.leaving() {
            let copy = copy(&mut self.disk, &mut self.copies, now_us, &key);
            let result = remove(&mut self.disk, &key, copy, archived_bytes);
            done(&key, result);
        }
    }
}

fn remove<D: RecordingDisk>(
    disk: &mut D,
    key: &RecordingKey,
    copy: &mut Copy,
    archived_bytes: u64,
) -> io::Result<bool> {
    let archived = copy.whole
        && copy.written.is_empty()
        && copy.safe.beyond().is_empty()
        && copy.safe.contiguous_bytes() == archived_bytes;
    // Already moved: a crash came before the end.
    if archived && !copy.moved {
        disk.mark_moved(key, archived_bytes)?;
        copy.moved = true;
    }
    if copy.moved {
        disk.remove_copy(key)?;
    }
    disk.forget_leaving(key)?;
    Ok(copy.moved)
}

/// `key`'s copy, read from the disk if nothing is known of it yet.
fn copy<'a, D: RecordingDisk>(
    disk: &mut D,
    copies: &'a mut HashMap<RecordingKey, Copy>,
    now_us: u64,
    key: &RecordingKey,
) -> &'a mut Copy {
    let copy = copies.entry(*key).or_insert_with(|| {
        if let Some(bytes) = disk.moved_bytes(key) {
            let mut safe = HeldRanges::default();
            safe.insert(ByteRange {
                start: 0,
                end: bytes,
            });
            return Copy {
                safe,
                whole: true,
                moved: true,
                ..Copy::default()
            };
        }
        let Some(loaded) = disk.load(key) else {
            return Copy::default();
        };
        // A map that says more than the copy holds is not this copy's.
        let safe = decode_map(&loaded.map).filter(|safe| safe.end() <= loaded.copy_bytes);
        if safe.is_none() && loaded.whole {
            // Nothing says it is whole any more: it is received again.
            let _ = disk.set_whole(key, false);
        }
        Copy {
            whole: loaded.whole && safe.is_some(),
            safe: safe.unwrap_or_default(),
            ..Copy::default()
        }
    });
    copy.last_used_us = now_us;
    copy
}

/// Marks the copy whole once the recording has ended and all of it is safe.
fn mark_whole<D: RecordingDisk>(disk: &mut D, key: &RecordingKey, copy: &mut Copy) {
    if !copy.whole
        && copy.written.is_empty()
        && copy.ended_bytes == Some(copy.safe.contiguous_bytes())
        && copy.safe.beyond().is_empty()
    {
        copy.whole = disk.set_whole(key, true).is_ok();
    }
}
