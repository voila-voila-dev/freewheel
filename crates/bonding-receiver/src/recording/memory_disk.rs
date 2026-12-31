//! A disk in memory that a power cut can hit at any moment, for tests.

use std::collections::HashMap;
use std::io;

use super::recording_disk::{LoadedCopy, RecordingDisk};
use super::recording_key::RecordingKey;

/// One copy: what programs read, and what would survive a power cut.
#[derive(Debug, Clone, Default)]
struct MemoryCopy {
    bytes: Vec<u8>,
    synced: Vec<u8>,
    /// Writes since the last sync: offset and bytes.
    unsynced: Vec<(usize, Vec<u8>)>,
    map: Vec<u8>,
    whole: bool,
}

/// A [`RecordingDisk`] in memory: [`power_cut`](Self::power_cut) keeps what was synced, and of the
/// rest only what it is told to. It can be made full, or fail.
#[derive(Debug, Clone, Default)]
pub struct MemoryDisk {
    copies: HashMap<RecordingKey, MemoryCopy>,
    moved: HashMap<RecordingKey, u64>,
    leaving: HashMap<RecordingKey, u64>,
    /// Writes fail: the disk is full.
    pub full: bool,
    /// The next this many writes fail, for no reason the caller can fix.
    pub failing_writes: usize,
    /// Syncs fail, and what they were to save is lost at the next power cut.
    pub failing_syncs: bool,
    /// Operations left before every one fails, as if the power had gone; `None`: no limit.
    pub operations_left: Option<usize>,
}

impl MemoryDisk {
    /// The copy as programs read it.
    #[must_use]
    pub fn copy(&self, key: &RecordingKey) -> Option<&[u8]> {
        self.copies.get(key).map(|copy| copy.bytes.as_slice())
    }

    /// The copy is marked whole.
    #[must_use]
    pub fn is_whole(&self, key: &RecordingKey) -> bool {
        self.copies.get(key).is_some_and(|copy| copy.whole)
    }

    /// Every recording it has a copy of.
    pub fn keys(&self) -> impl Iterator<Item = &RecordingKey> {
        self.copies.keys()
    }

    /// The archive has `bytes` of `key`, and asks its copy to leave.
    pub fn ask_to_leave(&mut self, key: RecordingKey, bytes: u64) {
        self.leaving.insert(key, bytes);
    }

    /// Damages the copy's map: its last byte changes.
    pub fn damage_map(&mut self, key: &RecordingKey) {
        if let Some(last) = self
            .copies
            .get_mut(key)
            .and_then(|copy| copy.map.last_mut())
        {
            *last ^= 1;
        }
    }

    /// The power goes and comes back: each write since its copy's last sync survives only if
    /// `survives` says so (disks write in any order).
    pub fn power_cut(&mut self, mut survives: impl FnMut() -> bool) {
        for copy in self.copies.values_mut() {
            for (offset, bytes) in std::mem::take(&mut copy.unsynced) {
                if survives() {
                    put(&mut copy.synced, offset, &bytes);
                }
            }
            copy.bytes.clone_from(&copy.synced);
        }
        self.operations_left = None;
    }

    fn operate(&mut self) -> io::Result<()> {
        match &mut self.operations_left {
            Some(0) => Err(io::ErrorKind::Other.into()),
            Some(left) => {
                *left -= 1;
                Ok(())
            }
            None => Ok(()),
        }
    }
}

impl RecordingDisk for MemoryDisk {
    fn load(&mut self, key: &RecordingKey) -> Option<LoadedCopy> {
        self.copies.get(key).map(|copy| LoadedCopy {
            map: copy.map.clone(),
            copy_bytes: copy.bytes.len() as u64,
            whole: copy.whole,
        })
    }

    fn write(&mut self, key: &RecordingKey, offset: u64, bytes: &[u8]) -> io::Result<()> {
        self.operate()?;
        if self.full {
            return Err(io::ErrorKind::StorageFull.into());
        }
        if self.failing_writes > 0 {
            self.failing_writes -= 1;
            return Err(io::ErrorKind::Other.into());
        }
        let offset = usize::try_from(offset).map_err(|_| io::ErrorKind::InvalidInput)?;
        let copy = self.copies.entry(*key).or_default();
        put(&mut copy.bytes, offset, bytes);
        copy.unsynced.push((offset, bytes.to_vec()));
        Ok(())
    }

    fn sync(&mut self, key: &RecordingKey) -> io::Result<()> {
        self.operate()?;
        let Some(copy) = self.copies.get_mut(key) else {
            return Ok(());
        };
        if self.failing_syncs {
            copy.unsynced.clear();
            return Err(io::ErrorKind::Other.into());
        }
        for (offset, bytes) in std::mem::take(&mut copy.unsynced) {
            put(&mut copy.synced, offset, &bytes);
        }
        Ok(())
    }

    fn replace_map(&mut self, key: &RecordingKey, map: &[u8]) -> io::Result<()> {
        self.operate()?;
        self.copies.entry(*key).or_default().map = map.to_vec();
        Ok(())
    }

    fn set_whole(&mut self, key: &RecordingKey, whole: bool) -> io::Result<()> {
        self.operate()?;
        self.copies.entry(*key).or_default().whole = whole;
        Ok(())
    }

    fn has_room(&mut self) -> bool {
        !self.full
    }

    fn moved_bytes(&mut self, key: &RecordingKey) -> Option<u64> {
        self.moved.get(key).copied()
    }

    fn mark_moved(&mut self, key: &RecordingKey, bytes: u64) -> io::Result<()> {
        self.operate()?;
        self.moved.insert(*key, bytes);
        Ok(())
    }

    fn unmark_moved(&mut self, key: &RecordingKey) -> io::Result<()> {
        self.operate()?;
        self.moved.remove(key);
        Ok(())
    }

    fn remove_copy(&mut self, key: &RecordingKey) -> io::Result<()> {
        self.operate()?;
        if let Some(copy) = self.copies.get_mut(key) {
            copy.map.clear();
        }
        self.operate()?;
        self.copies.remove(key);
        Ok(())
    }

    fn leaving(&mut self) -> Vec<(RecordingKey, u64)> {
        self.leaving
            .iter()
            .map(|(key, bytes)| (*key, *bytes))
            .collect()
    }

    fn forget_leaving(&mut self, key: &RecordingKey) -> io::Result<()> {
        self.operate()?;
        self.leaving.remove(key);
        Ok(())
    }
}

fn put(into: &mut Vec<u8>, offset: usize, bytes: &[u8]) {
    let end = offset + bytes.len();
    if into.len() < end {
        into.resize(end, 0);
    }
    if let Some(slot) = into.get_mut(offset..end) {
        slot.copy_from_slice(bytes);
    }
}
