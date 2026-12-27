//! The port between the recordings and the disk.

use std::io;

use super::recording_key::RecordingKey;

/// A copy found on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedCopy {
    /// Its map as last replaced (empty if there is none).
    pub map: Vec<u8>,
    /// The copy's length, in bytes.
    pub copy_bytes: u64,
    /// It was marked whole.
    pub whole: bool,
}

/// What [`RecordingStore`](super::RecordingStore) needs from a disk. A power cut may lose
/// anything written since the last [`sync`](Self::sync), in any part.
pub trait RecordingDisk {
    /// What is on disk of `key`'s copy; `None` if there is no copy.
    fn load(&mut self, key: &RecordingKey) -> Option<LoadedCopy>;

    /// Writes `bytes` at `offset` in the copy, creating it if needed.
    ///
    /// # Errors
    /// They were not written ([`io::ErrorKind::StorageFull`] when the disk is full).
    fn write(&mut self, key: &RecordingKey, offset: u64, bytes: &[u8]) -> io::Result<()>;

    /// Returns once everything written to the copy would survive a power cut.
    ///
    /// # Errors
    /// The disk could not promise it: what was written since the last sync may be lost.
    fn sync(&mut self, key: &RecordingKey) -> io::Result<()>;

    /// Replaces the copy's map, whole or not at all, and returns once the new one (and the copy's
    /// existence) would survive a power cut.
    ///
    /// # Errors
    /// The map may still be the previous one.
    fn replace_map(&mut self, key: &RecordingKey, map: &[u8]) -> io::Result<()>;

    /// Marks the copy whole, or not: whoever looks for finished recordings only sees whole ones.
    ///
    /// # Errors
    /// The mark did not change.
    fn set_whole(&mut self, key: &RecordingKey, whole: bool) -> io::Result<()>;

    /// There is room again, asked after a write found the disk full.
    fn has_room(&mut self) -> bool;

    /// Nothing is expected for `key` for now: what is open for it may be closed.
    fn release(&mut self, key: &RecordingKey) {
        let _ = key;
    }
}
