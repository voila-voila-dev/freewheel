//! A whole recording on the server's disk.

use std::time::SystemTime;

use bonding_protocol::freewheel::RecordingId;

/// A recording `freewheel-receiver` has whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalCopy {
    /// Whose it is: the box's public key, or `plaintext`. The directory it is in, here and on the storage.
    pub owner: String,
    /// Its name for good.
    pub id: RecordingId,
    /// Its length.
    pub bytes: u64,
    /// When a byte of it was last written.
    pub written_at: SystemTime,
}
